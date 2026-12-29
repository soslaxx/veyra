//! Owned by the unprivileged proxy helper. Parent EOF follows the same cleanup
//! path as an explicit disconnect. Do not overwrite another application's changes.
#[cfg(windows)]
mod os {
    use std::{
        io,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::{Foundation::GlobalFree, Networking::WinInet::*};
    #[derive(PartialEq)]
    pub struct State {
        flags: u32,
        address: Vec<u16>,
        bypass: Vec<u16>,
    }
    fn options() -> [INTERNET_PER_CONN_OPTIONW; 3] {
        [
            INTERNET_PER_CONN_FLAGS,
            INTERNET_PER_CONN_PROXY_SERVER,
            INTERNET_PER_CONN_PROXY_BYPASS,
        ]
        .map(|key| INTERNET_PER_CONN_OPTIONW {
            dwOption: key,
            ..Default::default()
        })
    }
    fn list(opts: &mut [INTERNET_PER_CONN_OPTIONW]) -> INTERNET_PER_CONN_OPTION_LISTW {
        INTERNET_PER_CONN_OPTION_LISTW {
            dwSize: size_of::<INTERNET_PER_CONN_OPTION_LISTW>() as _,
            dwOptionCount: opts.len() as _,
            pOptions: opts.as_mut_ptr(),
            ..Default::default()
        }
    }
    fn string(p: *mut u16) -> Vec<u16> {
        if p.is_null() {
            return vec![0];
        }
        unsafe {
            let mut n = 0;
            while *p.add(n) != 0 {
                n += 1;
            }
            let s = std::slice::from_raw_parts(p, n + 1).to_owned();
            GlobalFree(p.cast());
            s
        }
    }
    impl State {
        pub fn read() -> io::Result<Self> {
            let mut opts = options();
            let mut l = list(&mut opts);
            let mut len = l.dwSize;
            unsafe {
                if InternetQueryOptionW(
                    null(),
                    INTERNET_OPTION_PER_CONNECTION_OPTION,
                    (&mut l as *mut INTERNET_PER_CONN_OPTION_LISTW).cast(),
                    &mut len,
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                Ok(Self {
                    flags: opts[0].Value.dwValue,
                    address: string(opts[1].Value.pszValue),
                    bypass: string(opts[2].Value.pszValue),
                })
            }
        }
        pub fn new(port: u16) -> Self {
            Self {
                flags: 3,
                address: format!("127.0.0.1:{port}\0").encode_utf16().collect(),
                bypass: "localhost;127.*;[::1];<local>\0".encode_utf16().collect(),
            }
        }
        pub fn apply(&self) -> io::Result<()> {
            let mut opts = options();
            opts[0].Value.dwValue = self.flags;
            opts[1].Value.pszValue = self.address.as_ptr().cast_mut();
            opts[2].Value.pszValue = self.bypass.as_ptr().cast_mut();
            let l = list(&mut opts);
            unsafe {
                if InternetSetOptionW(
                    null(),
                    INTERNET_OPTION_PER_CONNECTION_OPTION,
                    (&l as *const INTERNET_PER_CONN_OPTION_LISTW).cast(),
                    l.dwSize,
                ) == 0
                {
                    return Err(io::Error::last_os_error());
                }
                for key in [INTERNET_OPTION_SETTINGS_CHANGED, INTERNET_OPTION_REFRESH] {
                    InternetSetOptionW(null(), key, null_mut(), 0);
                }
            }
            Ok(())
        }
    }
}
#[cfg(target_os = "linux")]
mod os {
    use std::{io, process::Command};
    const KEYS: [(&str, &str); 7] = [
        (".http", "host"),
        (".http", "port"),
        (".https", "host"),
        (".https", "port"),
        (".socks", "host"),
        (".socks", "port"),
        ("", "mode"),
    ];
    #[derive(PartialEq)]
    pub struct State(Vec<String>);
    fn setting(action: &str, k: (&str, &str), val: Option<&str>) -> io::Result<String> {
        let output = Command::new("/usr/bin/gsettings")
            .args([action, &format!("org.gnome.system.proxy{}", k.0), k.1])
            .args(val)
            .output()?;
        if !output.status.success() {
            return Err(io::Error::other("gsettings"));
        }
        Ok(String::from_utf8_lossy(&output.stdout).trim().to_owned())
    }
    impl State {
        pub fn read() -> io::Result<Self> {
            Ok(Self(
                KEYS.iter()
                    .map(|k| setting("get", *k, None))
                    .collect::<io::Result<_>>()?,
            ))
        }
        pub fn new(port: u16) -> Self {
            let mut fields = Vec::new();
            for _ in 0..3 {
                fields.push("'127.0.0.1'".into());
                fields.push(port.to_string());
            }
            fields.push("'manual'".into());
            Self(fields)
        }
        pub fn apply(&self) -> io::Result<()> {
            for (k, value) in KEYS.iter().zip(&self.0) {
                setting("set", *k, Some(value))?;
            }
            Ok(())
        }
    }
}
pub struct Guard {
    original: os::State,
    ours: os::State,
}
impl Guard {
    pub fn install(port: u16) -> std::io::Result<Self> {
        let original = os::State::read()?;
        let ours = os::State::new(port);
        if let Err(e) = ours.apply() {
            let _ = original.apply();
            return Err(e);
        }
        match os::State::read() {
            Ok(mapped) if mapped == ours => Ok(Self { original, ours }),
            _ => {
                let _ = original.apply();
                Err(std::io::Error::other("proxy verification"))
            }
        }
    }
}
impl Drop for Guard {
    fn drop(&mut self) {
        if os::State::read().is_ok_and(|s| s == self.ours) {
            let _ = self.original.apply();
        }
    }
}
