use serde_json::{Value, json};
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::Duration,
};
use veyra_core::{NetworkEngine, Request, Result, awg};
type Reader = Box<dyn Read + Send>;
type Writer = Box<dyn Write + Send>;
struct Link {
    out: Writer,
    events: mpsc::Receiver<Value>,
}
static TUN: Mutex<Option<Link>> = Mutex::new(None);
#[cfg(target_os = "linux")]
fn user_tool(name: &str) -> PathBuf {
    let path = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.parent()?.join("libexec").join(name)));
    path.filter(|p| p.is_file())
        .unwrap_or_else(|| PathBuf::from("/usr/libexec").join(name))
}
pub fn awg_path() -> PathBuf {
    #[cfg(windows)]
    {
        std::env::current_exe()
            .unwrap_or_default()
            .with_file_name("veyra-awg.exe")
    }
    #[cfg(target_os = "linux")]
    {
        user_tool("veyra-awg")
    }
}
fn start(cmd: &mut Command) -> Result<(Reader, Writer)> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x08000000);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("Не удалось запустить помощник · {e}"))?;
    let out = child.stdout.take().ok_or("Нет канала событий")?;
    let input = child.stdin.take().ok_or("Нет канала управления")?;
    std::thread::spawn(move || {
        let _ = child.wait();
    });
    Ok((Box::new(out), Box::new(input)))
}
fn open(tun: bool) -> Result<Link> {
    let (r, out): (Reader, Writer) = if tun {
        #[cfg(target_os = "linux")]
        {
            if !std::path::Path::new("/usr/libexec/veyra-helper").is_file() {
                return Err("Для TUN установите системный пакет Veyra. В переносной сборке доступны режимы прокси.".into());
            }
            start(Command::new("/usr/bin/pkexec").arg("/usr/libexec/veyra-helper"))?
        }
        #[cfg(windows)]
        {
            let (r, w) = crate::windows::spawn().map_err(|e| e.to_string())?;
            (Box::new(r), Box::new(w))
        }
    } else {
        #[cfg(windows)]
        let exe = std::env::current_exe()
            .map_err(|_| "Не найден путь программы")?
            .with_file_name("veyra-helper.exe");
        #[cfg(target_os = "linux")]
        let exe = user_tool("veyra-helper");
        start(Command::new(exe).arg("--proxy"))?
    };
    let (tx, events) = mpsc::sync_channel(16);
    std::thread::spawn(move || {
        for line in BufReader::new(r).lines() {
            let Ok(line) = line else { break };
            if let Ok(v) = serde_json::from_str::<Value>(&line)
                && tx.send(v).is_err()
            {
                break;
            }
        }
    });
    let ready = events
        .recv_timeout(Duration::from_secs(if cfg!(windows) { 12 } else { 90 }))
        .map_err(|_| "Помощник не подтвердил готовность. Проверьте версию и разрешение системы.")?;
    if ready["ev"] != "ready" || ready["tun"] != tun || ready["version"] != 2 {
        return Err(
            "Несовместимый помощник или TUN занят. Закройте другие экземпляры Veyra.".into(),
        );
    }
    Ok(Link { out, events })
}
pub fn authorize() -> Result<()> {
    let mut slot = TUN.lock().map_err(|_| "Канал TUN недоступен")?;
    if slot.is_none() {
        *slot = Some(open(true)?);
    }
    Ok(())
}
pub fn release() {
    if let Ok(mut slot) = TUN.lock() {
        slot.take();
    }
}
impl NetworkEngine for crate::VeyraEngine {
    fn run(
        &self,
        mut req: Request,
        stop: Arc<AtomicBool>,
        send: impl Fn(Value) + Send + Sync + 'static,
    ) -> Result<()> {
        if stop.load(Ordering::Acquire) {
            send(json!({"ev":"stopped"}));
            return Ok(());
        }
        let _bridge = awg::start(&mut req, &awg_path())?;
        let data = serde_json::to_vec(&req).map_err(|_| "Ошибка конфигурации")?;
        if data.len() > 40 << 20 {
            return Err("Превышен размер сообщения".into());
        }
        let tun = req.policy.capture.tun();
        #[cfg(windows)]
        let mut link = if tun {
            TUN.lock()
                .map_err(|_| "Канал занят")?
                .take()
                .ok_or("Выберите TUN ещё раз, чтобы разрешить доступ")?
        } else {
            open(false)?
        };
        #[cfg(target_os = "linux")]
        let mut link = open(tun)?;
        if stop.load(Ordering::Acquire) {
            #[cfg(windows)]
            if tun {
                *TUN.lock().unwrap() = Some(link)
            }
            send(json!({"ev":"stopped"}));
            return Ok(());
        }
        let gone = "Помощник отключился. Выберите режим подключения повторно.";
        link.out
            .write_all(&(data.len() as u32).to_le_bytes())
            .and_then(|_| link.out.write_all(&data))
            .and_then(|_| link.out.flush())
            .map_err(|_| gone)?;
        drop(data);
        let mut failure = None;
        let mut stopping = None;
        loop {
            if (stop.load(Ordering::Acquire) || failure.is_some()) && stopping.is_none() {
                link.out
                    .write_all(&0u32.to_le_bytes())
                    .and_then(|_| link.out.flush())
                    .map_err(|_| gone)?;
                stopping = Some(std::time::Instant::now());
            }
            if stopping.is_some_and(|t| t.elapsed() > Duration::from_secs(30)) {
                return Err("Нет подтверждения остановки. Проверьте параметры системы.".into());
            }
            match link.events.recv_timeout(Duration::from_millis(80)) {
                Ok(v) => {
                    if v["ev"] == "error" && v["blocked"] != true {
                        failure = Some(match v["stage"].as_str() {
                            Some("connect") => {
                                "Сервер не прошёл проверку HTTPS. Проверьте адрес и параметры профиля."
                            }
                            Some("profile") => "Помощник отклонил параметры профиля или DNS.",
                            Some("system") => {
                                "Система не разрешила изменить прокси. Попробуйте локальный режим."
                            }
                            Some("gvisor") => {
                                "Не удалось запустить gVisor. Проверьте комплектность сборки или выберите стек Авто."
                            }
                            Some("start") if !tun => {
                                "Не удалось открыть прокси. Проверьте, свободен ли локальный порт."
                            }
                            Some("start") => {
                                "Ошибка создания интерфейса TUN или маршрутов. Проверьте драйвер и другие VPN."
                            }
                            _ => "Системный компонент прервал соединение.",
                        });
                        continue;
                    }
                    if v["ev"] == "stopped" {
                        #[cfg(windows)]
                        if tun {
                            *TUN.lock().unwrap() = Some(link)
                        }
                        drop(_bridge);
                        if let Some(msg) = failure {
                            return Err(msg.to_owned());
                        }
                        send(v);
                        return Ok(());
                    }
                    send(v)
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(gone.into()),
                Err(mpsc::RecvTimeoutError::Timeout) => {}
            }
        }
    }
}
