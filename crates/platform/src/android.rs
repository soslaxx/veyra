use jni::{
    JNIEnv, JavaVM,
    objects::{GlobalRef, JClass, JObject, JString, JValue},
    sys::jboolean,
};
use rv_host::app;
use serde_json::{Value, json};
use std::{
    path::PathBuf,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering::SeqCst},
    },
};
use veyra_core::{NetworkEngine, Request, Result, awg, policy::Capture};
static JVM: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
type Sink = Box<dyn Fn(Value) + Send + Sync>;
static UI: Mutex<Option<Sink>> = Mutex::new(None);
static STOP: AtomicBool = AtomicBool::new(false);
static LIVE: AtomicBool = AtomicBool::new(false);
static REQUEST: Mutex<Option<Request>> = Mutex::new(None);
static COUNTRY: Mutex<Option<Option<String>>> = Mutex::new(None);
// Statistics are presentational. Never wake a background VPN for the graph.
static VISIBLE: AtomicBool = AtomicBool::new(false);
static MONITOR: Mutex<Option<std::thread::Thread>> = Mutex::new(None);
fn wake_monitor() {
    if let Some(thread) = MONITOR.lock().unwrap().as_ref() {
        thread.unpark()
    }
}
pub fn visible() -> bool {
    VISIBLE.load(SeqCst)
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Bridge_foreground(
    _: JNIEnv,
    _: JClass,
    visible: jboolean,
) {
    VISIBLE.store(visible != 0, SeqCst);
    rv_net::pace::set_quiet(visible == 0);
    if visible != 0 {
        emit(json!({"ev":"foreground"}));
    }
    wake_monitor();
}
fn emit(v: Value) {
    if let Some(f) = UI.lock().unwrap().as_ref() {
        f(v)
    }
}
pub fn attach(sink: impl Fn(Value) + Send + Sync + 'static) {
    *UI.lock().unwrap() = Some(Box::new(sink));
    if LIVE.load(SeqCst) {
        emit(json!({"ev":"started","mode":"tun"}));
        if let Some(c) = COUNTRY.lock().unwrap().clone() {
            emit(json!({"ev":"country","code":c}))
        }
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Bridge_init(env: JNIEnv, obj: JObject) {
    if let (Ok(vm), Ok(r)) = (env.get_java_vm(), env.new_global_ref(obj)) {
        let _ = JVM.set((vm, r));
    }
}
fn bridge<T>(f: impl FnOnce(&mut JNIEnv, &GlobalRef) -> jni::errors::Result<T>) -> Result<T> {
    let (vm, obj) = JVM.get().ok_or("Android ещё не готов")?;
    let mut env = vm
        .attach_current_thread()
        .map_err(|_| "Нет доступа к Android")?;
    let result = f(&mut env, obj);
    if env.exception_check().unwrap_or(false) {
        let _ = env.exception_clear();
    }
    result.map_err(|_| "Android отклонил действие. Проверьте разрешения.".into())
}
fn string(name: &str) -> Result<String> {
    bridge(|env, obj| {
        let r = JString::from(
            env.call_method(obj, name, "()Ljava/lang/String;", &[])?
                .l()?,
        );
        let s: String = env.get_string(&r)?.into();
        Ok(s)
    })
}
pub fn paste() -> Result<String> {
    string("paste")
}
pub fn dir() -> Result<PathBuf> {
    string("dataPath").map(Into::into)
}
pub fn awg_path() -> PathBuf {
    PathBuf::from(string("nativePath").unwrap_or_default()).join("libveyra_awg.so")
}
pub fn crypt(data: &[u8], seal: bool) -> Result<Vec<u8>> {
    bridge(|env, obj| {
        let input = env.byte_array_from_slice(data)?;
        let r = env
            .call_method(
                obj,
                "crypt",
                "([BZ)[B",
                &[(&input).into(), JValue::Bool(seal.into())],
            )?
            .l()?;
        env.convert_byte_array(jni::objects::JByteArray::from(r))
    })
}
pub fn action(name: &str) -> Result<()> {
    bridge(|env, obj| env.call_method(obj, name, "()V", &[]).map(|_| ()))
}
pub fn export(name: &str, data: &str) -> Result<()> {
    bridge(|env, obj| {
        let file = env.new_string(name)?;
        let bytes = env.byte_array_from_slice(data.as_bytes())?;
        env.call_method(
            obj,
            "exportFile",
            "(Ljava/lang/String;[B)V",
            &[(&file).into(), (&bytes).into()],
        )?;
        Ok(())
    })
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Bridge_file(
    env: JNIEnv,
    _: JClass,
    bytes: jni::objects::JByteArray,
) {
    let text = env
        .convert_byte_array(bytes)
        .ok()
        .and_then(|b| String::from_utf8(b).ok());
    emit(json!({"ev":"file","text":text}))
}
pub fn stop() {
    STOP.store(true, SeqCst);
    wake_monitor();
    REQUEST.lock().unwrap().take();
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Bridge_stop(_: JNIEnv, _: JClass) {
    stop();
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Bridge_cancel(_: JNIEnv, _: JClass) {
    stop();
    emit(json!({"ev":"stopped"}));
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Bridge_arm(_: JNIEnv, _: JClass) {
    STOP.store(false, SeqCst);
}
impl NetworkEngine for crate::VeyraEngine {
    fn run(
        &self,
        req: Request,
        cancel: Arc<AtomicBool>,
        _send: impl Fn(Value) + Send + Sync + 'static,
    ) -> Result<()> {
        if cancel.load(SeqCst) {
            emit(json!({"ev":"stopped"}));
            return Ok(());
        }
        STOP.store(false, SeqCst);
        *REQUEST.lock().unwrap() = Some(req);
        if let Err(e) = action("requestVpn") {
            stop();
            return Err(e);
        }
        Ok(())
    }
}
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_veyra_client_Tunnel_runVpn(
    mut env: JNIEnv,
    svc: JObject,
    from_tile: jboolean,
) -> jboolean {
    let result = run(&mut env, &svc, from_tile != 0);
    let _ = env.exception_clear();
    LIVE.store(false, SeqCst);
    COUNTRY.lock().unwrap().take();
    if result.is_err() && !STOP.load(SeqCst) {
        emit(json!({"ev":"error"}));
        return 0;
    }
    emit(json!({"ev":"stopped"}));
    1
}
fn run(env: &mut JNIEnv, svc: &JObject, tile: bool) -> Result<()> {
    emit(json!({"ev":"checking"}));
    let mut req = if tile {
        let mut r = Request::from_library(&crate::storage::load()?)?;
        r.prepare(&dir()?, false)?;
        r
    } else {
        REQUEST
            .lock()
            .unwrap()
            .take()
            .ok_or("Нет выбранного профиля")?
    };
    if STOP.load(SeqCst) {
        return Ok(());
    }
    req.policy.capture = Capture::Tun;
    let _ = rv_tun::ANDROID_STACK_BINARY.set(awg_path());
    let _wg = awg::start(&mut req, &awg_path())?;
    req.validate()?;
    let opt = req.policy.options(&req.sub)?;
    let options = opt.to_string();
    let (_, generation) = app::begin(&options)?;
    let prepared = app::prepare(
        &req.text,
        &req.profile,
        "{}",
        &dir()?.to_string_lossy(),
        &options,
        &Default::default(),
    )?;
    let vm = env.get_java_vm().map_err(|_| "JVM")?;
    let service = env.new_global_ref(svc).map_err(|_| "VPN")?;
    let protect = Arc::new(move |fd: i32| {
        let mut env = vm.attach_current_thread().map_err(std::io::Error::other)?;
        let r = env
            .call_method(&service, "protect", "(I)Z", &[fd.into()])
            .and_then(|x| x.z());
        let _ = env.exception_clear();
        if r.unwrap_or(false) {
            Ok(())
        } else {
            Err(std::io::Error::other("protect"))
        }
    });
    let failed = Arc::new(AtomicBool::new(false));
    let fail = failed.clone();
    let mut platform = app::Platform {
        protect: Some(protect),
        runtime: rv_net::pace::attach,
        on_start: Box::new(|_| {}),
        on_exit: Box::new(move |_| {
            fail.store(true, SeqCst);
            wake_monitor();
        }),
        country: None,
    };
    if opt["locate"] == true {
        platform.country = Some(Box::new(|code| {
            *COUNTRY.lock().unwrap() = Some(code.clone());
            emit(json!({"ev":"country","code":code}))
        }))
    }
    let mtu = req.policy.mtu as i32;
    if STOP.load(SeqCst) {
        return Ok(());
    }
    let fd = env
        .call_method(svc, "openTun", "(I)I", &[mtu.into()])
        .and_then(|v| v.i())
        .map_err(|_| "TUN")?;
    if fd < 0 {
        return Err("TUN".into());
    }
    let core = app::Core::start(
        prepared,
        generation,
        req.policy.port,
        move |network| rv_tun::Config {
            fd,
            mtu: mtu as usize,
            v4: Some(app::TUN_V4),
            v6: Some((
                "fdfe:dcba:9876::1".parse().unwrap(),
                "fdfe:dcba:9876::2".parse().unwrap(),
            )),
            network,
            stack: if req.policy.tcp_stack == 2 {
                rv_tun::Stack::Gvisor
            } else {
                rv_tun::Stack::User
            },
        },
        platform,
    )?;
    LIVE.store(true, SeqCst);
    emit(json!({"ev":"started","mode":"tun"}));
    if let Some(code) = COUNTRY.lock().unwrap().clone() {
        emit(json!({"ev":"country","code":code}))
    }
    let _ = env.call_method(svc, "ready", "()V", &[]);
    use rv_stats::{Slot::*, get};
    *MONITOR.lock().unwrap() = Some(std::thread::current());
    rv_net::pace::set_quiet(!visible());
    while !STOP.load(SeqCst) && !failed.load(SeqCst) {
        if !visible() {
            std::thread::park();
            continue;
        }
        emit(
            json!({"ev":"stats","up":get(Up),"down":get(Down),"vpnUp":get(VpnUp),"vpnDown":get(VpnDown),"directUp":get(DirectUp),"directDown":get(DirectDown),"tcp":get(TcpActive),"udp":get(UdpActive)}),
        );
        std::thread::park_timeout(std::time::Duration::from_secs(1));
    }
    MONITOR.lock().unwrap().take();
    core.stop();
    if failed.load(SeqCst) {
        Err("VPN".into())
    } else {
        Ok(())
    }
}

pub fn app_summary() -> String {
    string("appSummary").unwrap_or_default()
}
pub fn insets() -> [f32; 4] {
    let packed = bridge(|env, obj| env.call_method(obj, "safeArea", "()J", &[])?.j())
        .unwrap_or_default() as u64;
    [48, 32, 16, 0].map(|shift| ((packed >> shift) & 65535) as f32)
}
