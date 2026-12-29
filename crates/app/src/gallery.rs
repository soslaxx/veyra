//! Render the same views into offscreen wgpu textures, independent of OS window state.
use super::*;
use eframe::{
    egui_wgpu::{RenderState, ScreenDescriptor},
    wgpu as gpu,
};
fn fixture() -> Source {
    let names = [
        "Берлин",
        "Амстердам",
        "Хельсинки",
        "Стокгольм",
        "Париж",
        "Варшава",
        "Франкфурт-на-Майне",
    ];
    let nodes = names
        .iter()
        .enumerate()
        .map(|(i, name)| Server {
            id: format!("preview-{i}"),
            name: name.to_string(),
            kind: ["VLESS", "Trojan", "Shadowsocks"][i % 3].into(),
            endpoint: format!("ui-{i}.invalid"),
            supported: true,
        })
        .collect();
    Source {
        meta: Sub {
            id: "fixture".into(),
            title: Some("Пример для интерфейса".into()),
            updated: now(),
            ..Default::default()
        },
        removed: Default::default(),
        nodes: Arc::new(nodes),
        text: "".into(),
    }
}

pub fn capture() {
    let state = pollster::block_on(RenderState::create(
        &Default::default(),
        &gpu::Instance::default(),
        None,
        Default::default(),
    ))
    .expect("gallery GPU");
    field::install(&state);
    std::fs::create_dir_all("target/gallery").expect("gallery folder");
    let shots = [
        ("desktop", 0),
        ("import", 7),
        ("servers", 1),
        ("phone-route", 0),
        ("routes", 3),
        ("route-example", 0),
        ("profile", 9),
        ("awg", 9),
        ("phone-awg", 9),
        ("phone-network", 6),
        ("stats", 5),
        ("settings", 6),
        ("network", 6),
        ("tools", 6),
        ("diagnostics", 8),
        ("error", 7),
        ("editor", 3),
        ("preview", 7),
        ("list", 1),
        ("sources", 1),
        ("selected", 0),
        ("failed", 0),
        ("phone-failed", 0),
        ("phone", 0),
        ("phone-import", 7),
        ("phone-routes", 3),
        ("phone-settings", 6),
        ("phone-list", 1),
        ("phone-selected", 0),
        ("phone-stats", 5),
        ("small", 0),
        ("small-import", 7),
        ("light", 0),
        ("dpi200", 0),
    ];

    let ctx = Context::default();
    let mut app = App::with_ui(ctx.clone(), true);
    if std::env::args().any(|a| a == "--motion") {
        std::fs::create_dir_all("target/gallery/frames").expect("frames folder");
        app.lib.apply(fixture());
        app.lib.policy.capture = Capture::Tun;
        app.session.tunnel = true;
        app.session.exit = Some("DE".into());
        app.session.phase = Phase::Tunnel;
        for index in 0..240 {
            let mut input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 710.))),
                focused: true,
                time: Some(index as f64 / 60.),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(1.25);
            let frame = ctx.run(input, |ctx| app.draw(ctx));
            draw_frame(
                &state,
                &ctx,
                frame,
                &format!("frames/{index:03}"),
                1350,
                888,
            );
        }
        return;
    }
    for (i, (name, page)) in shots.into_iter().enumerate() {
        app.page = page;
        app.lib.welcome = matches!(name, "desktop" | "phone" | "small");
        app.problem = if name == "error" {
            "Формат не распознан. Проверьте ссылку или файл.".into()
        } else {
            String::new()
        };
        app.pref_tab = match name {
            "network" | "phone-network" => 1,
            "tools" => 3,
            "settings" | "phone-settings" => 2,
            _ => 0,
        };
        app.show_advanced = name == "network";
        app.route_form = name == "editor";
        app.preview = (name == "preview").then(fixture);
        app.lib.sources.clear();
        app.lib.notes.clear();
        app.lib.selected.clear();
        if matches!(
            name,
            "phone-stats"
                | "stats"
                | "list"
                | "sources"
                | "selected"
                | "phone-selected"
                | "phone-list"
        ) {
            app.lib.apply(fixture());
            app.lib
                .notes
                .entry("preview-2".into())
                .or_default()
                .favorite = true;
        }

        app.lib.policy.capture = Capture::default();
        app.session = Session::default();
        if name.ends_with("failed") {
            let mut source = fixture();
            let node = &mut Arc::make_mut(&mut source.nodes)[0];
            node.kind = "AmneziaWG".into();
            node.name = "WARP".into();
            app.lib.apply(source);
            app.session.phase = Phase::Error;
            app.problem =
                "Не удалось открыть UDP-сокет WG. Проверьте ListenPort и интерфейс".into();
            app.lib.policy.capture = Capture::Tun;
        }
        if name == "network" || name.starts_with("phone") {
            app.lib.policy.capture = Capture::Tun;
        }
        if name == "route-example" || name == "phone-route" {
            app.lib.apply(fixture());
            app.session.tunnel = true;
            app.session.exit = Some("DE".into());
            app.session.phase = Phase::Tunnel;
            app.lib.policy.capture = Capture::Tun;
        }
        if name.ends_with("awg") {
            let mut src = fixture();
            src.text="[Interface]\nAddress = 192.0.2.1/32\nPrivateKey = example\nJc = 5\nJmin = 18\nJmax = 80\nS1 = 30\nS2 = 31\n[Peer]\nPublicKey = example\nEndpoint = ui.invalid:443\nAllowedIPs = 0.0.0.0/0".into();
            let mut node = src.nodes[0].clone();
            node.name = "Пример".into();
            node.kind = "AmneziaWG".into();
            src.nodes = Arc::new(vec![node.clone()]);
            src.meta.url.clear();
            app.lib.apply(src.clone());
            app.open_profile(src, node);
            app.editor.as_mut().unwrap().awg_tab = true;
        }
        if name == "profile" {
            let mut src = fixture();
            src.text=r#"{"remarks":"Пример","outbounds":[{"protocol":"vless","settings":{"vnext":[{"address":"test.invalid","port":443,"users":[{"id":"00000000-0000-0000-0000-000000000000"}]}]},"streamSettings":{"network":"tcp","security":"tls"}}]}"#.into();
            let mut node = src.nodes[0].clone();
            node.name = "Пример".into();
            app.open_profile(src, node);
        }
        if name == "list" || name == "sources" {
            let mut extra = fixture();
            extra.meta.id = "second".into();
            extra.meta.title = Some("Вторая подписка".into());
            let mut nodes = extra.nodes[..2].to_vec();
            for n in &mut nodes {
                n.id.push_str("-second");
            }
            extra.nodes = Arc::new(nodes);
            app.lib.apply(extra);
        }
        app.lib.grid = name != "sources";
        for (i, country) in ["DE", "NL", "FI", "SE", "FR", "PL", "DE"]
            .iter()
            .enumerate()
        {
            app.lib
                .notes
                .entry(format!("preview-{i}"))
                .or_default()
                .country = country.to_string();
        }
        app.lib.theme = u8::from(name == "light");
        let size = if name.starts_with("phone") {
            [390, 820]
        } else if name.starts_with("small") {
            [348, 520]
        } else if name == "dpi200" {
            [510, 350]
        } else {
            [1080, 710]
        };
        let scale = if name == "dpi200" { 2. } else { 1.25 };
        let mut full = FullOutput::default();
        for j in 0..5 {
            let mut input = RawInput {
                focused: false,
                screen_rect: Some(Rect::from_min_size(
                    Pos2::ZERO,
                    vec2(size[0] as f32, size[1] as f32),
                )),
                time: Some(i as f64 * 2. + j as f64 * 0.25),
                ..Default::default()
            };
            input
                .viewports
                .get_mut(&ViewportId::ROOT)
                .unwrap()
                .native_pixels_per_point = Some(scale);
            full.append(ctx.run(input, |ctx| app.draw(ctx)));
        }
        let [width, height] = size.map(|v| (v as f32 * scale).round() as u32);
        draw_frame(&state, &ctx, full, name, width, height);
    }
}
fn draw_frame(
    state: &RenderState,
    ctx: &Context,
    full: FullOutput,
    name: &str,
    width: u32,
    height: u32,
) {
    let dev = &state.device;
    let q = &state.queue;
    let mut renderer = state.renderer.write();
    let size = gpu::Extent3d {
        width,
        height,
        depth_or_array_layers: 1,
    };
    let tex = dev.create_texture(&gpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: gpu::TextureDimension::D2,
        format: state.target_format,
        usage: gpu::TextureUsages::RENDER_ATTACHMENT | gpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = tex.create_view(&Default::default());
    let stride = (width * 4).next_multiple_of(gpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buf = dev.create_buffer(&gpu::BufferDescriptor {
        label: None,
        size: (stride * height) as u64,
        usage: gpu::BufferUsages::COPY_DST | gpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = dev.create_command_encoder(&Default::default());
    let screen = ScreenDescriptor {
        size_in_pixels: [width, height],
        pixels_per_point: full.pixels_per_point,
    };
    let jobs = ctx.tessellate(full.shapes, full.pixels_per_point);
    for (id, delta) in full.textures_delta.set {
        renderer.update_texture(dev, q, id, &delta);
    }
    let extra = renderer.update_buffers(dev, q, &mut encoder, &jobs, &screen);
    {
        let pass = encoder.begin_render_pass(&gpu::RenderPassDescriptor {
            label: None,
            color_attachments: &[Some(gpu::RenderPassColorAttachment {
                view: &view,
                depth_slice: None,
                resolve_target: None,
                ops: gpu::Operations {
                    load: gpu::LoadOp::Clear(gpu::Color::BLACK),
                    store: gpu::StoreOp::Store,
                },
            })],
            ..Default::default()
        });
        renderer.render(&mut pass.forget_lifetime(), &jobs, &screen);
    }
    encoder.copy_texture_to_buffer(
        tex.as_image_copy(),
        gpu::TexelCopyBufferInfo {
            buffer: &buf,
            layout: gpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(stride),
                rows_per_image: None,
            },
        },
        size,
    );
    q.submit(extra.into_iter().chain([encoder.finish()]));
    for id in full.textures_delta.free {
        renderer.free_texture(&id);
    }
    let slice = buf.slice(..);
    slice.map_async(gpu::MapMode::Read, |r| r.expect("map gallery frame"));
    dev.poll(gpu::PollType::wait_indefinitely())
        .expect("wait for GPU");
    let pixels = slice.get_mapped_range();
    let rgba: Vec<u8> = pixels
        .chunks_exact(stride as usize)
        .flat_map(|r| r[..width as usize * 4].iter().copied())
        .collect();
    image::save_buffer(
        format!("target/gallery/{name}.png"),
        &rgba,
        width,
        height,
        image::ColorType::Rgba8,
    )
    .expect("gallery capture");
}

#[cfg(test)]
mod ui_tests {
    use super::*;
    fn frame(app: &mut App, events: Vec<Event>) {
        let ctx = app.tx.1.clone();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 710.))),
            events,
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw(ctx));
    }
    fn tap(app: &mut App, x: f32, y: f32) {
        let pos = pos2(x, y);
        frame(app, vec![]);
        frame(app, vec![Event::PointerMoved(pos)]);
        for pressed in [true, false] {
            frame(
                app,
                vec![Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                }],
            );
        }
    }
    fn key(app: &mut App, key: Key, modifiers: Modifiers) {
        let ctx = app.tx.1.clone();
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1080., 710.))),
            modifiers,
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            }],
            ..Default::default()
        };
        let _ = ctx.run(input, |ctx| app.draw(ctx));
    }
    #[test]
    fn first_run_power_opens_import_and_escape_returns() {
        let mut app = App::with_ui(Context::default(), true);
        tap(&mut app, 540., 315.);
        assert_eq!(app.page, 7);
        key(&mut app, Key::Escape, Modifiers::NONE);
        assert_eq!(app.page, 0);
        assert!(app.writer.is_none() && !app.session.phase.live());
    }
    #[test]
    fn keyboard_search_and_favorites() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        frame(&mut app, vec![]);
        key(&mut app, Key::F, Modifiers::COMMAND);
        assert_eq!(app.page, 1);
        frame(&mut app, vec![Event::Text("бер".into())]);
        assert_eq!(app.filter, "бер");
        tap(&mut app, 919., 115.);
        assert!(!app.lib.grid);
        tap(&mut app, 920., 355.);
        assert!(app.lib.notes.get("preview-0").is_some_and(|n| n.favorite));
        assert_eq!(app.page, 1);
    }
    #[test]
    fn navigation_and_settings() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        tap(&mut app, 475., 32.);
        assert_eq!(app.page, 1);
        tap(&mut app, 919., 115.);
        assert!(!app.lib.grid);
        tap(&mut app, 615., 32.);
        assert_eq!(app.page, 3);
        tap(&mut app, 908., 32.);
        assert_eq!(app.page, 6);
        tap(&mut app, 333., 188.);
        assert_eq!(app.pref_tab, 1);
        tap(&mut app, 66., 32.);
        assert_eq!(app.page, 0);
        tap(&mut app, 1020., 675.);
        assert_eq!(app.page, 8);
        assert!(!app.checking && !app.busy);
    }
    #[test]
    fn gallery_power_never_starts_workers() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        tap(&mut app, 540., 315.);
        key(&mut app, Key::Escape, Modifiers::NONE);
        assert!(!app.session.phase.live());
        assert!(app.writer.is_none() && app.gallery);
    }

    #[test]
    fn source_tabs_filter_without_loading_any_subscription() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        app.go(1);
        tap(&mut app, 211., 173.);
        assert_eq!(app.group, "fixture");
        tap(&mut app, 111., 173.);
        assert!(app.group.is_empty() && !app.checking);
    }
    #[test]
    fn offline_settings_toggle_does_not_authorize_or_connect() {
        let mut app = App::with_ui(Context::default(), true);
        app.go(6);
        tap(&mut app, 333., 188.);
        tap(&mut app, 400., 326.);
        assert!(app.lib.policy.capture.tun() && !app.authorizing && !app.session.phase.live());
        tap(&mut app, 322., 435.);
        assert_eq!(app.lib.policy.tcp_stack, 2);
        tap(&mut app, 400., 262.);
        assert_eq!(app.lib.policy.capture, Capture::Local);
        assert!(app.writer.is_none());
    }
    #[test]
    fn home_server_and_route_open_separately() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        tap(&mut app, 460., 530.);
        assert_eq!(app.page, 1);
        app.go(0);
        tap(&mut app, 699., 530.);
        assert_eq!(app.page, 3);
        assert!(app.writer.is_none());
    }
    #[test]
    fn smart_wait_can_be_cancelled_before_any_connection() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        app.smart_loading = true;
        app.smart_wait = true;
        app.session.phase = Phase::Preparing;
        tap(&mut app, 540., 315.);
        assert!(!app.smart_wait && app.smart_loading && !app.session.phase.live());
        assert!(app.writer.is_none());
    }
    #[test]
    fn country_menu_updates_note_without_copying_subscription() {
        let mut app = App::with_ui(Context::default(), true);
        let mut source = fixture();
        source.text =
            "[Interface]\nAddress = 192.0.2.1/32\n[Peer]\nEndpoint = example.invalid:1234".into();
        app.lib.apply(source.clone());
        app.open_profile(source.clone(), source.nodes[0].clone());
        tap(&mut app, 210., 162.);
        assert!(Popup::is_any_open(&app.tx.1));
        tap(&mut app, 190., 220.);
        frame(&mut app, vec![Event::Text("Германия".into())]);
        frame(&mut app, vec![]);
        tap(&mut app, 190., 300.);
        assert_eq!(
            app.lib.notes.get("preview-0").map(|n| n.country.as_str()),
            Some("DE")
        );
        assert_eq!(app.lib.sources.len(), 1);
    }
    #[test]
    fn delete_dialog_can_cancel_then_remove_single_profile() {
        let mut app = App::with_ui(Context::default(), true);
        let mut src = fixture();
        src.nodes = Arc::new(vec![src.nodes[0].clone()]);
        app.lib.apply(src);
        app.go(1);
        let id = app.lib.selected.clone();
        app.delete_id = Some(id.clone());
        frame(&mut app, vec![]);
        key(&mut app, Key::Escape, Modifiers::NONE);
        assert!(app.delete_id.is_none());
        assert_eq!(app.lib.sources.len(), 1);
        app.delete_id = Some(id);
        tap(&mut app, 516., 419.);
        assert!(app.lib.sources.is_empty());
        assert!(app.lib.selected.is_empty() && app.writer.is_none());
    }
    #[test]
    fn delete_one_row_keeps_other_profiles() {
        let mut app = App::with_ui(Context::default(), true);
        let mut src = fixture();
        src.text = serde_json::to_string(
            &src.nodes
                .iter()
                .map(|n| serde_json::json!({"remarks":n.name,"outbounds":[]}))
                .collect::<Vec<_>>(),
        )
        .unwrap()
        .into();
        app.lib.apply(src);
        app.go(1);
        app.delete_id = Some(app.lib.selected.clone());
        tap(&mut app, 516., 419.);
        let kept = &app.lib.sources[0];
        assert_eq!(kept.nodes.len(), 6);
        assert!(!kept.text.contains("Берлин"));
        assert_eq!(app.lib.selected, "preview-1");
    }
    #[test]
    fn flags_follow_local_override_before_emoji() {
        let mut node = fixture().nodes[0].clone();
        node.name = "🇵🇱 Варшава".into();
        assert_eq!(map_route::code_for(&node, None), "PL");
        let note = Note {
            country: "DE".into(),
            ..Default::default()
        };
        assert_eq!(map_route::code_for(&node, Some(&note)), "DE");
        for iso in map_route::countries().keys() {
            assert!(flags::png(iso).is_some())
        }
    }
    #[test]
    fn settings_apps_and_back() {
        let mut app = App::with_ui(Context::default(), true);
        app.go(6);
        tap(&mut app, 300., 254.);
        assert_eq!(app.pref_tab, 3);
        key(&mut app, Key::Escape, Modifiers::NONE);
        assert_eq!((app.page, app.pref_tab), (6, 2));
    }
    #[test]
    fn expired_latency_does_not_crash_diagnostics() {
        let mut app = App::with_ui(Context::default(), true);
        app.lib.apply(fixture());
        app.go(8);
        let note = app.lib.notes.entry("preview-0".into()).or_default();
        note.samples = vec![431];
        note.measured = 1;
        frame(&mut app, vec![]);
        assert!(!app.checking);
    }
}
