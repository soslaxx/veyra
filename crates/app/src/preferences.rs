use super::*;

impl App {
    pub fn settings(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let page = self.pref_tab;
        if page == 2 {
            s.title(ui, "Настройки");
            let entries = [
                (
                    1,
                    "network",
                    "Подключение",
                    "Режим VPN, DNS и параметры сети",
                ),
                (3, "layers", "Приложения", "Раздельное туннелирование"),
                (13, "route", "Маршруты", "Режим и правила для сайтов"),
                (11, "server", "Серверы", "Профили и подписки"),
                (
                    18,
                    "activity",
                    "Диагностика",
                    "Проверки, базы Smart и события",
                ),
                (0, "palette", "Оформление", "Тема, масштаб и анимации"),
            ];
            ui.add_space(12.);
            ui.spacing_mut().item_spacing.y = 3.;
            for (idx, (dest, ico, title, caption)) in entries.into_iter().enumerate() {
                if idx == 3 {
                    ui.add_space(11.);
                }
                let r = block(ui, 72.);
                let res = click(ui, r);
                let h = hot(&res);
                let p = ui.painter();
                let mut corners = CornerRadius::same(5);
                if idx % 3 == 0 {
                    corners.nw = 22;
                    corners.ne = 22;
                }
                if idx % 3 == 2 {
                    corners.sw = 22;
                    corners.se = 22;
                }
                p.rect_filled(r, corners, mix(s.rail, s.card, h));
                let at = r.left_center() + vec2(34., 0.);
                p.circle_filled(at, 19., mix(s.rail, s.hot, 0.17));
                glyph(p, at, ico, 20., s.hot);
                label_at(
                    p,
                    at + vec2(34., -10.),
                    title,
                    bold(16.),
                    s.text,
                    r.width() - 104.,
                );
                label_at(
                    p,
                    at + vec2(34., 11.),
                    caption,
                    body(13.),
                    s.dim,
                    r.width() - 104.,
                );
                glyph(
                    p,
                    r.right_center() - vec2(23. - h, 0.),
                    "chevron-right",
                    17.,
                    s.dim,
                );
                if res.clicked() {
                    if dest >= 10 {
                        self.go(dest - 10)
                    } else {
                        self.pref_tab = dest;
                    }
                }
            }
            ui.add_space(18.);
            let r = block(ui, 30.);
            mid(
                ui.painter(),
                r.center(),
                concat!("Veyra   ·   ", env!("CARGO_PKG_VERSION")),
                body(13.),
                s.subtle,
                r.width(),
            );
            return;
        }
        let r = block(ui, 52.);
        if s.small(
            ui,
            centered(r.left_center() + vec2(21., 0.), 42., 42.),
            "arrow-left",
            "Настройки",
            false,
        )
        .clicked()
        {
            self.pref_tab = 2;
            return;
        }
        label_at(
            ui.painter(),
            r.left_center() + vec2(52., 0.),
            match page {
                1 => "Подключение",
                3 => "Приложения",
                _ => "Оформление",
            },
            bold(25.),
            s.text,
            r.width() - 54.,
        );
        ui.add_space(14.);
        let locked = self.locked();
        let mut capture = None;
        let mut changed = false;
        ui.push_id(("preferences", self.pref_tab), |ui| {
            ui.spacing_mut().item_spacing.y = 0.;
            match self.pref_tab {
                0 => changed = appearance(ui, s, &mut self.lib),
                1 => {
                    if self.authorizing {
                        s.label(ui, "Подтвердите запрос Windows для TUN…")
                    } else if locked {
                        s.label(
                            ui,
                            "Измените параметры после отключения VPN и завершения проверок.",
                        );
                        ui.add_space(12.);
                    }
                    ui.add_enabled_ui(!locked, |ui| {
                        changed =
                            connection(ui, s, &mut self.lib, &mut self.show_advanced, &mut capture);
                    });
                }
                _=>{
                    if locked {s.label(ui,"Отключите VPN, чтобы изменить список.");ui.add_space(10.);}
                    ui.add_enabled_ui(!locked,|ui|{
                        #[cfg(target_os="android")]
                        {
                            s.label(ui,"Выберите приложения, трафик которых будет обрабатывать VPN. Список действует и для плитки в шторке.");
                            ui.add_space(16.);
                            let summary=veyra_platform::android::app_summary();
                            if s.action(ui,"layers",&summary,true){if let Err(err)=veyra_platform::android::action("chooseApps"){self.problem=err}}
                        }
                        #[cfg(not(target_os="android"))]
                        {
                            let p=&mut self.lib.policy;
                            s.label(ui,"Действует в TUN. Укажите имена процессов без путей, по одному на строке.");
                            ui.add_space(14.);
                            ui.horizontal_wrapped(|ui|{
                                ui.spacing_mut().item_spacing=vec2(6.,6.);
                                for (id,name) in [(0,"Все"),(1,"Кроме выбранных"),(2,"Только выбранные")]{
                                    if s.pill(ui,name,p.split==id){p.split=id;changed=true;}
                                }
                            });
                            ui.add_space(16.);
                            if p.split!=0{
                                let field=ui.add(TextEdit::multiline(&mut p.apps).desired_width(f32::INFINITY).desired_rows(6).hint_text(if cfg!(windows){"chrome.exe\ndiscord.exe"}else{"firefox\ntelegram-desktop"}));
                                changed|=field.changed();
                                ui.add_space(12.);
                                if let Err(e)=p.lines(){ui.colored_label(s.bad,e);}
                                if p.split==2{s.label(ui,"Только перечисленные процессы идут через сервер. Остальные подключения идут напрямую.");}
                                if !p.capture.tun() || p.mode==Mode::Direct {s.label(ui,"Для работы выберите TUN и отключите прямой режим.");}
                            }
                        }
                    });
                }
            }
        });
        if let Some(c) = capture {
            self.choose_capture(c)
        }
        if changed {
            self.save();
        }
    }
}

