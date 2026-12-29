use super::*;
pub(super) struct Editor {
    name: String,
    kind: String,
    id: String,
    replace: Option<String>,
    text: String,
    pub(super) awg_tab: bool,
    raw: bool,
    reveal: bool,
    confirm: bool,
    wg: bool,
    parsed: Value,
    country_search: String,
}
impl App {
    pub(super) fn open_profile(&mut self, src: Source, n: Server) {
        let text = match src.editable(&n) {
            Ok(t) => t,
            Err(e) => {
                self.problem = e;
                return;
            }
        };
        let replace = (src.nodes.len() == 1 && src.meta.url.is_empty()).then_some(src.meta.id);
        self.editor = Some(Editor {
            country_search: String::new(),
            name: n.name,
            id: n.id,
            kind: n.kind,
            wg: awg::is_config(&text),
            parsed: serde_json::from_str(&text).unwrap_or_default(),
            text,
            awg_tab: false,
            raw: false,
            reveal: false,
            confirm: false,
            replace,
        });
        self.go(9)
    }
    pub(super) fn profile_ui(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let locked = self.locked();
        let Some(e) = &mut self.editor else { return };
        let head = block(ui, 43.);
        if s.small(
            ui,
            centered(head.left_center() + vec2(17., 0.), 36., 36.),
            "arrow-left",
            "К серверам",
            false,
        )
        .clicked()
        {
            self.go(1);
            return;
        }
        label_at(
            ui.painter(),
            head.left_center() + vec2(48., 0.),
            &format!("{}   ·   {}", e.kind, pages::clean(&e.name)),
            bold(22.),
            s.text,
            head.width() - 50.,
        );
        let selected = self
            .lib
            .notes
            .get(&e.id)
            .map(|n| n.country.clone())
            .unwrap_or_default();
        let name = map_route::country(&selected)
            .map(|v| v.0.as_str())
            .unwrap_or("Из названия");
        let row = block(ui, 50.);
        let resp = click(ui, row);
        ui.painter().rect_filled(row, 16, s.rail);
        map_route::draw_flag(
            ui.painter(),
            row.left_center() + vec2(25., 0.),
            25.,
            &selected,
            s.hot,
        );
        label_at(
            ui.painter(),
            row.left_center() + vec2(50., 0.),
            &format!("Страна · {name}"),
            bold(15.),
            s.text,
            row.width() - 90.,
        );
        glyph(
            ui.painter(),
            row.right_center() - vec2(22., 0.),
            "chevron-right",
            17.,
            s.dim,
        );
        let mut choice = None;
        Popup::menu(&resp)
            .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
            .width((row.width() - 20.).min(355.))
            .show(|ui| {
                s.field(ui, "search", &mut e.country_search, "Страна или код", false);
                if ui
                    .selectable_label(selected.is_empty(), "Из названия сервера")
                    .clicked()
                {
                    choice = Some(String::new());
                    ui.close();
                }
                let query = e.country_search.to_lowercase();
                {
                    let mut all: Vec<_> = map_route::countries()
                        .iter()
                        .filter(|(k, v)| {
                            k.to_lowercase().contains(&query) || v.0.to_lowercase().contains(&query)
                        })
                        .collect();
                    all.sort_by_key(|(_, v)| &v.0);
                    ui.set_width(ui.available_width());
                    ScrollArea::vertical()
                        .id_salt(("flags", &query))
                        .max_height(230.)
                        .show_rows(ui, 38., all.len(), |ui, range| {
                            for i in range {
                                let (code, v) = all[i];
                                let r = block(ui, 38.);
                                let res = click(ui, r);
                                if res.hovered() || *code == selected {
                                    ui.painter().rect_filled(r, 10, s.card);
                                }
                                map_route::draw_flag(
                                    ui.painter(),
                                    r.left_center() + vec2(18., 0.),
                                    24.,
                                    code,
                                    s.hot,
                                );
                                label_at(
                                    ui.painter(),
                                    r.left_center() + vec2(40., 0.),
                                    &v.0,
                                    body(15.),
                                    s.text,
                                    r.width() - 43.,
                                );
                                if res.clicked() {
                                    choice = Some(code.clone());
                                    ui.close();
                                }
                            }
                        });
                }
            });
        if let Some(code) = choice {
            self.lib.notes.entry(e.id.clone()).or_default().country = code;
            e.country_search.clear();
            self.save();
            return;
        }
        let copy = e.replace.is_none();
        if copy {
            s.label(
                ui,
                "Изменения сохранятся отдельным профилем. Обновления подписки его не затронут.",
            );
        }
        ui.add_space(6.);
        let mut save = false;
        let mut export = false;
        ui.horizontal_wrapped(|ui| {
            ui.add_enabled_ui(!locked, |ui| {
                save = s.action(
                    ui,
                    "check",
                    if copy {
                        "Сохранить копию"
                    } else {
                        "Сохранить"
                    },
                    true,
                );
            });
            if s.action(
                ui,
                "file-up",
                if e.wg {
                    "Экспорт .conf"
                } else {
                    "Экспорт JSON"
                },
                false,
            ) {
                e.confirm = !e.confirm;
            }
        });
        if !locked && !self.read_only && self.lib.servers().any(|(_, n)| n.id == e.id) {
            let row = block(ui, 40.);
            let r = Rect::from_min_size(row.min, vec2(row.width().min(220.), 40.));
            let btn = click(ui, r);
            glyph(
                ui.painter(),
                r.left_center() + vec2(13., 0.),
                "trash-2",
                17.,
                s.bad,
            );
            label_at(
                ui.painter(),
                r.left_center() + vec2(30., 0.),
                if copy {
                    "Удалить сервер"
                } else {
                    "Удалить конфиг"
                },
                bold(14.),
                mix(s.bad, s.text, hot(&btn)),
                r.width() - 30.,
            );
            if btn.clicked() {
                self.delete_id = Some(e.id.clone())
            }
        }
        if e.confirm {
            ui.colored_label(
                s.bad,
                "Файл содержит секретные данные без шифрования. Храните его в надёжном месте.",
            );
            ui.horizontal_wrapped(|ui| {
                if s.action(ui, "", "Выбрать файл", true) {
                    export = true;
                    e.confirm = false;
                }
                if s.action(ui, "", "Отмена", false) {
                    e.confirm = false
                }
            });
        }
        ui.add_space(7.);
        s.line(ui);
        ui.horizontal_wrapped(|ui| {
            if s.tab(
                ui,
                if e.wg {
                    "Туннель"
                } else {
                    "Параметры"
                },
                !e.raw && !e.awg_tab,
            ) {
                if e.wg {
                    e.raw = false;
                    e.awg_tab = false;
                } else if let Ok(j) = serde_json::from_str::<Value>(&e.text)
                    && j.is_object()
                {
                    e.parsed = j;
                    e.raw = false;
                } else {
                    self.problem = "Проверьте синтаксис JSON".into()
                }
            }
            if e.wg && s.tab(ui, "AWG", !e.raw && e.awg_tab) {
                e.awg_tab = true;
                e.raw = false;
            }
            if s.tab(ui, if e.wg { "Файл" } else { "JSON" }, e.raw) {
                e.raw = true
            }
            if s.action(
                ui,
                if e.reveal { "eye-off" } else { "eye" },
                if e.reveal {
                    "Скрыть"
                } else {
                    "Ключи"
                },
                false,
            ) {
                e.reveal = !e.reveal
            }
        });
        ui.add_space(7.);
        if e.raw {
            if e.reveal {
                ui.add(
                    TextEdit::multiline(&mut e.text)
                        .desired_rows(16)
                        .desired_width(f32::INFINITY)
                        .font(TextStyle::Monospace)
                        .lock_focus(true),
                );
            } else {
                s.label(ui, "Чтобы увидеть исходную конфигурацию, нажмите «Ключи».")
            }
        } else if e.wg {
            wg_fields(ui, s, e);
        } else if json_fields(ui, s, &mut e.parsed, "", e.reveal) {
            e.text = serde_json::to_string_pretty(&e.parsed).unwrap_or_default()
        }
        if export && !self.gallery {
            let text = e.text.clone();
            let filename = if e.wg { "Veyra.conf" } else { "Veyra.json" };
            #[cfg(target_os = "android")]
            if let Err(err) = veyra_platform::android::export(filename, &text) {
                self.problem = err
            }
            #[cfg(not(target_os = "android"))]
            {
                self.busy = true;
                self.worker(move |tx| {
                    let r = if let Some(path) =
                        rfd::FileDialog::new().set_file_name(filename).save_file()
                    {
                        let mut opts = std::fs::OpenOptions::new();
                        opts.write(true).truncate(true).create(true);
                        #[cfg(unix)]
                        {
                            use std::os::unix::fs::OpenOptionsExt;
                            opts.mode(0o600);
                        }
                        use std::io::Write;
                        opts.open(path)
                            .and_then(|mut f| f.write_all(text.as_bytes()))
                            .map(|_| true)
                            .map_err(|_| "Не удалось сохранить файл".into())
                    } else {
                        Ok(false)
                    };
                    tx.send(Msg::Exported(r))
                })
            }
        } else if save && !self.gallery {
            let (text, replace, old, wg, name) = (
                e.text.clone(),
                e.replace.clone(),
                e.id.clone(),
                e.wg,
                e.name.clone(),
            );
            self.busy = true;
            self.worker(move |tx| {
                let r = (|| {
                    if text.len() > MAX {
                        return Err("Размер профиля превышает 16 МиБ".into());
                    }
                    if wg {
                        return awg::source(&text, &name);
                    }
                    let json: Value = serde_json::from_str(&text)
                        .map_err(|e| format!("Ошибка JSON в строке {}", e.line()))?;
                    if !json.is_object() {
                        return Err("Нужен один объект JSON".into());
                    }
                    let mut src = Source::import(&text, None, "")?;
                    if src.nodes.len() != 1 {
                        return Err("Ожидается один сервер".into());
                    }
                    src.meta.title = Some(src.nodes[0].name.clone());
                    Ok(src)
                })();
                tx.send(Msg::Edited(r, replace, old))
            })
        }
    }
}
fn secret(k: &str) -> bool {
    let key = k.trim().to_ascii_lowercase();
    key == "id"
        || key == "uri"
        || key == "path"
        || [
            "pass", "key", "auth", "token", "secret", "uuid", "cookie", "shortid", "header", "user",
        ]
        .iter()
        .any(|needle| key.contains(needle))
}
fn field(ui: &mut Ui, s: Skin, key: &str, v: &mut String, masked: bool) -> bool {
    let wide = ui.available_width() >= 545.;
    let r = block(ui, if wide { 49. } else { 71. });
    let w = if wide { r.width() * 0.32 } else { r.width() };
    label_at(
        ui.painter(),
        if wide {
            r.left_center()
        } else {
            r.left_top() + vec2(0., 11.)
        },
        key,
        body(14.),
        s.dim,
        w - 6.,
    );
    let right = r
        .with_min_x(r.left() + if wide { w } else { 0. })
        .with_min_y(r.bottom() - 48.);
    ui.scope_builder(UiBuilder::new().max_rect(right), |ui| {
        s.field(ui, if masked { "lock-keyhole" } else { "" }, v, "", masked)
            .changed()
    })
    .inner
}
fn json_fields(ui: &mut Ui, s: Skin, value: &mut Value, key: &str, reveal: bool) -> bool {
    let mut changed = false;
    match value {
        Value::Object(o) => {
            let category = key.split(" · ").next().unwrap_or(key);
            let title = match category {
                "" | "settings" | "users" | "vnext" | "servers" => "",
                "outbounds" => "Сервер",
                "streamSettings" => "Транспорт и защита",
                "realitySettings" => "REALITY",
                "tlsSettings" => "TLS",
                "wsSettings" => "WebSocket",
                "grpcSettings" => "gRPC",
                "routing" => "Маршрутизация",
                "dns" => "DNS",
                k => k,
            };
            if !title.is_empty() {
                ui.add_space(8.);
                s.heading(
                    ui,
                    if key != category && !key.ends_with(" · 1") {
                        key
                    } else {
                        title
                    },
                );
            }
            if let Some(name) = o.get_mut("remarks") {
                changed |= json_fields(ui, s, name, "remarks", reveal)
            }
            for (k, v) in o {
                if k == "remarks" {
                    continue;
                }
                changed |= ui.push_id(k, |ui| json_fields(ui, s, v, k, reveal)).inner;
            }
        }
        Value::Array(a) => {
            for (i, v) in a.iter_mut().enumerate() {
                changed |= ui
                    .push_id(i, |ui| {
                        json_fields(ui, s, v, &format!("{key} · {}", i + 1), reveal)
                    })
                    .inner;
            }
        }
        Value::String(v) => {
            changed = field(
                ui,
                s,
                match key {
                    "remarks" => "Название",
                    "address" => "Адрес",
                    "id" => "UUID",
                    "serverName" => "SNI",
                    "network" => "Транспорт",
                    "security" => "Защита",
                    "protocol" => "Протокол",
                    "password" => "Пароль",
                    k => k,
                },
                v,
                !reveal && secret(key),
            )
        }
        Value::Bool(v) => {
            let r = block(ui, 42.);
            label_at(
                ui.painter(),
                r.left_center(),
                key,
                body(14.),
                s.dim,
                r.width() - 60.,
            );
            changed = s.switch_at(ui, r, v, key);
        }
        Value::Number(n) => {
            ui.horizontal(|ui| {
                s.label(ui, if key == "port" { "Порт" } else { key });
                if let Some(mut i) = n.as_i64() {
                    let mut field = DragValue::new(&mut i).update_while_editing(false);
                    if key == "port" {
                        field = field.range(1..=65535);
                    }
                    if ui.add(field).changed() {
                        *n = i.into();
                        changed = true;
                    }
                } else {
                    s.label(ui, n.to_string());
                }
            });
        }
        Value::Null => {}
    }
    changed
}

