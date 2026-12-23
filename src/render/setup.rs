//! Aygıt, dokular ve çizim hatları.

use crate::mesh::Vertex;
use crate::rng::Rng;
use crate::text;
use anyhow::{Context, Result, anyhow};
use image::{GrayImage, RgbImage};
use rayon::prelude::*;
use wgpu::*;

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const LDR: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub name: String,
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let instance = Instance::new(InstanceDescriptor::new_without_display_handle_from_env());
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::HighPerformance,
            ..Default::default()
        }))
        .context("uygun ekran kartı bulunamadı")?;
        let info = adapter.get_info();
        let limits = Limits { max_texture_dimension_2d: 8192, ..Limits::default() };
        let (device, queue) = pollster::block_on(
            adapter.request_device(&DeviceDescriptor { required_limits: limits, ..Default::default() }),
        )
        .context("ekran kartı açılamadı")?;
        Ok(Self { device, queue, name: format!("{} ({:?})", info.name, info.backend) })
    }
    pub fn encoder(&self) -> CommandEncoder {
        self.device.create_command_encoder(&Default::default())
    }
    fn stride(w: u32) -> u32 {
        (w * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT)
    }
    pub fn readback(&self, w: u32, h: u32) -> Buffer {
        self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: (Self::stride(w) * h) as u64,
            usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
            mapped_at_creation: false,
        })
    }
    pub fn copy(&self, enc: &mut CommandEncoder, tex: &Texture, buf: &Buffer, w: u32, h: u32) {
        let layout = TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(Self::stride(w)), rows_per_image: None };
        enc.copy_texture_to_buffer(
            tex.as_image_copy(),
            TexelCopyBufferInfo { buffer: buf, layout },
            Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        );
    }
    /// Eşlenmesi istenmiş tamponu bekler ve RGB'ye çevirir.
    pub fn pixels(&self, buf: &Buffer, w: u32, h: u32) -> Result<RgbImage> {
        self.device.poll(PollType::wait_indefinitely())?;
        let data = buf.get_mapped_range(..).map_err(|e| anyhow!("kare okunamadı: {e:?}"))?;
        let mut out = Vec::with_capacity((w * h * 3) as usize);
        for row in data.chunks(Self::stride(w) as usize) {
            out.extend(row[..w as usize * 4].as_chunks::<4>().0.iter().flat_map(|p| [p[0], p[1], p[2]]));
        }
        RgbImage::from_raw(w, h, out).context("kare boyutu tutmuyor")
    }
}

pub fn vertex_buffer(gpu: &Gpu, size: u64) -> Buffer {
    gpu.device.create_buffer(&BufferDescriptor {
        label: None,
        size: size.next_multiple_of(4).max(4),
        usage: BufferUsages::VERTEX | BufferUsages::INDEX | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

/// Gerektiğinde büyüyen köşe ve dizin tamponu.
pub struct Buffers {
    v: Buffer,
    i: Buffer,
    count: u32,
}

impl Buffers {
    pub fn new(gpu: &Gpu, v: u64, i: u64) -> Self {
        Self { v: vertex_buffer(gpu, v), i: vertex_buffer(gpu, i), count: 0 }
    }
    pub fn write(&mut self, gpu: &Gpu, v: &[u8], i: &[u32]) {
        let i: &[u8] = bytemuck::cast_slice(i);
        for (buf, data) in [(&mut self.v, v), (&mut self.i, i)] {
            let need = data.len() as u64;
            if need > buf.size() {
                *buf = vertex_buffer(gpu, need + need / 4);
            }
            gpu.queue.write_buffer(buf, 0, data);
        }
        self.count = i.len() as u32 / 4;
    }
    pub fn draw(&self, pass: &mut RenderPass) {
        if self.count > 0 {
            pass.set_vertex_buffer(0, self.v.slice(..));
            pass.set_index_buffer(self.i.slice(..), IndexFormat::Uint32);
            pass.draw_indexed(0..self.count, 0, 0..1);
        }
    }
}

pub fn depth_pass<'a>(enc: &'a mut CommandEncoder, view: &TextureView) -> RenderPass<'a> {
    enc.begin_render_pass(&RenderPassDescriptor {
        depth_stencil_attachment: Some(RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(Operations { load: LoadOp::Clear(1.0), store: StoreOp::Store }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

pub fn color_pass<'a>(
    enc: &'a mut CommandEncoder,
    view: &TextureView,
    depth: Option<&TextureView>,
    clear: bool,
) -> RenderPass<'a> {
    enc.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target: None,
            ops: Operations {
                load: if clear { LoadOp::Clear(Color::TRANSPARENT) } else { LoadOp::Load },
                store: StoreOp::Store,
            },
        })],
        // Ters derinlik: temiz değer 0.
        depth_stencil_attachment: depth.map(|view| RenderPassDepthStencilAttachment {
            view,
            depth_ops: Some(Operations { load: LoadOp::Clear(0.0), store: StoreOp::Discard }),
            stencil_ops: None,
        }),
        ..Default::default()
    })
}

