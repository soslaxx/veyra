// Adapted from ryNet rv-desktop/src/fetch.rs. GPL-3.0-or-later. See THIRD_PARTY_NOTICES.
use std::io::Read;

use std::time::Duration;

use base64::Engine;

use serde_json::Value;

use crate::store::{self, Sub};

const HAPP_AGENT: &str = "Happ/4.3.0";

fn agent(https_only: bool) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .https_only(https_only)
        .timeout_global(Some(Duration::from_secs(30)))
        .build()
        .into()
}

fn cleartext(url: &str) -> bool {
    url.trim_start()
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
}

fn b64(s: &str) -> Option<String> {
    use base64::engine::general_purpose::{STANDARD, STANDARD_NO_PAD, URL_SAFE, URL_SAFE_NO_PAD};
    let t = s.trim();
    [STANDARD, URL_SAFE, STANDARD_NO_PAD, URL_SAFE_NO_PAD]
        .iter()
        .find_map(|e| {
            e.decode(t.trim_end_matches('='))
                .ok()
                .or_else(|| e.decode(t).ok())
        })
        .and_then(|b| String::from_utf8(b).ok())
}

fn text(v: Option<String>) -> Option<String> {
    let v = v?.trim().to_string();
    let v = match v.strip_prefix("base64:") {
        Some(b) => b64(b)?,
        None => v,
    };
    Some(v.trim().to_string()).filter(|s| !s.is_empty())
}

fn happ_routing(link: Option<String>) -> Option<String> {
    let link = link?;
    let text = link.trim();
    let data = if let Some(at) = text.to_ascii_lowercase().find("://routing/") {
        let rest = &text[at + 11..];
        let kind = rest.split(['/', '?']).next()?;
        if !kind.eq_ignore_ascii_case("add") && !kind.eq_ignore_ascii_case("onadd") {
            return None;
        }
        rest.split_once("?data=")
            .map(|(_, b)| b)
            .or_else(|| rest.split_once('/').map(|(_, b)| b))?
    } else {
        text
    };
    let bytes = data.as_bytes();
    let mut decoded = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%'
            && i + 2 < bytes.len()
            && let (Some(h), Some(l)) = (
                (bytes[i + 1] as char).to_digit(16),
                (bytes[i + 2] as char).to_digit(16),
            )
        {
            decoded.push((h << 4 | l) as u8);
            i += 3;
        } else {
            decoded.push(bytes[i]);
            i += 1;
        }
    }
    let json = b64(std::str::from_utf8(&decoded).ok()?.trim())?;
    serde_json::from_str::<serde_json::Value>(&json)
        .ok()
        .filter(|v| v.is_object())
        .map(|v| v.to_string())
}

fn routing_line(body: &str) -> Option<String> {
    let compact: String = body.chars().filter(|c| !c.is_whitespace()).collect();
    let plain = b64(&compact).unwrap_or_else(|| body.to_string());
    plain
        .lines()
        .map(str::trim)
        .find(|l| {
            l.split_once("://").is_some_and(|(_, r)| {
                r.get(..8)
                    .is_some_and(|p| p.eq_ignore_ascii_case("routing/"))
            })
        })
        .map(str::to_string)
}

pub struct Client {
    pub agent: Option<String>,
    pub headers: Vec<(String, String)>,
    pub hwid: Option<String>,
    pub happ_retry: bool,
}

struct Got {
    headers: Vec<(String, String)>,
    body: String,
}

fn device_os() -> (&'static str, String) {
    (std::env::consts::OS, String::new())
}

fn get(
    url: &str,
    ua: &str,
    client: &Client,
    retry_after: &mut Option<String>,
) -> Result<Got, String> {
    let mut req = agent(!cleartext(url)).get(url).header("User-Agent", ua);
    if let Some(hwid) = &client.hwid
        && !cleartext(url)
    {
        let (os, version) = device_os();
        req = req
            .header("x-hwid", hwid)
            .header("x-device-os", os)
            .header("x-ver-os", version)
            .header("x-device-model", "PC");
    }
    for (k, v) in &client.headers {
        req = req.header(k.as_str(), v.as_str());
    }
    let mut resp = req.call().map_err(|e| {
        format!(
            "{}: {e}",
            rv_core::lang::t(
                "Не удалось загрузить подписку",
                "Couldn't load the subscription"
            )
        )
    })?;
    let headers = resp
        .headers()
        .iter()
        .map(|(k, v)| {
            (
                k.as_str().to_ascii_lowercase(),
                v.to_str().unwrap_or("").to_string(),
            )
        })
        .collect::<Vec<_>>();
    let status = resp.status().as_u16();
    if matches!(status, 429 | 503) {
        *retry_after = headers
            .iter()
            .find(|(k, _)| k == "retry-after")
            .map(|(_, v)| v.chars().take(128).collect());
    }
    let mut body = String::new();
    resp.body_mut()
        .as_reader()
        .take((16 << 20) + 1)
        .read_to_string(&mut body)
        .map_err(|e| format!("{}: {e}", rv_core::lang::t("Подписка", "Subscription")))?;
    if body.len() > (16 << 20) {
        return Err("size".into());
    }
    if headers
        .iter()
        .any(|(k, _)| k == "x-hwid-max-devices-reached")
    {
        return Err(rv_core::lang::t(
            "Достигнут лимит устройств в подписке",
            "The subscription's device limit is reached",
        )
        .into());
    }
    if !(200..300).contains(&status) {
        return Err(format!(
            "{} {status}",
            rv_core::lang::t("Панель ответила кодом", "The panel responded with code")
        ));
    }
    Ok(Got { headers, body })
}

