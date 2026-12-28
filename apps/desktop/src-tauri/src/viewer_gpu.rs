//! Native swapchain presentation. No video pixels enter a webview.
use font8x8::UnicodeFonts;
use ss_video::{Frame, Surface, render};
use std::sync::Arc;
use tauri::Manager;

/// The drawable can be smaller than its containing window. Both the initial
/// surface and any replacement must refer to the same native target.
pub trait Target: Send + Sync + 'static {
    fn parent(&self) -> &tauri::Window;
    fn size(&self) -> Result<tauri::PhysicalSize<u32>, String>;
    /// Called only on the main thread.
    fn surface(
        self: Arc<Self>,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, String>;
}

impl Target for tauri::Window {
    fn parent(&self) -> &tauri::Window {
        self
    }

    fn size(&self) -> Result<tauri::PhysicalSize<u32>, String> {
        self.inner_size().map_err(|e| e.to_string())
    }

    fn surface(
        self: Arc<Self>,
        instance: &wgpu::Instance,
    ) -> Result<wgpu::Surface<'static>, String> {
        instance.create_surface(self).map_err(|e| e.to_string())
    }
}

pub struct Gpu {
    // Drop the surface before releasing the native target.
    surface: wgpu::Surface<'static>,
    target: Arc<dyn Target>,
    instance: wgpu::Instance,
    pub(super) device: wgpu::Device,
    pub(super) queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    renderer: render::Renderer,
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}
const SHADER: &str = "
@group(0) @binding(0) var image: texture_2d<f32>;
@group(0) @binding(1) var sample_image: sampler;
struct Vertex { @builtin(position) position: vec4<f32>, @location(0) uv: vec2<f32> }
@vertex fn vertex(@builtin(vertex_index) id: u32) -> Vertex {
 let uv=vec2<f32>(f32((id << 1u) & 2u), f32(id & 2u));
 var out: Vertex; out.position=vec4<f32>(uv.x*2.0-1.0,1.0-uv.y*2.0,0.0,1.0); out.uv=uv; return out;
}
@fragment fn fragment(v: Vertex) -> @location(0) vec4<f32> { return textureSample(image,sample_image,v.uv); }
";
/// The bind group layout and pipeline that draw one RGBA texture over the
/// whole surface.
fn overlay_pipeline(
    device: &wgpu::Device,
    format: wgpu::TextureFormat,
) -> (wgpu::BindGroupLayout, wgpu::RenderPipeline) {
    let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: None,
        entries: &[
            wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
                count: None,
            },
            wgpu::BindGroupLayoutEntry {
                binding: 1,
                visibility: wgpu::ShaderStages::FRAGMENT,
                ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                count: None,
            },
        ],
    });
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(SHADER.into()),
    });
    let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
        label: None,
        bind_group_layouts: &[Some(&layout)],
        immediate_size: 0,
    });
    let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: None,
        layout: Some(&pipeline_layout),
        vertex: wgpu::VertexState {
            module: &shader,
            entry_point: Some("vertex"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            buffers: &[],
        },
        fragment: Some(wgpu::FragmentState {
            module: &shader,
            entry_point: Some("fragment"),
            compilation_options: wgpu::PipelineCompilationOptions::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        multiview_mask: None,
        cache: None,
    });
    (layout, pipeline)
}
impl Gpu {
    pub async fn new(
        target: Arc<dyn Target>,
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
    ) -> Result<Self, String> {
        Self::with_features(target, instance, surface, wgpu::Features::empty()).await
    }