pub struct Pipelines {
    globals: BindGroupLayout,
    world: BindGroupLayout,
    source: BindGroupLayout,
    mip_layout: BindGroupLayout,
    pub depth_static: RenderPipeline,
    pub depth_local: RenderPipeline,
    pub sky: RenderPipeline,
    pub model: RenderPipeline,
    pub trace: RenderPipeline,
    pub spray: RenderPipeline,
    pub finish: RenderPipeline,
    pub resolve: RenderPipeline,
    pub mip: RenderPipeline,
}

fn texture_entry(binding: u32, sample_type: TextureSampleType) -> BindGroupLayoutEntry {
    let ty = BindingType::Texture { sample_type, view_dimension: TextureViewDimension::D2, multisampled: false };
    BindGroupLayoutEntry { binding, visibility: ShaderStages::VERTEX_FRAGMENT, ty, count: None }
}
fn sampler_entry(binding: u32, ty: SamplerBindingType) -> BindGroupLayoutEntry {
    let visibility = ShaderStages::VERTEX_FRAGMENT;
    BindGroupLayoutEntry { binding, visibility, ty: BindingType::Sampler(ty), count: None }
}
const FLOAT: TextureSampleType = TextureSampleType::Float { filterable: true };

struct Build<'a> {
    module: &'a ShaderModule,
    layout: &'a [Option<&'a BindGroupLayout>],
    vs: &'a str,
    fs: Option<(&'a str, TextureFormat, Option<BlendState>)>,
    buffers: &'a [Option<VertexBufferLayout<'a>>],
    depth: Option<(CompareFunction, bool)>,
    constants: &'a [(&'a str, f64)],
    topology: PrimitiveTopology,
}

impl Build<'_> {
    fn done(self, device: &Device) -> RenderPipeline {
        let layout = device.create_pipeline_layout(&PipelineLayoutDescriptor {
            bind_group_layouts: self.layout,
            ..Default::default()
        });
        let options = PipelineCompilationOptions { constants: self.constants, ..Default::default() };
        let targets =
            self.fs.map(|f| [Some(ColorTargetState { format: f.1, blend: f.2, write_mask: ColorWrites::ALL })]);
        device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(self.vs),
            layout: Some(&layout),
            vertex: VertexState {
                module: self.module,
                entry_point: Some(self.vs),
                compilation_options: options,
                buffers: self.buffers,
            },
            primitive: PrimitiveState { topology: self.topology, ..Default::default() },
            depth_stencil: self.depth.map(|(compare, write)| DepthStencilState {
                format: DEPTH,
                depth_write_enabled: Some(write),
                depth_compare: Some(compare),
                stencil: Default::default(),
                bias: Default::default(),
            }),
            multisample: Default::default(),
            fragment: self.fs.as_ref().map(|f| FragmentState {
                module: self.module,
                entry_point: Some(f.0),
                compilation_options: Default::default(),
                targets: targets.as_ref().unwrap(),
            }),
            multiview_mask: None,
            cache: None,
        })
    }
}

