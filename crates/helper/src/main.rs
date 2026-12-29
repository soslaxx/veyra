#![cfg_attr(windows, windows_subsystem = "windows")]
use rv_desktop::{core::Cmd, tun};
use serde_json::{Value, json};
use std::{
    io::{Read, Write},
    sync::{OnceLock, mpsc},
};
use veyra_core::{Request, policy::Capture};
enum Event {
    Start(Box<Request>),
    Stop,
    Quit,
    Core(Value),
}
static CHANNEL: OnceLock<mpsc::Sender<Event>> = OnceLock::new();
fn publish(mut v: Value) {
    if let Some(obj) = v.as_object_mut() {
        obj.remove("message");
    }
    if let Some(tx) = CHANNEL.get() {
        let _ = tx.send(Event::Core(v));
    }
}
fn main() {
    if std::env::args().nth(1).as_deref() == Some("--proxy") {
        serve(std::io::stdin(), std::io::stdout(), false);
        return;
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::fd::AsRawFd;
        if std::env::var_os("PKEXEC_UID").is_none() {
            return;
        }
        let Ok(lock) = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open("/run/veyra-helper.lock")
        else {
            return;
        };
        if unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0
            || tun::occupied()
        {
            return;
        }
        serve(std::io::stdin(), std::io::stdout(), true);
    }
    #[cfg(windows)]
    {
        match veyra_platform::windows::helper() {
            Ok((input, out)) => serve(input, out, true),
            Err(e) => std::process::exit(if e.kind() == std::io::ErrorKind::AlreadyExists {
                20
            } else {
                21
            }),
        }
    }
}
fn receive(mut input: impl Read, tx: &mpsc::Sender<Event>) {
    loop {
        let mut len = [0u8; 4];
        if input.read_exact(&mut len).is_err() {
            break;
        }
        let size = u32::from_le_bytes(len) as usize;
        if size > 40 << 20 {
            break;
        }
        let event = if size == 0 {
            Event::Stop
        } else {
            let mut bytes = vec![0; size];
            if input.read_exact(&mut bytes).is_err() {
                break;
            }
            let Ok(req) = serde_json::from_slice::<Request>(&bytes) else {
                break;
            };
            Event::Start(Box::new(req))
        };
        if tx.send(event).is_err() {
            break;
        }
    }
    let _ = tx.send(Event::Quit);
}
fn serve(input: impl Read + Send + 'static, mut output: impl Write, tun_mode: bool) {
    let (tx, rx) = mpsc::channel();
    let _ = CHANNEL.set(tx.clone());
    let mut send = |v: &Value| writeln!(output, "{v}").and_then(|_| output.flush()).is_ok();
    if tun_mode && !tun::capable() {
        send(&json!({"ev":"unavailable"}));
        return;
    }
    if !send(&json!({"ev":"ready","version":2,"tun":tun_mode})) {
        return;
    }
    std::thread::spawn(move || receive(input, &tx));
    // A successful elevation owns only this pipe until the first Start.
    rv_desktop::set_emit(publish);
    let mut core = None;
    let mut active = false;
    let mut closing = false;
    let mut proxy = None;
    let mut system = false;
    let mut port = 0;
    while let Ok(event) = rx.recv() {
        match event {
            Event::Start(req) if !active && !closing => {
                let req = *req;
                if req.policy.capture.tun() != tun_mode || req.validate().is_err() {
                    if !send(&json!({"ev":"error","stage":"profile"})) {
                        break;
                    }
                    continue;
                }
                let Ok(options) = req.policy.options(&req.sub) else {
                    break;
                };
                let channel = core.get_or_insert_with(|| {
                    let core = rv_desktop::core::spawn();
                    if tun_mode {
                        let watcher = core.clone();
                        rv_desktop::netwatch::start(Box::new(move |online| {
                            let _ = watcher.send(Cmd::Network(online));
                        }));
                    }
                    core
                });
                system = req.policy.capture == Capture::System;
                port = if tun_mode { 0 } else { req.policy.port };
                active = true;
                if channel
                    .send(Cmd::Start {
                        text: req.text.to_string(),
                        profile: req.profile,
                        options,
                        tun: tun_mode,
                        port,
                        kill_switch: tun_mode && req.policy.kill,
                        mtu: req.policy.mtu as usize,
                        keep: req.policy.retry,
                    })
                    .is_err()
                {
                    break;
                }
                publish(json!({"ev":"checking"}));
            }
            Event::Start(_) => break,
            Event::Quit | Event::Stop => {
                closing |= matches!(event, Event::Quit);
                proxy.take();
                if active {
                    if core.as_ref().unwrap().send(Cmd::Stop).is_err() {
                        break;
                    }
                } else if closing || !send(&json!({"ev":"stopped"})) {
                    break;
                }
            }
            Event::Core(v) => {
                if !active {
                    continue;
                }
                if v["ev"] == "started" && system && proxy.is_none() && !closing {
                    match veyra_platform::system_proxy::Guard::install(port) {
                        Ok(guard) => proxy = Some(guard),
                        Err(_) => {
                            publish(json!({"ev":"error","stage":"system"}));
                            continue;
                        }
                    }
                }
                if v["ev"] == "stopped" {
                    proxy.take();
                    active = false;
                    if closing {
                        break;
                    }
                }
                if !closing && !send(&v) {
                    if !active {
                        break;
                    }
                    closing = true;
                    if core.as_ref().unwrap().send(Cmd::Stop).is_err() {
                        break;
                    }
                }
            }
        }
    }
    drop(proxy);
    if tun_mode && core.is_some() {
        tun::down();
        #[cfg(windows)]
        tun::close();
    }
}
