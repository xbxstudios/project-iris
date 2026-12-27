//! The graphics card through Vulkan or OpenGL: the picture passes, and copying results back to normal memory.
use crate::look::Params;
use anyhow::{anyhow, Context, Result};
use std::{collections::HashMap, sync::Mutex};
use wgpu::*;

pub struct Gpu {
    dev: Device,
    queue: Queue,
    sampler: Sampler,
    consts: Buffer,
    adjust: RenderPipeline,
    show: RenderPipeline,
    glow: RenderPipeline,
    luma: RenderPipeline,
    color: RenderPipeline,
    stages: Mutex<HashMap<u64, Buffer>>,
}
#[derive(Clone, Copy)]
pub enum Pass {
    Show,
    Glow,
    Luma,
    Color,
}
/// A texture passes draw into, with a view of each of its smaller copies.
pub struct Target {
    tex: Texture,
    levels: Vec<TextureView>,
    all: TextureView,
    pub size: (u32, u32),
}

fn bytes(f: TextureFormat) -> u32 {
    match f {
        TextureFormat::R8Unorm => 1,
        TextureFormat::Rg8Unorm => 2,
        _ => 4,
    }
}
fn extent((width, height): (u32, u32)) -> Extent3d {
    Extent3d { width, height, depth_or_array_layers: 1 }
}

impl Gpu {
    pub fn new() -> Result<Self> {
        let mut d = InstanceDescriptor::new_without_display_handle();
        d.backends = Backends::VULKAN | Backends::GL;
        // Every output is copied to normal memory, which costs less on the graphics unit beside the processor.
        let a = pollster::block_on(Instance::new(d).request_adapter(&RequestAdapterOptions {
            power_preference: PowerPreference::LowPower,
            ..Default::default()
        }))
        .context("no usable graphics card")?;
        log::info!("graphics card: {}", a.get_info().name);
        let (dev, queue) = pollster::block_on(a.request_device(&DeviceDescriptor {
            required_limits: Limits::downlevel_defaults().using_resolution(a.limits()),
            ..Default::default()
        }))
        .context("no usable graphics card")?;
        let m = dev.create_shader_module(ShaderModuleDescriptor {
            label: None,
            source: ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });
        let pipe = |entry: &str, format: TextureFormat| {
            dev.create_render_pipeline(&RenderPipelineDescriptor {
                label: Some(entry),
                layout: None,
                vertex: VertexState {
                    module: &m,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(FragmentState {
                    module: &m,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    targets: &[Some(format.into())],
                }),
                multiview_mask: None,
                cache: None,
            })
        };
        let sampler = dev.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            mipmap_filter: MipmapFilterMode::Linear,
            ..Default::default()
        });
        let consts = dev.create_buffer(&BufferDescriptor {
            label: None,
            size: size_of::<Params>() as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        Ok(Self {
            adjust: pipe("adjust", TextureFormat::Bgra8Unorm),
            show: pipe("show", TextureFormat::Bgra8Unorm),
            glow: pipe("glow", TextureFormat::Bgra8Unorm),
            luma: pipe("luma", TextureFormat::R8Unorm),
            color: pipe("color", TextureFormat::Rg8Unorm),
            sampler,
            consts,
            dev,
            queue,
            stages: Default::default(),
        })
    }

    /// `levels` counts the smaller copies, each half the size of the one before.
    pub fn target(&self, size: (u32, u32), format: TextureFormat, levels: u32) -> Target {
        let n = (levels + 1).min(size.0.max(size.1).ilog2() + 1);
        let tex = self.dev.create_texture(&TextureDescriptor {
            label: None,
            size: extent(size),
            mip_level_count: n,
            sample_count: 1,
            dimension: TextureDimension::D2,
            format,
            usage: TextureUsages::RENDER_ATTACHMENT
                | TextureUsages::TEXTURE_BINDING
                | TextureUsages::COPY_SRC
                | TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let levels = (0..n)
            .map(|l| {
                tex.create_view(&TextureViewDescriptor {
                    base_mip_level: l,
                    mip_level_count: Some(1),
                    ..Default::default()
                })
            })
            .collect();
        Target { all: tex.create_view(&Default::default()), levels, tex, size }
    }
    pub fn upload(&self, t: &Target, data: &[u8], stride: u32) {
        self.queue.write_texture(
            t.tex.as_image_copy(),
            data,
            TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(stride), rows_per_image: None },
            extent(t.size),
        );
    }

    fn draw(
        &self,
        e: &mut CommandEncoder,
        to: &TextureView,
        area: Option<[f32; 4]>,
        clear: f64,
        pipe: &RenderPipeline,
        group: &BindGroup,
    ) {
        let color = Color { r: clear, g: clear, b: clear, a: 1.0 };
        let mut p = e.begin_render_pass(&RenderPassDescriptor {
            color_attachments: &[Some(RenderPassColorAttachment {
                view: to,
                depth_slice: None,
                resolve_target: None,
                ops: Operations { load: LoadOp::Clear(color), store: StoreOp::Store },
            })],
            ..Default::default()
        });
        if let Some([x, y, w, h]) = area {
            p.set_viewport(x, y, w, h, 0.0, 1.0);
        }
        p.set_pipeline(pipe);
        p.set_bind_group(0, group, &[]);
        p.draw(0..3, 0..1);
    }
    fn group(&self, pipe: &RenderPipeline, more: &[BindGroupEntry], picture: &TextureView) -> BindGroup {
        let mut entries = vec![
            BindGroupEntry { binding: 0, resource: BindingResource::Sampler(&self.sampler) },
            BindGroupEntry { binding: 1, resource: BindingResource::TextureView(picture) },
        ];
        entries.extend_from_slice(more);
        self.dev.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipe.get_bind_group_layout(0),
            entries: &entries,
        })
    }

