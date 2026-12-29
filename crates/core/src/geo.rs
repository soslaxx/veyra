use crate::{Result, digest};
use serde::{Deserialize, Serialize};
use std::{io::Read, path::Path, time::Duration};
const REV: &str = "a8dc064e04882da27e3fd19c22c4f9498b235c66";
const IP: &str = "2bf584b3b2b18964a760d5c2c6eefdA16af213a6ed84c0e17974a18887332ed5";
const SITE: &str = "b7315ca2d38ea255ae19638e0e184b986a0bec06048f8f5910c48678cb72882a";
#[derive(Clone, Serialize, Deserialize)]
pub struct Geo {
    ip: String,
    site: String,
}
impl Geo {
    pub fn install(&self) -> Result<()> {
        if !digest(self.ip.as_bytes()).eq_ignore_ascii_case(IP)
            || digest(self.site.as_bytes()) != SITE
        {
            return Err("Контрольная сумма Geo не совпала".into());
        }
        rv_core::geo::PINNED.get_or_init(|| {
            let mut g = rv_core::geo::GeoData::default();
            g.geoip
                .insert("ru".into(), rv_core::geo::parse_cidrs(&self.ip));
            g.geosite.insert(
                "category-ru".into(),
                rv_core::geo::parse_domains(&self.site),
            );
            g
        });
        Ok(())
    }
    pub fn get(dir: &Path, online: bool) -> Result<Self> {
        static CACHE: std::sync::OnceLock<Geo> = std::sync::OnceLock::new();
        if let Some(g) = CACHE.get() {
            return Ok(g.clone());
        }
        let geo = Self::load(dir, online)?;
        Ok(CACHE.get_or_init(|| geo).clone())
    }
    fn load(dir: &Path, online: bool) -> Result<Self> {
        let path = dir.join(format!("geo-{REV}.json"));
        if let Ok(bytes) = std::fs::read(&path)
            && let Ok(g) = serde_json::from_slice::<Geo>(&bytes)
            && g.install().is_ok()
        {
            return Ok(g);
        }
        if !online {
            return Err(
                "Нет баз Smart. Повторите загрузку в диагностике или выберите другой маршрут."
                    .into(),
            );
        }
        let load = |file: &str| -> Result<String> {
            let url = format!(
                "https://raw.githubusercontent.com/MetaCubeX/meta-rules-dat/{REV}/geo/{file}.list"
            );
            let agent: ureq::Agent = ureq::Agent::config_builder()
                .https_only(true)
                .timeout_global(Some(Duration::from_secs(30)))
                .build()
                .into();
            let mut s = String::new();
            agent
                .get(url)
                .call()
                .map_err(|_| "Не удалось загрузить базу Smart. Проверьте доступ к GitHub.")?
                .body_mut()
                .as_reader()
                .take(2 << 20)
                .read_to_string(&mut s)
                .map_err(|_| "Ошибка чтения Geo")?;
            Ok(s)
        };
        let g = Self {
            ip: load("geoip/ru")?,
            site: load("geosite/category-ru")?,
        };
        g.install()?;
        let _ = std::fs::create_dir_all(dir);
        if let Ok(bytes) = serde_json::to_vec(&g) {
            let _ = std::fs::write(path, bytes);
        }
        Ok(g)
    }
}
