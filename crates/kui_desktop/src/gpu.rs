use std::{mem::size_of, sync::Arc};

use kui_core::{ATLAS_SIZE, Backend, Frame, Quad, Ui};
use winit::{event_loop::OwnedDisplayHandle, window::Window};

pub struct Gpu {
    window: Arc<Window>,
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
    painter: Painter,
}

struct Painter {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::RenderPipeline,
    bindings: wgpu::BindGroup,
    view: wgpu::Buffer,
    quads: wgpu::Buffer,
    atlas: wgpu::Texture,
}

const FLOATS_PER_QUAD: usize = size_of::<Quad>() / size_of::<f32>();

fn quad_bytes(quads: &[Quad]) -> Vec<u8> {
    let mut out = Vec::with_capacity(size_of_val(quads));
    for q in quads {
        let floats: [[f32; 4]; FLOATS_PER_QUAD / 4] = [q.rect, q.params, q.color, q.uv, q.clip];
        out.extend(floats.as_flattened().iter().flat_map(|f| f.to_ne_bytes()));
    }
    out
}

fn quad_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("quads"),
        size,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn open_device(instance: &wgpu::Instance, surface: Option<&wgpu::Surface>) -> (wgpu::Adapter, wgpu::Device, wgpu::Queue) {
    let options = wgpu::RequestAdapterOptions { compatible_surface: surface, ..Default::default() };
    let adapter = pollster::block_on(instance.request_adapter(&options)).expect("a GPU that wgpu supports");
    let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        required_limits: wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        ..Default::default()
    }))
    .expect("the GPU gives out a device");
    (adapter, device, queue)
}

impl Gpu {
    pub fn new(window: Arc<Window>, display: OwnedDisplayHandle) -> Self {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_with_display_handle(Box::new(display)));
        let surface = instance.create_surface(window.clone()).expect("the window can show GPU output");
        let (adapter, device, queue) = open_device(&instance, Some(&surface));
        let mut config = surface.get_default_config(&adapter, 1, 1).expect("the adapter was chosen for this surface");
        config.format = config.format.remove_srgb_suffix();
        config.present_mode = wgpu::PresentMode::AutoVsync;
        Self { window, surface, painter: Painter::new(device, queue, config.format), config }
    }
}

impl Painter {
    fn new(device: wgpu::Device, queue: wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::include_wgsl!("quad.wgsl"));
        let atlas = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("glyphs"),
            size: wgpu::Extent3d { width: ATLAS_SIZE as u32, height: ATLAS_SIZE as u32, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("view"),
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("quads"),
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: size_of::<Quad>() as u64,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4],
                })],
            },
            primitive: wgpu::PrimitiveState { topology: wgpu::PrimitiveTopology::TriangleStrip, ..Default::default() },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let bindings = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                wgpu::BindGroupEntry { binding: 0, resource: view.as_entire_binding() },
                wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&atlas.create_view(&Default::default())) },
            ],
        });
        let quads = quad_buffer(&device, 64 * size_of::<Quad>() as u64);
        Self { device, queue, pipeline, bindings, view, quads, atlas }
    }

    fn resize(&self, width: u32, height: u32, scale: f32) {
        let view = [width as f32 / scale, height as f32 / scale, scale, 0.0];
        self.queue.write_buffer(&self.view, 0, view.map(f32::to_ne_bytes).as_flattened());
    }

    fn upload(&mut self, frame: &Frame) {
        if let Some(rows) = frame.atlas_dirty {
            let size = wgpu::Extent3d { width: ATLAS_SIZE as u32, height: (rows.end - rows.start) as u32, depth_or_array_layers: 1 };
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.atlas,
                    mip_level: 0,
                    origin: wgpu::Origin3d { x: 0, y: rows.start as u32, z: 0 },
                    aspect: wgpu::TextureAspect::All,
                },
                &frame.atlas[rows.start * ATLAS_SIZE..rows.end * ATLAS_SIZE],
                wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(ATLAS_SIZE as u32), rows_per_image: None },
                size,
            );
        }
        let bytes = quad_bytes(frame.quads);
        if bytes.len() as u64 > self.quads.size() {
            self.quads = quad_buffer(&self.device, (bytes.len() as u64).next_power_of_two());
        }
        self.queue.write_buffer(&self.quads, 0, &bytes);
    }

    fn paint(&self, frame: &Frame, target: &wgpu::Texture) -> wgpu::CommandEncoder {
        let target = target.create_view(&Default::default());
        let mut encoder = self.device.create_command_encoder(&Default::default());
        let [r, g, b, a] = frame.background.0.map(f64::from);
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }), store: wgpu::StoreOp::Store },
            })],
            ..Default::default()
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.bindings, &[]);
        pass.set_vertex_buffer(0, self.quads.slice(..));
        pass.draw(0..4, 0..frame.quads.len() as u32);
        drop(pass);
        encoder
    }
}

impl Backend for Gpu {
    fn resize(&mut self, width: u32, height: u32, scale: f32) {
        (self.config.width, self.config.height) = (width.max(1), height.max(1));
        self.surface.configure(&self.painter.device, &self.config);
        self.painter.resize(self.config.width, self.config.height, scale);
    }

    fn draw(&mut self, frame: &Frame) -> bool {
        self.painter.upload(frame);
        let (texture, fits) = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(texture) => (texture, true),
            wgpu::CurrentSurfaceTexture::Suboptimal(texture) => (texture, false),
            wgpu::CurrentSurfaceTexture::Occluded => return true,
            _ => {
                self.surface.configure(&self.painter.device, &self.config);
                return false;
            }
        };
        let commands = self.painter.paint(frame, &texture.texture).finish();
        self.painter.queue.submit([commands]);
        self.window.pre_present_notify();
        self.painter.queue.present(texture);
        if !fits {
            self.surface.configure(&self.painter.device, &self.config);
        }
        true
    }
}

/// Draws one frame without a window and returns its RGBA bytes, row by row.
pub fn render_to_pixels(ui: &mut Ui, width: u32, height: u32, scale: f32) -> Vec<u8> {
    let (_, device, queue) = open_device(&wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle()), None);
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let size = wgpu::Extent3d { width, height, depth_or_array_layers: 1 };
    let target = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
        texture_binding_view_dimension: None,
    });
    let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let output = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: u64::from(row * height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut painter = Painter::new(device, queue, format);
    painter.resize(width, height, scale);
    ui.resize(width as f32 / scale, height as f32 / scale, scale);
    ui.restore_atlas();
    let frame = ui.frame(0.0);
    painter.upload(&frame);
    let mut commands = painter.paint(&frame, &target);
    let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(row), rows_per_image: None };
    commands.copy_texture_to_buffer(target.as_image_copy(), wgpu::TexelCopyBufferInfo { buffer: &output, layout }, size);
    painter.queue.submit([commands.finish()]);
    output.map_async(wgpu::MapMode::Read, .., |mapped| mapped.expect("the output buffer is readable"));
    painter.device.poll(wgpu::PollType::wait_indefinitely()).expect("the GPU finishes the frame");
    let mapped = output.get_mapped_range(..).expect("the output buffer was just mapped");
    mapped.chunks(row as usize).flat_map(|r| &r[..width as usize * 4]).copied().collect()
}
