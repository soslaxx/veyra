use super::*;
use std::collections::HashSet;

const MODES: [(Mode, &str, &str); 6] = [
    (
        Mode::Smart,
        "sparkles",
        "Локальные и российские ресурсы сначала открываются напрямую. Остальной трафик идёт через VPN.",
    ),
    (
        Mode::Global,
        "globe-lock",
        "Интернет идёт через VPN. Локальная сеть и ваши исключения остаются доступны.",
    ),
    (
        Mode::Selective,
        "list-filter",
        "Через VPN идут только выбранные вами соединения. По умолчанию трафик идёт напрямую.",
    ),
    (
        Mode::Custom,
        "sliders-horizontal",
        "Сначала проверяются ваши правила. Если совпадений нет, интернет идёт через VPN.",
    ),
    (
        Mode::Subscription,
        "cloud",
        "После ваших правил действуют маршруты провайдера. Они могут разрешать прямые соединения.",
    ),
    (
        Mode::Direct,
        "arrow-up-right",
        "Трафик идёт напрямую. VPN и ваши правила отключены.",
    ),
];

fn match_icon(kind: &str) -> &'static str {
    match kind {
        "PROCESS-NAME" => "laptop",
        "DST-PORT" => "cable",
        "NETWORK" => "network",
        "GEOIP" | "GEOSITE" => "map-pin",
        "IP-CIDR" => "server",
        _ => "globe",
    }
}

fn kind_name(kind: &str) -> &'static str {
    KINDS
        .iter()
        .find(|k| k.0 == kind)
        .map_or("Условие", |k| k.1)
}

fn direction(code: &str) -> (&'static str, &'static str) {
    let name = ACTIONS
        .iter()
        .find(|a| a.0 == code)
        .map_or("Маршрут", |a| a.1);
    let icon = match code {
        "PROXY" => "shield",
        "DIRECT" => "arrow-up-right",
        _ => "shield-off",
    };
    (name, icon)
}

fn picker(ui: &mut Ui, s: Skin, r: Rect, icon: &str, label: &str) -> Response {
    let response = click(ui, r);
    response.widget_info(|| WidgetInfo::labeled(WidgetType::ComboBox, ui.is_enabled(), label));
    let p = ui.painter();
    let edge = mix(s.line, s.subtle, hot(&response));
    p.rect(
        r.shrink(press(&response)),
        12,
        s.rail,
        Stroke::new(1.0_f32, edge),
        StrokeKind::Inside,
    );
    glyph(p, r.left_center() + vec2(21., 0.), icon, 18., s.hot);
    label_at(
        p,
        r.left_center() + vec2(40., 0.),
        label,
        bold(14.),
        s.text,
        r.width() - 73.,
    );
    glyph(
        p,
        r.right_center() - vec2(19., 0.),
        "chevron-down",
        16.,
        s.dim,
    );
    response
}

pub(super) fn menu_item(ui: &mut Ui, s: Skin, icon: &str, label: &str, selected: bool) -> bool {
    let r = block(ui, 36.);
    let response = click(ui, r);
    response.widget_info(|| {
        WidgetInfo::selected(
            WidgetType::SelectableLabel,
            ui.is_enabled(),
            selected,
            label,
        )
    });
    let p = ui.painter();
    let fg = if icon == "trash-2" {
        s.bad
    } else if selected {
        s.hot
    } else {
        s.text
    };
    p.rect_filled(r, 8, s.line.gamma_multiply(hot(&response)));
    glyph(p, r.left_center() + vec2(17., 0.), icon, 16., fg);
    label_at(
        p,
        r.left_center() + vec2(34., 0.),
        label,
        body(14.),
        fg,
        r.width() - 58.,
    );
    if selected {
        glyph(p, r.right_center() - vec2(16., 0.), "check", 16., fg);
    }
    if response.clicked() {
        ui.close()
    }
    response.clicked()
}