// Rows grow with their captions, including at the largest zoom factor.
fn description(ui: &mut Ui, s: Skin, icon: &str, title: &str, caption: &str, reserve: f32) -> Rect {
    let gutter = if ui.available_width() >= 282. {
        54.
    } else {
        8.
    };
    let width = (ui.available_width() - gutter - reserve).max(1.);
    let p = ui.painter();
    let text = p.layout(title.into(), bold(15.), s.text, width);
    let note = (!caption.is_empty()).then(|| p.layout(caption.into(), body(13.), s.dim, width));
    let height = text.size().y + note.as_ref().map_or(0., |g| g.size().y + 4.);
    let r = block(
        ui,
        (height + if note.is_some() { 28. } else { 18. }).max(52.),
    );
    let at = r.left_center() + vec2(gutter, -height * 0.5);
    let p = ui.painter();
    p.rect_filled(r, 12, s.rail);
    if gutter > 10. {
        p.circle_filled(
            r.left_center() + vec2(26., 0.),
            17.,
            mix(s.rail, s.hot, 0.13),
        );
        glyph(p, r.left_center() + vec2(26., 0.), icon, 18., s.hot);
    }
    if let Some(note) = note {
        p.galley(at + vec2(0., text.size().y + 4.), note, s.dim);
    }
    p.galley(at, text, s.text);
    r
}

fn toggle(ui: &mut Ui, s: Skin, icon: &str, title: &str, hint: &str, value: &mut bool) -> bool {
    let r = description(ui, s, icon, title, hint, 58.);
    s.switch_at(ui, r, value, title)
}

fn caption_at(p: &Painter, s: Skin, at: Pos2, ico: &str, label: &str, width: f32) {
    let indent = if width >= 156. {
        glyph(p, at + vec2(11., 0.), ico, 19., s.dim);
        54.
    } else {
        8.
    };
    label_at(
        p,
        at + vec2(indent, 0.),
        label,
        bold(15.),
        s.text,
        width - indent,
    );
}