const SECTIONS: &[(&str, &[(&str, &str)])] = &[
    (
        "Дополнительные пакеты",
        &[
            ("Jc", "Количество"),
            ("Jmin", "Мин. размер"),
            ("Jmax", "Макс. размер"),
        ],
    ),
    (
        "Дополнение пакетов",
        &[
            ("S1", "Инициация"),
            ("S2", "Ответ"),
            ("S3", "Cookie"),
            ("S4", "Данные"),
        ],
    ),
    (
        "Заголовки",
        &[
            ("H1", "Инициация"),
            ("H2", "Ответ"),
            ("H3", "Cookie"),
            ("H4", "Данные"),
        ],
    ),
    (
        "Сигнатуры",
        &[
            ("I1", "Пакет 1"),
            ("I2", "Пакет 2"),
            ("I3", "Пакет 3"),
            ("I4", "Пакет 4"),
            ("I5", "Пакет 5"),
        ],
    ),
    (
        "Таймеры и расширения",
        &[
            ("ContentPaddingAddition", ""),
            ("RekeyAfterTime", ""),
            ("RekeyTimeout", ""),
            ("RejectAfterTime", ""),
            ("KeepaliveTimeout", ""),
            ("MaxHandshakeAttempts", ""),
            ("RandomTrailers", ""),
            ("DisableCookies", ""),
            ("HeaderProtectionKey", ""),
        ],
    ),
];
fn wg_fields(ui: &mut Ui, s: Skin, e: &mut Editor) {
    let mut lines = e.text.lines().map(str::to_string).collect::<Vec<_>>();
    let mut changed = false;
    if e.awg_tab {
        s.label(
            ui,
            "Заполните только параметры из конфигурации сервера. Пустые поля не попадут в файл.",
        );
        for &(group, fields) in SECTIONS {
            ui.add_space(9.);
            s.heading(ui, group);
            for &(key, desc) in fields {
                let index = lines.iter().position(|l| {
                    l.split_once('=')
                        .is_some_and(|(k, _)| k.trim().eq_ignore_ascii_case(key))
                });
                let v = index
                    .map(|i| lines[i].split_once('=').unwrap().1)
                    .unwrap_or("");
                let (v, comment) = v
                    .split_once('#')
                    .map(|(v, c)| (v, format!("  #{c}")))
                    .unwrap_or((v, String::new()));
                let mut val = v.trim().to_owned();
                let title = if desc.is_empty() {
                    key.to_string()
                } else {
                    format!("{key}   ·   {desc}")
                };
                if ui
                    .push_id(key, |ui| {
                        field(ui, s, &title, &mut val, !e.reveal && secret(key))
                    })
                    .inner
                {
                    let line = format!("{key} = {val}{comment}");
                    if let Some(i) = index {
                        if val.is_empty() {
                            lines.remove(i);
                        } else {
                            lines[i] = line
                        }
                    } else if !val.is_empty() {
                        let i = lines
                            .iter()
                            .position(|l| l.trim().eq_ignore_ascii_case("[Peer]"))
                            .unwrap_or(lines.len());
                        lines.insert(i, line);
                    }
                    changed = true;
                }
            }
        }
    } else {
        field(ui, s, "Название", &mut e.name, false);
        let mut peer = 0;
        for (i, line) in lines.iter_mut().enumerate() {
            let raw = line.trim();
            if raw.starts_with(['#', ';']) {
                continue;
            }
            if raw.starts_with('[') {
                ui.add_space(8.);
                if raw.eq_ignore_ascii_case("[Peer]") {
                    peer += 1;
                    s.heading(ui, format!("Сервер  ·  {peer}"))
                } else {
                    s.heading(ui, "Интерфейс")
                }
                continue;
            }
            if let Some((key, val)) = line.split_once('=') {
                let key = key.trim();
                if SECTIONS
                    .iter()
                    .any(|(_, f)| f.iter().any(|(k, _)| key.eq_ignore_ascii_case(k)))
                {
                    continue;
                }
                let title = match key.to_lowercase().as_str() {
                    "privatekey" => "Закрытый ключ",
                    "publickey" => "Публичный ключ",
                    "presharedkey" => "Общий ключ",
                    "address" => "Адрес интерфейса",
                    "endpoint" => "Адрес и порт",
                    "allowedips" => "Разрешённые сети",
                    "persistentkeepalive" => "Keepalive, с",
                    "listenport" => "Порт интерфейса",
                    _ => key,
                };
                let (val, comment) = val
                    .split_once('#')
                    .map(|(v, c)| (v, format!("  #{c}")))
                    .unwrap_or((val, String::new()));
                let mut value = val.trim().to_owned();
                if ui
                    .push_id(i, |ui| {
                        field(ui, s, title, &mut value, !e.reveal && secret(key))
                    })
                    .inner
                {
                    *line = format!("{key} = {value}{comment}");
                    changed = true
                }
            }
        }
    }
    if changed {
        e.text = lines.join("\n") + "\n";
    }
}