const COMMON: &str = include_str!("shaders/common.wgsl");
const HOOKS: &str = include_str!("shaders/hooks.wgsl");

impl Pipelines {
    pub fn new(gpu: &Gpu, hooks: Option<&str>) -> Result<Self> {
        let d = &gpu.device;
        let globals = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[BindGroupLayoutEntry {
                binding: 0,
                visibility: ShaderStages::VERTEX_FRAGMENT,
                ty: BindingType::Buffer {
                    ty: BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let world = d.create_bind_group_layout(&BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                texture_entry(0, FLOAT),
                texture_entry(1, FLOAT),
                texture_entry(2, FLOAT),
                texture_entry(3, TextureSampleType::Depth),
                texture_entry(4, TextureSampleType::Depth),
                sampler_entry(5, SamplerBindingType::Filtering),
                sampler_entry(6, SamplerBindingType::Filtering),
                sampler_entry(7, SamplerBindingType::Comparison),
            ],
        });
        let pair = [texture_entry(0, FLOAT), sampler_entry(1, SamplerBindingType::Filtering)];
        let source = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &pair });
        let mip_layout = d.create_bind_group_layout(&BindGroupLayoutDescriptor { label: None, entries: &pair });

        let module = |parts: &[&str]| {
            d.create_shader_module(ShaderModuleDescriptor {
                label: None,
                source: ShaderSource::Wgsl(parts.join("\n").into()),
            })
        };
        // Sahnenin kendi WGSL'i hatalıysa panik yerine anlaşılır hata ver.
        let scope = d.push_error_scope(ErrorFilter::Validation);
        const WORLD: &str = include_str!("shaders/world.wgsl");
        let scene = module(&[
            COMMON,
            WORLD,
            hooks.unwrap_or(HOOKS),
            include_str!("shaders/faces.wgsl"),
            include_str!("shaders/model.wgsl"),
        ]);
        if hooks.is_some() {
            let before = COMMON.matches('\n').count() + WORLD.matches('\n').count() + 2;
            let info = pollster::block_on(scene.get_compilation_info());
            if let Some(m) = info.messages.iter().find(|m| m.message_type == CompilationMessageType::Error) {
                let line = m.location.map_or(0, |l| (l.line_number as usize).saturating_sub(before));
                return Err(anyhow!("scene.wgsl:{line}: {}", m.message));
            }
        }
        let depth = module(&[COMMON, include_str!("shaders/depth.wgsl")]);
        let post = module(&[COMMON, include_str!("shaders/finish.wgsl")]);
        let mips = module(&[include_str!("shaders/mip.wgsl")]);

        let attrs = vertex_attr_array![0 => Float32x3, 1 => Float32x3, 2 => Float32x3, 3 => Float32, 4 => Float32];
        let vertex = [Some(VertexBufferLayout {
            array_stride: size_of::<Vertex>() as u64,
            step_mode: VertexStepMode::Vertex,
            attributes: &attrs,
        })];
        let short = [attrs[0], attrs[3]];
        let depth_vertex = [Some(VertexBufferLayout { attributes: &short, ..vertex[0].clone().unwrap() })];
        let spray_attrs = vertex_attr_array![0 => Float32x3, 1 => Float32x4];
        let drops = [Some(VertexBufferLayout {
            array_stride: 28,
            step_mode: VertexStepMode::Instance,
            attributes: &spray_attrs,
        })];
        let blend = |src, dst| BlendComponent { src_factor: src, dst_factor: dst, operation: BlendOperation::Add };
        let over = BlendState {
            color: blend(BlendFactor::SrcAlpha, BlendFactor::OneMinusSrcAlpha),
            // Alfa uzaklığı taşır; parçacıklar onu bozmaz.
            alpha: blend(BlendFactor::Zero, BlendFactor::One),
        };
        let sum = BlendComponent {
            src_factor: BlendFactor::One,
            dst_factor: BlendFactor::One,
            operation: BlendOperation::Add,
        };

