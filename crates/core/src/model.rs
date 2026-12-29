use crate::{fetch, policy::Policy, store};
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;
pub const BRAND: &str = "Veyra";
pub const PROBE: &str = "https://cp.cloudflare.com/generate_204";
pub const MAX: usize = 16 << 20;
pub type Result<T> = std::result::Result<T, String>;

#[derive(Clone, Serialize, Deserialize)]
pub struct Server {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub endpoint: String,
    pub supported: bool,
}
#[derive(Clone, Default, Serialize, Deserialize)]
pub struct Note {
    #[serde(default)]
    pub measured: u64,
    #[serde(default)]
    pub country: String,
    pub favorite: bool,
    pub alias: String,
    pub samples: Vec<u32>,
    pub failed: bool,
}
impl Note {
    pub fn sample(&mut self, ms: Option<u32>) {
        self.measured = now();
        self.failed = ms.is_none();
        if self.failed {
            self.samples.clear()
        }
        if let Some(ms) = ms {
            self.samples.push(ms);
            if self.samples.len() > 15 {
                self.samples.remove(0);
            }
        }
    }
    pub fn median(&self) -> Option<u32> {
        if self.failed || self.measured == 0 || now().saturating_sub(self.measured) > 300 {
            return None;
        }
        let mut times = self.samples.clone();
        times.sort_unstable();
        times.get(times.len() / 2).copied()
    }
}
#[derive(Clone, Serialize, Deserialize)]
pub struct Source {
    pub meta: store::Sub,
    pub text: Arc<str>,
    pub nodes: Arc<Vec<Server>>,
    #[serde(default)]
    pub removed: HashSet<String>,
}
impl Source {
    pub fn title(&self) -> &str {
        self.meta
            .title
            .as_deref()
            .unwrap_or(if self.meta.url.is_empty() {
                "Локальный импорт"
            } else {
                "Подписка"
            })
    }
    pub fn import(input: &str, old: Option<&Self>, agent: &str) -> Result<Self> {
        let s = input.trim_start_matches('\u{feff}').trim();
        if s.len() > MAX || s.is_empty() {
            return Err("Пустые данные или размер больше 16 МиБ".into());
        }
        if crate::awg::is_config(s) {
            return crate::awg::source(s, "AmneziaWG");
        }
        let id = old.map(|a| a.meta.id.clone()).unwrap_or_else(store::new_id);
        let (meta, text) = if s.starts_with("https://") && !s.contains(char::is_whitespace) {
            let mut retry = None;
            let client = fetch::Client {
                agent: Some(if agent.is_empty() {
                    format!("{BRAND}/{}", env!("CARGO_PKG_VERSION"))
                } else {
                    agent.to_owned()
                }),
                headers: vec![],
                hwid: None,
                happ_retry: true,
            };
            fetch::download_metadata(s, Some(&id), &client, &mut retry).map_err(|why| {
                if let Some(seconds) = retry.and_then(|s| s.parse::<u32>().ok()) {
                    format!("Провайдер просит повторить через {seconds} с")
                } else if why.contains("HWID") {
                    "Провайдер требует ID устройства. Отправка отключена.".into()
                } else {
                    "Не удалось получить подписку. Проверьте ссылку и доступ к ней.".into()
                }
            })?
        } else {
            if s.starts_with("http://") && !s.contains(char::is_whitespace) {
                return Err(
                    "Для подписки нужен HTTPS. Для прокси используйте http-proxy://".into(),
                );
            }
            (
                store::Sub {
                    id,
                    updated: store::now(),
                    ..Default::default()
                },
                s.to_owned(),
            )
        };
        let rows = fetch::describe(&text)
            .map_err(|_| "Формат не распознан. Проверьте ссылку или файл.")?;
        let mut nodes = Vec::new();
        let mut seen = HashSet::new();
        for row in rows {
            if row["placeholder"] == true {
                continue;
            }
            let field = |k: &str| row[k].as_str().unwrap_or_default().to_owned();
            let (name, kind, endpoint) = (field("remarks"), field("kind"), field("server"));
            let key = format!("{}|{}|{}|{}", meta.id, kind, endpoint, name);
            if !seen.insert(key.clone()) {
                continue;
            }
            nodes.push(Server {
                id: key,
                name,
                kind,
                endpoint,
                supported: row["supported"] == true,
            });
        }
        if !nodes.iter().any(|s| s.supported) {
            return Err(
                "В источнике нет совместимых серверов Veyra. Прежние данные сохранены.".into(),
            );
        }
        let mut source = Self {
            meta,
            text: text.into(),
            nodes: Arc::new(nodes),
            removed: old.map(|s| s.removed.clone()).unwrap_or_default(),
        };
        if !source.removed.is_empty() {
            source.prune()?;
        }
        Ok(source)
    }
}
#[derive(Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Library {
    pub sources: Vec<Source>,
    pub selected: String,
    pub notes: BTreeMap<String, Note>,
    pub policy: Policy,
    pub welcome: bool,
    pub theme: u8,
    pub accent: u8,
    pub reduced: bool,
    pub scale: f32,
    pub user_agent: String,
    pub autorefresh: bool,
    pub compact: bool,
    pub grid: bool,
    pub show_names: bool,
}
impl Default for Library {
    fn default() -> Self {
        Self {
            sources: Vec::new(),
            selected: String::new(),
            notes: BTreeMap::new(),
            policy: Policy::default(),
            welcome: true,
            theme: 0,
            accent: 0,
            reduced: false,
            scale: 1.,
            user_agent: String::new(),
            autorefresh: false,
            compact: false,
            grid: true,
            show_names: true,
        }
    }
}
impl Library {
    pub fn servers(&self) -> impl Iterator<Item = (&Source, &Server)> {
        self.sources
            .iter()
            .flat_map(|src| src.nodes.iter().map(move |s| (src, s)))
    }
    pub fn current(&self) -> Option<(&Source, &Server)> {
        self.servers()
            .find(|(_, s)| s.id == self.selected && s.supported)
    }
    pub fn name<'a>(&'a self, s: &'a Server) -> &'a str {
        if !self.show_names {
            return "Скрытый сервер";
        }
        self.notes
            .get(&s.id)
            .map(|n| n.alias.as_str())
            .filter(|s| !s.is_empty())
            .unwrap_or(&s.name)
    }
    pub fn best(&self) -> Option<&Server> {
        self.servers()
            .filter_map(|(_, s)| {
                let note = self.notes.get(&s.id)?;
                if s.supported && !note.failed {
                    Some((s, note.median()?))
                } else {
                    None
                }
            })
            .min_by_key(|(_, ms)| *ms)
            .map(|(s, _)| s)
    }
    pub fn apply(&mut self, source: Source) {
        if let Some(i) = self
            .sources
            .iter()
            .position(|a| a.meta.id == source.meta.id)
        {
            for old in self.sources[i].nodes.iter() {
                if let Some(n) = self.notes.get_mut(&old.id) {
                    n.samples.clear();
                    n.failed = false;
                    n.measured = 0;
                }
            }
            self.sources[i] = source
        } else {
            self.sources.push(source)
        }
        self.reconcile()
    }
    pub fn delete_server(&mut self, id: &str) -> Result<()> {
        let index = self
            .sources
            .iter()
            .position(|s| s.nodes.iter().any(|n| n.id == id))
            .ok_or("Сервер уже удалён")?;
        if self.sources[index].nodes.len() == 1 {
            self.sources.remove(index);
        } else {
            let mut source = self.sources[index].clone();
            source.removed.insert(digest(id.as_bytes()));
            source.prune()?;
            self.sources[index] = source;
        }
        self.reconcile();
        Ok(())
    }
    pub fn reconcile(&mut self) {
        let valid: HashSet<_> = self.servers().map(|(_, s)| s.id.clone()).collect();
        self.notes.retain(|id, _| valid.contains(id));
        if self.current().is_none() {
            let next = self
                .servers()
                .find(|(_, s)| s.supported)
                .map(|(_, s)| s.id.clone())
                .unwrap_or_default();
            self.selected = next;
        }
    }
}
pub fn now() -> u64 {
    store::now()
}
pub fn digest(b: &[u8]) -> String {
    ring::digest::digest(&ring::digest::SHA256, b)
        .as_ref()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

impl Source {
    // Remove the profile from the stored payload too, so it cannot be selected
    // indirectly or re-exported. Preserve disambiguated names across imports.
    fn prune(&mut self) -> Result<()> {
        let deleted: HashSet<_> = self
            .nodes
            .iter()
            .filter(|n| self.removed.contains(&digest(n.id.as_bytes())))
            .map(|n| n.name.clone())
            .collect();
        if deleted.is_empty() {
            return Ok(());
        }
        let err = "Не удалось безопасно разделить конфигурацию. Исходный профиль сохранён.";
        let profiles = rv_config::parse_subscription(&self.text).map_err(|_| err)?;
        let values = rv_config::subscription_values(&self.text).map_err(|_| err)?;
        if profiles.len() != values.len() {
            return Err(err.into());
        }
        let mut kept = Vec::new();
        for (profile, mut value) in profiles.into_iter().zip(values) {
            if deleted.contains(&profile.remarks) {
                continue;
            }
            value
                .as_object_mut()
                .ok_or(err)?
                .insert("remarks".into(), profile.remarks.into());
            kept.push(value);
        }
        let text = serde_json::to_string(&kept).map_err(|_| err)?;
        if text.len() > MAX {
            return Err(err.into());
        }
        let parsed = rv_config::parse_subscription(&text).map_err(|_| err)?;
        let names: HashSet<_> = parsed.iter().map(|p| p.remarks.as_str()).collect();
        if deleted.iter().any(|name| names.contains(name.as_str()))
            || self
                .nodes
                .iter()
                .any(|n| !deleted.contains(&n.name) && !names.contains(n.name.as_str()))
        {
            return Err(err.into());
        }
        Arc::make_mut(&mut self.nodes).retain(|n| !deleted.contains(&n.name));
        if self.nodes.is_empty() {
            return Err("В обновлении остались только удалённые серверы.".into());
        }
        self.text = text.into();
        Ok(())
    }
    pub fn editable(&self, node: &Server) -> Result<String> {
        if crate::awg::is_config(&self.text) {
            return Ok(self.text.to_string());
        }
        let error = "Не удалось выделить параметры этого сервера";
        let index = rv_config::parse_subscription(&self.text)
            .map_err(|_| error)?
            .iter()
            .position(|p| p.remarks == node.name)
            .ok_or(error)?;
        let mut profile = rv_config::subscription_values(&self.text)
            .map_err(|_| error)?
            .into_iter()
            .nth(index)
            .ok_or(error)?;
        profile["remarks"] = node.name.clone().into();
        serde_json::to_string_pretty(&profile).map_err(|_| error.into())
    }
}
