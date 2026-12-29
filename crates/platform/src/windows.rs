use std::{
    fs::{self, File, OpenOptions},
    io::{self, Error},
    os::windows::{
        ffi::OsStrExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::PathBuf,
    ptr::{null, null_mut},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Storage::FileSystem::*,
    System::{Pipes::*, Threading::*},
    UI::Shell::*,
};
const DLL: &str = "e5da8447dc2c320edc0fc52fa01885c103de8c118481f683643cacc3220dafce";
fn valid_dll(exe: &std::path::Path) -> io::Result<()> {
    if veyra_core::digest(&fs::read(exe.with_file_name("wintun.dll"))?) != DLL {
        return Err(Error::other("Контрольная сумма wintun.dll не совпала"));
    }
    Ok(())
}
fn wide(s: impl AsRef<std::ffi::OsStr>) -> Vec<u16> {
    s.as_ref().encode_wide().chain([0]).collect()
}
fn path(s: &str, tag: &str) -> String {
    format!(r"\\.\pipe\Veyra.{s}.{tag}")
}
fn server(name: &str) -> io::Result<File> {
    let h = unsafe {
        CreateNamedPipeW(
            wide(name).as_ptr(),
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
            PIPE_TYPE_BYTE | PIPE_NOWAIT | PIPE_REJECT_REMOTE_CLIENTS,
            1,
            65536,
            65536,
            1000,
            null(),
        )
    };
    if h == INVALID_HANDLE_VALUE {
        return Err(Error::last_os_error());
    }
    Ok(unsafe { File::from_raw_handle(h) })
}
fn accept(f: &File, pid: u32, child: &OwnedHandle) -> io::Result<()> {
    let h = f.as_raw_handle();
    let until = Instant::now() + Duration::from_secs(12);
    if pid == 0 {
        return Err(Error::other("Windows не сообщил PID помощника"));
    }
    let mut peer = 0;
    unsafe {
        loop {
            // A nonblocking first ConnectNamedPipe can report a listener, not a peer.
            let _ = ConnectNamedPipe(h, null_mut());
            if GetNamedPipeClientProcessId(h, &mut peer) != 0 && peer != 0 {
                break;
            }
            if WaitForSingleObject(child.as_raw_handle(), 25) != WAIT_TIMEOUT {
                let mut code = 0;
                GetExitCodeProcess(child.as_raw_handle(), &mut code);
                return Err(Error::other(format!(
                    "Помощник завершился до открытия канала (код {code})"
                )));
            }
            if Instant::now() >= until {
                return Err(Error::other("Помощник не открыл канал за 12 секунд"));
            }
        }
        if peer != pid {
            return Err(Error::other("PID отправителя не совпал"));
        }
        if SetNamedPipeHandleState(h, &PIPE_WAIT, null(), null()) == 0 {
            return Err(Error::other(format!(
                "Режим канала · {}",
                Error::last_os_error()
            )));
        }
    }
    Ok(())
}
pub fn spawn() -> io::Result<(File, File)> {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut nonce = [0u8; 16];
    SystemRandom::new()
        .fill(&mut nonce)
        .map_err(|_| Error::other("random"))?;
    let id = veyra_core::digest(&nonce);
    let exe = std::env::current_exe()?.with_file_name("veyra-helper.exe");
    valid_dll(&exe).map_err(|e| Error::other(format!("wintun.dll · {e}")))?;
    if !exe.is_file() {
        return Err(Error::other("Не найден veyra-helper.exe рядом с Veyra"));
    }
    let r = server(&path(&id, "events"))?;
    let w = server(&path(&id, "commands"))?;
    let file = wide(&exe);
    let args = wide(format!("{id} {}", std::process::id()));
    let runas = wide("runas");
    let cwd = wide(exe.parent().unwrap());
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC,
        lpFile: file.as_ptr(),
        lpParameters: args.as_ptr(),
        lpVerb: runas.as_ptr(),
        lpDirectory: cwd.as_ptr(),
        nShow: 0,
        ..Default::default()
    };
    unsafe {
        if ShellExecuteExW(&mut info) == 0 || info.hProcess.is_null() {
            let e = Error::last_os_error();
            if e.raw_os_error() == Some(1223) {
                return Err(Error::other("Доступ к TUN отклонён"));
            }
            return Err(Error::other(format!("Запуск помощника · {e}")));
        }
        let child = OwnedHandle::from_raw_handle(info.hProcess);
        let pid = GetProcessId(child.as_raw_handle());
        accept(&r, pid, &child)?;
        accept(&w, pid, &child)?;
    }
    Ok((r, w))
}
fn check_server(f: &File, expected: u32) -> io::Result<()> {
    let mut pid = 0;
    unsafe {
        if GetNamedPipeServerProcessId(f.as_raw_handle(), &mut pid) == 0 || pid != expected {
            return Err(Error::other("peer"));
        }
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if h.is_null() {
            return Err(Error::last_os_error());
        }
        let _owner = OwnedHandle::from_raw_handle(h);
        let mut buffer = vec![0u16; 32768];
        let mut len = buffer.len() as u32;
        if QueryFullProcessImageNameW(h, 0, buffer.as_mut_ptr(), &mut len) == 0 {
            return Err(Error::last_os_error());
        }
        let name = PathBuf::from(String::from_utf16_lossy(&buffer[..len as usize]));
        if fs::canonicalize(name)?
            != fs::canonicalize(std::env::current_exe()?.with_file_name("veyra.exe"))?
        {
            return Err(Error::other("client"));
        }
    }
    Ok(())
}
pub fn helper() -> io::Result<(File, File)> {
    let mut args = std::env::args().skip(1);
    let id = args.next().unwrap_or_default();
    let pid = args
        .next()
        .and_then(|v| v.parse().ok())
        .ok_or_else(|| Error::other("pid"))?;
    if id.len() != 64 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(Error::other("nonce"));
    }
    valid_dll(&std::env::current_exe()?)?;
    // Do not allow the lower-integrity pipe server to impersonate this process.
    let w = OpenOptions::new()
        .write(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(path(&id, "events"))?;
    let r = OpenOptions::new()
        .read(true)
        .security_qos_flags(SECURITY_IDENTIFICATION)
        .open(path(&id, "commands"))?;
    check_server(&w, pid)?;
    check_server(&r, pid)?;
    unsafe {
        let m = CreateMutexW(null(), 1, wide(r"Global\Veyra.Tun.v1").as_ptr());
        if m.is_null() || GetLastError() == ERROR_ALREADY_EXISTS {
            return Err(Error::new(io::ErrorKind::AlreadyExists, "busy"));
        }
    }
    Ok((r, w))
}