        let list = PrimitiveTopology::TriangleList;
        let both = [Some(&globals), Some(&world)];
        let to_source = [Some(&globals), Some(&source)];
        let shadow = |local: f64| {
            Build {
                module: &depth,
                layout: &[Some(&globals)],
                vs: "vs_depth",
                fs: None,
                buffers: &depth_vertex,
                depth: Some((CompareFunction::Less, true)),
                constants: &[("LOCAL", local)],
                topology: list,
            }
            .done(d)
        };
        let solid = |fs, format| {
            Build {
                module: &scene,
                layout: &both,
                vs: "vs_model",
                fs: Some((fs, format, None)),
                buffers: &vertex,
                depth: Some((CompareFunction::Greater, true)),
                constants: &[],
                topology: list,
            }
            .done(d)
        };
        let full = |module, layout, vs, fs, format, blend, depth| {
            Build {
                module,
                layout,
                vs,
                fs: Some((fs, format, blend)),
                buffers: &[],
                depth,
                constants: &[],
                topology: list,
            }
            .done(d)
        };
        let made = (
            shadow(0.0),
            shadow(1.0),
            full(&scene, &both, "vs_full", "fs_sky", HDR, None, Some((CompareFunction::Always, false))),
            solid("fs_model", HDR),
            solid("fs_trace", LDR),
            Build {
                module: &scene,
                layout: &both,
                vs: "vs_spray",
                fs: Some(("fs_spray", HDR, Some(over))),
                buffers: &drops,
                depth: Some((CompareFunction::Greater, false)),
                constants: &[],
                topology: PrimitiveTopology::TriangleStrip,
            }
            .done(d),
            full(&post, &to_source, "vs_full", "fs_finish", HDR, Some(BlendState { color: sum, alpha: sum }), None),
            full(&post, &to_source, "vs_full", "fs_resolve", LDR, None, None),
            full(&mips, &[Some(&mip_layout)], "vs", "fs", HDR, None, None),
        );
        if let Some(e) = pollster::block_on(scope.pop()) {
            return Err(anyhow!("gölgelendirici derlenemedi:\n{e}"));
        }
        let (depth_static, depth_local, sky, model, trace, spray, finish, resolve, mip) = made;
        Ok(Self {
            globals,
            world,
            source,
            mip_layout,
            depth_static,
            depth_local,
            sky,
            model,
            trace,
            spray,
            finish,
            resolve,
            mip,
        })
    }
}

/// Çizim yüzeyleri ve bağlama grupları.
pub struct Target {
    pub size: (u32, u32),
    pub actor_size: u32,
    pub uniform: Buffer,
    pub globals: BindGroup,
    pub world: BindGroup,
    pub sun: TextureView,
    pub actor: TextureView,
    pub depth: TextureView,
    pub image_base: TextureView,
    pub image_bind: BindGroup,
    /// Her mip düzeyi ve bir öncekini okuyan grup.
    pub mips: Vec<(TextureView, BindGroup)>,
    pub sum: TextureView,
    pub sum_bind: BindGroup,
    pub out: Texture,
    pub out_view: TextureView,
    pub trace: Texture,
    pub trace_view: TextureView,
}

const MIPS: u32 = 10;

fn texture(gpu: &Gpu, (w, h): (u32, u32), format: TextureFormat, mips: u32, usage: TextureUsages) -> Texture {
    gpu.device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d { width: w, height: h, depth_or_array_layers: 1 },
        mip_level_count: mips,
        sample_count: 1,
        dimension: TextureDimension::D2,
        format,
        usage,
        view_formats: &[],
        texture_binding_view_dimension: None,
    })
}

