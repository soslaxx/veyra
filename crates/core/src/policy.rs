use crate::{PROBE, Result};
use rv_core::engine::{Engine, Options, RoutingMode, tunnel_dns};
use rv_rules::{Decision, Network, RouteCtx, Router};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::net::IpAddr;
#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum Capture {
    Tun,
    System,
    Local,
}
impl Default for Capture {
    fn default() -> Self {
        if cfg!(windows) {
            Self::System
        } else {
            Self::Tun
        }
    }
}
impl Capture {
    pub fn name(self) -> &'static str {
        match self {
            Self::Tun => "VPN · TUN",
            Self::System => "Системный прокси",
            Self::Local => "Локальный прокси",
        }
    }
    pub fn tun(self) -> bool {
        self == Self::Tun
    }
}
pub fn dns_override(value: &str) -> Result<Vec<String>> {
    let value = value.trim();
    if value.is_empty() {
        return Ok(vec![]);
    }
    if value.parse::<IpAddr>().is_ok() {
        return Ok(vec![value.into()]);
    }
    if value.starts_with("https://")
        && !value.contains(['@', '#'])
        && !value.chars().any(|c| c.is_whitespace() || c.is_control())
        && value[8..]
            .split_once('/')
            .is_some_and(|(host, path)| !host.is_empty() && !path.is_empty())
        && rv_core::dns::parse(value, None).is_some()
    {
        return Ok(vec![value.to_string()]);
    }
    Err("Укажите IP или полный адрес DoH, например https://dns.google/dns-query".into())
}