    pub async fn with_features(
        target: Arc<dyn Target>,
        instance: wgpu::Instance,
        surface: wgpu::Surface<'static>,
        required_features: wgpu::Features,
    ) -> Result<Self, String> {
        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                required_features,
                ..Default::default()
            })
            .await
            .map_err(|e| e.to_string())?;
        let size = target.size()?;
        let mut config = surface
            .get_default_config(&adapter, size.width.max(1), size.height.max(1))
            .ok_or("No surface configuration")?;
        if let Some(format) = surface
            .get_capabilities(&adapter)
            .formats
            .into_iter()
            .find(|f| !f.is_srgb())
        {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoNoVsync;
        config.desired_maximum_frame_latency = 1;
        surface.configure(&device, &config);
        let renderer = render::Renderer::new(&device, &queue, render::Config::new())
            .map_err(|e| e.to_string())?;
        let (layout, pipeline) = overlay_pipeline(&device, config.format);
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Ok(Self {
            surface,
            target,
            instance,
            device,
            queue,
            config,
            renderer,
            pipeline,
            layout,
            sampler,
        })
    }
    fn bind(&self, texture: &wgpu::Texture) -> wgpu::BindGroup {
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(
                        &texture.create_view(&wgpu::TextureViewDescriptor::default()),
                    ),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        })
    }
    fn text(&self, text: &str) -> wgpu::Texture {
        let text: String = text.chars().take(110).collect();
        // At most 110 characters of up to 4 bytes, so this cannot overflow.
        let width = u32::try_from(text.len()).map_or(8, |n| (n * 8).max(8));
        let height = 12;
        let mut pixels = vec![0_u8; (width * height * 4) as usize];
        for p in pixels.as_chunks_mut::<4>().0.iter_mut() {
            p.copy_from_slice(&[15, 20, 25, 240]);
        }
        for (i, c) in text.chars().enumerate() {
            if let Some(glyph) = font8x8::BASIC_FONTS.get(c) {
                for (y, row) in glyph.into_iter().enumerate() {
                    for x in 0..8 {
                        if row & (1 << x) != 0 {
                            let j = ((y + 2) * width as usize + i * 8 + x) * 4;
                            pixels[j..j + 4].copy_from_slice(&[230, 240, 250, 255]);
                        }
                    }
                }
            }
        }
        let size = wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        self.queue.write_texture(
            texture.as_image_copy(),
            &pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(width * 4),
                rows_per_image: Some(height),
            },
            size,
        );
        texture
    }
    pub fn recreate_surface(&mut self) -> Result<(), String> {
        let instance = self.instance.clone();
        let target = self.target.clone();
        let (send, receive) = std::sync::mpsc::sync_channel(1);
        self.target
            .parent()
            .app_handle()
            .run_on_main_thread(move || {
                let _ = send.send(target.surface(&instance));
            })
            .map_err(|e| e.to_string())?;
        self.surface = receive
            .recv_timeout(std::time::Duration::from_secs(2))
            .map_err(|e| e.to_string())??;
        self.surface.configure(&self.device, &self.config);
        Ok(())
    }

    /// Copy a GPU picture this device can't use directly. On Windows that is
    /// every captured one.
    fn picture(&mut self, frame: &Frame) -> Result<wgpu::Texture, String> {
        match self.renderer.render(frame) {
            Err(_) if !matches!(frame.surface, Surface::I420(_)) => {
                let pixels = frame.surface.to_i420().map_err(|e| e.to_string())?;
                let copy = Frame::new(frame.timestamp, Surface::I420(pixels.into_owned()));
                self.renderer.render(&copy)
            }
            drawn => drawn,
        }
        .map_err(|e| e.to_string())
    }

    pub fn draw(&mut self, frame: Option<&Frame>, text: Option<&str>) -> Result<(), String> {
        self.draw_timed(frame, text, None).map(drop)
    }

    /// Record optional GPU timestamps for the final pass. False indicates
    /// that the surface could not present this frame.
    pub fn draw_timed(
        &mut self,
        frame: Option<&Frame>,
        text: Option<&str>,
        timestamp_writes: Option<wgpu::RenderPassTimestampWrites<'_>>,
    ) -> Result<bool, String> {
        let size = self.target.size()?;
        if size.width == 0 || size.height == 0 {
            return Ok(false);
        }
        if (size.width, size.height) != (self.config.width, self.config.height) {
            self.config.width = size.width;
            self.config.height = size.height;
            self.surface.configure(&self.device, &self.config);
        }
        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(t)
            | wgpu::CurrentSurfaceTexture::Suboptimal(t) => t,
            wgpu::CurrentSurfaceTexture::Lost => {
                self.recreate_surface()?;
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Outdated => {
                self.surface.configure(&self.device, &self.config);
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                return Ok(false);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                return Err("GPU surface validation failed".into());
            }
        };
        let video = frame.map(|f| self.picture(f)).transpose()?;
        let video_bind = video.as_ref().map(|t| self.bind(t));
        let overlay = text.map(|t| self.text(t));
        let text_bind = overlay.as_ref().map(|t| self.bind(t));
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor::default());
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(&self.pipeline);
            if let (Some(f), Some(bind)) = (frame, video_bind.as_ref()) {
                let (x, y, w, h) =
                    aspect_fit(f.size().width, f.size().height, size.width, size.height);
                pass.set_viewport(x, y, w, h, 0.0, 1.0);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
            if let (Some(texture), Some(bind)) = (overlay.as_ref(), text_bind.as_ref()) {
                let w = (px(texture.width()) * 1.5).min(px(size.width));
                pass.set_viewport(0.0, 0.0, w, 18.0_f32.min(px(size.height)), 0.0, 1.0);
                pass.set_bind_group(0, bind, &[]);
                pass.draw(0..3, 0..1);
            }
        }
        self.queue.submit([encoder.finish()]);
        self.queue.present(output);
        Ok(true)
    }
}
/// A pixel dimension as a float. Exact: window and video sizes are far below
/// 2^24 pixels.
#[allow(
    clippy::cast_precision_loss,
    reason = "pixel dimensions are far below 2^24"
)]
fn px(value: u32) -> f32 {
    value as f32
}
pub fn aspect_fit(vw: u32, vh: u32, ww: u32, wh: u32) -> (f32, f32, f32, f32) {
    let scale = (px(ww) / px(vw.max(1))).min(px(wh) / px(vh.max(1)));
    let (w, h) = (px(vw) * scale, px(vh) * scale);
    ((px(ww) - w) / 2.0, (px(wh) - h) / 2.0, w, h)
}
#[cfg(test)]
mod tests {
    #[test]
    fn fit_keeps_portrait_and_landscape_centered() {
        assert_eq!(
            super::aspect_fit(1920, 1080, 800, 600),
            (0.0, 75.0, 800.0, 450.0)
        );
        assert_eq!(
            super::aspect_fit(100, 200, 800, 600),
            (250.0, 0.0, 300.0, 600.0)
        );
    }
}