/// CPU'da kutu süzgeciyle mip zinciri kurup yükler. `ch` kanal sayısı 1 ya da 4.
fn upload(gpu: &Gpu, w: u32, h: u32, ch: usize, data: Vec<u8>) -> TextureView {
    let format = if ch == 1 { TextureFormat::R8Unorm } else { LDR };
    let levels = w.max(h).ilog2() + 1;
    let tex = texture(gpu, (w, h), format, levels, TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST);
    let (mut w, mut h, mut data) = (w as usize, h as usize, data);
    for level in 0..levels {
        gpu.queue.write_texture(
            TexelCopyTextureInfo { mip_level: level, ..tex.as_image_copy() },
            &data,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some((w * ch) as u32), rows_per_image: None },
            Extent3d { width: w as u32, height: h as u32, depth_or_array_layers: 1 },
        );
        let (nw, nh) = ((w / 2).max(1), (h / 2).max(1));
        let mut next = vec![0; nw * nh * ch];
        for y in 0..nh {
            for x in 0..nw {
                for c in 0..ch {
                    let at = |dx: usize, dy: usize| {
                        data[((2 * y + dy).min(h - 1) * w + (2 * x + dx).min(w - 1)) * ch + c] as u32
                    };
                    next[(y * nw + x) * ch + c] = ((at(0, 0) + at(1, 0) + at(0, 1) + at(1, 1) + 2) / 4) as u8;
                }
            }
        }
        (w, h, data) = (nw, nh, next);
    }
    tex.create_view(&Default::default())
}

/// Döşenebilir üç kanallı yumuşak gürültü.
fn noise_field() -> Vec<u8> {
    const N: usize = 1024;
    let mut rng = Rng::new(42);
    let raw: Vec<f32> = (0..N * N * 3).map(|_| rng.random_f32()).collect();
    let mut out = vec![255u8; N * N * 4];
    for (ch, sigma) in [13.0f32, 4.0, 1.3].into_iter().enumerate() {
        let radius = (4.0 * sigma + 0.5) as usize;
        let mut kernel: Vec<f32> =
            (0..=2 * radius).map(|i| (-0.5 * ((i as f32 - radius as f32) / sigma).powi(2)).exp()).collect();
        let total: f32 = kernel.iter().sum();
        kernel.iter_mut().for_each(|k| *k /= total);
        // Satırları süzüp devrik yazar; iki kez uygulanınca yön eski hâline döner.
        let pass = |src: &[f32]| -> Vec<f32> {
            let rows: Vec<Vec<f32>> = src
                .par_chunks(N)
                .map(|row| {
                    (0..N)
                        .map(|x| kernel.iter().enumerate().map(|(i, k)| k * row[(x + i + N - radius) % N]).sum())
                        .collect()
                })
                .collect();
            (0..N * N).map(|i| rows[i % N][i / N]).collect()
        };
        let one: Vec<f32> = raw.iter().skip(ch).step_by(3).copied().collect();
        let a = pass(&pass(&one));
        let mean = a.iter().map(|&x| x as f64).sum::<f64>() / a.len() as f64;
        let std = (a.iter().map(|&x| (x as f64 - mean).powi(2)).sum::<f64>() / a.len() as f64).sqrt();
        for (i, x) in a.iter().enumerate() {
            let x = 0.5 + (*x as f64 - 0.5) * 0.177 / std;
            out[i * 4 + ch] = (x * 255.0).clamp(0.0, 255.0) as u8;
        }
    }
    out
}

