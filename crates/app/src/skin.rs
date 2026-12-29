use super::glyph;
use eframe::egui::*;
pub fn setup(ctx: &Context) {
    let mut f = FontDefinitions::default();
    for (face, data) in [
        (
            "Book",
            include_bytes!("../../../assets/fonts/onest/450.ttf").as_slice(),
        ),
        (
            "Medium",
            include_bytes!("../../../assets/fonts/onest/600.ttf").as_slice(),
        ),
        (
            "Heavy",
            include_bytes!("../../../assets/fonts/onest/720.ttf").as_slice(),
        ),
    ] {
        f.font_data.insert(
            face.into(),
            std::sync::Arc::new(FontData::from_static(data)),
        );
        let mut fam = f.families[&FontFamily::Proportional].clone();
        fam.insert(0, face.into());
        f.families.insert(FontFamily::Name(face.into()), fam);
    }
    f.families
        .get_mut(&FontFamily::Proportional)
        .unwrap()
        .insert(0, "Book".into());
    ctx.set_fonts(f);
}
pub fn bold(size: f32) -> FontId {
    FontId::new(
        size,
        FontFamily::Name(if size >= 20. { "Heavy" } else { "Medium" }.into()),
    )
}
pub fn body(size: f32) -> FontId {
    FontId::proportional(size)
}
pub fn color(n: u32) -> Color32 {
    Color32::from_rgb((n >> 16) as u8, (n >> 8) as u8, n as u8)
}
pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    a.lerp_to_gamma(b, t.clamp(0., 1.))
}
pub fn tween(ctx: &Context, id: Id, b: bool, t: f32) -> f32 {
    if ctx.style().animation_time == 0. {
        return if b { 1. } else { 0. };
    }
    let x = ctx.animate_bool_with_time(id, b, t);
    x * x * (3. - 2. * x)
}
pub fn hot(r: &Response) -> f32 {
    tween(
        &r.ctx,
        r.id.with("over"),
        r.hovered() || r.has_focus(),
        0.15,
    )
}
pub fn press(r: &Response) -> f32 {
    tween(
        &r.ctx,
        r.id.with("press"),
        r.is_pointer_button_down_on(),
        0.08,
    )
}
pub fn click(ui: &mut Ui, r: Rect) -> Response {
    let id = ui.next_auto_id();
    ui.skip_ahead_auto_ids(1);
    ui.interact(r, id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand)
}
pub fn text_size(p: &Painter, t: &str, font: FontId) -> f32 {
    p.layout_no_wrap(t.into(), font, Color32::WHITE).size().x
}
pub fn write_at(p: &Painter, at: Pos2, align: Align2, t: &str, font: FontId, c: Color32, max: f32) {
    if max < 1. {
        return;
    }
    let mut j = text::LayoutJob::simple_singleline(t.into(), font.clone(), c);
    j.sections[0].format.extra_letter_spacing = font.size
        * if font.size >= 22. {
            -0.028
        } else if font.size >= 15. {
            -0.012
        } else {
            -0.009
        };
    j.wrap = text::TextWrapping::truncate_at_width(max);
    let g = p.layout_job(j);
    let r = align.anchor_size(at, g.size());
    p.galley(r.min, g, c);
}
pub fn mid(p: &Painter, at: Pos2, t: &str, font: FontId, c: Color32, max: f32) {
    write_at(p, at, Align2::CENTER_CENTER, t, font, c, max)
}
pub fn label_at(p: &Painter, at: Pos2, t: &str, font: FontId, c: Color32, max: f32) {
    write_at(p, at, Align2::LEFT_CENTER, t, font, c, max)
}
pub fn centered(at: Pos2, w: f32, h: f32) -> Rect {
    Rect::from_center_size(at, vec2(w, h))
}
pub fn block(ui: &mut Ui, h: f32) -> Rect {
    ui.allocate_space(vec2(ui.available_width(), h)).1
}
pub fn logo(p: &Painter, c: Pos2, w: f32, light: bool) {
    let q = |x: f32, y: f32| c + vec2(x - 0.5, y - 0.5) * w;
    let path = |pts: &[(f32, f32)], col: Color32| {
        p.add(Shape::convex_polygon(
            pts.iter().map(|(x, y)| q(*x, *y)).collect(),
            col,
            Stroke::NONE,
        ));
    };
    path(
        &[(0., 0.105), (0.271, 0.105), (0.525, 0.567), (0.375, 0.884)],
        if light {
            color(0x243977)
        } else {
            color(0xc9d2ff)
        },
    );
    path(
        &[
            (0.375, 0.884),
            (0.642, 0.156),
            (0.692, 0.105),
            (1., 0.105),
            (0.563, 0.85),
            (0.51, 0.884),
        ],
        if light {
            color(0x1e5bff)
        } else {
            color(0x678eff)
        },
    );
}
#[derive(Clone, Copy)]
pub struct Skin {
    pub bg: Color32,
    pub rail: Color32,
    pub card: Color32,
    pub line: Color32,
    pub text: Color32,
    pub dim: Color32,
    pub subtle: Color32,
    pub hot: Color32,
    pub bad: Color32,
    pub light: bool,
}
impl Skin {
    pub fn new(light: bool, accent: u8) -> Self {
        let colors = if light {
            [
                0xfff8f3, 0xf7ede6, 0xf0e3db, 0xe7d5ca, 0x10121b, 0x505568, 0x717789, 0xbd282d,
            ]
        } else {
            [
                0x121110, 0x201e1c, 0x2a2724, 0x393532, 0xfff6ef, 0xcac1ba, 0xa0958e, 0xff8084,
            ]
        };
        let [bg, rail, card, line, text, dim, subtle, bad] = colors.map(color);
        let hot = color(
            if light {
                [0x8d481b, 0x00846f, 0x833fd1, 0xcc3226]
            } else {
                [0xffbe91, 0x5ce8ca, 0xc0a1ff, 0xff7065]
            }[(accent as usize).min(3)],
        );
        Self {
            bg,
            rail,
            card,
            line,
            text,
            dim,
            subtle,
            hot,
            bad,
            light,
        }
    }
    pub fn apply(self, ctx: &Context, reduced: bool) {
        let mut v = if self.light {
            Visuals::light()
        } else {
            Visuals::dark()
        };
        v.override_text_color = Some(self.text);
        v.extreme_bg_color = self.rail;
        v.panel_fill = self.bg;
        v.window_fill = self.rail;
        v.faint_bg_color = self.rail;
        v.window_stroke = Stroke::new(1.0_f32, self.line);
        v.window_corner_radius = CornerRadius::same(18);
        v.menu_corner_radius = CornerRadius::same(12);
        v.selection.bg_fill = mix(self.hot, self.rail, 0.69);
        v.selection.stroke = Stroke::new(1.0_f32, self.hot);
        v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, self.line);
        for w in [
            &mut v.widgets.inactive,
            &mut v.widgets.open,
            &mut v.widgets.active,
            &mut v.widgets.hovered,
        ] {
            w.weak_bg_fill = self.card;
            w.bg_fill = self.card;
            w.fg_stroke = Stroke::new(1.6_f32, self.text);
            w.bg_stroke = Stroke::NONE;
            w.corner_radius = CornerRadius::same(9);
        }
        v.widgets.hovered.weak_bg_fill = self.line;
        v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, self.line);
        v.widgets.active.bg_fill = self.hot;
        v.hyperlink_color = self.hot;
        ctx.set_visuals(v);
        ctx.style_mut(|s| {
            s.animation_time = if reduced { 0. } else { 0.18 };
            s.spacing.item_spacing = vec2(8., 8.);
            s.spacing.window_margin = Margin::same(22);
            s.spacing.button_padding = vec2(12., 8.);
            s.spacing.interact_size.y = 32.;
            s.spacing.menu_margin = Margin::same(7);
            s.spacing.scroll = style::ScrollStyle::thin();
            s.text_styles.insert(TextStyle::Body, body(14.5));
            s.text_styles.insert(TextStyle::Button, bold(14.));
            s.text_styles.insert(TextStyle::Heading, bold(24.));
        });
    }
    pub fn label(self, ui: &mut Ui, t: impl Into<String>) {
        ui.label(RichText::new(t).size(14.).color(self.dim));
    }
    pub fn heading(self, ui: &mut Ui, t: impl Into<String>) {
        ui.label(RichText::new(t).font(bold(20.)).extra_letter_spacing(-0.65));
    }
    pub fn section(self, ui: &mut Ui, name: &str) {
        let r = block(ui, 34.);
        label_at(
            ui.painter(),
            r.left_center(),
            name,
            bold(18.),
            self.text,
            r.width(),
        );
    }
    pub fn title(self, ui: &mut Ui, name: &str) {
        let r = block(ui, 45.);
        label_at(
            ui.painter(),
            r.left_center(),
            name,
            bold(if r.width() > 445. { 34. } else { 28. }),
            self.text,
            r.width(),
        );
    }
    pub fn line(self, ui: &mut Ui) {
        let r = block(ui, 1.);
        ui.painter().rect_filled(r, 0, self.line);
    }
    pub fn small(self, ui: &mut Ui, r: Rect, name: &str, tip: &str, active: bool) -> Response {
        let resp = click(ui, r);
        let h = hot(&resp);
        let p = ui.painter();
        if name == "x" && tip == "Закрыть окно" {
            p.rect_filled(r, 6, self.bad.gamma_multiply(h * 0.85));
        } else {
            p.rect_filled(
                r,
                20,
                self.line
                    .gamma_multiply(if active { 0.86 } else { 0.6 * h }),
            );
        }
        glyph(
            p,
            r.center(),
            name,
            if tip == "Закрыть окно" || name == "minus" {
                17.
            } else if name == "square" || name == "copy" {
                14.
            } else {
                19.
            } - press(&resp) * 1.8,
            if active {
                self.text
            } else {
                mix(self.dim, self.text, h)
            },
        );
        resp.on_hover_text(tip)
    }
    pub fn button_at(self, ui: &mut Ui, r: Rect, ico: &str, text: &str, primary: bool) -> Response {
        let res = click(ui, r);
        res.widget_info(|| WidgetInfo::labeled(WidgetType::Button, ui.is_enabled(), text));
        let hover = hot(&res);
        let push = press(&res);
        let p = ui.painter();
        let btn = r
            .shrink2(vec2(push * 1.6, push * 1.))
            .translate(vec2(0., push - 0.8 * hover));
        let (bg, fg) = if primary {
            (
                mix(
                    self.hot,
                    self.text,
                    if self.light {
                        0.13 * hover
                    } else {
                        0.07 * hover
                    },
                ),
                self.bg,
            )
        } else {
            (mix(self.card, self.line, hover), self.text)
        };
        let border = if primary {
            Stroke::NONE
        } else {
            Stroke::new(1.0_f32, mix(self.line, self.subtle, 0.32 * hover))
        };
        let radius = (btn.height() * 0.5).round() as u8;
        p.rect(btn, radius, bg, border, StrokeKind::Inside);
        if res.has_focus() {
            p.rect_stroke(
                btn.expand(3.),
                radius,
                Stroke::new(1.0_f32, self.hot),
                StrokeKind::Outside,
            );
        }
        if text.is_empty() && !ico.is_empty() {
            glyph(p, btn.center(), ico, 21., fg);
            return res;
        }
        let offset = if ico.is_empty() { 0. } else { 25. };
        let f = bold(if r.height() >= 45. { 15. } else { 14. });
        let width = (text_size(p, text, f.clone()) + offset).min(btn.width() - 18.);
        if offset > 0. {
            glyph(p, btn.center() - vec2(width / 2. - 8.5, 0.), ico, 17.5, fg);
        }
        mid(
            p,
            btn.center() + vec2(offset * 0.5, 0.),
            text,
            f,
            fg,
            btn.width() - offset - 12.,
        );
        res
    }
    pub fn action(self, ui: &mut Ui, ico: &str, t: &str, primary: bool) -> bool {
        let width = text_size(ui.painter(), t, bold(14.)) + if ico.is_empty() { 32. } else { 56. };
        let (_, r) = ui.allocate_space(vec2(width.min(ui.max_rect().width()), 40.));
        self.button_at(ui, r, ico, t, primary).clicked()
    }
    pub fn pill(self, ui: &mut Ui, t: &str, active: bool) -> bool {
        let w = text_size(ui.painter(), t, bold(14.)) + 26.;
        let r = ui.allocate_space(vec2(w, 34.)).1;
        let res = click(ui, r);
        let a = tween(ui.ctx(), res.id.with(t), active, 0.15);
        let h = hot(&res);
        ui.painter().rect_filled(
            r.shrink(press(&res)),
            18,
            mix(mix(self.rail, self.card, h), self.hot, a),
        );
        mid(
            ui.painter(),
            r.center(),
            t,
            bold(14.),
            mix(mix(self.dim, self.text, h), self.bg, a),
            w,
        );
        res.clicked()
    }
    pub fn tab(self, ui: &mut Ui, t: &str, active: bool) -> bool {
        let r = ui
            .allocate_space(vec2(text_size(ui.painter(), t, bold(15.)) + 8., 38.))
            .1;
        let res = click(ui, r);
        let a = tween(ui.ctx(), res.id.with(t), active, 0.18);
        mid(
            ui.painter(),
            r.center(),
            t,
            bold(15.),
            mix(self.dim, self.text, hot(&res).max(a)),
            r.width(),
        );
        if a > 0. {
            ui.painter()
                .rect_filled(centered(r.center_bottom(), r.width() * a, 2.), 2, self.text);
        }
        res.clicked()
    }
    pub fn switch_at(self, ui: &mut Ui, r: Rect, b: &mut bool, name: &str) -> bool {
        let res = click(ui, r);
        if res.clicked() {
            *b = !*b
        }
        res.widget_info(|| WidgetInfo::selected(WidgetType::Checkbox, ui.is_enabled(), *b, name));
        let pos = tween(ui.ctx(), res.id.with(name), *b, 0.16);
        let h = hot(&res);
        let p = ui.painter();
        let k = r.right_center() - vec2(21., 0.);
        p.rect_filled(
            centered(k, 42., 24.),
            12,
            mix(mix(self.line, self.subtle, 0.22 + 0.12 * h), self.hot, pos),
        );
        p.circle_filled(
            k + vec2(-9. + 18. * pos, 0.),
            9. - press(&res),
            if self.light {
                Color32::WHITE
            } else {
                mix(self.text, self.bg, pos)
            },
        );
        res.clicked()
    }
    pub fn field(
        self,
        ui: &mut Ui,
        ico: &str,
        val: &mut String,
        hint: &str,
        secret: bool,
    ) -> Response {
        let r = block(ui, 48.);
        let id = ui.next_auto_id();
        ui.skip_ahead_auto_ids(1);
        let focus = ui.memory(|m| m.has_focus(id));
        let p = ui.painter();
        let over = ui.rect_contains_pointer(r);
        let c = if focus {
            self.hot
        } else if over {
            self.subtle
        } else {
            self.line
        };
        p.rect(
            r,
            12,
            self.rail,
            Stroke::new(1.0_f32, c),
            StrokeKind::Inside,
        );
        if !ico.is_empty() {
            glyph(
                p,
                r.left_center() + vec2(22., 0.),
                ico,
                18.,
                if focus { self.hot } else { self.subtle },
            );
        }
        let mut area = r.shrink2(vec2(13., 2.));
        if !ico.is_empty() {
            area.min.x += 27.
        }
        ui.put(
            area,
            TextEdit::singleline(val)
                .id(id)
                .frame(false)
                .vertical_align(Align::Center)
                .margin(Margin::ZERO)
                .font(body(15.))
                .password(secret)
                .hint_text(RichText::new(hint).color(self.subtle))
                .desired_width(area.width()),
        )
    }
}
pub fn bytes(n: u64) -> String {
    if n >= 1 << 30 {
        format!("{:.2} ГБ", n as f64 / 1073741824.)
    } else if n >= 1 << 20 {
        format!("{:.1} МБ", n as f64 / 1048576.)
    } else if n >= 1024 {
        format!("{:.1} КБ", n as f64 / 1024.)
    } else {
        format!("{n} Б")
    }
}
