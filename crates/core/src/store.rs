// Adapted from ryNet rv-desktop/src/store.rs. GPL-3.0-or-later.
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Sub {
    pub id: String,
    pub url: String,
    pub title: Option<String>,
    pub upload: u64,
    pub download: u64,
    pub total: u64,
    pub expire: u64,
    pub updated: u64,
    pub interval_hours: Option<u32>,
    pub announce: Option<String>,
    pub routing: Option<String>,
    pub support_url: Option<String>,
    pub web_page: Option<String>,
    pub client_override: Option<String>,
    pub headers_override: Option<String>,
    pub update_interval_minutes: Option<u32>,
    #[serde(flatten)]
    pub extra: std::collections::BTreeMap<String, serde_json::Value>,
}

pub fn new_id() -> String {
    let mut bytes = [0u8; 16];
    ring::rand::SecureRandom::fill(&ring::rand::SystemRandom::new(), &mut bytes)
        .expect("OS random source");
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