// Preview the globe, control and navigator in both modes. The system
// thumbnail is a clipped pair, so its two halves always have matching geometry.
fn theme_preview(p: &Painter, r: Rect, theme: u8, accent: u8, over: f32) {
    if !r.intersects(p.clip_rect()) {
        return;
    }
    let dyes = [
        (0xffbf93, 0xbc6037),
        (0x05b1d5, 0x00a488),
        (0x6a2cff, 0xe93190),
        (0xf73c1c, 0xed1448),
    ];
    let (a, b) = dyes[usize::from(accent.min(3))];
    for light in [false, true] {
        if theme != 2 && (theme == 1) != light {
            continue;
        }
        let clip = if theme != 2 {
            r
        } else if light {
            r.with_min_x(r.center().x)
        } else {
            r.with_max_x(r.center().x)
        };
        let p = p.with_clip_rect(clip);
        let s = Skin::new(light, accent);
        let h = r.height();
        p.rect_filled(r, 8, s.bg);
        let earth = r.width() * 0.58;
        let origin = r.center_top() + vec2(0., 0.20 * h + earth);
        let rim = mix(color(a), color(b), 0.38);
        p.circle_stroke(origin, earth, Stroke::new(1.0_f32, mix(s.bg, rim, 0.82)));
        let data = field::land();
        for row in 0..(h * 0.28) as i32 {
            for col in 0..(r.width() / 2.) as i32 {
                let xy = r.min + vec2(col as f32 * 2., row as f32 * 2. + h * 0.20);
                let v = (xy - origin) / earth;
                if v.length_sq() > 1. {
                    continue;
                }
                let lon = v.x.atan2((1. - v.length_sq()).sqrt()) + 0.445059;
                let lat = (-v.y).asin();
                let x = ((0.5 + lon / std::f32::consts::TAU) * 4096.) as usize;
                let y = ((0.5 - lat / std::f32::consts::PI) * 2048.) as usize;
                if data[y * 4096 + x] != 0 {
                    p.circle_filled(xy, 0.64, mix(s.bg, s.hot, 0.9 - 1.6 * row as f32 / h));
                }
            }
        }
        let c = r.center() + vec2(0., h * 0.015);
        let radius = h * 0.156 + over * 0.9;
        let rim = mix(s.hot, s.text, 0.34);
        p.circle_stroke(c, radius + 2.6, Stroke::new(0.8_f32, mix(s.bg, rim, 0.44)));
        p.circle(c, radius, s.rail, Stroke::new(0.9_f32, rim));
        glyph(&p, c, "power", radius * 1.15, s.text);
        let bar = mix(s.bg, s.text, 0.34);
        let y = r.top() + h * 0.13;
        for i in 0..3 {
            p.circle_filled(pos2(r.left() + 8. + i as f32 * 4., y), 1., bar);
        }
        p.rect_filled(
            centered(pos2(r.center().x, y), r.width() * 0.22, 2.),
            1,
            bar,
        );
        let base = r.bottom() - h * 0.14;
        for i in [-1., 1.] {
            p.rect_filled(
                centered(
                    pos2(r.center().x + i * r.width() * 0.105, base),
                    r.width() * 0.17,
                    2.6,
                ),
                2,
                bar,
            );
        }
    }
}

fn themes(ui: &mut Ui, s: Skin, lib: &mut Library) -> bool {
    let w = ui.available_width();
    let wide = w >= 640.;
    let spacing = if wide {
        17.
    } else if w < 325. {
        8.
    } else {
        12.
    };
    let width = if wide { (w * 0.68).min(580.) } else { w - 6. };
    let item = (width - spacing * 2.) / 3.;
    let height = (item * 0.58).clamp(48., 105.);
    let row = block(ui, height + 48.);
    if wide {
        caption_at(
            ui.painter(),
            s,
            row.left_center() - vec2(0., 13.),
            "monitor",
            "Тема приложения",
            w - width - 12.,
        );
    }
    let mut changed = false;
    for (index, text) in ["Тёмная", "Светлая", "Системная"].into_iter().enumerate()
    {
        let n = index as u8;
        let x = row.right() - width - 3. + index as f32 * (item + spacing);
        let tile = Rect::from_min_size(pos2(x, row.top() + 4.), vec2(item, height));
        let res = click(ui, tile.with_max_y(tile.bottom() + 32.));
        if res.clicked() {
            lib.theme = n;
            changed = true
        }
        let selected = lib.theme == n;
        res.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), selected, text)
        });
        let hover = hot(&res);
        let selected = tween(ui.ctx(), res.id.with("selected"), selected, 0.17);
        let p = ui.painter();
        let screen = tile
            .shrink(press(&res) * 1.5)
            .translate(vec2(0., -hover * 1.5));
        theme_preview(p, screen, n, lib.accent, hover);
        p.rect_stroke(
            screen,
            8,
            Stroke::new(1.0_f32, mix(s.line, s.subtle, 0.55 * hover)),
            StrokeKind::Inside,
        );
        if selected > 0. {
            p.rect_stroke(
                screen.expand(3.),
                11,
                Stroke::new(1.7_f32, s.hot.gamma_multiply(selected)),
                StrokeKind::Middle,
            );
        }
        let title = if n == 2 && item < 68. {
            "Авто"
        } else {
            text
        };
        let font = bold(if item < 79. {
            11.5
        } else if item < 106. {
            13.
        } else {
            14.
        });
        mid(
            p,
            tile.center_bottom() + vec2(0., 19.),
            title,
            font,
            mix(mix(s.dim, s.text, hover), s.hot, selected),
            item + 3.,
        );
    }
    changed
}