impl Target {
    pub fn new(gpu: &Gpu, p: &Pipelines, size: (u32, u32), out: (u32, u32), big: bool, signs: &[String]) -> Self {
        let d = &gpu.device;
        let attach = TextureUsages::RENDER_ATTACHMENT;
        let read = attach | TextureUsages::TEXTURE_BINDING;
        let copy = attach | TextureUsages::COPY_SRC;
        let view = |t: &Texture| t.create_view(&Default::default());
        let scale = if big { 2 } else { 1 };
        let actor_size = 2048 * scale;
        let sun = view(&texture(gpu, (4096 * scale, 4096 * scale), DEPTH, 1, read));
        let actor = view(&texture(gpu, (actor_size, actor_size), DEPTH, 1, read));

        let sampler = |mode, compare| {
            d.create_sampler(&SamplerDescriptor {
                address_mode_u: mode,
                address_mode_v: mode,
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                mipmap_filter: MipmapFilterMode::Linear,
                compare,
                ..Default::default()
            })
        };
        let clamp = sampler(AddressMode::ClampToEdge, None);
        let wrap = sampler(AddressMode::Repeat, None);
        let compare = sampler(AddressMode::ClampToEdge, Some(CompareFunction::LessEqual));

        let word = |i: usize| signs.get(i).map_or("", String::as_str);
        let mut title = GrayImage::new(2048, 180);
        text::centered(&mut title, 1024.0, 84.0, word(0), 144.0);
        let mut boards = GrayImage::new(1024, 432);
        text::centered(&mut boards, 512.0, 108.0, word(1), 174.0);
        text::centered(&mut boards, 512.0, 324.0, word(2), 174.0);
        let field = upload(gpu, 1024, 1024, 4, noise_field());
        let letters = upload(gpu, 2048, 180, 1, title.into_raw());
        let signs = upload(gpu, 1024, 432, 1, boards.into_raw());

        let uniform = d.create_buffer(&BufferDescriptor {
            label: None,
            size: size_of::<super::Globals>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let bind = |layout: &BindGroupLayout, items: Vec<BindingResource>| {
            let entries: Vec<_> = items
                .into_iter()
                .enumerate()
                .map(|(i, resource)| BindGroupEntry { binding: i as u32, resource })
                .collect();
            d.create_bind_group(&BindGroupDescriptor { label: None, layout, entries: &entries })
        };
        fn tex(v: &TextureView) -> BindingResource<'_> {
            BindingResource::TextureView(v)
        }
        let smp = BindingResource::Sampler;
        let globals = bind(&p.globals, vec![uniform.as_entire_binding()]);
        let world = bind(
            &p.world,
            vec![
                tex(&field),
                tex(&letters),
                tex(&signs),
                tex(&sun),
                tex(&actor),
                smp(&wrap),
                smp(&clamp),
                smp(&compare),
            ],
        );

        let image = texture(gpu, size, HDR, MIPS, read);
        let level = |base| {
            image.create_view(&TextureViewDescriptor {
                base_mip_level: base,
                mip_level_count: Some(1),
                ..Default::default()
            })
        };
        let whole = view(&image);
        let image_bind = bind(&p.source, vec![tex(&whole), smp(&clamp)]);
        let mips = (1..MIPS)
            .map(|i| {
                let above = level(i - 1);
                (level(i), bind(&p.mip_layout, vec![tex(&above), smp(&clamp)]))
            })
            .collect();
        let sum = view(&texture(gpu, size, HDR, 1, read));
        let sum_bind = bind(&p.source, vec![tex(&sum), smp(&clamp)]);
        let depth = view(&texture(gpu, size, DEPTH, 1, attach));
        let out = texture(gpu, out, LDR, 1, copy);
        let trace = texture(gpu, size, LDR, 1, copy);
        Self {
            size,
            actor_size,
            globals,
            world,
            uniform,
            sun,
            actor,
            depth,
            image_base: level(0),
            image_bind,
            mips,
            sum,
            sum_bind,
            out_view: view(&out),
            out,
            trace_view: view(&trace),
            trace,
        }
    }
}