fn modes(ui: &mut Ui, s: Skin, mode: &mut Mode) -> bool {
    let previous = *mode;
    let w = ui.available_width();
    let widths = MODES.map(|(m, _, _)| text_size(ui.painter(), m.name(), bold(14.5)) + 25.);
    let sum = widths.iter().sum::<f32>();
    if w >= (sum + 80.).max(640.) {
        let bar = block(ui, 46.);
        let gap = (w - sum) / 5.;
        let mut x = bar.left();
        ui.painter().rect_filled(
            Rect::from_min_size(bar.left_bottom() - vec2(0., 1.), vec2(w, 1.)),
            0,
            s.line,
        );
        for ((m, icon, _), width) in MODES.into_iter().zip(widths) {
            let r = Rect::from_min_size(pos2(x, bar.top()), vec2(width, bar.height()));
            let res = click(ui, r);
            res.widget_info(|| {
                WidgetInfo::selected(
                    WidgetType::SelectableLabel,
                    ui.is_enabled(),
                    *mode == m,
                    m.name(),
                )
            });
            if res.clicked() {
                *mode = m
            }
            let a = tween(ui.ctx(), res.id.with(m.name()), *mode == m, 0.18);
            let p = ui.painter();
            let ink = mix(s.dim, s.text, a.max(hot(&res)));
            glyph(
                p,
                r.left_center() + vec2(9., -1.),
                icon,
                17.5,
                mix(ink, s.hot, a),
            );
            label_at(
                p,
                r.left_center() + vec2(25., -1.),
                m.name(),
                bold(14.5),
                ink,
                width - 21.,
            );
            if a > 0. {
                p.rect_filled(
                    centered(r.center_bottom() - vec2(0., 1.), width * a, 2.),
                    2,
                    s.hot,
                );
            }
            x += width + gap;
        }
    } else {
        let r = block(ui, 48.);
        let icon = MODES.iter().find(|m| m.0 == *mode).unwrap().1;
        let res = picker(ui, s, r, icon, mode.name());
        Popup::menu(&res)
            .width(w.min(320.) - 14.)
            .gap(4.)
            .show(|ui| {
                for (m, icon, _) in MODES {
                    if menu_item(ui, s, icon, m.name(), *mode == m) {
                        *mode = m;
                    }
                }
            });
    }
    ui.add_space(5.);
    if let Some((_, _, description)) = MODES.iter().find(|m| m.0 == *mode) {
        s.label(ui, *description);
    }
    previous != *mode
}

