use super::*;
use std::sync::OnceLock;
type Country = (String, f32, f32);
pub(super) fn countries() -> &'static std::collections::BTreeMap<String, Country> {
    static ALL: OnceLock<std::collections::BTreeMap<String, Country>> = OnceLock::new();
    ALL.get_or_init(|| {
        serde_json::from_str(include_str!("../../../assets/map/countries.json"))
            .expect("bundled map")
    })
}
pub(super) fn country(code: &str) -> Option<&'static Country> {
    countries().get(code)
}
pub(super) fn code_for<'a>(node: &'a Server, note: Option<&'a Note>) -> &'a str {
    if let Some(n) = note
        && country(&n.country).is_some()
    {
        return &n.country;
    }
    let mut previous = None;
    for ch in node.name.chars() {
        if ('🇦'..='🇿').contains(&ch) {
            let letter = (b'A' + (ch as u32 - '🇦' as u32) as u8) as char;
            if let Some(first) = previous {
                if let Some((code, _)) = countries().get_key_value(&format!("{first}{letter}")) {
                    return code;
                }
            }
            previous = Some(letter);
        } else {
            previous = None
        }
    }
    ""
}
pub(super) fn draw_flag(p: &Painter, c: Pos2, w: f32, code: &str, ink: Color32) {
    let Some(bytes) = flags::png(code) else {
        glyph(p, c, "globe", w * 0.84, ink);
        return;
    };
    let id = Id::new(("flag-img", code));
    let tex = p
        .ctx()
        .data(|d| d.get_temp::<TextureHandle>(id))
        .unwrap_or_else(|| {
            let img = image::load_from_memory(bytes)
                .expect("bundled png")
                .to_rgba8();
            let image = ColorImage::from_rgba_unmultiplied(
                [img.width() as usize, img.height() as usize],
                img.as_raw(),
            );
            let tex = p.ctx().load_texture(code, image, TextureOptions::LINEAR);
            p.ctx().data_mut(|d| d.insert_temp(id, tex.clone()));
            tex
        });
    let r = centered(c, w, w * 0.75);
    p.add(
        eframe::egui::epaint::RectShape::filled(r, (w * 0.18) as u8, Color32::WHITE)
            .with_texture(tex.id(), Rect::from_min_max(Pos2::ZERO, pos2(1., 1.))),
    );
}

