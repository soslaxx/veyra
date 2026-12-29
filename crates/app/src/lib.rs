use eframe::egui::*;
use serde_json::Value;
use std::{
    collections::VecDeque,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, Receiver, Sender},
    },
    thread,
    time::{Duration, Instant},
};
use veyra_core::{policy::*, *};
use veyra_platform::{VeyraEngine, capabilities, storage};
mod chrome;
mod field;
mod glyphs;
mod skin;
use glyphs::glyph;
#[cfg(not(target_os = "android"))]
mod gallery;
mod home;
mod import_ui;
mod pages;
use skin::*;
#[cfg(not(target_os = "android"))]
pub fn launch() -> eframe::Result {
    if std::env::args().any(|a| a == "--gallery") {
        gallery::capture();
        return Ok(());
    }
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport: ViewportBuilder::default()
            .with_decorations(false)
            .with_inner_size([1080., 710.])
            .with_min_inner_size([348., 520.])
            .with_icon(app_icon()),
        ..Default::default()
    };
    eframe::run_native(BRAND, opts, Box::new(move |cc| Ok(Box::new(App::new(cc)))))
}
#[cfg(not(target_os = "android"))]
fn app_icon() -> IconData {
    let logo = image::load_from_memory(include_bytes!("../../../assets/veyra.png"))
        .expect("Veyra icon")
        .into_rgba8();
    IconData {
        width: logo.width(),
        height: logo.height(),
        rgba: logo.into_raw(),
    }
}
#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub fn android_main(app: android_activity::AndroidApp) {
    let opts = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        android_app: Some(app),
        ..Default::default()
    };
    let _ = eframe::run_native(BRAND, opts, Box::new(|cc| Ok(Box::new(App::new(cc)))));
}
enum Msg {
    #[cfg(windows)]
    Permission(Result<()>),
    File(Result<(String, String)>),
    Exported(Result<bool>),
    Edited(Result<Source>, Option<String>, String),
    Loaded(Result<Library>),
    Smart(Result<()>),
    Saved(Result<()>),
    Imported(Result<Source>, bool),
    Input(Result<String>),
    Net(Value),
    Problem(String),
    Latency(String, Option<u32>),
    Done(Result<()>),
    Info(Result<Vec<String>>),
}
#[derive(Clone)]
struct Events(Sender<Msg>, Context);
impl Events {
    fn send(&self, m: Msg) {
        let _ = self.0.send(m);
        self.1.request_repaint();
    }
}
struct App {
    lib: Library,
    session: Session,
    page: usize,
    skin: Skin,
    style_key: Option<(bool, u8, bool)>,
    tx: Events,
    rx: Receiver<Msg>,
    writer: Option<Sender<Library>>,
    saves: usize,
    loaded: bool,
    read_only: bool,
    toast: Option<(String, Instant)>,
    problem: String,
    busy: bool,
    checking: bool,
    stop: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
    input: String,
    preview: Option<Source>,
    filter: String,
    favs: bool,
    fast: bool,
    group: String,
    edit: Option<(String, String)>,
    remove: Option<String>,
    delete_id: Option<String>,
    draft: Rule,
    host: String,
    process: String,
    udp: bool,
    port: u16,
    info: Vec<String>,
    show_advanced: bool,
    smart_loading: bool,
    smart_issue: Option<String>,
    smart_wait: bool,
    closing: bool,
    started: Option<Instant>,
    prev: Option<(Instant, Totals)>,
    samples: VecDeque<(u64, u64)>,
    entered: Instant,
    focus_search: bool,
    pref_tab: usize,
    rule_edit: Option<(bool, usize)>,
    other_draft: Rule,
    advanced_route: bool,
    route_form: bool,
    previous: usize,
    show_input: bool,
    gallery: bool,
    last_refresh: Instant,
    history: VecDeque<String>,
    authorizing: bool,
    granted: bool,
    pending: std::collections::HashSet<String>,
    editor: Option<profile_ui::Editor>,
}
impl App {
    fn new(cc: &eframe::CreationContext<'_>) -> Self {
        if let Some(state) = &cc.wgpu_render_state {
            field::install(state);
        }
        Self::with_ui(cc.egui_ctx.clone(), false)
    }
    fn with_ui(ctx: Context, gallery: bool) -> Self {
        setup(&ctx);
        let (send, rx) = mpsc::channel();
        let tx = Events(send, ctx.clone());
        let (writer, queue) = mpsc::channel();
        if !gallery {
            #[cfg(target_os = "android")]
            {
                let ui = tx.clone();
                veyra_platform::android::attach(move |v| ui.send(Msg::Net(v)));
            }
            let smart = tx.clone();
            thread::spawn(move || {
                smart.send(Msg::Smart(
                    storage::dir().and_then(|path| geo::Geo::get(&path, true).map(|_| ())),
                ));
            });
            let e = tx.clone();
            thread::spawn(move || {
                e.send(Msg::Loaded(storage::load()));
                for lib in queue {
                    e.send(Msg::Saved(storage::save(&lib)))
                }
            });
        }
        Self {
            lib: Library::default(),
            page: 0,
            session: Session::default(),
            skin: Skin::new(false, 0),
            style_key: None,
            tx,
            rx,
            writer: (!gallery).then_some(writer),
            saves: 0,
            loaded: gallery,
            read_only: false,
            toast: None,
            problem: String::new(),
            busy: false,
            checking: false,
            stop: Arc::default(),
            cancel: Arc::default(),
            input: String::new(),
            preview: None,
            filter: String::new(),
            favs: false,
            fast: false,
            group: String::new(),
            edit: None,
            remove: None,
            delete_id: None,
            draft: Rule::default(),
            host: String::new(),
            process: String::new(),
            udp: false,
            port: 443,
            info: vec![],
            show_advanced: false,
            smart_loading: !gallery,
            smart_issue: None,
            smart_wait: false,
            closing: false,
            started: None,
            prev: None,
            samples: VecDeque::new(),
            entered: Instant::now(),
            focus_search: false,
            pref_tab: 2,
            rule_edit: None,
            other_draft: Rule::default(),
            advanced_route: false,
            route_form: false,
            previous: 0,
            show_input: false,
            gallery,
            last_refresh: Instant::now(),
            history: VecDeque::new(),
            authorizing: false,
            granted: false,
            pending: Default::default(),
            editor: None,
        }
    }
    fn save(&mut self) {
        if self.loaded
            && !self.read_only
            && let Some(w) = &self.writer
            && w.send(self.lib.clone()).is_ok()
        {
            self.saves += 1;
        }
    }
    fn notify(&mut self, s: impl Into<String>) {
        self.toast = Some((s.into(), Instant::now()));
    }
    fn go(&mut self, n: usize) {
        if self.page == 6 && n != 6 {
            self.pref_tab = 2;
        }
        if self.page != n {
            self.entered = Instant::now();
            self.focus_search = false;
            self.previous = self.page;
            if n != 9 {
                self.editor = None;
            }
            self.page = n;
            self.info.clear();
            self.remove = None;
            self.edit = None;
            self.show_input = false;
            self.route_form = false;
            self.rule_edit = None;
        }
    }
    fn worker(&self, f: impl FnOnce(Events) + Send + 'static) {
        if !self.gallery {
            let e = self.tx.clone();
            thread::spawn(move || f(e));
        }
    }
    fn import(&mut self, old: Option<Source>) {
        let input = old
            .as_ref()
            .map(|s| s.meta.url.clone())
            .unwrap_or_else(|| self.input.clone());
        let agent = self.lib.user_agent.clone();
        self.busy = true;
        self.problem.clear();
        self.worker(move |e| {
            e.send(Msg::Imported(
                Source::import(&input, old.as_ref(), &agent),
                old.is_some(),
            ))
        });
    }
    fn measure(&mut self, ids: std::collections::HashSet<String>) {
        if self.locked() || ids.is_empty() {
            return;
        }
        let sources = self.lib.sources.clone();
        self.cancel = Arc::default();
        let cancel = self.cancel.clone();
        self.checking = true;
        self.pending = ids.clone();
        for id in &ids {
            if let Some(n) = self.lib.notes.get_mut(id) {
                n.failed = false;
                n.samples.clear();
                n.measured = 0;
            }
        }
        self.worker(move |e| {
            let result = veyra_core::measure(
                &veyra_platform::awg_path(),
                &sources,
                ids,
                cancel,
                |id, ms| e.send(Msg::Latency(id, ms)),
            );
            e.send(Msg::Done(result))
        });
    }
    fn choose_capture(&mut self, mode: Capture) {
        if self.locked() {
            return;
        }
        #[cfg(windows)]
        if !self.gallery {
            if mode.tun() {
                if self.granted {
                    return;
                }
                self.authorizing = true;
                self.problem.clear();
                self.worker(|e| e.send(Msg::Permission(veyra_platform::authorize())));
                return;
            }
            veyra_platform::release();
            self.granted = false;
        }
        self.lib.policy.capture = mode;
        self.save();
    }
    fn clear_failure(&mut self) {
        if self.session.phase == Phase::Error {
            self.problem.clear();
            self.session = Session::default();
        }
    }
    fn connect(&mut self) {
        if self.locked() || self.gallery {
            return;
        }
        if cfg!(windows) && self.lib.policy.capture.tun() && !self.granted {
            self.pref_tab = 1;
            self.go(6);
            return;
        }
        let Ok(mut req) = Request::from_library(&self.lib) else {
            self.go(7);
            return;
        };
        if req.policy.geo()
            && let Some(problem) = &self.smart_issue
            && !self.smart_loading
        {
            self.problem = format!("{problem} Открыть диагностику");
            self.session.phase = Phase::Error;
            return;
        }
        if req.policy.geo() && self.smart_loading {
            self.problem.clear();
            self.smart_wait = true;
            self.session.phase = Phase::Preparing;
            return;
        }
        self.session = Session {
            phase: Phase::Preparing,
            direct: req.policy.mode == Mode::Direct,
            ..Default::default()
        };
        self.stop = Arc::default();
        let stop = self.stop.clone();
        self.problem.clear();
        self.prev = None;
        self.started = None;
        self.samples.clear();
        self.worker(move |e| {
            let result = (|| {
                req.prepare(&storage::dir()?, false)?;
                let emitter = e.clone();
                VeyraEngine.run(req, stop, move |v| emitter.send(Msg::Net(v)))
            })();
            if let Err(err) = result {
                e.send(Msg::Problem(err))
            }
        });
    }
    fn disconnect(&mut self) {
        if self.smart_wait {
            self.smart_wait = false;
            self.session = Session::default();
            return;
        }
        self.stop.store(true, Ordering::Release);
        #[cfg(target_os = "android")]
        veyra_platform::android::stop();
        self.session.phase = Phase::Stopping;
    }
    fn locked(&self) -> bool {
        self.authorizing || self.session.phase.live() || self.busy || self.checking || !self.loaded
    }
    fn process_events(&mut self, ctx: &Context) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Smart(result) => {
                    self.smart_loading = false;
                    self.smart_issue = result.as_ref().err().cloned();
                    if self.smart_wait {
                        self.smart_wait = false;
                        self.session.phase = Phase::Idle;
                        match result {
                            Ok(()) => self.connect(),
                            Err(e) => {
                                self.problem = e;
                                self.session.phase = Phase::Error;
                            }
                        }
                    }
                }
                Msg::Loaded(result) => {
                    self.loaded = true;
                    match result {
                        Ok(lib) => {
                            self.lib = lib;
                            let p = &mut self.lib.policy;
                            for mut r in std::mem::take(&mut p.bypass) {
                                r.enabled &= p.bypass_on;
                                p.rules.push(r);
                            }
                            p.bypass_on = false;
                            #[cfg(target_os = "android")]
                            {
                                p.capture = Capture::Tun;
                            }
                            #[cfg(windows)]
                            if p.capture.tun() {
                                self.choose_capture(Capture::Tun)
                            }
                            ctx.set_zoom_factor(self.lib.scale.clamp(0.85, 1.6));
                        }
                        Err(err) => {
                            self.problem = err;
                            self.read_only = true
                        }
                    }
                }
                #[cfg(windows)]
                Msg::Permission(result) => {
                    self.authorizing = false;
                    self.granted = result.is_ok();
                    match result {
                        Ok(()) => {
                            self.lib.policy.capture = Capture::Tun;
                            self.notify("TUN разрешён до выхода или смены режима");
                        }
                        Err(err) => {
                            self.lib.policy.capture = Capture::System;
                            self.problem = format!("{err} Выбран системный прокси.")
                        }
                    }
                    self.save();
                }
                Msg::File(result) => {
                    self.busy = false;
                    match result {
                        Ok((name, s)) if !s.is_empty() => {
                            self.input = s.trim_start_matches('\u{feff}').to_owned();
                            if awg::is_config(&self.input) {
                                self.busy = true;
                                let input = self.input.clone();
                                self.worker(move |e| {
                                    e.send(Msg::Imported(awg::source(&input, &name), false))
                                });
                            }
                        }
                        Ok(_) => {}
                        Err(e) => self.problem = e,
                    }
                }
                Msg::Exported(r) => {
                    self.busy = false;
                    match r {
                        Ok(true) => self.notify("Файл сохранён"),
                        Ok(false) => {}
                        Err(e) => self.problem = e,
                    }
                }
                Msg::Edited(r, replace, old) => {
                    self.busy = false;
                    match r {
                        Ok(src) => {
                            let id = src.nodes[0].id.clone();
                            if let Some(key) = replace {
                                self.lib.sources.retain(|a| a.meta.id != key);
                                if let Some(mut n) = self.lib.notes.remove(&old) {
                                    n.measured = 0;
                                    n.samples.clear();
                                    n.failed = false;
                                    self.lib.notes.insert(id.clone(), n);
                                }
                            }
                            if let Some(note) = self.lib.notes.get(&old) {
                                let code = note.country.clone();
                                self.lib.notes.entry(id.clone()).or_default().country = code;
                            }
                            self.group = src.meta.id.clone();
                            if self.lib.selected == old {
                                self.clear_failure();
                                self.lib.selected = id
                            }
                            self.lib.apply(src);
                            self.filter.clear();
                            self.favs = false;
                            self.save();
                            self.go(1);
                            self.notify("Профиль сохранён локально")
                        }
                        Err(e) => self.problem = e,
                    }
                }
                Msg::Saved(r) => {
                    self.saves = self.saves.saturating_sub(1);
                    if let Err(err) = r {
                        self.problem = err;
                        self.read_only = true
                    }
                }
                Msg::Imported(result, refresh) => {
                    self.busy = false;
                    match result {
                        Ok(src) if refresh => {
                            self.lib.apply(src);
                            self.save();
                            self.notify("Подписка обновлена");
                        }
                        Ok(src) => {
                            self.preview = Some(src);
                            if self.page != 7 {
                                self.notify("Импорт готов. Откройте добавление для просмотра.")
                            }
                        }
                        Err(err) => self.problem = err,
                    }
                }
                Msg::Input(result) => {
                    self.busy = false;
                    match result {
                        Ok(input) => {
                            if !input.is_empty() {
                                self.input = input
                            }
                        }
                        Err(err) => self.problem = err,
                    }
                }
                Msg::Net(v) => {
                    #[cfg(target_os = "android")]
                    if v["ev"] == "foreground" {
                        self.prev = None;
                        continue;
                    }
                    #[cfg(target_os = "android")]
                    if v["ev"] == "file" {
                        self.tx.send(Msg::File(
                            v["text"]
                                .as_str()
                                .map(|s| ("AmneziaWG".into(), s.into()))
                                .ok_or("Нужен файл UTF-8".into()),
                        ));
                        continue;
                    }
                    let old = self.session.phase;
                    self.session.event(&v);
                    if old != self.session.phase {
                        self.history.push_front(self.session.phase.name().into());
                        self.history.truncate(20);
                    }
                    if v["ev"] == "started" {
                        self.started = Some(Instant::now());
                        self.prev = Some((Instant::now(), Totals::default()));
                    }
                    if v["ev"] == "stats" && self.session.tunnel {
                        let t = self.session.traffic;
                        if let Some((at, p)) = self.prev {
                            let dt = at.elapsed().as_secs_f64().max(0.001);
                            self.samples.push_back((
                                (t.down.saturating_sub(p.down) as f64 / dt) as u64,
                                (t.up.saturating_sub(p.up) as f64 / dt) as u64,
                            ));
                            if self.samples.len() > 90 {
                                self.samples.pop_front();
                            }
                        }
                        self.prev = Some((Instant::now(), t));
                    }
                    if let Some(e) = self.session.error.take() {
                        self.problem = e;
                    }
                }
                Msg::Problem(err) => {
                    #[cfg(windows)]
                    if err.starts_with("Помощник отключился")
                        || err.starts_with("Нет подтверждения остановки")
                    {
                        self.granted = false;
                        self.lib.policy.capture = Capture::System;
                        self.save()
                    }
                    if let Some(n) = self.lib.notes.get_mut(&self.lib.selected) {
                        n.samples.clear();
                        n.measured = 0;
                        if err.starts_with("Сервер не прошёл") {
                            n.sample(None);
                        }
                    }
                    self.session.phase = Phase::Error;
                    self.session.tunnel = false;
                    self.problem = err;
                    self.history
                        .push_front("Ошибка сети или системного помощника".into());
                }
                Msg::Latency(id, ms) => {
                    self.pending.remove(&id);
                    self.lib.notes.entry(id).or_default().sample(ms)
                }
                Msg::Done(result) => {
                    self.checking = false;
                    self.pending.clear();
                    self.save();
                    match result {
                        Ok(()) => self.notify(if self.cancel.load(Ordering::Acquire) {
                            "Проверка отменена"
                        } else {
                            "Проверка завершена"
                        }),
                        Err(err) => self.problem = err,
                    }
                }
                Msg::Info(r) => {
                    self.busy = false;
                    match r {
                        Ok(data) => self.info = data,
                        Err(e) => self.problem = e,
                    }
                }
            }
        }
        if matches!(self.page, 0 | 1 | 8) {
            let time = now();
            let expiry = self
                .lib
                .notes
                .iter()
                .filter(|(id, _)| self.page == 1 || **id == self.lib.selected)
                .filter_map(|(_, n)| n.measured.saturating_add(301).checked_sub(time))
                .filter(|d| *d > 0 && *d <= 301)
                .min();
            if let Some(seconds) = expiry {
                ctx.request_repaint_after(Duration::from_secs(seconds));
            }
        }
        if self.closing && !self.session.phase.live() && self.saves == 0 {
            ctx.send_viewport_cmd(ViewportCommand::Close)
        }
        if self.delete_id.is_none() && self.lib.autorefresh && !self.locked() && !self.gallery {
            if self.last_refresh.elapsed() > Duration::from_secs(60) {
                self.last_refresh = Instant::now();
                if let Some(src) = self
                    .lib
                    .sources
                    .iter()
                    .find(|s| {
                        !s.meta.url.is_empty()
                            && now().saturating_sub(s.meta.updated)
                                > s.meta.interval_hours.unwrap_or(12).clamp(1, 168) as u64 * 3600
                    })
                    .cloned()
                {
                    self.import(Some(src))
                }
            }
            ctx.request_repaint_after(Duration::from_secs(61));
        }
    }
}
impl eframe::App for App {
    fn update(&mut self, ctx: &Context, _: &mut eframe::Frame) {
        #[cfg(target_os = "android")]
        if !veyra_platform::android::visible() {
            return;
        }
        self.draw(ctx)
    }
}
impl App {
    fn draw(&mut self, ctx: &Context) {
        self.process_events(ctx);

        let light =
            self.lib.theme == 1 || self.lib.theme == 2 && ctx.system_theme() == Some(Theme::Light);
        let key = (light, self.lib.accent, self.lib.reduced);
        if self.style_key != Some(key) {
            self.skin = Skin::new(light, self.lib.accent);
            self.skin.apply(ctx, self.lib.reduced);
            self.style_key = Some(key)
        }
        let s = self.skin;
        #[cfg(not(target_os = "android"))]
        if ctx.input(|i| i.viewport().close_requested())
            && (self.saves > 0 || self.session.phase.live())
        {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            self.closing = true;
            if self.session.phase.live() {
                self.disconnect()
            }
        }
        if ctx.input(|i| i.key_pressed(Key::Escape)) && !Popup::is_any_open(ctx) {
            if self.delete_id.take().is_some() {
            } else if self.page == 6 && self.pref_tab != 2 {
                self.pref_tab = 2;
            } else if self.page == 7 && self.preview.is_some() {
                self.preview = None
            } else if self.route_form {
                self.route_form = false;
                self.rule_edit = None
            } else if self.edit.is_some() {
                self.edit = None
            } else if self.page == 7 || self.page == 9 {
                self.go(self.previous)
            } else {
                self.go(0)
            }
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::N)) && !self.locked() {
            self.go(7)
        }
        if ctx.input(|i| i.modifiers.command && i.key_pressed(Key::F)) {
            self.go(1);
            self.focus_search = true;
        }
        #[cfg(target_os = "android")]
        if !self.gallery {
            let [l, t, r, b] =
                veyra_platform::android::insets().map(|n| n / ctx.pixels_per_point());
            let frame = Frame::new().fill(s.bg);
            if t > 0. {
                TopBottomPanel::top("safe-top")
                    .exact_height(t)
                    .frame(frame)
                    .show(ctx, |_| {});
            }
            if b > 0. {
                TopBottomPanel::bottom("safe-bottom")
                    .exact_height(b)
                    .frame(frame)
                    .show(ctx, |_| {});
            }
            if l > 0. {
                SidePanel::left("safe-l")
                    .exact_width(l)
                    .resizable(false)
                    .frame(frame)
                    .show(ctx, |_| {});
            }
            if r > 0. {
                SidePanel::right("safe-r")
                    .exact_width(r)
                    .resizable(false)
                    .frame(frame)
                    .show(ctx, |_| {});
            }
        }
        let width = ctx.available_rect().width();
        let narrow = width < 896.;
        self.navigation(ctx, narrow);
        CentralPanel::default()
            .frame(Frame::new().fill(s.bg))
            .show(ctx, |ui| {
                if !self.loaded {
                    ui.centered_and_justified(|ui| {
                        ui.spinner();
                    });
                    return;
                }
                let page = self.page;
                if page == 0 {
                    self.home(ui);
                    if (!self.problem.is_empty() && self.session.phase != Phase::Error)
                        || self.read_only
                    {
                        Area::new("problem".into())
                            .anchor(Align2::CENTER_TOP, [0., if narrow { 58. } else { 74. }])
                            .order(Order::Foreground)
                            .show(ctx, |ui| {
                                ui.set_width((width - 36.).min(580.));
                                Frame::new().fill(s.bg).corner_radius(10).show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    self.notice(ui);
                                });
                            });
                    }
                    return;
                }
                let pad = if width < 560. { 18. } else { 36. };
                let max = match page {
                    7 => 580.,
                    6 => 780.,
                    _ => 900.,
                };

