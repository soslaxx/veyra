use eframe::egui::Ui;
// Full-bleed light field. One draw call, no CPU rasterization on resize.
use eframe::{
    egui_wgpu::{self, CallbackResources, ScreenDescriptor},
    wgpu::*,
};
struct Globe {
    pipeline: RenderPipeline,
    group: BindGroup,
    uniform: Buffer,
    srgb: bool,
}
pub fn install(state: &egui_wgpu::RenderState) {
    let device = &state.device;
    let shader = device.create_shader_module(ShaderModuleDescriptor {
        label: Some("Veyra / globe"),
        source: ShaderSource::Wgsl(include_str!("field.wgsl").into()),
    });
    let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some("Veyra / earth"),
        layout: None,
        vertex: VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            buffers: &[],
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            targets: &[Some(ColorTargetState {
                format: state.target_format,
                blend: None,
                write_mask: ColorWrites::ALL,
            })],
            compilation_options: Default::default(),
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    });
    let uniform = device.create_buffer(&BufferDescriptor {
        label: Some("Veyra / parameters"),
        size: 112,
        usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    });
    let mask = device.create_texture(&TextureDescriptor {
        label: Some("Natural Earth land mask"),
        size: Extent3d {
            width: 4096,
            height: 2048,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format: TextureFormat::R8Unorm,
        usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
        view_formats: &[],
    });
    let pixels = land();
    state.queue.write_texture(
        mask.as_image_copy(),
        &pixels,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(4096),
            rows_per_image: Some(2048),
        },
        mask.size(),
    );
    let view = mask.create_view(&Default::default());
    let group = device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            BindGroupEntry {
                binding: 0,
                resource: uniform.as_entire_binding(),
            },
            BindGroupEntry {
                binding: 1,
                resource: BindingResource::TextureView(&view),
            },
        ],
    });
    state.renderer.write().callback_resources.insert(Globe {
        pipeline,
        group,
        uniform,
        srgb: state.target_format.is_srgb(),
    });
}
pub struct Field(pub [f32; 28]);
impl egui_wgpu::CallbackTrait for Field {
    fn prepare(
        &self,
        _: &Device,
        q: &Queue,
        _: &ScreenDescriptor,
        _: &mut CommandEncoder,
        resources: &mut CallbackResources,
    ) -> Vec<CommandBuffer> {
        if let Some(p) = resources.get::<Globe>() {
            let mut args = self.0;
            args[15] = u8::from(p.srgb) as f32;
            let mut data = [0u8; 112];
            for (v, b) in args.iter().zip(data.chunks_exact_mut(4)) {
                b.copy_from_slice(&v.to_ne_bytes())
            }
            q.write_buffer(&p.uniform, 0, &data);
        }
        Vec::new()
    }
    fn paint(
        &self,
        _: eframe::egui::PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        resources: &CallbackResources,
    ) {
        if let Some(p) = resources.get::<Globe>() {
            pass.set_pipeline(&p.pipeline);
            pass.set_bind_group(0, &p.group, &[]);
            pass.draw(0..3, 0..1);
        }
    }
}
impl Field {
    pub fn paint(self, ui: &Ui, rect: eframe::egui::Rect) {
        ui.painter()
            .add(egui_wgpu::Callback::new_paint_callback(rect, self));
    }
}

// A single shared CPU copy also supplies the small previews in Appearance.
pub fn land() -> &'static [u8] {
    static MASK: std::sync::OnceLock<Vec<u8>> = std::sync::OnceLock::new();
    MASK.get_or_init(|| {
        let mut iter = include_bytes!("../../../assets/map/land.bin")
            .chunks_exact(2)
            .map(|p| u16::from_le_bytes([p[0], p[1]]) as usize);
        let mut data = vec![0; 4096 * 2048];
        for row in data.chunks_exact_mut(4096) {
            for _ in 0..iter.next().unwrap() / 2 {
                let a = iter.next().unwrap();
                let b = iter.next().unwrap();
                row[a..b].fill(255)
            }
        }
        data
    })
}
