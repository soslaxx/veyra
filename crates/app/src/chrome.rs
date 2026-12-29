use super::*;
const NAV: [(usize, &str); 4] = [
    (0, "Главная"),
    (1, "Серверы"),
    (3, "Маршруты"),
    (5, "Статистика"),
];
impl App {
    pub fn navigation(&mut self, ctx: &Context, narrow: bool) {
        let s = self.skin;
        let desktop = cfg!(not(target_os = "android")) && !(self.gallery && narrow);
        let full = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
        let on = match self.page {
            7 | 9 => 1,

            8 => 5,
            n => n,
        };
        if narrow {
            TopBottomPanel::bottom("mobile-tabs")
                .show_separator_line(false)
                .exact_height(84.)
                .frame(Frame::new().fill(s.bg))
                .show(ctx, |ui| {
                    let r = ui.max_rect().shrink2(vec2(12., 8.));
                    ui.painter().rect_filled(r, 34, s.rail);
                    let w = r.width() / 5.;
                    for (i, (n, name, ico)) in [
                        (0, "Главная", "house"),
                        (1, "Серверы", "globe"),
                        (3, "Маршруты", "route"),
                        (5, "Трафик", "activity"),
                        (6, "Настройки", "settings"),
                    ]
                    .into_iter()
                    .enumerate()
                    {
                        let b =
                            centered(pos2(r.left() + w * (i as f32 + 0.5), r.center().y), w, 54.);
                        let res = click(ui, b);
                        let a = tween(ctx, res.id.with("tab"), on == n, 0.17);
                        let c = mix(s.dim, s.hot, a);
                        ui.painter().rect_filled(
                            centered(b.center(), (w - 6.).min(88.), 55.),
                            28,
                            mix(s.rail, s.hot, 0.12 * a),
                        );
                        glyph(
                            ui.painter(),
                            b.center() - vec2(0., 8. + 2. * a),
                            ico,
                            20. + a * 1.5 - press(&res),
                            c,
                        );
                        mid(
                            ui.painter(),
                            b.center() + vec2(0., 14.),
                            name,
                            bold(if w < 70. { 10. } else { 11. }),
                            c,
                            w - 2.,
                        );
                        if res.clicked() {
                            self.go(n)
                        }
                    }
                });
        }
        if !desktop && narrow {
            if self.page == 0 {
                TopBottomPanel::top("app-bar")
                    .show_separator_line(false)
                    .exact_height(62.)
                    .frame(Frame::new().fill(s.bg))
                    .show(ctx, |ui| {
                        let r = ui.max_rect();
                        mid(ui.painter(), r.center(), BRAND, bold(24.), s.text, 135.);
                        for (n, x, icon, hint) in [
                            (8, r.left() + 35., "gauge", "Диагностика"),
                            (7, r.right() - 35., "plus", "Добавить сервер"),
                        ] {
                            let b = centered(pos2(x, r.center().y), 44., 44.);
                            ui.painter().circle_filled(b.center(), 22., s.rail);
                            if s.small(ui, b, icon, hint, false).clicked()
                                && (n != 7 || !self.locked())
                            {
                                self.go(n)
                            }
                        }
                    });
            }
            return;
        }
        TopBottomPanel::top("title")
            .show_separator_line(false)
            .exact_height(if narrow { 55. } else { 65. })
            .frame(Frame::new().fill(s.bg))
            .show(ctx, |ui| {
                let r = ui.max_rect();
                let y = r.center().y;
                let pad = if narrow { 14. } else { 26. };
                let title = Rect::from_min_max(
                    pos2(r.left() + pad, y - 20.),
                    pos2(r.left() + pad + 112., y + 20.),
                );
                let drag = ui.interact(r.shrink(5.), ui.id().with("drag"), Sense::click_and_drag());
                if desktop && drag.drag_started() {
                    ctx.send_viewport_cmd(ViewportCommand::StartDrag)
                }
                if desktop && drag.double_clicked() {
                    ctx.send_viewport_cmd(ViewportCommand::Maximized(!full))
                }
                let brand = click(ui, title);
                logo(
                    ui.painter(),
                    title.left_center() + vec2(15., 0.),
                    30. + hot(&brand) * 1.5,
                    s.light,
                );
                label_at(
                    ui.painter(),
                    title.left_center() + vec2(37., 0.),
                    BRAND,
                    bold(24.),
                    s.text,
                    75.,
                );
                if brand.clicked() {
                    self.go(0)
                }
                let mut right = r.right() - 11.;
                if desktop {
                    let span = if narrow { 33. } else { 39. };
                    for (symbol, tooltip, cmd) in [
                        ("x", "Закрыть окно", ViewportCommand::Close),
                        (
                            if full { "copy" } else { "square" },
                            if full {
                                "Восстановить"
                            } else {
                                "Развернуть"
                            },
                            ViewportCommand::Maximized(!full),
                        ),
                        ("minus", "Свернуть", ViewportCommand::Minimized(true)),
                    ] {
                        if s.small(
                            ui,
                            centered(pos2(right - span / 2., y), span - 2., 32.),
                            symbol,
                            tooltip,
                            false,
                        )
                        .clicked()
                        {
                            ctx.send_viewport_cmd(cmd)
                        }
                        right -= span;
                    }
                    if !narrow {
                        right -= 10.;
                        ui.painter().vline(
                            right,
                            (y - 10.)..=(y + 10.),
                            Stroke::new(1.0_f32, s.line),
                        );
                        right -= 12.;
                    }
                }
                if !narrow || r.width() > 330. || !desktop {
                    if s.small(
                        ui,
                        centered(pos2(right - 18., y), 35., 35.),
                        "settings",
                        "Настройки",
                        self.page == 6,
                    )
                    .clicked()
                    {
                        self.go(if self.page == 6 { 0 } else { 6 })
                    }
                    right -= 42.;
                }
                if !narrow || r.width() > 384. || !desktop {
                    if self.session.phase.live() && self.page != 0 {
                        let b = centered(pos2(right - 17., y), 34., 34.);
                        let res = s.small(ui, b, "power", "Отключить VPN", false);
                        ui.painter().circle_filled(
                            b.right_top() - vec2(4., -4.),
                            3.,
                            if self.session.phase == Phase::Verified {
                                color(0x46d5a5)
                            } else {
                                s.hot
                            },
                        );
                        if res.clicked() {
                            self.disconnect()
                        }
                    } else if !self.locked() {
                        if s.small(
                            ui,
                            centered(pos2(right - 17., y), 34., 34.),
                            "plus",
                            "Добавить подключение  ·  Ctrl+N",
                            self.page == 7,
                        )
                        .clicked()
                        {
                            self.go(7)
                        }
                    }
                    right -= 40.;
                }
                if !narrow {
                    let font = bold(14.5);
                    let widths = NAV.map(|(_, name)| text_size(ui.painter(), name, font.clone()));
                    let span = (right - title.right() - 28.).min(506.);
                    let gap = ((span - widths.iter().sum::<f32>()) / 3.).clamp(8., 34.);
                    let total = widths.iter().sum::<f32>() + gap * 3.;
                    let mut x = (r.center().x - total * 0.5)
                        .min(right - total - 8.)
                        .max(title.right() + 8.);
                    for (i, (n, t)) in NAV.iter().enumerate() {
                        let w = widths[i];
                        let b = centered(pos2(x + w * 0.5, y), w + gap * 0.7, 40.);
                        let res = click(ui, b);
                        let a = tween(ctx, res.id.with("nav"), *n == on, 0.19);
                        let c = mix(s.dim, s.hot, a.max(hot(&res)));
                        ui.painter().rect_filled(
                            b,
                            22,
                            mix(s.bg, s.hot, 0.13 * a + 0.045 * hot(&res)),
                        );
                        mid(
                            ui.painter(),
                            b.center() + vec2(0., press(&res)),
                            t,
                            font.clone(),
                            c,
                            w + 4.,
                        );
                        if res.clicked() {
                            self.go(*n)
                        }
                        x += w + gap;
                    }
                }
                if self.page != 0 {
                    ui.painter()
                        .hline(r.x_range(), r.bottom() - 0.5, Stroke::new(1.0_f32, s.line));
                }
            });
    }
    pub fn edges(&self, ctx: &Context) {
        if cfg!(target_os = "android") || ctx.input(|i| i.viewport().maximized == Some(true)) {
            return;
        }
        let r = ctx.content_rect();
        let Some(point) = ctx.pointer_hover_pos() else {
            return;
        };
        let near = |d: f32| d < 5.;
        use ResizeDirection::*;
        let dir = match (
            near(point.x - r.left()),
            near(r.right() - point.x),
            near(point.y - r.top()),
            near(r.bottom() - point.y),
        ) {
            (true, _, true, _) => NorthWest,
            (true, _, _, true) => SouthWest,
            (_, true, true, _) => NorthEast,
            (_, true, _, true) => SouthEast,
            (true, _, _, _) => West,
            (_, true, _, _) => East,
            (_, _, true, _) => North,
            (_, _, _, true) => South,
            _ => return,
        };
        ctx.set_cursor_icon(match dir {
            West | East => CursorIcon::ResizeHorizontal,
            North | South => CursorIcon::ResizeVertical,
            NorthWest | SouthEast => CursorIcon::ResizeNwSe,
            _ => CursorIcon::ResizeNeSw,
        });
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
    pub fn notice(&mut self, ui: &mut Ui) {
        let s = self.skin;
        if self.read_only {
            s.label(
                ui,
                "Изменения хранятся только до выхода. Проверьте доступ к хранилищу.",
            )
        }
        if !self.problem.is_empty() {
            Frame::new()
                .fill(mix(s.bg, s.bad, 0.075))
                .corner_radius(10)
                .inner_margin(10)
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        let (r, _) = ui.allocate_exact_size(Vec2::splat(22.), Sense::hover());
                        glyph(ui.painter(), r.center(), "circle-alert", 18., s.bad);
                        ui.allocate_ui(vec2((ui.available_width() - 43.).max(60.), 24.), |ui| {
                            ui.colored_label(s.bad, &self.problem);
                        });
                        let r = ui.allocate_space(Vec2::splat(30.)).1;
                        if s.small(ui, r, "x", "Скрыть ошибку", false).clicked() {
                            self.problem.clear()
                        }
                    });
                });
        }
    }
    pub fn transition(&self, ui: &mut Ui) {
        let a = if self.lib.reduced || self.gallery {
            1.
        } else {
            (self.entered.elapsed().as_secs_f32() / 0.20).min(1.)
        };
        if a < 1. {
            let v = (1. - a).powi(3);
            ui.multiply_opacity(1. - 0.74 * v);
            // Keep hit targets fixed while the content fades in.
            ui.ctx().request_repaint();
        }
    }
}