// Keep the input separate from the policy until the entire rule validates.
enum Edit {
    Keep,
    Cancel,
    Commit,
}
fn editor(ui: &mut Ui, s: Skin, draft: &mut Rule, editing: bool) -> Edit {
    let compact = ui.available_width() < 640.;
    let hint = match draft.kind.as_str() {
        "GEOIP" => "ru или private",
        "GEOSITE" => "category-ru",
        "PROCESS-NAME" => "browser.exe",
        "NETWORK" => "tcp или udp",
        "IP-CIDR" => "192.0.2.0/24",
        "DST-PORT" => "443",
        _ => "example.org",
    };
    let row = block(ui, 48.);
    let mut kind_rect = row;
    if !compact {
        kind_rect.max.x = row.left() + 240.;
    }
    let pick = picker(
        ui,
        s,
        kind_rect,
        match_icon(&draft.kind),
        kind_name(&draft.kind),
    );
    Popup::menu(&pick).width(230.).gap(4.).show(|ui| {
        ScrollArea::vertical().max_height(340.).show(ui, |ui| {
            for (key, t) in KINDS {
                if (key != "PROCESS-NAME" || capabilities().process)
                    && menu_item(ui, s, match_icon(key), t, key == draft.kind)
                {
                    draft.kind = key.to_owned();
                }
            }
        });
    });
    let val = if compact {
        s.field(ui, "", &mut draft.value, hint, false)
    } else {
        let area = Rect::from_min_max(pos2(kind_rect.right() + 10., row.top()), row.max);
        let mut right = ui.new_child(
            UiBuilder::new()
                .max_rect(area)
                .layout(Layout::top_down(Align::Min)),
        );
        s.field(&mut right, "", &mut draft.value, hint, false)
    };
    let mut commit = val.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
    if compact {
        let (name, icon) = direction(&draft.action);
        let r = block(ui, 46.);
        let action = picker(ui, s, r, icon, name);
        Popup::menu(&action).width(216.).gap(4.).show(|ui| {
            for (key, t) in ACTIONS {
                if menu_item(ui, s, direction(key).1, t, draft.action == key) {
                    draft.action = key.into();
                }
            }
        });
    } else {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 6.;
            for (key, t) in ACTIONS {
                if s.pill(ui, t, draft.action == key) {
                    draft.action = key.into();
                }
            }
        });
    }
    let has_error = !draft.value.trim().is_empty() && draft.line().is_err();
    if has_error {
        ui.colored_label(s.bad, format!("Проверьте значение. Пример — {hint}"));
    }
    let mut cancel = false;
    ui.horizontal_wrapped(|ui| {
        ui.add_enabled_ui(!has_error && !draft.value.trim().is_empty(), |ui| {
            commit |= s.action(
                ui,
                "check",
                if editing {
                    "Сохранить"
                } else {
                    "Добавить"
                },
                true,
            );
        });
        cancel = s.action(ui, "", "Отмена", false);
    });
    if cancel {
        Edit::Cancel
    } else if commit && draft.line().is_ok() {
        Edit::Commit
    } else {
        Edit::Keep
    }
}

enum RowAction {
    Edit(usize),
    Remove(usize),
    Move(usize, usize),
    Toggle,
}

fn rule_row(
    ui: &mut Ui,
    s: Skin,
    index: usize,
    len: usize,
    rule: &mut Rule,
    shadowed: bool,
) -> Option<RowAction> {
    let compact = ui.available_width() < 640.;
    let r = block(ui, if compact { 68. } else { 56. });
    let controls = if compact { 98. } else { 225. };
    let mut result = None;
    let edit_area = Rect::from_min_max(r.min, r.max - vec2(controls, 0.));
    let edit = click(ui, edit_area).on_hover_text(format!("Изменить правило\n{}", rule.value));
    if edit.clicked() {
        result = Some(RowAction::Edit(index));
    }
    let text = if rule.enabled { s.text } else { s.subtle };
    let p = ui.painter();
    let dx = if compact { 0. } else { 60. };
    if !compact {
        label_at(
            p,
            r.left_center(),
            &(index + 1).to_string(),
            body(13.),
            s.subtle,
            30.,
        );
        glyph(
            p,
            r.left_center() + vec2(39., 0.),
            match_icon(&rule.kind),
            18.,
            mix(s.dim, s.hot, hot(&edit)),
        );
    }
    let (to, icon) = direction(&rule.action);
    let right = if compact { 0. } else { 155. };
    let title = r.left_center() + vec2(dx, -10.);
    let detail = if compact {
        format!("{}  ·  {}", index + 1, to)
    } else {
        kind_name(&rule.kind).to_owned()
    };
    label_at(
        p,
        title,
        &rule.value,
        bold(15.),
        mix(text, s.hot, hot(&edit)),
        edit_area.width() - dx - right - 5.,
    );
    label_at(
        p,
        title + vec2(0., 21.),
        if shadowed {
            "Перекрыто правилом выше"
        } else {
            &detail
        },
        body(12.5),
        if shadowed { s.bad } else { s.subtle },
        edit_area.width() - dx - right,
    );
    if !compact {
        let dest = edit_area.right_center() - vec2(140., 0.);
        glyph(p, dest, icon, 16., s.dim);
        label_at(p, dest + vec2(16., 0.), to, body(14.), text, 121.);
    }
    let toggle = Rect::from_center_size(edit_area.right_center() + vec2(24., 0.), vec2(48., 40.));
    if s.switch_at(ui, toggle, &mut rule.enabled, &rule.value) {
        result = Some(RowAction::Toggle)
    }
    if !compact {
        for (i, (icon, desc)) in [
            ("arrow-up", "Поднять"),
            ("arrow-down", "Опустить"),
            ("pencil", "Изменить"),
        ]
        .into_iter()
        .enumerate()
        {
            let b = centered(r.right_center() - vec2(145. - i as f32 * 42., 0.), 36., 36.);
            let enabled = match i {
                0 => index > 0,
                1 => index + 1 < len,
                _ => true,
            };
            if enabled && s.small(ui, b, icon, desc, false).clicked() {
                result = Some(match i {
                    0 => RowAction::Move(index, index - 1),
                    1 => RowAction::Move(index, index + 1),
                    _ => RowAction::Edit(index),
                });
            }
        }
    }
    let more = s.small(
        ui,
        centered(r.right_center() - vec2(20., 0.), 40., 40.),
        if compact { "ellipsis" } else { "trash-2" },
        if compact {
            "Действия"
        } else {
            "Удалить"
        },
        false,
    );
    Popup::menu(&more).width(190.).gap(4.).show(|ui| {
        if compact {
            if menu_item(ui, s, "pencil", "Изменить", false) {
                result = Some(RowAction::Edit(index));
            }
            if index > 0 && menu_item(ui, s, "arrow-up", "Поднять", false) {
                result = Some(RowAction::Move(index, index - 1));
            }
            if index + 1 < len && menu_item(ui, s, "arrow-down", "Опустить", false) {
                result = Some(RowAction::Move(index, index + 1));
            }
        }
        if menu_item(ui, s, "trash-2", "Удалить правило", false) {
            result = Some(RowAction::Remove(index));
        }
    });
    result
}

