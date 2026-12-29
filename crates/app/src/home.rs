use super::*;
impl App {
    fn trigger(&mut self) {
        if self.session.phase.live() {
            self.disconnect()
        } else if self.locked() {
            self.notify("Дождитесь окончания операции")
        } else if self.lib.current().is_some() {
            self.connect()
        } else {
            self.go(7)
        }
    }
    pub fn home(&mut self, ui: &mut Ui) {
        let s = self.skin;
        let ctx = ui.ctx().clone();
        let state = self.session.phase;
        let has = self.lib.current().is_some();
        let active = state == Phase::Verified;
        let view = ui.available_rect_before_wrap();
        let phone = view.width() < 610.;
        let compact = view.height() < 540.;
        let stacked = view.width() < 355.;
        let foot = if view.height() < 425. || (phone && !self.session.tunnel) {
            0.
        } else if phone {
            61.
        } else {
            69.
        };
        let h = (view.height() - foot).max(204.);
        let tiny = h < 340.;
        let hero = Rect::from_min_size(view.min, vec2(view.width(), h));
        let large = h > 535.;
        let rad = (h * 0.148).clamp(28., 114.).min(view.width() * 0.27);
        let c = pos2(
            hero.center().x,
            hero.top()
                + h * if tiny {
                    0.29
                } else if stacked && compact {
                    0.404
                } else {
                    0.444
                },
        );
        let power = click(ui, centered(c, rad * 2.15, rad * 2.15));
        let hint = if state.live() {
            "Отключить"
        } else if has {
            "Подключиться"
        } else {
            "Добавить подключение"
        };
        power.widget_info(|| WidgetInfo::labeled(WidgetType::Button, true, hint));
        let focus = hot(&power);
        let down = press(&power);
        let t = ctx.input(|i| i.time % (std::f64::consts::TAU / 3.)) as f32;
        if active {
            ctx.request_repaint_after(Duration::from_secs(1));
        }
        let busy = matches!(
            state,
            Phase::Preparing | Phase::Checking | Phase::Stopping | Phase::Retrying
        );
        if busy && !self.lib.reduced && ctx.input(|i| i.focused) {
            ctx.request_repaint_after(Duration::from_millis(if cfg!(target_os = "android") {
                42
            } else {
                16
            }));
        }
        let verified = tween(&ctx, Id::new("connected"), active, 0.60);
        let err = tween(
            &ctx,
            Id::new("error"),
            matches!(state, Phase::Error | Phase::Failing | Phase::Blocked),
            0.5,
        );
        let u = ctx.pointer_hover_pos().unwrap_or(c) - c;
        let earth = (hero.width() * 0.58)
            .clamp(h * 0.77, h * 1.08)
            .min(hero.width() * 1.60);
        let horizon = h * 0.053;
        let camera = self.camera(&ctx, hero, earth, horizon);
        let [a, b, d, e, f, g, i, j, k, l, m, n] = camera.axes;
        field::Field([
            hero.width(),
            h,
            c.y - hero.top(),
            rad,
            horizon,
            focus,
            down,
            verified,
            s.light as u8 as f32,
            self.lib.accent as f32,
            err,
            earth,
            u.x,
            u.y,
            0.,
            0.,
            a,
            b,
            d,
            e,
            f,
            g,
            i,
            j,
            k,
            l,
            m,
            n,
        ])
        .paint(ui, hero);
        if h >= 345. {
            self.route_arc(ui, hero, earth, phone, camera)
        }
        if power.clicked() {
            self.trigger()
        }
        if busy || power.has_focus() {
            let a = if self.lib.reduced { 0. } else { t * 3. };
            let pts = (0..92)
                .map(|i| {
                    c + Vec2::angled(
                        a + (i as f32 / 91.) * if busy { 1.7 } else { std::f32::consts::TAU },
                    ) * (rad + 12.)
                })
                .collect();
            ui.painter()
                .add(Shape::line(pts, Stroke::new(2.0_f32, s.hot)));
        }
        let proxy = !self.lib.policy.capture.tun();
        let title = if self.gallery && self.session.tunnel {
            "Пример маршрута"
        } else {
            match state {
                Phase::Idle if self.authorizing => "Разрешение TUN",
                Phase::Idle if proxy => "Прокси выключен",
                Phase::Tunnel if proxy => "Прокси запущен",
                Phase::Verified if proxy => "Прокси включён",
                Phase::Idle => "VPN отключён",
                Phase::Verified => "VPN подключён",
                Phase::Preparing if self.smart_wait => "Загружаем базы Smart…",
                Phase::Preparing => "Подготовка",
                Phase::Checking => "Подключение",
                Phase::Failing => "Нет ответа",
                Phase::Blocked => "Трафик заблокирован",
                Phase::Error => "Нет подключения",
                _ => state.name(),
            }
        };
        let heading_y = c.y
            + rad
            + if large {
                47.
            } else if tiny {
                32.
            } else if compact {
                42.
            } else {
                49.
            };
        let title_size = (view.width() * 1.60 / title.chars().count() as f32).min(if tiny {
            23.
        } else if phone {
            25.
        } else if large {
            28.
        } else {
            26.
        });
        mid(
            ui.painter(),
            pos2(c.x, heading_y),
            title,
            bold(title_size),
            s.text,
            hero.width() - 25.,
        );
        let first = !has && self.lib.welcome;
        let endpoint = format!(
            "{}   ·   127.0.0.1:{}",
            self.lib.policy.capture.name(),
            self.lib.policy.port
        );
        let detail = match state {
            Phase::Idle if self.authorizing => "Подтвердите запрос Windows",
            Phase::Idle if proxy && has => &endpoint,
            Phase::Tunnel if proxy => &endpoint,
            Phase::Checking if proxy => "Запускаем прокси",
            Phase::Idle if first => "Добавьте подписку или ссылку на сервер",
            Phase::Idle if !has => "Сервер пока не выбран",
            Phase::Idle => "",
            Phase::Verified => "Обмен данными подтверждён",
            Phase::Direct => "Работают только прямые соединения",
            Phase::Checking => "Запускаем TUN",
            Phase::Tunnel if self.gallery => "Демонстрация без подключения",
            Phase::Tunnel => "Ждём ответ через VPN",
            Phase::Retrying => "Пробуем восстановить соединение",
            Phase::Failing => "Проверьте доступность сервера",
            Phase::Error => "Попробовать снова",
            Phase::Blocked => "Kill Switch удерживает блокировку",
            Phase::Preparing if self.smart_wait => "Загружаем базы Smart…",
            Phase::Preparing => "Проверяем правила и разрешения",
            Phase::Stopping => "Восстанавливаем сеть",
        };
        let subtitle_y = heading_y
            + if large {
                37.
            } else if tiny {
                24.
            } else {
                30.
            };
        let sub = if self.session.tunnel && self.started.is_some() && active {
            let sec = self.started.unwrap().elapsed().as_secs();
            format!("{:02}:{:02}:{:02}", sec / 3600, sec / 60 % 60, sec % 60)
        } else {
            detail.to_string()
        };
        let error = state == Phase::Error && !self.problem.is_empty();
        let show_sub =
            error || !sub.is_empty() && !(has && state == Phase::Idle && !self.authorizing);
        let mut bottom = heading_y + title_size * 0.52;
        if error {
            let font = body(if phone { 13. } else { 14. });
            let width = (hero.width() - 40.).min(490.);
            let mut job =
                eframe::egui::text::LayoutJob::simple(self.problem.clone(), font, s.bad, width);
            job.halign = Align::Center;
            job.wrap.max_rows = if tiny {
                1
            } else if phone {
                3
            } else {
                2
            };
            let text = ui.painter().layout_job(job);
            let start = pos2(c.x, bottom + 7.);
            let rect = centered(start + vec2(0., text.size().y * 0.5), width, text.size().y);
            ui.painter().galley(start, text, s.bad);
            if click(ui, rect).on_hover_text(&self.problem).clicked() {
                self.go(8)
            }
            bottom = rect.bottom();
        } else if show_sub {
            mid(
                ui.painter(),
                pos2(c.x, subtitle_y),
                &sub,
                body(if phone { 13. } else { 15. }),
                s.dim,
                hero.width() - 28.,
            );
            bottom = subtitle_y + 9.;
        }
        let height = if tiny { 42. } else { 68. };
        let row_y = bottom
            + height / 2.
            + if tiny {
                12.
            } else if compact {
                18.
            } else {
                26.
            };
        let row_y = if phone && !compact {
            row_y.max(hero.bottom() - height / 2. - 16.)
        } else {
            row_y
        };
        let width = (hero.width() - 26.).min(446.);
        let row = centered(pos2(c.x, row_y), width, height);
        if let Some((_, node)) = self.lib.current() {
            let name = pages::clean(self.lib.name(node));
            let kind = node.kind.clone();
            let mode = self.lib.policy.mode.name();
            let mode_w = (text_size(ui.painter(), mode, bold(14.)) + 50.).min(width * 0.41);
            let (mut a, mut b) = (row, row);
            a.max.x -= mode_w;
            b.min.x = a.right();
            let server = click(ui, a);
            let route = click(ui, b);
            let p = ui.painter();
            let hover = hot(&server);
            let focus = hot(&route);
            p.rect_filled(row, 22, mix(s.rail, s.card, 0.4 + 0.6 * hover));
            let pad = if width > 285. { 62. } else { 14. };
            if width > 285. {
                let code = map_route::code_for(node, self.lib.notes.get(&node.id));
                map_route::draw_flag(p, a.left_center() + vec2(32., 0.), 37., code, s.hot);
            }
            let at = a.left_center() + vec2(pad, press(&server));
            label_at(
                p,
                at - vec2(0., if tiny { 0. } else { 10. }),
                &name,
                bold(15.),
                s.text,
                a.width() - pad - 15.,
            );
            if !tiny {
                let label = if self.lib.policy.capture.tun() {
                    format!("{kind}  ·  TUN")
                } else {
                    format!("{kind}  ·  127.0.0.1:{}", self.lib.policy.port)
                };
                label_at(
                    p,
                    at + vec2(0., 10.),
                    &label,
                    body(12.),
                    s.dim,
                    a.width() - pad - 12.,
                );
            }
            p.vline(
                b.left(),
                (row_y - 12.)..=(row_y + 12.),
                Stroke::new(1.0_f32, s.line),
            );
            let ink = mix(s.dim, s.text, focus);
            mid(
                p,
                b.center() - vec2(8., -press(&route)),
                mode,
                bold(14.),
                ink,
                b.width() - 27.,
            );
            glyph(
                p,
                b.right_center() - vec2(17. - focus, 0.),
                "chevron-right",
                15.,
                ink,
            );
            if server
                .on_hover_text(format!("{name} · Выбрать сервер"))
                .clicked()
            {
                self.go(1)
            }
            if route.on_hover_text("Маршруты").clicked() {
                self.go(3)
            }
        } else if s
            .button_at(
                ui,
                centered(row.center(), width.min(213.), 45.),
                "plus",
                "Добавить сервер",
                true,
            )
            .clicked()
        {
            self.go(7)
        }
        if foot > 0. {
            self.telemetry(
                ui,
                Rect::from_min_max(pos2(view.left(), view.bottom() - foot), view.max),
                phone,
            );
        }
    }
    fn telemetry(&mut self, ui: &mut Ui, r: Rect, phone: bool) {
        let s = self.skin;
        let p = &ui.painter().clone();
        let speed = self.samples.back().filter(|_| self.session.tunnel);
        let latency = self
            .lib
            .notes
            .get(&self.lib.selected)
            .filter(|n| !n.failed)
            .and_then(|n| n.median());
        let values = [
            latency.map(|ms| format!("{ms} мс")),
            speed.map(|a| format!("{}/с", bytes(a.0))),
            speed.map(|a| format!("{}/с", bytes(a.1))),
        ];
        let side = r.width() > 880.;
        let pad = (r.width() * 0.036).min(54.);
        if self.session.tunnel {
            p.hline(
                (r.left() + pad)..=(r.right() - pad),
                r.top(),
                Stroke::new(1.0_f32, s.line),
            );
        }
        if side {
            let b = centered(pos2(r.left() + pad + 102., r.center().y), 204., 40.);
            let resp = click(ui, b);
            let c = mix(s.dim, s.text, hot(&resp));
            glyph(p, b.left_center() + vec2(11., 0.), "shield", 17., c);
            label_at(
                p,
                b.left_center() + vec2(29., 0.),
                self.lib.policy.capture.name(),
                bold(13.5),
                c,
                174.,
            );
            if resp.on_hover_text("Параметры подключения").clicked() {
                self.pref_tab = 1;
                self.go(6)
            }
            let b = centered(pos2(r.right() - pad - 18., r.center().y), 36., 36.);
            let resp = click(ui, b);
            let c = mix(s.subtle, s.text, hot(&resp));
            glyph(p, b.center(), "activity", 19., c);
            if resp.on_hover_text("Диагностика").clicked() {
                self.go(8)
            }
        }
        if !self.session.tunnel {
            return;
        }
        let w = ((r.width() - 2. * pad) / 3.).min(155.);
        for i in 0..3 {
            let b = centered(
                r.center() + vec2((i as f32 - 1.) * w, 0.),
                w - 2.,
                r.height() - 6.,
            );
            let res = click(ui, b);
            let h = hot(&res);
            let label = ["Задержка", "Загрузка", "Отдача"][i];
            let value = values[i].as_deref().unwrap_or("—");
            let cap = mix(s.subtle, s.text, h);
            if phone {
                mid(
                    p,
                    b.center() - vec2(0., 11.),
                    label,
                    body(12.),
                    cap,
                    b.width(),
                );
                mid(
                    p,
                    b.center() + vec2(0., 11.),
                    value,
                    bold(14.),
                    s.text,
                    b.width(),
                );
            } else {
                let x = b.center().x - 42.;
                glyph(
                    p,
                    pos2(x, b.center().y),
                    ["gauge", "arrow-down", "arrow-up"][i],
                    18.,
                    mix(s.dim, s.hot, h),
                );
                label_at(
                    p,
                    pos2(x + 20., b.center().y - 10.),
                    label,
                    body(12.5),
                    cap,
                    w - 36.,
                );
                label_at(
                    p,
                    pos2(x + 20., b.center().y + 10.),
                    value,
                    bold(14.5),
                    s.text,
                    w - 36.,
                );
            }
            if res.clicked() {
                self.go(if i == 0 { 8 } else { 5 })
            }
        }
    }
}
