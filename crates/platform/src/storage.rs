use std::{fs, io::Write, path::PathBuf};
use veyra_core::{Library, Result};

pub fn dir() -> Result<PathBuf> {
    #[cfg(target_os = "android")]
    return crate::android::dir();
    #[cfg(not(target_os = "android"))]
    dirs::data_local_dir()
        .map(|p| p.join(veyra_core::BRAND))
        .ok_or_else(|| "Нет папки приложения".into())
}
#[cfg(windows)]
fn crypt(b: &[u8], seal: bool) -> Result<Vec<u8>> {
    use std::ptr::{null, null_mut};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::*};
    let input = CRYPT_INTEGER_BLOB {
        cbData: b.len().try_into().map_err(|_| "Слишком большой профиль")?,
        pbData: b.as_ptr() as *mut u8,
    };
    let mut out = CRYPT_INTEGER_BLOB::default();
    // DPAPI binds the envelope to the signed-in user and checks its integrity.
    unsafe {
        let ok = if seal {
            CryptProtectData(
                &input,
                null(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        } else {
            CryptUnprotectData(
                &input,
                null_mut(),
                null(),
                null(),
                null(),
                CRYPTPROTECT_UI_FORBIDDEN,
                &mut out,
            )
        };
        if ok == 0 || out.pbData.is_null() {
            return Err("DPAPI не открыл хранилище текущего пользователя".into());
        }
        let bytes = std::slice::from_raw_parts(out.pbData, out.cbData as usize).to_vec();
        LocalFree(out.pbData.cast());
        Ok(bytes)
    }
}
#[cfg(target_os = "linux")]
fn crypt(b: &[u8], seal: bool) -> Result<Vec<u8>> {
    use ring::{
        aead::*,
        rand::{SecureRandom, SystemRandom},
    };
    use std::process::{Command, Stdio};
    let err = "Разблокируйте Secret Service и установите secret-tool";
    let attrs = ["application", "dev.veyra.client", "purpose", "profiles-v1"];
    let tool = || Command::new("/usr/bin/secret-tool");
    let found = tool().arg("lookup").args(attrs).output().map_err(|_| err)?;
    let mut key = [0u8; 32];
    if found.status.success() {
        let s = std::str::from_utf8(&found.stdout).map_err(|_| err)?.trim();
        if s.len() != 64 || !s.is_ascii() {
            return Err(err.into());
        }
        for (i, k) in key.iter_mut().enumerate() {
            *k = u8::from_str_radix(&s[i * 2..i * 2 + 2], 16).map_err(|_| err)?
        }
    } else if seal && !dir()?.join("vault.v1").exists() {
        SystemRandom::new().fill(&mut key).map_err(|_| err)?;
        let mut child = tool()
            .args(["store", "--label=Veyra"])
            .args(attrs)
            .stdin(Stdio::piped())
            .spawn()
            .map_err(|_| err)?;
        let value: String = key.iter().map(|n| format!("{n:02x}")).collect();
        child
            .stdin
            .take()
            .ok_or(err)?
            .write_all(value.as_bytes())
            .map_err(|_| err)?;
        if !child.wait().map_err(|_| err)?.success() {
            return Err(err.into());
        }
    } else {
        return Err(err.into());
    }
    let aead = LessSafeKey::new(UnboundKey::new(&AES_256_GCM, &key).map_err(|_| err)?);
    let mut iv = [0u8; 12];
    let aad = Aad::from(b"dev.veyra.client/v1");
    if seal {
        SystemRandom::new().fill(&mut iv).map_err(|_| err)?;
        let mut data = b.to_vec();
        aead.seal_in_place_append_tag(Nonce::assume_unique_for_key(iv), aad, &mut data)
            .map_err(|_| err)?;
        Ok([iv.as_slice(), data.as_slice()].concat())
    } else {
        iv.copy_from_slice(b.get(..12).ok_or(err)?);
        let mut data = b[12..].to_vec();
        Ok(aead
            .open_in_place(Nonce::assume_unique_for_key(iv), aad, &mut data)
            .map_err(|_| err)?
            .to_vec())
    }
}
#[cfg(target_os = "android")]
use crate::android::crypt;
pub fn load() -> Result<Library> {
    let path = dir()?.join("vault.v1");
    match fs::read(path) {
        Ok(bytes) => serde_json::from_slice(&crypt(&bytes, false)?)
            .map_err(|_| "Хранилище повреждено. Запись отключена.".into()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Library::default()),
        Err(_) => Err("Не удалось прочитать хранилище".into()),
    }
}
pub fn save(lib: &Library) -> Result<()> {
    let path = dir()?;
    let error = "Не удалось записать хранилище";
    fs::create_dir_all(&path).map_err(|_| error)?;
    let sealed = crypt(&serde_json::to_vec(lib).map_err(|_| error)?, true)?;
    let tmp = path.join(format!("vault-{}.tmp", std::process::id()));
    let mut opts = fs::OpenOptions::new();
    opts.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(&tmp).map_err(|_| error)?;
    let result = f.write_all(&sealed).and_then(|_| f.sync_all());
    drop(f);
    result
        .and_then(|_| fs::rename(&tmp, path.join("vault.v1")))
        .map_err(|_| {
            let _ = fs::remove_file(tmp);
            error.to_string()
        })
}