impl App {
    pub fn routes(&mut self, ui: &mut Ui, bypass: bool) {
        let s = self.skin;
        let locked = self.locked();
        s.title(
            ui,
            if bypass {
                "Обход"
            } else {
                "Маршруты"
            },
        );
        if locked {
            s.label(
                ui,
                "Изменения доступны после отключения VPN и завершения проверок.",
            );
        }
        let mut changed = false;
        ui.add_enabled_ui(!locked, |ui| {
            if bypass {
                let p = &mut self.lib.policy;
                let r = block(ui, 44.);
                glyph(ui.painter(), r.left_center()+vec2(12.,0.), "git-branch", 21., s.hot);
                let title = if r.width()<320. {"Весь набор"} else {"Исключения для сервисов"};
                label_at(ui.painter(), r.left_center()+vec2(34.,0.), title, bold(17.), s.text, r.width()-87.);
                let direct = p.mode == Mode::Direct;
                if !direct {
                    changed |= s.switch_at(ui, r, &mut p.bypass_on, "Использовать набор");
                }
                s.label(ui, "При запуске VPN этот набор действует после ваших основных правил, до правил режима.");
                if direct {
                    ui.colored_label(s.bad, "В прямом режиме обход отключён.");
                    if s.action(ui, "route", "К маршрутам", false) {
                        self.go(3);
                    }
                }
            } else {
                changed |= modes(ui, s, &mut self.lib.policy.mode);
            }
            if self.lib.policy.mode != Mode::Direct {
                ui.add_space(16.);
                s.line(ui);
                ui.add_space(4.);
                changed |= self.rule_list(ui, bypass);
            }
        });
        if changed {
            self.save();
            self.info.clear();
        }
        ui.add_space(14.);
        s.line(ui);
        self.route_preview(ui);
    }