type V = [f32; 3];
fn dot(a: V, b: V) -> f32 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn point(lat: f32, lon: f32) -> V {
    let (sy, cy) = lat.sin_cos();
    let (sx, cx) = lon.sin_cos();
    [cy * sx, sy, cy * cx]
}
fn unit(a: V) -> V {
    let d = dot(a, a).sqrt().max(0.00001);
    a.map(|x| x / d)
}
fn cross(a: V, b: V) -> V {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
fn combine(a: V, b: V, t: f32) -> V {
    std::array::from_fn(|i| a[i] + t * b[i])
}
pub(super) struct Camera {
    pub axes: [f32; 12],
    start: Pos2,
    end: Option<Pos2>,
    label: String,
    alpha: f32,
}
impl App {
    pub(super) fn camera(&self, ctx: &Context, hero: Rect, r: f32, horizon: f32) -> Camera {
        let live =
            self.session.tunnel && self.lib.policy.locate && self.lib.policy.mode != Mode::Direct;
        let iso = self.session.exit.as_deref().unwrap_or("");
        let dst = country(iso).filter(|_| live && iso != "RU");
        let ru = country("RU").expect("RU");
        let a = point(ru.1.to_radians(), ru.2.to_radians());
        let b = dst
            .map(|(_, lat, lon)| point(lat.to_radians(), lon.to_radians()))
            .unwrap_or(a);
        let mid = unit(combine(a, b, 1.));
        let delta = unit(combine(b, a, -1.));
        let yaw = mid[0].atan2(mid[2]);
        let lat = mid[1].clamp(-1., 1.).asin();
        let east = point(0., yaw + std::f32::consts::FRAC_PI_2);
        let north = cross(mid, east);
        let sign = if dot(east, delta) < 0. { -1. } else { 1. };
        let roll = if dst.is_some() {
            (sign * dot(north, delta)).atan2(sign * dot(east, delta))
        } else {
            0.
        };
        let span = (hero.width() * 0.115 / r).clamp(0.095, 0.19);
        let half = dot(a, b).clamp(-1., 1.).acos() * 0.5;
        let zoom = if dst.is_some() {
            ((half * 0.5).tan() / (span.asin() * 0.5).tan()).clamp(0.38, 12.)
        } else {
            1.
        };
        let duration = if self.gallery || self.lib.reduced {
            0.
        } else {
            0.85
        };
        let smooth = |i: u8, v: f32| {
            if duration == 0. {
                v
            } else {
                ctx.animate_value_with_time(Id::new(("camera", i)), v, duration)
            }
        };
        let yaw = smooth(0, yaw);
        let lat = smooth(1, lat);
        let roll = smooth(2, roll);
        let zoom = smooth(3, zoom);
        let front = point(lat, yaw);
        let east = point(0., yaw + std::f32::consts::FRAC_PI_2);
        let north = cross(front, east);
        let right = std::array::from_fn(|i| east[i] * roll.cos() + north[i] * roll.sin());
        let up = cross(front, right);
        let tilt = (1. - (hero.height() * 0.19 - horizon) / r)
            .clamp(0.58, 0.89)
            .asin();
        // Inverse stereographic lens, also used in field.wgsl. Pins and texture share a camera.
        let project = |v: V| {
            let k = 1. / ((1. + dot(v, front)).max(0.0001) * zoom);
            let x = dot(v, right) * k;
            let y = dot(v, up) * k;
            let q = x * x + y * y;
            let pt = vec2(2. * x, -(2. * y * tilt.cos() + (1. - q) * tilt.sin())) / (1. + q);
            hero.center_top() + vec2(0., r + horizon) + pt * r
        };
        let label = if live && iso == "RU" {
            "Выход в России"
        } else if live && dst.is_none() {
            if self.session.located {
                "Страна не определена"
            } else {
                "Определяем страну…"
            }
        } else {
            "Вы в России"
        };
        let start = project(a);
        let end = dst.map(|_| project(b));
        let visible = end.is_none_or(|p| {
            (p.y - start.y).abs() < 4.
                && p.distance(start) > 13.
                && p.y < hero.top() + hero.height() * 0.26
        });
        Camera {
            axes: [
                right[0],
                right[1],
                right[2],
                zoom,
                up[0],
                up[1],
                up[2],
                tilt.sin(),
                front[0],
                front[1],
                front[2],
                tilt.cos(),
            ],
            start,
            end,
            label: dst.map(|t| t.0.clone()).unwrap_or_else(|| label.to_owned()),
            alpha: if duration == 0. {
                1.
            } else {
                tween(ctx, Id::new("pins"), visible, 0.3)
            },
        }
    }
}
impl App {
    pub fn route_arc(&self, ui: &Ui, hero: Rect, r: f32, phone: bool, camera: Camera) {
        let s = self.skin;
        let mut painter = ui.painter().clone();
        painter.multiply_opacity(camera.alpha);
        let p = &painter;
        let start = camera.start;
        let tag = |a: Pos2, city: &str, side: f32, ru: bool| {
            let font = if phone { 12.5 } else { 14. };
            let max = if side > 0. {
                hero.right() - a.x
            } else {
                a.x - hero.left()
            } - 21.;
            let w = (text_size(p, city, bold(font)) + 49.).min(max.max(32.));
            let location = a + vec2(side * (w * 0.5 + 14.), 0.);
            let rect = centered(location, w, if phone { 29. } else { 32. });
            p.rect(
                rect,
                18,
                if s.light {
                    Color32::from_white_alpha(235)
                } else {
                    s.rail.gamma_multiply(0.95)
                },
                Stroke::new(1.0_f32, mix(s.line, s.hot, 0.32)),
                StrokeKind::Inside,
            );
            let icon = rect.left_center() + vec2(20., 0.);
            if ru {
                draw_flag(p, icon, 18., "RU", s.hot)
            } else {
                draw_flag(
                    p,
                    icon,
                    18.,
                    self.session.exit.as_deref().unwrap_or(""),
                    s.hot,
                )
            }
            mid(
                p,
                location + vec2(12., 0.),
                city,
                bold(font),
                s.text,
                w - 30.,
            );
            p.circle_filled(a, 11., s.hot.gamma_multiply(0.22));
            p.circle_filled(a, 7., s.hot.gamma_multiply(0.42));
            p.circle(a, 4.2, s.text, Stroke::new(1.2_f32, s.hot));
        };
        let Some(end) = camera.end else {
            if !hero.contains(start) || start.y > hero.top() + hero.height() * 0.27 {
                return;
            }
            if camera.label == "Вы в России" || camera.label == "Выход в России"
            {
                tag(start, &camera.label, 1., true)
            } else {
                tag(start, "Россия", 1., true);
                mid(
                    p,
                    hero.center_top() + vec2(0., hero.height() * 0.10),
                    &camera.label,
                    body(13.),
                    s.text,
                    hero.width() - 20.,
                );
            }
            return;
        };
        if (start.y - end.y).abs() > 10. || start.distance(end) < 8. || !hero.contains(end) {
            return;
        }
        let curve = |t: f32| {
            start + (end - start) * t
                - vec2(0., t * (1. - t) * (r * 0.36).min(hero.height() * 0.36))
        };
        let moving = !self.lib.reduced && ui.ctx().input(|i| i.focused);
        #[cfg(target_os = "android")]
        let moving = moving && veyra_platform::android::visible();
        // Animate a single pass on mobile. Resume only for a new route.
        let key = Id::new(("route-pass", self.started, &self.session.exit));
        let now = ui.ctx().input(|i| i.time);
        let start_time = ui
            .ctx()
            .data_mut(|d| *d.get_temp_mut_or_insert_with(key, || now));
        let phase = if moving && cfg!(target_os = "android") {
            let elapsed = now - start_time;
            if elapsed < 3.8 {
                ui.ctx().request_repaint_after(Duration::from_millis(42));
            }
            (elapsed / 3.8).min(1.) as f32
        } else if moving {
            ui.ctx().request_repaint_after(Duration::from_millis(16));
            (now % 3.8) as f32 / 3.8
        } else {
            0.5
        };
        let count = ((start.distance(end) + hero.height() * 0.10) / 8.5).clamp(14., 86.) as usize;
        for i in 1..count {
            let t = i as f32 / count as f32;
            let peak = (-((t - (phase * 1.4 - 0.2)) / 0.115).powi(2)).exp();
            let pt = curve(t);
            let ink = mix(s.hot, s.text, 0.42 + 0.58 * peak);
            if peak > 0.01 {
                p.circle_filled(pt, 6., ink.gamma_multiply(peak * 0.16));
            }
            p.circle_filled(pt, 1.4 + 0.8 * peak, ink.gamma_multiply(0.7 + 0.3 * peak));
        }
        let side = if start.x > end.x { 1. } else { -1. };
        tag(start, "Россия", side, true);
        tag(end, &camera.label, -side, false);
    }
}
