use super::import_ui::info_line;
use super::*;
impl App {
    fn statistics_bar(&mut self, ui: &mut Ui) {
        let s = self.skin;
        s.title(ui, "Статистика");
        ui.horizontal_wrapped(|ui| {
            for (n, title) in [(5, "Сессия"), (8, "Диагностика")] {
                if s.pill(ui, title, self.page == n) {
                    self.go(n)
                }
            }
        });
        ui.add_space(12.);
    }
    pub fn stats(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let t = self.session.traffic;
        self.statistics_bar(ui);
        let narrow = ui.available_width() < 480.;
        let upcolor = if s.light {
            color(0xb03767)
        } else {
            color(0xff9fbd)
        };
        if let Some((_, node)) = self.lib.current() {
            let code = self
                .session
                .exit
                .as_deref()
                .filter(|_| self.session.tunnel)
                .unwrap_or_else(|| map_route::code_for(node, self.lib.notes.get(&node.id)));
            let r = block(ui, 46.);
            ui.painter().rect_filled(r, 16, s.rail);
            map_route::draw_flag(
                ui.painter(),
                r.left_center() + vec2(27., 0.),
                29.,
                code,
                s.hot,
            );
            label_at(
                ui.painter(),
                r.left_center() + vec2(53., 0.),
                &pages::clean(self.lib.name(node)),
                bold(15.),
                s.text,
                r.width() - 139.,
            );
            write_at(
                ui.painter(),
                r.right_center() - vec2(15., 0.),
                Align2::RIGHT_CENTER,
                &node.kind,
                body(13.),
                s.dim,
                75.,
            );
            ui.add_space(12.);
        }
        let r = block(ui, 65.);
        let last = self.samples.back().filter(|_| self.session.tunnel);
        for (i, (icon, label, tint)) in [
            ("arrow-down", "Загрузка", s.hot),
            ("arrow-up", "Отдача", upcolor),
        ]
        .into_iter()
        .enumerate()
        {
            let a = r.left_top() + vec2(i as f32 * r.width() * 0.5 + 1., 12.);
            let val = last
                .map(|(a, b)| format!("{}/с", bytes(if i == 0 { *a } else { *b })))
                .unwrap_or_else(|| "—".into());
            glyph(ui.painter(), a + vec2(8., 0.), icon, 17., tint);
            label_at(
                ui.painter(),
                a + vec2(23., 0.),
                label,
                bold(14.),
                tint,
                r.width() / 2. - 23.,
            );
            label_at(
                ui.painter(),
                a + vec2(0., 31.),
                &val,
                bold(if narrow { 21. } else { 27. }),
                s.text,
                r.width() / 2. - 6.,
            );
        }
        let r = block(ui, if narrow { 140. } else { 180. });
        let p = ui.painter();
        for i in 0..5 {
            let y = r.top() + i as f32 * r.height() / 4.;
            p.hline(r.x_range(), y, Stroke::new(1.0_f32, s.line));
        }
        if self.samples.len() < 2 {
            let title = if self.session.tunnel {
                "Ждём первых измерений"
            } else {
                "Пока нет измерений"
            };
            let plate = centered(r.center(), r.width().min(246.), 40.);
            p.rect_filled(plate, 16, s.bg);
            glyph(
                p,
                plate.left_center() + vec2(24., 0.),
                "activity",
                20.,
                s.subtle,
            );
            mid(
                p,
                plate.center() + vec2(14., 0.),
                title,
                body(14.),
                s.dim,
                plate.width() - 33.,
            );
        } else {
            let peak = self
                .samples
                .iter()
                .map(|(a, b)| (*a).max(*b))
                .max()
                .unwrap_or(1)
                .max(1);
            for down in [false, true] {
                let points: Vec<_> = self
                    .samples
                    .iter()
                    .enumerate()
                    .map(|(i, (a, b))| {
                        pos2(
                            r.left() + i as f32 * r.width() / (self.samples.len() - 1) as f32,
                            r.bottom()
                                - (r.height() - 8.) * (if down { *a } else { *b }) as f32
                                    / peak as f32,
                        )
                    })
                    .collect();
                let tint = if down { s.hot } else { upcolor };
                let mut area = Mesh::default();
                for (i, pt) in points.iter().enumerate() {
                    let k = i as u32 * 2;
                    area.colored_vertex(*pt, tint.gamma_multiply(0.23));
                    area.colored_vertex(pos2(pt.x, r.bottom()), Color32::TRANSPARENT);
                    if k > 0 {
                        area.add_triangle(k - 2, k - 1, k);
                        area.add_triangle(k, k - 1, k + 1);
                    }
                }
                p.add(Shape::mesh(area));
                p.add(Shape::line(points, Stroke::new(2.0_f32, tint)));
            }
        }
        ui.label(
            RichText::new(if self.samples.is_empty() {
                "График появится после начала сессии."
            } else if !self.session.tunnel {
                "Последняя сессия завершена."
            } else {
                "До 90 последних измерений."
            })
            .font(body(13.))
            .color(s.dim),
        );
        ui.add_space(11.);
        for (i, (title, down, up)) in [
            ("Всего", t.down, t.up),
            ("Через VPN", t.vpn_down, t.vpn_up),
            ("Напрямую", t.direct_down, t.direct_up),
        ]
        .into_iter()
        .enumerate()
        {
            s.line(ui);
            let r = block(ui, 32.);
            let p = ui.painter();
            let f = if narrow { 13. } else { 15. };
            label_at(p, r.left_center(), title, bold(f), s.text, r.width() * 0.36);
            for (j, val) in [down, up].into_iter().enumerate() {
                let x = r.right() - r.width() * 0.33 * (1 - j) as f32;
                let b = if self.started.is_none() {
                    "—".to_string()
                } else {
                    bytes(val)
                };
                let wid = text_size(p, &b, body(f)).min(r.width() * 0.31 - 18.);
                write_at(
                    p,
                    pos2(x, r.center().y),
                    Align2::RIGHT_CENTER,
                    &b,
                    body(f),
                    s.text,
                    wid + 2.,
                );
                glyph(
                    p,
                    pos2(x - wid - 12., r.center().y),
                    if j == 0 { "arrow-down" } else { "arrow-up" },
                    14.,
                    if j == 0 { s.hot } else { upcolor },
                );
            }
            if i == 2 {
                s.line(ui);
            }
        }
        if self.session.tunnel {
            s.label(ui, format!("Активно TCP {}    UDP {}", t.tcp, t.udp));
        }
    }
    pub fn diagnostics(&mut self, ui: &mut Ui) {
        let s = self.skin;
        self.statistics_bar(ui);
        s.section(ui, self.session.phase.name());
        for (ico, label, detail) in [
            (
                "layers",
                "Интерфейс",
                if self.lib.policy.capture.tun() {
                    capabilities().tun.to_string()
                } else {
                    format!("127.0.0.1:{}", self.lib.policy.port)
                },
            ),
            (
                "shield",
                self.lib.policy.capture.name(),
                if self.session.tunnel {
                    "Активен"
                } else {
                    "Нет подтверждения"
                }
                .into(),
            ),
            (
                "arrow-down-up",
                "Обмен через сервер",
                if self.session.phase == Phase::Verified {
                    "Подтверждён"
                } else {
                    "Не подтверждён"
                }
                .into(),
            ),
        ] {
            let w = ui.available_width();
            let stacked = w < 400. || text_size(ui.painter(), &detail, body(14.)) > w * 0.52;
            let r = block(ui, if stacked { 49. } else { 31. });
            let a = r.left_center() - vec2(0., if stacked { 11. } else { 0. });
            glyph(ui.painter(), a + vec2(9., 0.), ico, 17., s.hot);
            label_at(
                ui.painter(),
                a + vec2(29., 0.),
                label,
                bold(14.5),
                s.text,
                w - 30.,
            );
            if stacked {
                label_at(
                    ui.painter(),
                    a + vec2(29., 22.),
                    &detail,
                    body(13.),
                    s.dim,
                    w - 30.,
                )
            } else {
                write_at(
                    ui.painter(),
                    r.right_center(),
                    Align2::RIGHT_CENTER,
                    &detail,
                    body(14.),
                    s.dim,
                    w * 0.54,
                );
            }
        }
        s.line(ui);
        if let Some((_, node)) = self.lib.current() {
            s.section(ui, "Задержка");
            s.label(ui, self.lib.name(node));
            if let Some(n) = self.lib.notes.get(&self.lib.selected) {
                if let Some(ms) = n.median() {
                    s.label(
                        ui,
                        format!(
                            "HTTPS 204   ·   {ms} мс   ·   {} с назад",
                            now().saturating_sub(n.measured)
                        ),
                    );
                } else if n.failed && now().saturating_sub(n.measured) <= 300 {
                    s.label(ui, "Нет ответа")
                } else {
                    s.label(ui, "Свежих измерений нет")
                }
            }
            if !self.locked() {
                info_line(
                    ui,
                    s,
                    "info",
                    &format!("Запрос HTTPS через выбранный сервер до {PROBE} без запуска TUN."),
                );
                if s.action(ui, "radar", "Проверить сервер", false) {
                    self.measure([self.lib.selected.clone()].into())
                }
            }
            s.line(ui);
        }
        s.section(ui, "Базы Smart");
        if self.smart_loading {
            info_line(ui, s, "database", "Готовим GeoIP и GeoSite в фоне…");
        } else if let Some(error) = self.smart_issue.clone() {
            info_line(ui, s, "circle-alert", &error);
            if !self.locked()
                && !self.gallery
                && s.action(ui, "download", "Загрузить заново", false)
            {
                self.clear_failure();
                self.smart_loading = true;
                self.worker(|e| {
                    e.send(Msg::Smart(
                        storage::dir().and_then(|path| geo::Geo::get(&path, true).map(|_| ())),
                    ))
                });
            }
        } else {
            info_line(
                ui,
                s,
                "database",
                if self.gallery {
                    "GeoIP и GeoSite · демонстрационный режим"
                } else {
                    "GeoIP и GeoSite готовы · SHA-256 проверен"
                },
            );
        }
        if self.busy || self.smart_loading {
            ui.spinner();
        }
        for line in &self.info {
            ui.label(line);
        }
        ui.add_space(6.);
        s.line(ui);
        s.section(ui, "События сессии");
        if self.history.is_empty() {
            info_line(ui, s, "history", "Событий пока нет.")
        }
        for h in &self.history {
            info_line(ui, s, "dot", h);
        }
    }
}
