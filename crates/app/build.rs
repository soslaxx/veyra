use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=app.rc");
    println!("cargo:rerun-if-changed=../../assets/veyra.ico");
    if env::var("TARGET").unwrap().ends_with("linux-android") {
        println!("cargo:rustc-link-arg-cdylib=-Wl,-z,max-page-size=16384");
    }
    if !env::var("TARGET").unwrap().ends_with("windows-msvc") {
        return;
    }
    let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("veyra.res");
    let rc = Command::new("rc.exe")
        .args(["/nologo", "/fo"])
        .arg(&res)
        .arg("app.rc")
        .status();
    let result = rc.or_else(|_| {
        Command::new("windres")
            .args(["-i", "app.rc", "-O", "res", "-o"])
            .arg(&res)
            .status()
    });
    match result {
        Ok(exit) if exit.success() => println!("cargo:rustc-link-arg-bin=veyra={}", res.display()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            println!("cargo:warning=Install rc.exe or windres for Explorer icon support")
        }
        _ => panic!("Could not compile app.rc"),
    }
}