    fn rule_list(&mut self, ui: &mut Ui, bypass: bool) -> bool {
        let s = self.skin;
        let p = &mut self.lib.policy;
        let mut seen = HashSet::new();
        if bypass {
            for r in p.rules.iter().filter(|r| r.enabled) {
                seen.insert((r.kind.clone(), r.value.trim().to_lowercase()));
            }
        }
        let geo_ready = p.geo();
        let rules = if bypass { &mut p.bypass } else { &mut p.rules };
        let draft = if bypass {
            &mut self.other_draft
        } else {
            &mut self.draft
        };
        let len = rules.len();
        let editing = self
            .rule_edit
            .filter(|&(scope, i)| scope == bypass && i < len && self.route_form)
            .map(|(_, i)| i);
        let adding = self.route_form && self.rule_edit.is_none();
        let active = adding || editing.is_some();
        let r = block(ui, 44.);
        let button_w = if r.width() < 340. { 42. } else { 129. };
        let title = if adding {
            "Новое правило"
        } else if bypass {
            "Правила обхода"
        } else {
            "Свои правила"
        };
        label_at(
            ui.painter(),
            r.left_center(),
            title,
            bold(20.),
            s.text,
            if active {
                r.width()
            } else {
                r.width() - button_w - 6.
            },
        );
        if !active {
            let button = centered(r.right_center() - vec2(button_w / 2., 0.), button_w, 40.);
            let res = if button_w > 50. {
                s.button_at(ui, button, "plus", "Добавить", true)
            } else {
                s.small(ui, button, "plus", "Добавить правило", true)
            };
            if res.clicked() {
                *draft = Rule::default();
                self.rule_edit = None;
                self.route_form = true;
            }
        }
        if len == 0 && !active {
            if bypass {
                s.label(ui, "Выберите домен для первого правила или добавьте свой. Поддомены тоже попадут в правило.");
                ui.horizontal_wrapped(|ui| {
                    for site in ["telegram.org", "discord.com", "youtube.com"] {
                        if s.action(ui, "plus", site, false) {
                            *draft = Rule {
                                value: site.into(),
                                ..Rule::default()
                            };
                            self.rule_edit = None;
                            self.route_form = true;
                        }
                    }
                });
            } else {
                s.label(ui, "Укажите сайт или сеть и выберите маршрут. Первое совпавшее правило имеет приоритет.");
            }
        }
        let mut operation = None;
        let mut outcome = Edit::Keep;
        if adding {
            outcome = editor(ui, s, draft, false);
        }
        if bypass
            && !geo_ready
            && (active && draft.kind.starts_with("GEO")
                || rules.iter().any(|r| r.enabled && r.kind.starts_with("GEO")))
        {
            s.label(
                ui,
                "Для GeoIP и GeoSite выберите Smart или добавьте правило Geo в основные маршруты.",
            );
        }
        for (i, rule) in rules.iter_mut().enumerate() {
            let shadowed =
                rule.enabled && !seen.insert((rule.kind.clone(), rule.value.trim().to_lowercase()));
            ui.push_id(("rule", bypass, i), |ui| {
                if editing == Some(i) {
                    s.label(ui, format!("Редактирование правила №{}", i + 1));
                    outcome = editor(ui, s, draft, true);
                } else {
                    ui.add_enabled_ui(!active, |ui| {
                        if let Some(op) = rule_row(ui, s, i, len, rule, shadowed) {
                            operation = Some(op)
                        }
                    });
                }
            });
        }
        if !matches!(outcome, Edit::Keep) {
            self.rule_edit = None;
            self.route_form = false;
            let mut rule = std::mem::take(draft);
            if matches!(outcome, Edit::Commit) {
                rule.value = rule.value.trim().to_owned();
                if let Some(i) = editing {
                    rules[i] = rule
                } else {
                    rules.push(rule)
                }
                return true;
            }
        }
        match operation {
            Some(RowAction::Edit(i)) => {
                self.rule_edit = Some((bypass, i));
                self.route_form = true;
                *draft = rules[i].clone();
                false
            }
            Some(RowAction::Remove(i)) => {
                rules.remove(i);
                true
            }
            Some(RowAction::Move(a, b)) => {
                rules.swap(a, b);
                true
            }
            Some(RowAction::Toggle) => true,
            None => false,
        }
    }