    /// The adjustment pass: camera planes in, finished picture and its smaller copies out.
    pub fn develop(&self, planes: &[Target; 2], to: &Target, p: &Params) {
        self.queue.write_buffer(&self.consts, 0, p.bytes());
        let mut e = self.dev.create_command_encoder(&Default::default());
        let g = self.group(
            &self.adjust,
            &[
                BindGroupEntry { binding: 2, resource: BindingResource::TextureView(&planes[1].all) },
                BindGroupEntry { binding: 3, resource: self.consts.as_entire_binding() },
            ],
            &planes[0].all,
        );
        self.draw(&mut e, &to.levels[0], None, 0.0, &self.adjust, &g);
        for l in to.levels.windows(2) {
            self.draw(&mut e, &l[1], None, 0.0, &self.show, &self.group(&self.show, &[], &l[0]));
        }
        self.queue.submit([e.finish()]);
    }
    /// Draws a finished picture into part of the target and fills the rest with `clear`.
    pub fn paint(&self, pass: Pass, from: &Target, to: &Target, area: [f32; 4], clear: f64) {
        let pipe = match pass {
            Pass::Show => &self.show,
            Pass::Glow => &self.glow,
            Pass::Luma => &self.luma,
            Pass::Color => &self.color,
        };
        let mut e = self.dev.create_command_encoder(&Default::default());
        self.draw(&mut e, &to.levels[0], Some(area), clear, pipe, &self.group(pipe, &[], &from.all));
        self.queue.submit([e.finish()]);
    }

    /// Copies targets into normal memory one after another, without gaps between rows. Waits for the card once.
    pub fn read(&self, from: &[&Target], out: &mut [u8]) -> Result<()> {
        // The card wants rows at multiples of 256 bytes.
        let plan: Vec<_> = from
            .iter()
            .scan(0u64, |at, t| {
                let (row, start) = (t.size.0 * bytes(t.tex.format()), *at);
                let wide = row.next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
                *at += wide as u64 * t.size.1 as u64;
                Some((*t, row as usize, wide, start))
            })
            .collect();
        let size = plan.last().map_or(0, |(t, _, wide, start)| start + *wide as u64 * t.size.1 as u64);
        let mut stages = self.stages.lock().unwrap();
        // Sizes change while a window is dragged, so only a few buffers are kept.
        if stages.len() > 6 && !stages.contains_key(&size) {
            stages.clear();
        }
        let stage = stages.entry(size).or_insert_with(|| {
            self.dev.create_buffer(&BufferDescriptor {
                label: None,
                size,
                usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
                mapped_at_creation: false,
            })
        });
        let mut e = self.dev.create_command_encoder(&Default::default());
        for (t, _, wide, offset) in &plan {
            e.copy_texture_to_buffer(
                t.tex.as_image_copy(),
                TexelCopyBufferInfo {
                    buffer: stage,
                    layout: TexelCopyBufferLayout { offset: *offset, bytes_per_row: Some(*wide), rows_per_image: None },
                },
                extent(t.size),
            );
        }
        self.queue.submit([e.finish()]);
        let (tx, rx) = std::sync::mpsc::channel();
        stage.map_async(MapMode::Read, .., move |r| {
            let _ = tx.send(r);
        });
        self.dev.poll(PollType::wait_indefinitely())?;
        rx.recv().map_err(|_| anyhow!("the graphics card did not answer"))??;
        {
            let m = stage.get_mapped_range(..)?;
            let mut out = out;
            for (t, row, wide, start) in &plan {
                let (now, rest) = out.split_at_mut(row * t.size.1 as usize);
                for (to, from) in now.chunks_exact_mut(*row).zip(m[*start as usize..].chunks(*wide as usize)) {
                    to.copy_from_slice(&from[..*row]);
                }
                out = rest;
            }
        }
        stage.unmap();
        Ok(())
    }
}
