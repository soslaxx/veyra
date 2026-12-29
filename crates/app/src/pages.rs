use super::routing_ui::menu_item;
use super::*;

impl App {
    pub(super) fn confirm_delete(&mut self, ctx: &Context) {
        let Some(id) = self.delete_id.clone() else {
            return;
        };
        let Some((source, node)) = self.lib.servers().find(|(_, n)| n.id == id) else {
            self.delete_id = None;
            return;
        };
        let name = clean(self.lib.name(node));
        let hint = if source.nodes.len() == 1 {
            if source.meta.url.is_empty() {
                "Конфигурация будет удалена из Veyra. Файл на устройстве сохранится."
            } else {
                "Это последний сервер. Подписка также будет удалена из Veyra."
            }
        } else if source.meta.url.is_empty() {
            "Остальные серверы останутся в списке. Исходный файл не изменится."
        } else {
            "При обновлении подписки этот сервер останется исключённым. Повторный импорт вернёт его."
        };
        let mut agreed = false;
        let s = self.skin;
        let result = Modal::new(Id::new("remove-server")).show(ctx, |ui| {
            ui.set_width((ctx.content_rect().width() - 72.).clamp(185., 340.));
            s.heading(ui, "Удалить профиль?");
            ui.add_space(8.);
            ui.label(RichText::new(name).color(s.hot).font(bold(16.)));
            s.label(ui, hint);
            ui.add_space(14.);
            ui.horizontal_wrapped(|ui| {
                if s.action(ui, "", "Отмена", false) {
                    ui.close();
                }
                if !self.locked()
                    && !self.read_only
                    && (Skin { hot: s.bad, ..s }).action(ui, "trash-2", "Удалить", true)
                {
                    agreed = true;
                }
            });
        });
        if agreed {
            self.delete_id = None;
            match self.lib.delete_server(&id) {
                Ok(()) => {
                    self.clear_failure();
                    if !self.lib.sources.iter().any(|s| s.meta.id == self.group) {
                        self.group.clear();
                    }
                    self.filter.clear();
                    self.save();
                    self.go(1);
                    self.notify("Профиль удалён");
                }
                Err(e) => self.problem = e,
            }
        } else if result.should_close() {
            self.delete_id = None;
        }
    }
    fn library_bar(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let header = block(ui, 50.);
        label_at(
            ui.painter(),
            header.left_center(),
            "Серверы",
            bold(28.),
            s.text,
            header.width() - 136.,
        );
        if !self.locked() {
            let add = centered(header.right_center() - vec2(21., 0.), 42., 42.);
            if s.button_at(ui, add, "plus", "", true).clicked() {
                self.go(7)
            }
        }
        if self.lib.sources.is_empty() {
            return;
        }
        let layout = centered(header.right_center() - vec2(70., 0.), 40., 40.);
        let toggle = click(ui, layout);
        layout_icon(ui.painter(), layout.center(), s, self.lib.grid);
        if toggle.on_hover_text("Сетка или список").clicked() {
            self.lib.grid = !self.lib.grid;
            self.save()
        }
        let source = s.small(
            ui,
            centered(header.right_center() - vec2(115., 0.), 42., 42.),
            "ellipsis",
            "Управление источниками",
            false,
        );
        if !self.lib.sources.is_empty() {
            Popup::menu(&source)
                .close_behavior(PopupCloseBehavior::CloseOnClickOutside)
                .width((header.width() - 24.).min(352.))
                .show(|ui| {
                    ScrollArea::vertical()
                        .max_height((ui.ctx().content_rect().height() * 0.55).min(460.))
                        .show(ui, |ui| {
                            ui.set_width(ui.available_width());
                            self.source_menu(ui);
                        });
                });
        }
        ui.add_space(10.);

        let s = self.skin;
        ScrollArea::horizontal()
            .id_salt(("sources", self.page))
            .auto_shrink([false, true])
            .show(ui, |ui| {
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 6.;
                    if s.pill(ui, "Все", self.group.is_empty()) {
                        self.group.clear();
                        self.remove = None
                    }
                    for (i, src) in self.lib.sources.iter().enumerate() {
                        let name = if src.meta.title.is_none() && src.nodes.len() == 1 {
                            self.lib.name(&src.nodes[0])
                        } else {
                            src.title()
                        };
                        let name = clean(name);
                        let name =
                            if name.is_empty() || name == "Подписка" || name == "Локальный импорт"
                            {
                                format!("{} {}", name, i + 1)
                            } else {
                                name
                            };
                        let name = if name.chars().count() > 23 {
                            format!("{}…", name.chars().take(22).collect::<String>())
                        } else {
                            name
                        };
                        if s.pill(
                            ui,
                            &format!("{}  ·  {}", name, src.nodes.len()),
                            self.group == src.meta.id,
                        ) {
                            self.group = src.meta.id.clone();
                            self.remove = None;
                            self.filter.clear();
                            self.favs = false;
                        }
                    }
                });
            });
        ui.add_space(10.);
    }
    fn empty(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let compact = ui.ctx().content_rect().height() < 520.;
        let (title, hint, button) = (
            "Нет серверов",
            "Добавьте подписку, ссылку или файл.",
            "Добавить сервер",
        );
        let h = (ui.ctx().content_rect().height()
            - ui.cursor().min.y
            - if ui.ctx().content_rect().width() < 896. {
                65.
            } else {
                0.
            })
        .max(0.);
        ui.add_space(((h - 262.) * 0.32).clamp(0., 164.));
        if !compact {
            let r = block(ui, 116.);
            orbit(ui.painter(), r.center(), s);
        }
        let r = block(ui, 32.);
        mid(
            ui.painter(),
            r.center(),
            title,
            bold(24.),
            s.text,
            r.width(),
        );
        ui.vertical_centered(|ui| {
            s.label(ui, hint);
        });
        ui.add_space(8.);
        let r = block(ui, 44.);
        if s.button_at(
            ui,
            centered(r.center(), r.width().min(214.), 44.),
            "plus",
            button,
            true,
        )
        .clicked()
        {
            self.go(7)
        }
    }
    pub fn servers(&mut self, ui: &mut Ui) {
        self.library_bar(ui);
        if self.lib.sources.is_empty() {
            self.empty(ui);
            return;
        }
        let s = self.skin;
        let locked = self.locked();
        let w = ui.available_width();
        let narrow = w < 600.;
        let mut area = ui.available_rect_before_wrap();
        area.max.y = area.top() + 48.;
        let tools = 2;
        area.max.x -= tools as f32 * 46.;
        let res = ui
            .scope_builder(UiBuilder::new().max_rect(area), |ui| {
                s.field(
                    ui,
                    "search",
                    &mut self.filter,
                    if narrow {
                        "Поиск"
                    } else {
                        "Поиск по названию, адресу или протоколу"
                    },
                    false,
                )
            })
            .inner;
        if std::mem::take(&mut self.focus_search) {
            res.request_focus()
        }
        let tool = |i: f32| centered(area.right_center() + vec2(26. + i * 46., 0.), 40., 40.);
        if s.small(ui, tool(0.), "star", "Только избранное", self.favs)
            .clicked()
        {
            self.favs = !self.favs
        }
        if s.small(
            ui,
            tool(1.),
            "arrow-down-up",
            "Сначала с наименьшей задержкой",
            self.fast,
        )
        .clicked()
        {
            self.fast = !self.fast
        }
        let mut open = None;
        let mut rename = None;
        if let Some((id, name)) = &mut self.edit {
            s.label(ui, "Название сервера");
            let res = s.field(ui, "pencil", name, "Оставьте пустым для сброса", false);
            let (id, alias) = (id.clone(), name.clone());
            ui.horizontal_wrapped(|ui| {
                if s.action(ui, "check", "Сохранить", true)
                    || res.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter))
                {
                    rename = Some((id, alias))
                }
                if s.action(ui, "", "Отмена", false) {
                    self.edit = None
                }
            });
        }
        let q = self.filter.trim().to_lowercase();
        let mut list = self
            .lib
            .servers()
            .filter(|(src, v)| {
                (self.group.is_empty() || self.group == src.meta.id)
                    && (!self.favs || self.lib.notes.get(&v.id).is_some_and(|n| n.favorite))
                    && (q.is_empty()
                        || self.lib.name(v).to_lowercase().contains(&q)
                        || map_route::country(map_route::code_for(v, self.lib.notes.get(&v.id)))
                            .is_some_and(|c| c.0.to_lowercase().contains(&q))
                        || v.kind.to_lowercase().contains(&q)
                        || v.endpoint.to_lowercase().contains(&q))
            })
            .collect::<Vec<_>>();
        let delay = |n: &Server| {
            self.lib
                .notes
                .get(&n.id)
                .filter(|a| n.supported && !a.failed)
                .and_then(Note::median)
        };
        if self.fast {
            list.sort_by_cached_key(|(_, n)| delay(n).unwrap_or(u32::MAX))
        }
        let mut pick = None;
        let mut fav = None;
        let mut check = None;
        let count = list.iter().filter(|(_, n)| n.supported).count();
        let best = list
            .iter()
            .filter_map(|(_, n)| Some((n, delay(n)?)))
            .min_by_key(|(_, ms)| *ms);
        if list.is_empty() {
            ui.add_space(22.);
            s.heading(ui, "Нет совпадений");
            if s.action(ui, "x", "Сбросить фильтры", false) {
                self.favs = false;
                self.filter.clear();
                self.group.clear();
            }
        } else {
            ui.horizontal_wrapped(|ui| {
                if self.checking {
                    ui.spinner();
                    s.label(ui, "Проверяем задержку");
                    if s.action(ui, "x", "Отменить", false) {
                        self.cancel.store(true, Ordering::Release)
                    }
                } else if !locked {
                    if count > 0 && s.action(ui, "radar", &format!("Проверить · {count}"), false)
                    {
                        check = Some(
                            list.iter()
                                .filter(|(_, n)| n.supported)
                                .map(|(_, n)| n.id.clone())
                                .collect(),
                        )
                    }
                    if let Some((best, _)) = best
                        && s.action(
                            ui,
                            "zap",
                            if narrow {
                                "Лучший"
                            } else {
                                "Выбрать лучший"
                            },
                            false,
                        )
                    {
                        pick = Some(best.id.clone())
                    }
                    if count > 0 && !narrow {
                        ui.add_space(6.);
                        ui.label(
                            RichText::new("HTTPS 204  ·  cp.cloudflare.com  ·  5 мин")
                                .font(body(13.))
                                .color(s.subtle),
                        );
                    }
                } else {
                    s.label(
                        ui,
                        if self.session.phase.live() {
                            "Отключите VPN для смены сервера."
                        } else {
                            "Обновляем список…"
                        },
                    )
                }
            });
        }
        ui.add_space(8.);
        let columns = if self.lib.grid {
            ((w + 8.) / 161.).floor().clamp(1., 4.) as usize
        } else {
            1
        };
        let height = if self.lib.compact { 50. } else { 63. };
        let scroll_id = (
            "server_list",
            &self.filter,
            self.favs,
            self.fast,
            &self.group,
            columns,
        );
        ScrollArea::vertical()
            .id_salt(scroll_id)
            .auto_shrink([false, false])
            .show_rows(ui, height, list.len().div_ceil(columns), |ui, range| {
                for line in range {
                    let band = block(ui, height);
                    let width = (band.width() + 7.) / columns as f32 - 7.;
                    for col in 0..columns {
                        let i = line * columns + col;
                        let Some(&(source, node)) = list.get(i) else {
                            break;
                        };
                        let r = Rect::from_min_size(
                            band.min + vec2(col as f32 * (width + 7.), 0.),
                            vec2(width, height),
                        );
                        let selected = node.id == self.lib.selected;
                        let note = self.lib.notes.get(&node.id);
                        let active = note.is_some_and(|n| n.favorite);
                        let name = self.lib.name(node);
                        let dense = width < 285.;
                        let more_w = if dense { 30. } else { 42. };
                        let star_w = if dense { 0. } else { 40. };
                        let main = Rect::from_min_max(r.min, r.max - vec2(more_w + star_w, 0.));
                        let res = ui.interact(
                            main,
                            ui.id().with(("server", &node.id)),
                            if locked || !node.supported {
                                Sense::hover()
                            } else {
                                Sense::click()
                            },
                        );
                        let p = ui.painter();
                        let h = hot(&res);
                        p.rect_filled(
                            r,
                            17,
                            if selected {
                                mix(s.rail, s.hot, 0.19 + 0.07 * h)
                            } else {
                                mix(s.rail, s.card, h)
                            },
                        );
                        let x = if dense { 26. } else { 34. };
                        let c = r.left_center() + vec2(x, 0.);
                        map_route::draw_flag(
                            p,
                            c,
                            if dense { 34. } else { 40. },
                            map_route::code_for(node, note),
                            s.dim,
                        );
                        if selected || (dense && active) {
                            let dot = c + vec2(13., 10.);
                            p.circle_filled(dot, 8., s.hot);
                            glyph(p, dot, if selected { "check" } else { "star" }, 12., s.bg)
                        }
                        let start = c + vec2(x, 0.);
                        let limit = main.right() - start.x;
                        let failed = note
                            .is_some_and(|n| n.failed && now().saturating_sub(n.measured) <= 300);
                        let latency = if self.pending.contains(&node.id) {
                            "…".into()
                        } else if !node.supported {
                            "Недоступен".into()
                        } else if failed {
                            "Нет ответа".into()
                        } else {
                            note.and_then(Note::median)
                                .map(|ms| format!("{ms} мс"))
                                .unwrap_or_default()
                        };
                        let dw = if latency.is_empty() {
                            0.
                        } else {
                            text_size(p, &latency, body(12.)) + 5.
                        };
                        let meta = if width > 530. && self.lib.show_names {
                            format!(
                                "{}  ·  {}  ·  {}",
                                node.kind,
                                node.endpoint,
                                clean(source.title())
                            )
                        } else {
                            node.kind.clone()
                        };
                        label_at(
                            p,
                            start - vec2(0., 10.),
                            &clean(name),
                            bold(if dense { 13. } else { 15. }),
                            if selected { s.hot } else { s.text },
                            limit,
                        );
                        label_at(
                            p,
                            start + vec2(0., 10.),
                            &meta,
                            body(12.),
                            s.dim,
                            limit - dw,
                        );
                        write_at(
                            p,
                            main.right_center() + vec2(0., 10.),
                            Align2::RIGHT_CENTER,
                            &latency,
                            body(12.),
                            if failed { s.bad } else { s.hot },
                            limit,
                        );
                        if res.clicked() && !locked && node.supported {
                            pick = Some(node.id.clone())
                        }
                        if res.secondary_clicked() || res.long_touched() {
                            open = Some((source.clone(), node.clone()))
                        }
                        res.on_hover_text(name)
                            .on_hover_cursor(CursorIcon::PointingHand);
                        if !dense
                            && s.small(
                                ui,
                                centered(r.right_center() - vec2(more_w + 20., 0.), 38., 40.),
                                "star",
                                "Избранное",
                                active,
                            )
                            .clicked()
                        {
                            fav = Some(node.id.clone())
                        }
                        let more = s.small(
                            ui,
                            centered(
                                r.right_center() - vec2(more_w / 2., 0.),
                                more_w,
                                height - 6.,
                            ),
                            "ellipsis",
                            "Действия",
                            false,
                        );
                        Popup::menu(&more).width(230.).show(|ui| {
                            if menu_item(
                                ui,
                                s,
                                "star",
                                if active {
                                    "Из избранного"
                                } else {
                                    "В избранное"
                                },
                                false,
                            ) {
                                fav = Some(node.id.clone())
                            }
                            if menu_item(ui, s, "settings-2", "Параметры и экспорт", false)
                            {
                                open = Some((source.clone(), node.clone()))
                            }
                            if !locked
                                && node.supported
                                && menu_item(ui, s, "radar", "Проверить", false)
                            {
                                check = Some([node.id.clone()].into())
                            }
                            if !locked
                                && !self.read_only
                                && menu_item(
                                    ui,
                                    s,
                                    "trash-2",
                                    if source.nodes.len() == 1 && source.meta.url.is_empty() {
                                        "Удалить конфиг"
                                    } else {
                                        "Удалить сервер"
                                    },
                                    false,
                                )
                            {
                                self.delete_id = Some(node.id.clone());
                            }
                            if self.lib.show_names
                                && menu_item(ui, s, "pencil", "Переименовать", false)
                            {
                                self.edit = Some((node.id.clone(), name.to_owned()))
                            }
                        });
                    }
                }
            });
        drop(list);
        if let Some((src, n)) = open {
            self.open_profile(src, n);
            return;
        }
        if let Some((id, text)) = rename {
            self.lib.notes.entry(id).or_default().alias = text.trim().to_owned();
            self.edit = None;
            self.save()
        }
        if let Some(id) = pick {
            self.clear_failure();
            self.lib.selected = id;
            self.save();
            self.go(0)
        }
        if let Some(id) = fav {
            let n = self.lib.notes.entry(id).or_default();
            n.favorite = !n.favorite;
            self.save()
        }
        if let Some(ids) = check {
            self.measure(ids)
        }
    }
    fn source_menu(&mut self, ui: &mut Ui) {
        let s = self.skin;

        let mut refresh = None;
        let mut delete = None;
        let mut select = None;
        let locked = self.locked();
        let time = now();
        for src in &self.lib.sources {
            let m = &src.meta;
            if !self.group.is_empty() && self.group != m.id {
                continue;
            }
            let r = block(ui, 54.);
            let c = r.left_center() + vec2(12., 0.);
            glyph(
                ui.painter(),
                c,
                if m.url.is_empty() {
                    "file-text"
                } else {
                    "cloud"
                },
                23.,
                s.hot,
            );
            let title = c + vec2(25., -12.);
            label_at(
                ui.painter(),
                title,
                &clean(src.title()),
                bold(18.),
                s.text,
                r.width() - 86.,
            );
            let dt = time.saturating_sub(m.updated) / 60;
            let ago = match dt {
                0 => "только что".into(),
                1..60 => format!("{dt} мин назад"),
                60..1440 => format!("{} ч назад", dt / 60),
                _ => format!("{} дн. назад", dt / 1440),
            };
            label_at(
                ui.painter(),
                title + vec2(0., 24.),
                &format!("Серверов {}   ·   {}", src.nodes.len(), ago),
                body(13.),
                s.dim,
                r.width() - 79.,
            );
            if !locked
                && s.small(
                    ui,
                    centered(r.right_center() - vec2(19., 0.), 37., 37.),
                    "trash-2",
                    "Удалить источник",
                    false,
                )
                .clicked()
            {
                self.remove = Some(m.id.clone())
            }
            if m.total > 0 {
                let used = m.upload.saturating_add(m.download);
                let fraction = (used as f32 / m.total as f32).min(1.);
                let track = block(ui, 5.);
                ui.painter().rect_filled(track, 3, s.card);
                ui.painter().rect_filled(
                    Rect::from_min_size(track.min, vec2(track.width() * fraction, 5.)),
                    3,
                    if fraction >= 1. { s.bad } else { s.hot },
                );
                s.label(
                    ui,
                    format!(
                        "{} из {}  ·  осталось {}",
                        bytes(used),
                        bytes(m.total),
                        bytes(m.total.saturating_sub(used))
                    ),
                );
            }
            if m.expire > 0 {
                if m.expire <= time {
                    ui.colored_label(s.bad, "Срок истёк");
                } else {
                    s.label(
                        ui,
                        format!(
                            "Дней до окончания подписки  ·  {}",
                            (m.expire - time).div_ceil(86400)
                        ),
                    )
                }
            }
            if let Some(msg) = &m.announce {
                s.label(ui, msg.chars().take(512).collect::<String>());
            }
            if !m.extra.is_empty() {
                s.label(
                    ui,
                    "Провайдер предложил новый адрес. Он не применён автоматически.",
                );
            }
            if !locked && self.remove.as_ref() == Some(&m.id) {
                ui.colored_label(s.bad, "Удалить источник и все его серверы?");
                ui.horizontal_wrapped(|ui| {
                    if s.action(ui, "trash-2", "Удалить", false) {
                        delete = Some(m.id.clone())
                    }
                    if s.action(ui, "", "Отмена", false) {
                        self.remove = None
                    }
                });
            } else {
                ui.horizontal_wrapped(|ui| {
                    if s.action(ui, "server", "Серверы", false) {
                        select = Some(m.id.clone())
                    }
                    if !locked && !m.url.is_empty() && s.action(ui, "refresh-cw", "Обновить", false)
                    {
                        refresh = Some(src.clone())
                    }
                });
            }
            ui.add_space(6.);
            s.line(ui);
            ui.add_space(6.);
        }
        if let Some(id) = select {
            self.group = id;
            self.favs = false;
            self.filter.clear();
            ui.close();
        }
        if let Some(src) = refresh {
            self.import(Some(src));
            ui.close()
        }
        if let Some(id) = delete {
            self.lib.sources.retain(|a| a.meta.id != id);
            self.group.clear();
            self.remove = None;
            self.lib.reconcile();
            self.save();
            self.notify("Источник удалён");
            ui.close()
        }
        if self.busy {
            ui.spinner();
        }
    }
}
fn orbit(p: &Painter, c: Pos2, s: Skin) {
    let globe = field::land();
    for i in -13..=13 {
        for j in -13..=13 {
            let x = i as f32 / 13.;
            let y = j as f32 / 13.;
            let z2 = 1. - x * x - y * y;
            if z2 <= 0. {
                continue;
            }
            let lon = x.atan2(z2.sqrt()) + 0.445;
            let lat = (y.asin() - 0.35).max(-1.57);
            let idx = ((lat / std::f32::consts::PI + 0.5) * 2048.) as usize * 4096
                + ((lon / std::f32::consts::TAU + 0.5) * 4096.) as usize;
            let land = globe[idx] != 0;
            p.circle_filled(
                c + vec2(x, y) * 43.,
                if land { 1.16 } else { 0.65 },
                s.hot.gamma_multiply(if land { 0.76 } else { 0.21 }),
            );
        }
    }
    p.circle_stroke(c, 44., Stroke::new(1.0_f32, s.hot.gamma_multiply(0.38)));
    let point = |i: f32| {
        let t = i * std::f32::consts::TAU / 120.;
        c + vec2(78. * t.cos(), 18. * t.sin() - 21. * t.cos())
    };
    for i in 0..120 {
        let pos = point(i as f32);
        if i < 60 || (pos - c).length() > 44. {
            p.line_segment(
                [pos, point((i + 1) as f32)],
                Stroke::new(
                    1.1_f32,
                    s.hot.gamma_multiply(if i < 60 { 0.85 } else { 0.27 }),
                ),
            );
        }
    }
    let pos = point(44.);
    p.circle(pos, 15., s.hot, Stroke::new(3.0_f32, s.bg));
    glyph(p, pos, "server", 16., s.bg);
    p.circle_filled(point(115.), 3.8, s.hot);
}

pub(super) fn clean(name: &str) -> String {
    let s=name.chars().filter(|c|!matches!(*c,'\u{1f000}'..='\u{1ffff}'|'\u{200d}'|'\u{fe0f}'|'\u{2600}'..='\u{27ff}')).collect::<String>();
    s.trim().to_owned()
}

fn layout_icon(p: &Painter, c: Pos2, s: Skin, grid: bool) {
    if grid {
        glyph(p, c, "menu", 21., s.dim)
    } else {
        for x in [-5., 5.] {
            for y in [-5., 5.] {
                p.rect_filled(centered(c + vec2(x, y), 8., 8.), 2, s.dim);
            }
        }
    }
}
