//! Parse wg-quick/AmneziaWG INI as data only. Preserve the original for editing and export.
use crate::*;
use base64::{Engine as _, engine::general_purpose::STANDARD};
use std::{
    io::{BufRead, BufReader, Write},
    net::IpAddr,
    process::{Child, Command, Stdio},
    sync::Arc,
};
pub fn is_config(s: &str) -> bool {
    s.trim_start_matches('\u{feff}')
        .lines()
        .map(str::trim)
        .find(|l| !l.is_empty() && !l.starts_with(['#', ';']))
        .is_some_and(|s| s.eq_ignore_ascii_case("[Interface]"))
}
pub fn source(text: &str, name: &str) -> Result<Source> {
    let cfg = parse(text)?;
    let kind = if cfg.extended {
        "AmneziaWG"
    } else {
        "WireGuard"
    };
    let title = if name == "AmneziaWG" { kind } else { name };
    let meta = Sub {
        id: store::new_id(),
        updated: now(),
        title: Some(title.to_string()),
        ..Default::default()
    };
    let node = Server {
        id: format!("{}|wg", meta.id),
        kind: kind.into(),
        name: title.into(),
        endpoint: cfg.endpoint.clone(),
        supported: true,
    };
    Ok(Source {
        meta,
        text: Arc::from(text),
        removed: Default::default(),
        nodes: Arc::new(vec![node]),
    })
}
#[derive(Default, serde::Serialize)]
struct Config {
    addresses: Vec<String>,
    dns: Vec<String>,
    mtu: u16,
    device: String,
    peers: Vec<String>,
    #[serde(skip)]
    extended: bool,
    #[serde(skip)]
    endpoint: String,
}
fn key(s: &str) -> Result<String> {
    let b = STANDARD.decode(s).map_err(|_| "Неверный формат ключа WG")?;
    if b.len() != 32 || b.iter().all(|n| *n == 0) {
        return Err("Проверьте длину и значение ключа WG".into());
    }
    Ok(b.iter().map(|n| format!("{n:02x}")).collect())
}
fn parse(s: &str) -> Result<Config> {
    let mut cfg = Config {
        mtu: 1420,
        ..Default::default()
    };
    let mut iface = false;
    let mut seen = std::collections::HashSet::new();
    for (i, line) in s.trim_start_matches('\u{feff}').lines().enumerate() {
        let line = line.split('#').next().unwrap().trim();
        if line.is_empty() || line.starts_with(';') {
            continue;
        }
        let err = || format!("Проверьте параметр WG в строке {}", i + 1);
        if line.eq_ignore_ascii_case("[Interface]") && !iface {
            iface = true;
            continue;
        }
        if !iface {
            return Err(err());
        }
        if line.eq_ignore_ascii_case("[Peer]") {
            cfg.peers.push(String::new());
            seen.clear();
            continue;
        }
        let (k, v) = line.split_once('=').ok_or_else(err)?;
        let k = k.trim().to_ascii_lowercase();
        let k = k.as_str();
        let v = v.trim();
        if v.is_empty() || v.chars().any(char::is_control) || v.len() > 32768 {
            return Err(err());
        }
        if !matches!(k, "allowedips" | "address" | "dns") && !seen.insert(k.to_owned()) {
            return Err(err());
        }
        if let Some(peer) = cfg.peers.last_mut() {
            match k {
                "publickey" => peer.insert_str(0, &format!("public_key={}\n", key(v)?)),
                "presharedkey" => peer.push_str(&format!("preshared_key={}\n", key(v)?)),
                "allowedips" => {
                    for net in v.split(',').map(str::trim) {
                        if rv_core::geo::net(net).is_none() {
                            return Err(err());
                        }
                        peer.push_str(&format!("allowed_ip={net}\n"))
                    }
                }
                "endpoint" => {
                    let (host, port) = v.rsplit_once(':').ok_or_else(err)?;
                    if host.is_empty()
                        || host.contains(char::is_whitespace)
                        || port.parse::<u16>().unwrap_or(0) == 0
                    {
                        return Err(err());
                    }
                    if cfg.endpoint.is_empty() {
                        cfg.endpoint = v.into()
                    }
                    peer.push_str(&format!("endpoint={v}\n"))
                }
                "persistentkeepalive" => peer.push_str(&format!(
                    "persistent_keepalive_interval={}\n",
                    if v == "off" {
                        0
                    } else {
                        v.parse::<u16>().map_err(|_| err())?
                    }
                )),
                _ => return Err(err()),
            }
            continue;
        }
        let header;
        let v = match k {
            "randomtrailers" | "disablecookies" => match v.to_ascii_lowercase().as_str() {
                "true" | "on" | "yes" | "1" => "true",
                "false" | "off" | "no" | "0" => "false",
                _ => return Err(format!("Строка {}. Для {k} укажите on или off", i + 1)),
            },
            "headerprotectionkey" if v.len() != 64 => {
                header = key(v)?;
                &header
            }
            _ => v,
        };
        let field = match k {
            "address" | "dns" => {
                for item in v.split(',').map(str::trim) {
                    let ip = item
                        .split('/')
                        .next()
                        .unwrap()
                        .parse::<IpAddr>()
                        .map_err(|_| err())?;
                    if k == "address" {
                        cfg.addresses.push(ip.to_string())
                    } else {
                        cfg.dns.push(ip.to_string())
                    }
                }
                continue;
            }
            "mtu" => {
                cfg.mtu = v.parse().map_err(|_| err())?;
                if !(576..=9000).contains(&cfg.mtu) {
                    return Err(err());
                }
                continue;
            }
            "privatekey" => {
                cfg.device.push_str(&format!("private_key={}\n", key(v)?));
                continue;
            }
            "listenport" => "listen_port",
            "contentpaddingaddition" => "content_padding_addition",
            "rekeyaftertime" => "rekey_after_time",
            "rekeytimeout" => "rekey_timeout",
            "rejectaftertime" => "reject_after_time",
            "keepalivetimeout" => "keepalive_timeout",
            "maxhandshakeattempts" => "max_handshake_attempts",
            "randomtrailers" => "random_trailers",
            "disablecookies" => "disable_cookies",
            "headerprotectionkey" => "header_protection_key",
            "jc" | "jmin" | "jmax" | "s1" | "s2" | "s3" | "s4" | "h1" | "h2" | "h3" | "h4"
            | "i1" | "i2" | "i3" | "i4" | "i5" => k,
            _ => {
                return Err(format!(
                    "Строка {} содержит неподдерживаемый параметр WG. Системные команды не выполняются.",
                    i + 1
                ));
            }
        };
        cfg.extended |= k != "listenport";
        cfg.device.push_str(&format!("{field}={v}\n"));
    }
    if !cfg.device.lines().any(|l| l.starts_with("private_key="))
        || cfg.addresses.is_empty()
        || cfg.peers.is_empty()
        || cfg.peers.iter().any(|p| {
            !["public_key=", "endpoint=", "allowed_ip="]
                .iter()
                .all(|k| p.lines().any(|l| l.starts_with(k)))
        })
    {
        return Err("Для WG нужны PrivateKey, Address и хотя бы один Peer с PublicKey, Endpoint и AllowedIPs.".into());
    }
    Ok(cfg)
}
pub struct Bridge(Child);
impl Drop for Bridge {
    fn drop(&mut self) {
        self.0.stdin.take();
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
pub fn start(req: &mut Request, path: &std::path::Path) -> Result<Option<Bridge>> {
    if !is_config(&req.text) {
        return Ok(None);
    }
    let cfg = parse(&req.text)?;
    let mut cmd = Command::new(path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut handle = Bridge(
        cmd.stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn()
            .map_err(
                |_| "Не удалось запустить компонент AmneziaWG. Проверьте комплектность сборки.",
            )?,
    );
    let child = &mut handle.0;
    let input = child.stdin.as_mut().unwrap();
    serde_json::to_writer(&mut *input, &cfg).map_err(|_| "Ошибка передачи конфигурации WG")?;
    input
        .write_all(b"\n")
        .map_err(|_| "Компонент WG не ответил")?;
    let stdout = child.stdout.take().ok_or("Нет канала WG")?;
    let (tx, rx) = std::sync::mpsc::sync_channel(1);
    std::thread::spawn(move || {
        use std::io::Read;
        let mut line = String::new();
        let read = BufReader::new(stdout.take(256)).read_line(&mut line);
        let _ = tx.send(read.map(|_| line));
    });
    let response = rx
        .recv_timeout(std::time::Duration::from_secs(12))
        .map_err(|_| "Компонент WG не ответил за 12 секунд. Проверьте Endpoint.")?
        .map_err(|_| "Ошибка запуска WG")?;
    match response.trim() {
        "ERR resolve" => return Err("Не удалось определить адрес Endpoint WG".into()),
        "ERR interface" => return Err("Для Endpoint WG не найден исходящий интерфейс".into()),
        "ERR device" => {
            return Err("Не удалось создать сетевой стек WG. Проверьте Address и MTU".into());
        }
        "ERR config" => {
            return Err("Ядро AWG отклонило конфигурацию. Проверьте диапазоны и заголовки".into());
        }
        "ERR bind" => {
            return Err("Не удалось открыть UDP-сокет WG. Проверьте ListenPort и интерфейс".into());
        }
        "ERR local" => return Err("Не удалось открыть локальный канал WG".into()),
        _ => {}
    }
    let mut parts = response.split_whitespace();
    let port = parts
        .next()
        .and_then(|v| v.parse::<u16>().ok())
        .filter(|p| *p > 0)
        .ok_or("AmneziaWG отклонил параметры. Проверьте ключи, адрес и расширенные поля.")?;
    let secret = parts
        .next()
        .filter(|s| s.len() == 48 && s.bytes().all(|b| b.is_ascii_hexdigit()))
        .ok_or("Ошибка канала WG")?;
    req.text = format!("socks5://veyra:{secret}@127.0.0.1:{port}#VeyraWG").into();
    req.profile = "VeyraWG".into();
    if req.policy.dns.is_empty() {
        if let Some(dns) = cfg.dns.first() {
            req.policy.dns = dns.clone()
        }
    }
    req.policy.mtu = cfg.mtu.clamp(1280, 9000);
    Ok(Some(handle))
}
