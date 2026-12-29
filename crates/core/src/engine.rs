use crate::{geo::Geo, policy::*, *};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    path::Path,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Serialize, Deserialize, Clone)]
pub struct Request {
    pub text: Arc<str>,
    pub profile: String,
    pub policy: Policy,
    pub sub: Option<String>,
    pub geo: Option<Geo>,
}
impl Request {
    pub fn from_library(lib: &Library) -> Result<Self> {
        let (src, node) = lib.current().ok_or("Сначала выберите сервер")?;
        Ok(Self {
            text: src.text.clone(),
            profile: node.name.clone(),
            policy: lib.policy.clone(),
            sub: src.meta.routing.clone(),
            geo: None,
        })
    }
    pub fn validate(&self) -> Result<Value> {
        if self.text.len() > MAX || self.policy.rules.len() + self.policy.bypass.len() > 4096 {
            return Err("Профиль слишком большой".into());
        }
        if self.policy.geo() {
            self.geo.as_ref().ok_or("Нет данных Geo")?.install()?;
        }
        let all = rv_config::parse_subscription(&self.text)
            .map_err(|_| "Не удалось разобрать конфигурацию")?;
        let mut profile = rv_config::find_profile(&all, &self.profile).ok_or("Сервер не найден")?;
        if (rv_core::describe::is_placeholder(&profile)
            && !(self.profile == "VeyraWG"
                && self.text.starts_with("socks5://veyra:")
                && self.text.contains("@127.0.0.1:")))
            || profile.main_outbound().is_none()
        {
            return Err("Неподдерживаемый профиль".into());
        }
        let view = self.policy.inspect(&mut profile, &self.sub)?;
        if view["warnings"].as_array().is_some_and(|a| !a.is_empty()) {
            return Err(
                "Ядро не смогло применить все параметры. Проверьте конфигурацию и правила.".into(),
            );
        }
        Ok(view)
    }
    pub fn prepare(&mut self, dir: &Path, online: bool) -> Result<Value> {
        if self.policy.geo() {
            self.geo = Some(Geo::get(dir, online)?);
        }
        if awg::is_config(&self.text) {
            return self.policy.options(&self.sub);
        }
        self.validate()
    }
}
#[derive(Default, Clone, Copy, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Totals {
    pub up: u64,
    pub down: u64,
    pub vpn_up: u64,
    pub vpn_down: u64,
    pub direct_up: u64,
    pub direct_down: u64,
    pub tcp: u64,
    pub udp: u64,
}
#[derive(Clone, Copy, PartialEq, Default)]
pub enum Phase {
    #[default]
    Idle,
    Preparing,
    Checking,
    Tunnel,
    Verified,
    Direct,
    Failing,
    Retrying,
    Blocked,
    Stopping,
    Error,
}
impl Phase {
    pub fn live(self) -> bool {
        !matches!(self, Self::Idle | Self::Error)
    }
    pub fn name(self) -> &'static str {
        match self {
            Self::Idle => "Отключено",
            Self::Preparing => "Подготовка",
            Self::Checking => "Подключение",
            Self::Tunnel => "Туннель создан",
            Self::Verified => "Подключено",
            Self::Direct => "Прямой маршрут",
            Self::Failing => "Нет ответа",
            Self::Retrying => "Переподключение",
            Self::Blocked => "Трафик закрыт",
            Self::Stopping => "Отключение",
            Self::Error => "Ошибка подключения",
        }
    }
}
#[derive(Default)]
pub struct Session {
    pub exit: Option<String>,
    pub located: bool,
    pub proxy: bool,
    pub phase: Phase,
    pub traffic: Totals,
    pub tunnel: bool,
    pub direct: bool,
    pub error: Option<String>,
}
impl Session {
    pub fn event(&mut self, v: &Value) {
        if self.phase == Phase::Stopping && v["ev"] != "stopped" && v["ev"] != "lost" {
            return;
        }
        if matches!(
            v["ev"].as_str(),
            Some("retrying" | "stopped" | "error" | "lost" | "checking")
        ) {
            self.exit = None;
            self.located = false;
        }
        match v["ev"].as_str().unwrap_or_default() {
            "checking" => self.phase = Phase::Checking,
            "country" if self.tunnel => {
                self.located = true;
                self.exit = v["code"].as_str().map(str::to_string);
                if self.exit.is_some() && self.phase == Phase::Tunnel {
                    self.phase = Phase::Verified;
                }
            }
            "started" if v["mode"] == "tun" || v["mode"] == "proxy" => {
                self.proxy = v["mode"] == "proxy";
                self.exit = None;
                self.located = false;
                self.tunnel = true;
                self.traffic = Totals::default();
                self.phase = if self.direct {
                    Phase::Direct
                } else {
                    Phase::Tunnel
                }
            }
            "stats" if self.tunnel => {
                if let Ok(t) = serde_json::from_value::<Totals>(v.clone()) {
                    if self.phase == Phase::Tunnel
                        && t.vpn_down > self.traffic.vpn_down
                        && t.vpn_up > 0
                    {
                        self.phase = Phase::Verified
                    }
                    self.traffic = t;
                }
            }
            "failing" if self.tunnel => self.phase = Phase::Failing,
            "recovered" if self.tunnel => {
                self.phase = if self.direct {
                    Phase::Direct
                } else {
                    Phase::Tunnel
                }
            }
            "retrying" => {
                self.tunnel = false;
                self.phase = if v["blocked"] == true {
                    Phase::Blocked
                } else {
                    Phase::Retrying
                }
            }
            "error" | "lost" => {
                self.tunnel = false;
                self.phase = if v["blocked"] == true {
                    Phase::Blocked
                } else {
                    Phase::Error
                };
                self.error = Some(
                    if v["ev"] == "lost" {
                        "Связь с ядром потеряна. Проверьте состояние сети."
                    } else {
                        "Не удалось запустить туннель. Проверьте сервер и системное разрешение."
                    }
                    .into(),
                )
            }
            "stopped" => {
                self.phase = Phase::Idle;
                self.tunnel = false;
                self.error = None
            }
            _ => {}
        }
    }
}
pub trait NetworkEngine {
    fn run(
        &self,
        req: Request,
        stop: Arc<AtomicBool>,
        send: impl Fn(Value) + Send + Sync + 'static,
    ) -> Result<()>;
}
pub fn measure(
    awg_path: &Path,
    sources: &[Source],
    ids: std::collections::HashSet<String>,
    stop: Arc<AtomicBool>,
    mut emit: impl FnMut(String, Option<u32>),
) -> Result<()> {
    use rv_core::ping::{self, Mode as ProbeMode};
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|_| "Нет среды для проверки")?;
    rt.block_on(async{
 for src in sources{
   if stop.load(Ordering::Acquire){break}
   let wanted:Vec<_>=src.nodes.iter().filter(|s|s.supported&&ids.contains(&s.id)).collect();
   if wanted.is_empty(){continue}
   let mut req=Request{text:src.text.clone(),profile:wanted[0].name.clone(),policy:Policy::default(),sub:None,geo:None};
   let _wg=match awg::start(&mut req,awg_path){Ok(b)=>b,Err(_)=>{emit(wanted[0].id.clone(),None);continue}};
   let all=rv_config::parse_subscription_dial(&req.text).map_err(|_|"Ошибка профиля")?;
   let names:Vec<_>=wanted.iter().map(|s|if _wg.is_some(){req.profile.clone()}else{s.name.clone()}).collect();
   let index:std::collections::HashMap<_,_>=names.iter().cloned().zip(wanted.iter().map(|s|&s.id)).collect();
   let batch=ping::prepare(all,names,&Default::default());
   for (name,_) in batch.broken{if let Some(id)=index.get(&name){emit(id.to_string(),None)}}
   tokio::select!{
    _=async{while !stop.load(Ordering::Acquire){tokio::time::sleep(std::time::Duration::from_millis(100)).await}}=>break,
    _=ping::ping_stream(batch.profiles,ProbeMode::Proxy,None,ping::Opts::for_batch(6,6000,PROBE),|i,r|{if let Some(id)=index.get(&batch.names[i]){emit(id.to_string(),r.as_ref().ok().copied())}})=>{}
   }
 }
 Ok(())
 })
}
