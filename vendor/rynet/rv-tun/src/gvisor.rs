use std::{
    io::{self, Read, Write},
    net::SocketAddr,
    process::{Child, Command, Stdio},
    sync::mpsc::{SyncSender, TrySendError, sync_channel},
    time::Duration,
};
use tokio::{
    io::AsyncReadExt,
    net::{TcpListener, TcpStream},
    sync::{mpsc, oneshot},
    time::timeout,
};

#[cfg(target_os = "android")]
pub static ANDROID_STACK_BINARY: std::sync::OnceLock<std::path::PathBuf> =
    std::sync::OnceLock::new();

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

pub(super) struct Bridge {
    _process: Process,
    listener: TcpListener,
    key: [u8; 32],
    input: SyncSender<Vec<u8>>,
    output: mpsc::Receiver<Vec<u8>>,
}

pub(super) enum Frame {
    Packet(Vec<u8>),
    Stream(TcpStream, [u8; 32]),
}

fn closed() -> io::Error {
    io::Error::other("gVisor завершил работу или недоступен")
}

impl Bridge {
    pub async fn start(mtu: usize) -> io::Result<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        #[cfg(target_os = "android")]
        let path = ANDROID_STACK_BINARY.get().ok_or_else(closed)?;
        #[cfg(windows)]
        let path = std::env::current_exe()?.with_file_name("veyra-awg.exe");
        #[cfg(not(any(windows, target_os = "android")))]
        let path = "/usr/libexec/veyra-awg";
        let mut cmd = Command::new(path);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut process = Process(
            cmd.arg("--gvisor")
                .arg(listener.local_addr()?.port().to_string())
                .arg(mtu.to_string())
                .stdout(Stdio::piped())
                .stdin(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .map_err(|_| io::Error::other("Не удалось запустить компонент gVisor"))?,
        );
        let mut stdout = process.0.stdout.take().ok_or_else(closed)?;
        let mut stdin = process.0.stdin.take().ok_or_else(closed)?;
        let (ready, rx) = oneshot::channel();
        let (tx, output) = mpsc::channel(512);
        std::thread::Builder::new().spawn(move || -> io::Result<()> {
            let mut key = [0; 32];
            stdout.read_exact(&mut key)?;
            ready.send(key).map_err(|_| closed())?;
            loop {
                let mut len = [0; 4];
                stdout.read_exact(&mut len)?;
                let n = u32::from_be_bytes(len) as usize;
                if !(20..=65535).contains(&n) {
                    return Err(closed());
                }
                let mut pkt = vec![0; n];
                stdout.read_exact(&mut pkt)?;
                tx.blocking_send(pkt).map_err(|_| closed())?;
            }
        })?;
        let key = timeout(Duration::from_secs(5), rx)
            .await
            .map_err(|_| closed())?
            .map_err(|_| closed())?;
        let (input, rx) = sync_channel::<Vec<u8>>(512);
        std::thread::Builder::new().spawn(move || -> io::Result<()> {
            for data in rx {
                stdin.write_all(&data)?;
            }
            Ok(())
        })?;
        Ok(Self {
            _process: process,
            listener,
            key,
            input,
            output,
        })
    }
    pub fn send(&self, data: &[u8]) -> io::Result<()> {
        let mut frame = Vec::with_capacity(data.len() + 4);
        frame.extend_from_slice(&(data.len() as u32).to_be_bytes());
        frame.extend_from_slice(data);
        match self.input.try_send(frame) {
            Err(TrySendError::Disconnected(_)) => Err(closed()),
            // Keep the TUN loop responsive. TCP will retransmit dropped packets.
            Ok(()) | Err(TrySendError::Full(_)) => Ok(()),
        }
    }
}

pub(super) async fn next(bridge: &mut Option<Bridge>) -> io::Result<Frame> {
    let Some(b) = bridge else {
        return std::future::pending().await;
    };
    tokio::select! {
        p=b.output.recv()=>Ok(Frame::Packet(p.ok_or_else(closed)?)),
        r=b.listener.accept()=>Ok(Frame::Stream(r?.0,b.key)),
    }
}

pub(super) async fn authenticate(
    stream: &mut TcpStream,
    key: [u8; 32],
) -> io::Result<(SocketAddr, SocketAddr)> {
    timeout(Duration::from_secs(2), async {
        let mut token = [0; 32];
        stream.read_exact(&mut token).await?;
        if token != key {
            return Err(closed());
        }
        let mut line = Vec::new();
        loop {
            let b = stream.read_u8().await?;
            if b == b'\n' {
                break;
            }
            if line.len() >= 128 {
                return Err(closed());
            }
            line.push(b);
        }
        let (src, dst) = std::str::from_utf8(&line)
            .ok()
            .and_then(|s| s.split_once(' '))
            .ok_or_else(closed)?;
        Ok((
            src.parse().map_err(|_| closed())?,
            dst.parse().map_err(|_| closed())?,
        ))
    })
    .await
    .map_err(|_| closed())?
}