#[derive(Default, Serialize, Deserialize, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Mode {
    #[default]
    Smart,
    Global,
    Selective,
    Custom,
    Subscription,
    Direct,
}
impl Mode {
    pub fn name(self) -> &'static str {
        match self {
            Self::Smart => "Smart",
            Self::Global => "Global",
            Self::Selective => "Выборочно",
            Self::Custom => "Свои правила",
            Self::Subscription => "Из подписки",
            Self::Direct => "Напрямую",
        }
    }
    fn key(self) -> &'static str {
        match self {
            Self::Smart => "smart",
            Self::Global => "global",
            Self::Custom => "custom",
            Self::Subscription => "subscription",
            Self::Selective | Self::Direct => "direct",
        }
    }
}
#[derive(Serialize, Deserialize, Clone, PartialEq)]
pub struct Rule {
    pub kind: String,
    pub value: String,
    pub action: String,
    pub enabled: bool,
}
pub const KINDS: [(&str, &str); 9] = [
    ("DOMAIN-SUFFIX", "Домен и поддомены"),
    ("DOMAIN", "Точный домен"),
    ("DOMAIN-KEYWORD", "Часть домена"),
    ("IP-CIDR", "IP или сеть"),
    ("PROCESS-NAME", "Процесс"),
    ("DST-PORT", "Порт"),
    ("NETWORK", "TCP или UDP"),
    ("GEOIP", "GeoIP"),
    ("GEOSITE", "GeoSite"),
];
pub const ACTIONS: [(&str, &str); 3] = [
    ("PROXY", "Через VPN"),
    ("DIRECT", "Напрямую"),
    ("REJECT", "Блокировать"),
];
impl Default for Rule {
    fn default() -> Self {
        Self {
            kind: KINDS[0].0.into(),
            value: String::new(),
            action: "PROXY".into(),
            enabled: true,
        }
    }
}
impl Rule {
    pub fn line(&self) -> Result<String> {
        let s = self.value.trim();
        let ok = match self.kind.as_str() {
            "DOMAIN-SUFFIX" | "DOMAIN" | "DOMAIN-KEYWORD" => {
                s.len() <= 253 && s.chars().all(|c| c.is_alphanumeric() || ".-_".contains(c))
            }
            "IP-CIDR" => rv_core::geo::net(s).is_some(),
            "DST-PORT" => s.parse::<u16>().is_ok_and(|n| n > 0),
            "NETWORK" => matches!(s, "tcp" | "udp"),
            "PROCESS-NAME" => !cfg!(target_os = "android") && s.len() < 256,
            "GEOIP" => matches!(s, "ru" | "private"),
            "GEOSITE" => s == "category-ru",
            _ => false,
        };
        if !ok
            || s.is_empty()
            || s.contains([',', '#', ';', '\n', '\r'])
            || s.chars().any(char::is_control)
            || !ACTIONS.iter().any(|a| a.0 == self.action)
        {
            return Err("Проверьте тип правила и значение".into());
        }
        Ok(format!("{},{},{}", self.kind, s, self.action))
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Policy {
    pub capture: Capture,
    pub port: u16,
    pub locate: bool,
    pub tcp_stack: u8,
    pub split: u8,
    pub apps: String,
    pub preflight: bool,
    pub timeout: u8,
    pub mode: Mode,
    pub rules: Vec<Rule>,
    pub ipv4: bool,
    pub fake: bool,
    pub mtu: u16,
    pub kill: bool,
    pub retry: bool,
    pub dns: String,
    pub bypass: Vec<Rule>,
    pub bypass_on: bool,
}
impl Default for Policy {
    fn default() -> Self {
        Self {
            capture: Capture::default(),
            port: 10808,
            locate: true,
            tcp_stack: 0,
            split: 0,
            apps: String::new(),
            preflight: false,
            timeout: 7,
            mode: Mode::Smart,
            rules: vec![],
            ipv4: false,
            fake: false,
            mtu: 1500,
            kill: false,
            retry: false,
            dns: String::new(),
            bypass: vec![],
            bypass_on: false,
        }
    }
}
impl Policy {
    pub fn geo(&self) -> bool {
        self.mode == Mode::Smart
            || self
                .rules
                .iter()
                .any(|r| r.enabled && r.kind.starts_with("GEO"))
    }
    pub fn lines(&self) -> Result<String> {
        if self.mode == Mode::Direct {
            return Ok(String::new());
        }
        let mut lines = vec![];
        #[cfg(not(target_os = "android"))]
        if self.capture.tun() && self.split != 0 {
            let names = rv_core::procroute::parse_list(&self.apps)?;
            if self.split == 2 && names.is_empty() {
                return Err("Укажите хотя бы одно приложение для VPN".into());
            }
            for name in names {
                lines.push(
                    Rule {
                        enabled: true,
                        kind: "PROCESS-NAME".into(),
                        value: name,
                        action: if self.split == 2 { "PROXY" } else { "DIRECT" }.into(),
                    }
                    .line()?,
                );
            }
            if self.split == 2 {
                lines.push("MATCH,DIRECT".into());
                return Ok(lines.join("\n"));
            }
        }
        for r in self
            .rules
            .iter()
            .chain(self.bypass.iter().filter(|_| self.bypass_on))
            .filter(|r| r.enabled)
        {
            lines.push(r.line()?);
        }
        if self.mode == Mode::Selective {
            lines.push("MATCH,DIRECT".into());
        }
        Ok(lines.join("\n"))
    }
    pub fn options(&self, sub: &Option<String>) -> Result<Value> {
        if !(1280..=9000).contains(&self.mtu) {
            return Err("MTU должен быть от 1280 до 9000".into());
        }
        if !self.capture.tun() && self.port < 1024 {
            return Err("Порт прокси должен быть от 1024 до 65535".into());
        }
        let dns = dns_override(&self.dns)?;
        let route: Option<Value> = sub.as_ref().and_then(|s| serde_json::from_str(s).ok());
        Ok(
            json!({"routingMode":self.mode.key(),"userRules":self.lines()?,"subRouting":route,"ipv4Only":self.ipv4,"fakeDns":self.fake,"locate":self.locate&&self.mode!=Mode::Direct,"tcpStack":match self.tcp_stack{1=>"user",2=>"gvisor",_=>"auto"},"preflight":self.preflight,"pingTimeout":self.timeout.clamp(5,30),"pingUrl":PROBE,"dns":dns}),
        )
    }
    pub fn inspect(&self, p: &mut rv_config::Profile, sub: &Option<String>) -> Result<Value> {
        let o = self.options(sub)?;
        let opts = Options {
            routing: RoutingMode::from_name(self.mode.key()).unwrap(),
            user_rules: self.lines()?,
            fake_dns: self.fake || !self.capture.tun(),
            ipv4_only: self.ipv4,
            sub_routing: o["subRouting"].as_object().cloned().map(Value::Object),
            dns: serde_json::from_value(o["dns"].clone()).unwrap_or_default(),
            ..Default::default()
        };
        if self.capture.tun() {
            tunnel_dns(p, &opts, &[]);
        }
        Engine::inspect(
            p,
            rv_core::geo::PINNED.get().unwrap_or(&Default::default()),
            &opts,
        )
        .map_err(|_| "Не удалось собрать маршруты профиля".into())
    }
}
pub fn explain(
    view: &Value,
    input: &str,
    proc_name: &str,
    port: u16,
    udp: bool,
) -> Result<Vec<String>> {
    let input = input.trim();
    let ip = input.parse().ok();
    let mut ctx = RouteCtx::new(
        (ip.is_none() && !input.is_empty()).then_some(input),
        ip,
        port,
        if udp { Network::Udp } else { Network::Tcp },
    );
    ctx.process = (!proc_name.is_empty()).then_some(proc_name);
    let geo = rv_core::geo::PINNED.get().cloned().unwrap_or_default();
    let mut matches = vec![];
    for (n, item) in view["rules"].as_array().into_iter().flatten().enumerate() {
        let router = Router::new(&json!({"rules":[item["rule"]]}), &geo)
            .map_err(|_| "Ошибка компиляции правила")?;
        let tag = match router.route(&ctx) {
            Decision::Default => continue,
            Decision::Outbound(t) => t,
            Decision::Balancer(t) => format!("Группа {t}"),
        };
        let dest = match tag.as_str() {
            "rv-smart-direct" => "Напрямую, резерв через VPN",
            "proxy" => "VPN",
            "direct" => "Напрямую",
            "block" => "Блокировка",
            _ => &tag,
        };
        let src = item["source"].as_str().unwrap_or("?");
        matches.push(format!("№{}  ·  {src}  →  {dest}", n + 1));
    }
    if matches.is_empty() {
        matches.push(format!(
            "По умолчанию → {}",
            view["defaultRoute"].as_str().unwrap_or("—")
        ))
    }
    Ok(matches)
}
