use super::*;
impl App {
    pub fn add(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let locked = self.locked();
        let w = ui.available_width();
        let preview = self.preview.is_some();
        let top = block(ui, 42.);
        if s.small(
            ui,
            centered(top.left_center() + vec2(17., 0.), 37., 37.),
            "arrow-left",
            "Назад  ·  Esc",
            false,
        )
        .clicked()
        {
            if preview {
                self.preview = None
            } else {
                self.go(self.previous)
            }
            return;
        }
        let step = if preview { 2 } else { 1 };
        for i in 0..2 {
            ui.painter().rect_filled(
                centered(top.right_center() - vec2(45. - i as f32 * 32., 0.), 26., 3.),
                4,
                if i < step { s.hot } else { s.line },
            );
        }
        ui.add_space(if w < 460. { 5. } else { 18. });
        if let Some(src) = self.preview.as_ref() {
            let usable = src.nodes.iter().filter(|n| n.supported).count();
            let total = src.nodes.len();
            s.title(ui, "Проверьте импорт");
            if awg::is_config(&src.text) {
                s.label(
                    ui,
                    "Файл .conf   ·   Все параметры сохранятся для редактирования и экспорта.",
                );
            }
            s.label(
                ui,
                format!("{}   ·   Доступно {usable} из {total}", src.title()),
            );
            ui.add_space(12.);
            s.line(ui);
            for n in src.nodes.iter().take(6) {
                let r = block(ui, 32.);
                let p = ui.painter();
                glyph(
                    p,
                    r.left_center() + vec2(10., 0.),
                    if n.supported {
                        "circle-check"
                    } else {
                        "circle-alert"
                    },
                    17.,
                    if n.supported { s.hot } else { s.bad },
                );
                let kind = if n.supported {
                    &n.kind
                } else {
                    "Недоступен"
                };
                let kind_w = text_size(p, kind, body(13.)).min(100.);
                label_at(
                    p,
                    r.left_center() + vec2(30., 0.),
                    self.lib.name(n),
                    bold(14.5),
                    s.text,
                    w - kind_w - 42.,
                );
                write_at(
                    p,
                    r.right_center(),
                    Align2::RIGHT_CENTER,
                    kind,
                    body(13.),
                    s.dim,
                    kind_w,
                );
            }
            if total > 6 {
                s.label(ui, format!("И ещё {}", total - 6))
            }
            s.line(ui);
            if src.meta.routing.is_some() {
                s.label(ui, "У провайдера есть правила для режима «Из подписки».");
            }
            s.label(ui, "Формат проверен. Доступность серверов пока неизвестна.");
            ui.add_space(10.);
            let mut accept = false;
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!locked, |ui| {
                    accept = s.action(ui, "check", "Сохранить", true)
                });
                if s.action(ui, "", "Назад", false) {
                    self.preview = None
                }
            });
            if accept {
                let src = self.preview.take().unwrap();
                if let Some(n) = src.nodes.iter().find(|n| n.supported) {
                    self.lib.selected = n.id.clone()
                }
                self.clear_failure();
                self.lib.apply(src);
                self.lib.welcome = false;
                self.input.clear();
                self.show_input = false;
                self.group.clear();
                self.filter.clear();
                self.favs = false;
                self.save();
                self.go(0);
                self.notify("Подключение добавлено")
            }
            return;
        }
        s.title(
            ui,
            if w < 325. {
                "Импорт"
            } else {
                "Добавить подключение"
            },
        );
        s.label(
            ui,
            "Ссылка на подписку или сервер, Base64, JSON и файлы .conf для WireGuard и AmneziaWG.",
        );
        ui.add_space(13.);
        let mut enter = false;
        ui.add_enabled_ui(!locked, |ui| {
            let mut a = ui.available_rect_before_wrap();
            a.max.x -= 48.;
            a.max.y = a.min.y + 48.;
            let res = ui
                .scope_builder(UiBuilder::new().max_rect(a), |ui| {
                    s.field(
                        ui,
                        "link",
                        &mut self.input,
                        if w < 350. {
                            "Ссылка или ключ"
                        } else {
                            "https://…   или   vless://…"
                        },
                        !self.show_input,
                    )
                })
                .inner;
            if res.changed() {
                self.problem.clear();
            }
            enter = res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if s.small(
                ui,
                centered(a.right_center() + vec2(28., 0.), 40., 40.),
                if self.show_input { "eye-off" } else { "eye" },
                if self.show_input {
                    "Скрыть текст"
                } else {
                    "Показать текст"
                },
                self.show_input,
            )
            .clicked()
            {
                self.show_input = !self.show_input
            }
            ui.add_space(5.);
            let empty = self.input.trim().is_empty();
            if !empty {
                let r = block(ui, 46.);
                if s.button_at(ui, r, "arrow-right", "Продолжить", true)
                    .clicked()
                    || enter
                {
                    self.import(None)
                }
            }
            let compact = ui.available_width() < 410.;
            let row = block(ui, 44.);
            let mut clip = row;
            {
                clip.max.x = row.center().x + if compact { 2. } else { 10. };
            }
            if s.button_at(
                ui,
                clip,
                "clipboard",
                if compact {
                    "Из буфера"
                } else {
                    "Вставить из буфера"
                },
                empty,
            )
            .clicked()
            {
                self.busy = true;
                self.problem.clear();
                self.show_input = false;
                self.worker(|e| {
                    #[cfg(not(target_os = "android"))]
                    let r = arboard::Clipboard::new()
                        .and_then(|mut c| c.get_text())
                        .map_err(|_| "В буфере обмена нет текста".into());
                    #[cfg(target_os = "android")]
                    let r = veyra_platform::android::paste();
                    e.send(Msg::Input(r))
                })
            }
            if s.button_at(
                ui,
                Rect::from_min_max(pos2(clip.right() + 9., clip.top()), row.max),
                "file-up",
                if compact {
                    "Из файла"
                } else {
                    "Файл .conf / JSON"
                },
                false,
            )
            .clicked()
            {
                self.problem.clear();
                self.show_input = false;
                #[cfg(target_os = "android")]
                if !self.gallery {
                    if let Err(err) = veyra_platform::android::action("openFile") {
                        self.problem = err
                    }
                }
                #[cfg(not(target_os = "android"))]
                {
                    self.busy = true;
                    self.worker(|e| {
                        let result = if let Some(path) = rfd::FileDialog::new()
                            .add_filter("Конфигурации", &["txt", "json", "conf", "list"])
                            .pick_file()
                        {
                            std::fs::metadata(&path)
                                .ok()
                                .filter(|m| m.len() <= MAX as u64)
                                .and_then(|_| {
                                    std::fs::read_to_string(&path).ok().map(|s| {
                                        (
                                            path.file_stem()
                                                .unwrap_or_default()
                                                .to_string_lossy()
                                                .to_string(),
                                            s,
                                        )
                                    })
                                })
                                .ok_or_else(|| "Не удалось прочитать файл до 16 МиБ".to_owned())
                        } else {
                            Ok(Default::default())
                        };
                        e.send(Msg::File(result))
                    })
                }
            }
        });
        ui.add_space(14.);
        if self.busy {
            ui.horizontal(|ui| {
                ui.spinner();
                s.label(ui, "Получаем данные…");
            });
        } else if locked {
            s.label(
                ui,
                "Добавление доступно после отключения VPN и окончания проверок.",
            );
        } else {
            s.line(ui);
            ui.add_space(6.);
            info_line(
                ui,
                s,
                "lock-keyhole",
                "Перед сохранением вы увидите список серверов. VPN включается отдельно.",
            );
        }
    }
}
pub(super) fn info_line(ui: &mut Ui, s: Skin, ico: &str, text: &str) {
    let g = ui.painter().layout(
        text.to_owned(),
        body(13.5),
        s.dim,
        (ui.available_width() - 30.).max(40.),
    );
    let r = block(ui, g.size().y.max(20.));
    glyph(
        ui.painter(),
        r.left_top() + vec2(10., 10.),
        ico,
        17.,
        s.subtle,
    );
    ui.painter().galley(r.left_top() + vec2(29., 0.), g, s.dim);
}