pub fn need_hwid() -> String {
    rv_core::lang::t(
        "Провайдер подписки требует HWID: включите «Отправлять HWID»",
        "The subscription provider requires HWID: turn on \"Send HWID\"",
    )
    .into()
}

fn hwid_cleartext() -> String {
    rv_core::lang::t(
        "Провайдер подписки требует HWID, а ссылка без шифрования (http://): по такой ссылке HWID не отправляется. Нужна ссылка https://",
        "The subscription provider requires HWID, but the link is unencrypted (http://): HWID is not sent over such a link. An https:// link is needed",
    )
    .into()
}

pub fn describe(text: &str) -> Result<Vec<serde_json::Value>, String> {
    let v = rv_core::describe::describe(text).map_err(|e| {
        format!(
            "{}: {e}",
            rv_core::lang::t(
                "Не похоже на подписку",
                "This doesn't look like a subscription"
            )
        )
    })?;
    Ok(v.as_array().cloned().unwrap_or_default())
}

pub fn download(url: &str, id: Option<&str>, client: &Client) -> Result<(Sub, String), String> {
    download_metadata(url, id, client, &mut None)
}

pub fn download_metadata(
    url: &str,
    id: Option<&str>,
    client: &Client,
    retry_after: &mut Option<String>,
) -> Result<(Sub, String), String> {
    *retry_after = None;
    let version = env!("CARGO_PKG_VERSION");
    let ua = client.agent.clone().unwrap_or_else(|| {
        let (os, os_version) = device_os();
        format!("Veyra/{version} ({os} {os_version})").replace(" )", ")")
    });
    let mut got = get(url, &ua, client, retry_after)?;
    let only_stubs = |t: &str| {
        describe(t)
            .map(|p| !p.is_empty() && p.iter().all(|x| x["placeholder"] == true))
            .unwrap_or(true)
    };
    if client.happ_retry && only_stubs(&got.body) {
        got = get(url, HAPP_AGENT, client, retry_after)?;
    }
    let sent_hwid = client.hwid.is_some() && !cleartext(url);
    let wants_hwid = !sent_hwid && got.headers.iter().any(|(k, _)| k == "x-hwid-not-supported");
    let hwid_error = || {
        if client.hwid.is_some() {
            hwid_cleartext()
        } else {
            need_hwid()
        }
    };
    let profiles = describe(&got.body).map_err(|e| if wants_hwid { hwid_error() } else { e })?;
    if profiles.iter().all(|p| p["placeholder"] == true) {
        if wants_hwid {
            return Err(hwid_error());
        }
        return Err(rv_core::lang::t(
            "Подписка без серверов (панель требует HWID или не поддерживает клиент)",
            "The subscription has no servers (the panel requires HWID or doesn't support the client)",
        )
        .into());
    }
    let h = |name: &str| -> Option<String> {
        got.headers
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.clone())
            .or_else(|| {
                got.body
                    .lines()
                    .map(str::trim)
                    .take_while(|l| l.is_empty() || l.starts_with('#'))
                    .filter_map(|l| l.trim_start_matches('#').split_once(':'))
                    .find(|(k, _)| k.trim().eq_ignore_ascii_case(name))
                    .map(|(_, v)| v.trim().to_string())
            })
    };
    let ui: Vec<(String, u64)> = h("subscription-userinfo")
        .unwrap_or_default()
        .split(';')
        .filter_map(|kv| {
            kv.split_once('=')
                .map(|(k, v)| (k.trim().to_string(), v.trim().parse().unwrap_or(0)))
        })
        .collect();
    let u = |k: &str| ui.iter().find(|(n, _)| n == k).map_or(0, |(_, v)| *v);
    let link = |v: Option<String>| {
        v.map(|s| s.trim().to_string())
            .filter(|s| s.starts_with("https://") || s.starts_with("http://"))
    };
    let sub = Sub {
        id: id.map(str::to_string).unwrap_or_else(store::new_id),
        url: url.to_owned(),
        title: text(h("profile-title")),
        upload: u("upload"),
        download: u("download"),
        total: u("total"),
        expire: u("expire"),
        updated: store::now(),
        interval_hours: h("profile-update-interval").and_then(|v| v.trim().parse().ok()),
        announce: text(h("announce")),
        support_url: link(h("support-url")),
        web_page: link(h("profile-web-page-url")),
        client_override: None,
        headers_override: None,
        update_interval_minutes: None,
        extra: ["new-url", "new-domain"]
            .into_iter()
            .filter_map(|k| h(k).map(|v| (k.to_owned(), Value::String(v))))
            .collect(),
        routing: happ_routing(h("routing").or_else(|| routing_line(&got.body))),
    };
    Ok((sub, got.body))
}