                let inset = ((ui.available_width() - max) * 0.5).max(pad);
                let mut area = ui.max_rect().shrink2(vec2(inset, 0.));
                area.min.y += if width < 580. { 16. } else { 27. };
                area.max.y -= 12.;
                ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                    ui.set_width(area.width());
                    self.transition(ui);
                    self.notice(ui);
                    if self.checking && page != 1 {
                        ui.horizontal_wrapped(|ui| {
                            ui.spinner();
                            s.label(ui, "Проверяем серверы");
                            if s.action(ui, "x", "Отменить", false) {
                                self.cancel.store(true, Ordering::Release)
                            }
                        });
                    }
                    if page == 1 {
                        self.servers(ui);
                        return;
                    }
                    ScrollArea::vertical()
                        .id_salt((page, self.pref_tab))
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            match page {
                                3 => self.routes(ui, false),
                                9 => self.profile_ui(ui),
                                5 => self.stats(ui),
                                6 => self.settings(ui),
                                7 => self.add(ui),
                                8 => self.diagnostics(ui),
                                _ => {}
                            }
                            ui.add_space(10.);
                        });
                });
            });
        self.edges(ctx);
        self.confirm_delete(ctx);

        if let Some((t, since)) = &self.toast
            && since.elapsed().as_secs_f32() < 3.
        {
            Area::new("notice".into())
                .anchor(
                    Align2::CENTER_BOTTOM,
                    [0., if narrow { -88. } else { -30. }],
                )
                .order(Order::Foreground)
                .show(ctx, |ui| {
                    Frame::new()
                        .corner_radius(10)
                        .fill(s.hot)
                        .inner_margin(14)
                        .show(ui, |ui| {
                            ui.colored_label(s.bg, t);
                        });
                });
            ctx.request_repaint_after(Duration::from_secs(3).saturating_sub(since.elapsed()));
        }
    }
}
mod tools;

mod flags;
mod map_route;
mod preferences;
mod profile_ui;
mod routing_ui;