fn controls(ui: &mut Ui, s: Skin, icon: &str, label: &str, controls_width: f32) -> Rect {
    let w = ui.available_width();
    let stack = w < controls_width + if w < 282. { 82. } else { 135. };
    let r = block(ui, if stack { 83. } else { 56. });
    let width = controls_width.min(w);
    if stack {
        caption_at(
            ui.painter(),
            s,
            r.left_top() + vec2(0., 18.),
            icon,
            label,
            w,
        );
        return centered(r.center_bottom() - vec2(0., 27.), width, 42.);
    }
    caption_at(
        ui.painter(),
        s,
        r.left_center(),
        icon,
        label,
        w - width - 4.,
    );
    centered(r.right_center() - vec2(width / 2., 0.), width, 42.)
}

fn appearance(ui: &mut Ui, s: Skin, lib: &mut Library) -> bool {
    let mut changed = themes(ui, s, lib);
    s.line(ui);
    let swatches = controls(ui, s, "palette", "Акцент", 168.);
    for (i, name) in ["Персиковый", "Мятный", "Лиловый", "Коралловый"]
        .into_iter()
        .enumerate()
    {
        let dx = swatches.width() / 4.;
        let c = swatches.left_center() + vec2((i as f32 + 0.5) * dx, 0.);
        let res = click(ui, centered(c, dx, 42.));
        let accent = i as u8;
        if res.clicked() {
            lib.accent = accent;
            changed = true
        }
        let selected = lib.accent == accent;
        res.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), selected, name)
        });
        let t = tween(ui.ctx(), res.id.with("picked"), selected, 0.18);
        let dye = Skin::new(s.light, accent).hot;
        let radius = 11. + hot(&res) * 1.6 - press(&res);
        ui.painter().circle_filled(c, radius, dye);
        if t > 0. {
            ui.painter()
                .circle_stroke(c, radius + 3., Stroke::new(1.5_f32, dye.gamma_multiply(t)));
            glyph(ui.painter(), c, "check", 14., s.bg.gamma_multiply(t));
        }
        res.on_hover_text(name);
    }
    s.line(ui);
    let scales = [
        (0.9_f32, "90%"),
        (1., "100%"),
        (1.15, "115%"),
        (1.3, "130%"),
    ];
    let row = controls(ui, s, "scan-line", "Масштаб", 242.);
    let track = row.shrink2(vec2(0., 3.));
    let delta = track.width() / 4.;
    ui.painter().rect_filled(track, 10, s.rail);
    let index = scales
        .iter()
        .position(|(z, _)| (*z - lib.scale).abs() < 0.001)
        .unwrap_or(1);
    let duration = ui.style().animation_time;
    let offset = if duration == 0. {
        index as f32
    } else {
        ui.ctx()
            .animate_value_with_time(ui.id().with("scale-index"), index as f32, duration)
    };
    let active = centered(
        track.left_center() + vec2((offset + 0.5) * delta, 0.),
        delta - 4.,
        track.height() - 6.,
    );
    ui.painter().rect_filled(active, 8, s.line);
    for (i, (factor, name)) in scales.into_iter().enumerate() {
        let c = row.left_center() + vec2((i as f32 + 0.5) * delta, 0.);
        let res = click(ui, centered(c, delta, row.height()));
        res.widget_info(|| {
            WidgetInfo::selected(WidgetType::RadioButton, ui.is_enabled(), i == index, name)
        });
        let shade = if i == index {
            s.text
        } else {
            mix(s.dim, s.text, hot(&res))
        };
        mid(
            ui.painter(),
            c,
            name,
            bold(if delta < 46. { 11. } else { 13. }),
            shade,
            delta,
        );
        if res.clicked() {
            lib.scale = factor;
            ui.ctx().set_zoom_factor(factor);
            changed = true;
        }
    }
    for (icon, name, value) in [
        ("sparkles", "Меньше движения", &mut lib.reduced),
        (
            "list-filter",
            "Компактный список серверов",
            &mut lib.compact,
        ),
        ("eye", "Показывать названия серверов", &mut lib.show_names),
    ] {
        s.line(ui);
        changed |= toggle(ui, s, icon, name, "", value);
    }
    changed
}