    fn route_preview(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let r = block(ui, 51.);
        let res = click(ui, r);
        if res.clicked() {
            self.advanced_route = !self.advanced_route
        }
        let p = ui.painter();
        glyph(p, r.left_center() + vec2(10., 0.), "route", 20., s.hot);
        label_at(
            p,
            r.left_center() + vec2(33., 0.),
            "Проверить маршрут",
            bold(17.),
            mix(s.text, s.hot, hot(&res)),
            r.width() - 78.,
        );
        glyph(
            p,
            r.right_center() - vec2(14., 0.),
            if self.advanced_route {
                "chevron-up"
            } else {
                "chevron-down"
            },
            18.,
            s.dim,
        );
        if !self.advanced_route {
            return;
        }
        if self.lib.current().is_none() {
            s.label(ui, "Для расчёта нужен профиль сервера.");
            if s.action(ui, "plus", "Добавить сервер", false) {
                self.go(7)
            }
            return;
        }
        s.label(
            ui,
            "Локальный расчёт без DNS-запроса. Для Smart нужны базы из раздела «Диагностика».",
        );
        let mut query = false;
        let mut modified = false;
        let compact = ui.available_width() < 640.;
        ui.add_enabled_ui(!self.busy, |ui| {
            let fields = |ui: &mut Ui, input: &mut String, icon: &str, hint: &str| {
                let response = s.field(ui, icon, input, hint, false);
                (
                    response.changed(),
                    response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)),
                )
            };
            if !compact && capabilities().process {
                ui.columns(2, |cols| {
                    let (a, b) = fields(&mut cols[0], &mut self.host, "globe", "Домен или IP");
                    let (c, d) = fields(&mut cols[1], &mut self.process, "laptop", "Имя процесса");
                    modified = a || c;
                    query = b || d;
                });
            } else {
                (modified, query) = fields(ui, &mut self.host, "globe", "Домен или IP");
                if capabilities().process {
                    let (a, b) = fields(ui, &mut self.process, "laptop", "Имя процесса");
                    modified |= a;
                    query |= b;
                }
            }
            ui.horizontal_wrapped(|ui| {
                modified |= ui
                    .add(
                        DragValue::new(&mut self.port)
                            .range(1..=65535)
                            .prefix("Порт "),
                    )
                    .changed();
                for (udp, t) in [(false, "TCP"), (true, "UDP")] {
                    if s.pill(ui, t, self.udp == udp) {
                        modified |= self.udp != udp;
                        self.udp = udp;
                    }
                }
                query |= s.action(ui, "search", "Рассчитать", false);
            });
        });
        if modified {
            self.info.clear();
        }
        if self.busy {
            ui.spinner();
        }
        if query
            && !self.busy
            && let Ok(mut req) = Request::from_library(&self.lib)
        {
            let (h, process, port, udp) = (
                self.host.trim().to_string(),
                self.process.trim().to_string(),
                self.port,
                self.udp,
            );
            self.busy = true;
            self.info.clear();
            self.worker(move |e| {
                let data = (|| {
                    let view = req.prepare(&storage::dir()?, false)?;
                    explain(&view, &h, &process, port, udp)
                })();
                e.send(Msg::Info(data));
            });
        }
        for (i, line) in self.info.iter().enumerate() {
            if i == 1 {
                s.label(ui, "Ниже по приоритету");
            }
            ui.label(
                RichText::new(line)
                    .color(if i == 0 { s.hot } else { s.dim })
                    .font(if i == 0 { bold(15.) } else { body(14.) }),
            );
        }
    }
}