fn connection(
    ui: &mut Ui,
    s: Skin,
    lib: &mut Library,
    advanced: &mut bool,
    capture: &mut Option<Capture>,
) -> bool {
    let platform = capabilities();
    let p = &mut lib.policy;
    let mut changed = false;
    if !cfg!(target_os = "android") {
        let system = if cfg!(windows) {
            "Приложения с настройками Windows"
        } else {
            "Приложения с настройками GNOME"
        };
        let tun = if cfg!(windows) {
            "Весь трафик устройства · UAC один раз на сеанс TUN"
        } else {
            "Весь трафик устройства · Polkit"
        };
        for (mode, ico, caption) in [
            (Capture::System, "monitor", system),
            (
                Capture::Local,
                "cable",
                "Только для приложений с ручной настройкой",
            ),
            (Capture::Tun, "shield", tun),
        ] {
            let r = description(ui, s, ico, mode.name(), caption, 35.);
            let res = click(ui, r);
            res.widget_info(|| {
                WidgetInfo::labeled(WidgetType::RadioButton, ui.is_enabled(), mode.name())
            });
            let selected = p.capture == mode;
            let k = tween(ui.ctx(), res.id.with("mode"), selected, 0.22);
            let dot = r.right_center() - vec2(16., 0.);
            let ink = mix(s.subtle, s.hot, k.max(hot(&res) * 0.6));
            ui.painter()
                .circle_stroke(dot, 9., Stroke::new(1.7_f32, ink));
            ui.painter().circle_filled(dot, 5.3 * k, ink);
            if res.clicked() && !selected {
                *capture = Some(mode)
            }
            s.line(ui);
        }
        if !p.capture.tun() {
            let row = controls(ui, s, "network", "HTTP / SOCKS5", 192.);
            ui.scope_builder(
                UiBuilder::new()
                    .max_rect(row)
                    .layout(Layout::left_to_right(Align::Center)),
                |ui| {
                    ui.label(RichText::new("127.0.0.1").font(bold(15.)));
                    let port = ui.add_sized(
                        vec2(82., 32.),
                        DragValue::new(&mut p.port)
                            .range(1024..=65535)
                            .update_while_editing(false),
                    );
                    changed |= port.lost_focus()
                        || port.drag_stopped()
                        || port.changed() && !port.dragged();
                },
            );
            s.line(ui);
        }
    }
    #[cfg(target_os = "android")]
    {
        description(
            ui,
            s,
            "shield",
            "VPN на устройстве",
            "Android VpnService · TUN",
            0.,
        );
        if s.action(ui, "plus", "Плитка VPN в шторке", false) {
            let _ = veyra_platform::android::action("addTile");
        }
        ui.add_space(12.);
    }
    ui.add_space(16.);
    if p.capture.tun() {
        s.heading(ui, "Стек TCP в TUN");
        ui.add_space(8.);
        ui.horizontal_wrapped(|ui| {
            for (id, label) in [(0, "Авто"), (1, "Veyra"), (2, "gVisor")] {
                if id == 0 && cfg!(target_os = "android") {
                    continue;
                }
                if s.pill(
                    ui,
                    label,
                    p.tcp_stack == id
                        || (cfg!(target_os = "android") && id == 1 && p.tcp_stack == 0),
                ) {
                    p.tcp_stack = id;
                    changed = true;
                }
            }
        });
        ui.add_space(6.);
        s.label(
            ui,
            match p.tcp_stack {
                2 => "gVisor обрабатывает TCP. DNS и UDP остаются в Veyra.",
                1 => "Пользовательский TCP-стек Veyra.",
                _ if cfg!(windows) => "Системный стек Windows.",
                _ => "Пользовательский TCP-стек Veyra.",
            },
        );
        ui.add_space(16.);
    }
    s.heading(ui, "DNS");
    ui.add_space(9.);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(5., 6.);
        for (name, url) in [
            ("Авто", ""),
            ("Cloudflare", "https://cloudflare-dns.com/dns-query"),
            ("Google", "https://dns.google/dns-query"),
            ("Quad9", "https://dns.quad9.net/dns-query"),
        ] {
            if s.pill(ui, name, p.dns == url) {
                p.dns = url.into();
                changed = true;
            }
        }
    });
    ui.add_space(8.);
    let input = s.field(
        ui,
        "database",
        &mut p.dns,
        "IP или https://…/dns-query",
        false,
    );
    changed |= input.lost_focus();
    ui.add_space(5.);
    if let Err(e) = dns_override(&p.dns) {
        ui.colored_label(s.bad, e);
    } else if p.dns.starts_with("https://") {
        s.label(ui, "DNS over HTTPS · зашифрованные запросы ядра");
    } else if p.dns.is_empty() {
        s.label(ui, "DNS профиля или автоматический выбор ядра");
    }
    ui.add_space(14.);
    s.line(ui);
    changed |= toggle(
        ui,
        s,
        "globe",
        "Страна выхода на карте",
        "Проверять IP через сервер на ipwho.is, при сбое — через Cloudflare.",
        &mut p.locate,
    );
    if !cfg!(target_os = "android") {
        s.line(ui);
        changed |= toggle(
            ui,
            s,
            "activity",
            "Проверять сервер до запуска",
            "Дождаться ответа от Cloudflare через выбранный сервер.",
            &mut p.preflight,
        );
        if p.preflight {
            ui.horizontal_wrapped(|ui| {
                s.label(ui, "Тайм-аут попытки");
                for n in [5, 7, 10, 15, 30] {
                    if s.pill(ui, &format!("{n} с"), p.timeout == n) {
                        p.timeout = n;
                        changed = true
                    }
                }
            });
        }
    }
    if platform.kill && p.capture.tun() {
        s.line(ui);
        changed |= toggle(
            ui,
            s,
            "shield-alert",
            "Kill Switch",
            "Блокировать трафик при обрыве, пока работает системный помощник.",
            &mut p.kill,
        );
        s.line(ui);
        changed |= toggle(
            ui,
            s,
            "refresh-cw",
            "Переподключение",
            "До пяти попыток восстановить соединение.",
            &mut p.retry,
        );
    }
    s.line(ui);
    changed |= toggle(
        ui,
        s,
        "layers",
        "Автообновление подписок",
        "По расписанию провайдера, пока окно открыто и VPN выключен.",
        &mut lib.autorefresh,
    );
    s.line(ui);
    let r = description(
        ui,
        s,
        "settings-2",
        "Дополнительно",
        "IPv4, Fake DNS, MTU и User-Agent",
        34.,
    );
    let res = click(ui, r);
    res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), "Дополнительно"));
    if res.clicked() {
        *advanced = !*advanced
    }
    glyph(
        ui.painter(),
        r.right_center() - vec2(12., 0.),
        if *advanced {
            "chevron-up"
        } else {
            "chevron-down"
        },
        19.,
        mix(s.dim, s.text, hot(&res)),
    );
    if *advanced {
        s.line(ui);
        if !cfg!(target_os = "android") {
            changed |= toggle(ui, s, "globe", "Только IPv4", "", &mut p.ipv4);
        }
        changed |= toggle(ui, s, "network", "Fake DNS", "", &mut p.fake);
        s.line(ui);
        ui.add_space(10.);
        let row = controls(ui, s, "cable", "MTU", 284.);
        ui.scope_builder(UiBuilder::new().max_rect(row), |ui| {
            ui.spacing_mut().slider_width = (row.width() - 76.).max(40.);
            ui.style_mut().visuals.slider_trailing_fill = true;
            let slider = ui.add(Slider::new(&mut p.mtu, 1280..=9000));
            changed |= slider.drag_stopped() || slider.changed() && !slider.dragged();
        });
        for (name, ico, field, hint) in [(
            "User-Agent",
            "terminal",
            &mut lib.user_agent,
            "По умолчанию",
        )] {
            ui.add_space(12.);
            let wide = ui.available_width() >= 640.;
            let row = block(ui, if wide { 52. } else { 79. });
            let label = if wide {
                row.left_center()
            } else {
                row.left_top() + vec2(0., 12.)
            };
            label_at(ui.painter(), label, name, bold(15.), s.text, row.width());
            let area = row
                .with_min_x(if wide {
                    row.right() - row.width() * 0.6
                } else {
                    row.left()
                })
                .with_min_y(row.bottom() - 48.);
            ui.scope_builder(UiBuilder::new().max_rect(area), |ui| {
                let res = s.field(ui, ico, field, hint, false);
                changed |= res.lost_focus();
            });
        }
    }
    changed
}
