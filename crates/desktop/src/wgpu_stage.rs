//! Native in-process `wgpu` DX12 (Windows) / Vulkan (Linux) video stage renderer.
//!
//! Renders decoded RGBA video frames directly on the host GPU into a swapchain
//! owned by the main desktop executable (`Numera Video Sub Finder.exe`).
//! This achieves two goals simultaneously:
//! 1. Zero-encode, low-latency frame presentation during scrubbing and arrow-key
//!    stepping (raw RGBA uploaded straight to a GPU texture).
//! 2. Native `IDXGISwapChain::Present` inside the main executable so hardware
//!    overlays (such as the NVIDIA Overlay) recognize the app cleanly.
//!
//! When `--features e2e`, `NVSF_DISABLE_WGPU=1`, or no hardware adapter is
//! present, the stage stays inactive and the frontend seamlessly falls back to
//! its Canvas2D / WebGL2 renderer.

use serde::{Deserialize, Serialize};
use std::sync::{Arc, Mutex};

const SHADER_WGSL: &str = r#"
struct Uniforms {
    // Normalized NDC rect: center (xy), half-size (zw)
    rect_center_half: vec4<f32>,
    // cos(rad), sin(rad), viewport aspect (w/h), frame aspect (fw/fh)
    xform: vec4<f32>,
    // uv offset (xy), uv scale (zw) for pan/zoom
    uv_xform: vec4<f32>,
};

@group(0) @binding(0) var frame_tex: texture_2d<f32>;
@group(0) @binding(1) var frame_samp: sampler;
@group(0) @binding(2) var<uniform> u: Uniforms;

struct VsOut {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
};

@vertex
fn vs_main(@builtin(vertex_index) idx: u32) -> VsOut {
    var corners = array<vec2<f32>, 4>(
        vec2<f32>(-1.0,  1.0),
        vec2<f32>( 1.0,  1.0),
        vec2<f32>(-1.0, -1.0),
        vec2<f32>( 1.0, -1.0),
    );
    let c = corners[idx];
    let local = c * u.rect_center_half.zw;
    // Rotate in aspect-corrected pixel space so rotation never shears the video.
    let aspect = max(u.xform.z, 0.001);
    let px = vec2<f32>(local.x * aspect, local.y);
    let rot = vec2<f32>(
        px.x * u.xform.x - px.y * u.xform.y,
        px.x * u.xform.y + px.y * u.xform.x,
    );
    let ndc = vec2<f32>(rot.x / aspect, rot.y) + u.rect_center_half.xy;

    var out: VsOut;
    out.pos = vec4<f32>(ndc, 0.0, 1.0);
    let base_uv = vec2<f32>(c.x * 0.5 + 0.5, 0.5 - c.y * 0.5);
    out.uv = base_uv * u.uv_xform.zw + u.uv_xform.xy;
    return out;
}

@fragment
fn fs_main(in: VsOut) -> @location(0) vec4<f32> {
    if (in.uv.x < 0.0 || in.uv.x > 1.0 || in.uv.y < 0.0 || in.uv.y > 1.0) {
        return vec4<f32>(0.0, 0.0, 0.0, 0.0);
    }
    return textureSample(frame_tex, frame_samp, in.uv);
}
"#;

#[repr(C)]
#[derive(Clone, Copy, Debug)]
struct Uniforms {
    rect_center_half: [f32; 4],
    xform: [f32; 4],
    uv_xform: [f32; 4],
}

impl Uniforms {
    fn as_bytes(&self) -> &[u8] {
        // SAFETY: `Uniforms` is `#[repr(C)]` plain `f32` data with no padding or pointers.
        unsafe {
            std::slice::from_raw_parts(
                (self as *const Self).cast::<u8>(),
                std::mem::size_of::<Self>(),
            )
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub struct WgpuStatus {
    pub active: bool,
    pub backend: String,
    pub adapter: String,
    pub driver: String,
    pub has_frame: bool,
    pub frame_width: u32,
    pub frame_height: u32,
    pub reason: Option<String>,
}

impl WgpuStatus {
    pub fn inactive(reason: impl Into<String>) -> Self {
        Self {
            active: false,
            backend: "webview".into(),
            adapter: String::new(),
            driver: String::new(),
            has_frame: false,
            frame_width: 0,
            frame_height: 0,
            reason: Some(reason.into()),
        }
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct ViewportParams {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub window_width: f32,
    pub window_height: f32,
    pub zoom: f32,
    pub pan_x: f32,
    pub pan_y: f32,
    pub rotation_deg: f32,
    pub bg_r: f32,
    pub bg_g: f32,
    pub bg_b: f32,
    pub visible: bool,
}

impl Default for ViewportParams {
    fn default() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            width: 0.0,
            height: 0.0,
            window_width: 1440.0,
            window_height: 900.0,
            zoom: 1.0,
            pan_x: 0.0,
            pan_y: 0.0,
            rotation_deg: 0.0,
            bg_r: 0.075,
            bg_g: 0.082,
            bg_b: 0.098,
            visible: false,
        }
    }
}

struct GpuCore {
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    pipeline: wgpu::RenderPipeline,
    sampler: wgpu::Sampler,
    bind_group_layout: wgpu::BindGroupLayout,
    uniform_buf: wgpu::Buffer,
    frame_tex: Option<(wgpu::Texture, wgpu::BindGroup, u32, u32)>,
    viewport: ViewportParams,
    info: wgpu::AdapterInfo,
}

impl GpuCore {
    fn ensure_frame_texture(&mut self, w: u32, h: u32) {
        let same = self
            .frame_tex
            .as_ref()
            .is_some_and(|(_, _, tw, th)| *tw == w && *th == h);
        if same {
            return;
        }
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("nvsf-video-frame"),
            size: wgpu::Extent3d {
                width: w.max(1),
                height: h.max(1),
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = tex.create_view(&wgpu::TextureViewDescriptor::default());
        let bind_group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("nvsf-video-bg"),
            layout: &self.bind_group_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: self.uniform_buf.as_entire_binding(),
                },
            ],
        });
        self.frame_tex = Some((tex, bind_group, w, h));
    }

    fn upload_rgba(&mut self, w: u32, h: u32, rgba: &[u8]) {
        if w == 0 || h == 0 || rgba.len() != (w as usize) * (h as usize) * 4 {
            return;
        }
        self.ensure_frame_texture(w, h);
        if let Some((tex, _, _, _)) = &self.frame_tex {
            self.queue.write_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: tex,
                    mip_level: 0,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(w * 4),
                    rows_per_image: Some(h),
                },
                wgpu::Extent3d {
                    width: w,
                    height: h,
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    fn resize(&mut self, width: u32, height: u32) {
        let w = width.max(1);
        let h = height.max(1);
        if self.config.width == w && self.config.height == h {
            return;
        }
        self.config.width = w;
        self.config.height = h;
        self.surface.configure(&self.device, &self.config);
    }

    fn render(&mut self) {
        let vp = &self.viewport;
        let win_w = vp.window_width.max(1.0);
        let win_h = vp.window_height.max(1.0);
        let frame_dims = self.frame_tex.as_ref().map(|(_, _, w, h)| (*w, *h));

        if let Some((fw, fh)) = frame_dims {
            let vp_w = vp.width.max(1.0);
            let vp_h = vp.height.max(1.0);
            let stage_cx = ((vp.x + vp_w * 0.5) / win_w) * 2.0 - 1.0;
            let stage_cy = 1.0 - ((vp.y + vp_h * 0.5) / win_h) * 2.0;

            // Fit video inside stage rectangle preserving aspect ratio.
            let frame_aspect = fw as f32 / fh.max(1) as f32;
            let stage_aspect = vp_w / vp_h;
            let (fit_w, fit_h) = if frame_aspect > stage_aspect {
                (vp_w, vp_w / frame_aspect)
            } else {
                (vp_h * frame_aspect, vp_h)
            };
            let zoom = vp.zoom.clamp(0.05, 16.0);
            let draw_w = fit_w * zoom;
            let draw_h = fit_h * zoom;
            let half_w = draw_w / win_w;
            let half_h = draw_h / win_h;
            let pan_nx = (vp.pan_x / win_w) * 2.0;
            let pan_ny = -(vp.pan_y / win_h) * 2.0;
            let rad = vp.rotation_deg.to_radians();
            let uniforms = Uniforms {
                rect_center_half: [stage_cx + pan_nx, stage_cy + pan_ny, half_w, half_h],
                xform: [rad.cos(), rad.sin(), win_w / win_h, frame_aspect],
                uv_xform: [0.0, 0.0, 1.0, 1.0],
            };
            self.queue
                .write_buffer(&self.uniform_buf, 0, uniforms.as_bytes());
        }

        let output = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                return;
            }
            _ => return,
        };
        let view = output
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("nvsf-frame-enc"),
            });
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("nvsf-stage-pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: f64::from(vp.bg_r.clamp(0.0, 1.0)),
                            g: f64::from(vp.bg_g.clamp(0.0, 1.0)),
                            b: f64::from(vp.bg_b.clamp(0.0, 1.0)),
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            if vp.visible
                && vp.width > 1.0
                && vp.height > 1.0
                && let Some((_, bg, _, _)) = &self.frame_tex
            {
                let sx = (vp.x.max(0.0) as u32).min(self.config.width.saturating_sub(1));
                let sy = (vp.y.max(0.0) as u32).min(self.config.height.saturating_sub(1));
                let sw = (vp.width.max(1.0) as u32).min(self.config.width.saturating_sub(sx));
                let sh = (vp.height.max(1.0) as u32).min(self.config.height.saturating_sub(sy));
                if sw > 0 && sh > 0 {
                    pass.set_scissor_rect(sx, sy, sw, sh);
                    pass.set_pipeline(&self.pipeline);
                    pass.set_bind_group(0, bg, &[]);
                    pass.draw(0..4, 0..1);
                }
            }
        }
        self.queue.submit(std::iter::once(encoder.finish()));
        self.queue.present(output);
    }
}

#[derive(Clone)]
pub struct WgpuStage {
    core: Arc<Mutex<Option<GpuCore>>>,
    status: Arc<Mutex<WgpuStatus>>,
}

impl WgpuStage {
    pub fn disabled(reason: &str) -> Self {
        Self {
            core: Arc::new(Mutex::new(None)),
            status: Arc::new(Mutex::new(WgpuStatus::inactive(reason))),
        }
    }

    /// Initialize `wgpu` on the main desktop window handle.
    ///
    /// # Safety
    /// Caller ensures `window` outlives the returned `WgpuStage` (we explicitly
    /// call `shutdown()` before the Tauri window closes/exits).
    pub fn attach(window: &tauri::WebviewWindow, log: &nvsf_app::logging::Log) -> Self {
        if cfg!(feature = "e2e") {
            return Self::disabled("e2e-mode");
        }
        if std::env::var_os("NVSF_DISABLE_WGPU").is_some_and(|v| v == "1") {
            return Self::disabled("env-disabled");
        }
        match Self::try_init(window) {
            Ok(core) => {
                let info = core.info.clone();
                let backend = format!("{:?}", info.backend);
                log.event(
                    "INFO",
                    "WGPU",
                    &format!(
                        "Active backend={backend} adapter=\"{}\" driver=\"{}\"",
                        info.name, info.driver
                    ),
                );
                let status = WgpuStatus {
                    active: true,
                    backend,
                    adapter: info.name,
                    driver: info.driver,
                    has_frame: false,
                    frame_width: 0,
                    frame_height: 0,
                    reason: None,
                };
                Self {
                    core: Arc::new(Mutex::new(Some(core))),
                    status: Arc::new(Mutex::new(status)),
                }
            }
            Err(reason) => {
                log.event(
                    "WARNING",
                    "WGPU",
                    &format!("Inactive, using WebView fallback: {reason}"),
                );
                Self::disabled(&reason)
            }
        }
    }

    fn try_init(window: &tauri::WebviewWindow) -> std::result::Result<GpuCore, String> {
        use raw_window_handle::{HasDisplayHandle, HasWindowHandle};
        let backends = if cfg!(windows) {
            wgpu::Backends::DX12
        } else if cfg!(target_os = "macos") {
            wgpu::Backends::METAL
        } else {
            wgpu::Backends::VULKAN
        };
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends,
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let raw_window = window
            .window_handle()
            .map_err(|e| format!("window handle unavailable: {e}"))?
            .as_raw();
        let raw_display = window
            .display_handle()
            .map_err(|e| format!("display handle unavailable: {e}"))?
            .as_raw();
        // SAFETY: `WgpuStage::shutdown` drops the surface before window destruction.
        let surface = unsafe {
            instance
                .create_surface_unsafe(wgpu::SurfaceTargetUnsafe::RawHandle {
                    raw_display_handle: Some(raw_display),
                    raw_window_handle: raw_window,
                })
                .map_err(|e| format!("create_surface failed: {e}"))?
        };
        let adapter = tauri::async_runtime::block_on(instance.request_adapter(
            &wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                compatible_surface: Some(&surface),
                force_fallback_adapter: false,
                apply_limit_buckets: false,
            },
        ))
        .map_err(|e| format!("no hardware GPU adapter: {e}"))?;
        let info = adapter.get_info();
        if info.device_type == wgpu::DeviceType::Cpu {
            return Err("only software CPU adapter available".into());
        }
        let (device, queue) =
            tauri::async_runtime::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
                label: Some("nvsf-wgpu-device"),
                ..Default::default()
            }))
            .map_err(|e| format!("request_device failed: {e}"))?;

        let size = window.inner_size().unwrap_or(tauri::PhysicalSize {
            width: 1440,
            height: 900,
        });
        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| {
                matches!(
                    f,
                    wgpu::TextureFormat::Bgra8UnormSrgb | wgpu::TextureFormat::Rgba8UnormSrgb
                )
            })
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| "surface has no supported formats".to_string())?;
        let present_mode = if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else {
            wgpu::PresentMode::Fifo
        };
        let alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Opaque);
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width.max(1),
            height: size.height.max(1),
            present_mode,
            alpha_mode,
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);

        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("nvsf-video-shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER_WGSL.into()),
        });
        let bind_group_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("nvsf-video-bgl"),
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
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::VERTEX,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("nvsf-video-pl"),
            bind_group_layouts: &[Some(&bind_group_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("nvsf-video-pipeline"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs_main"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs_main"),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        let uniform_buf = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("nvsf-video-uniforms"),
            size: std::mem::size_of::<Uniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut core = GpuCore {
            surface,
            device,
            queue,
            config,
            pipeline,
            sampler,
            bind_group_layout,
            uniform_buf,
            frame_tex: None,
            viewport: ViewportParams::default(),
            info,
        };
        // Present an initial frame immediately so IDXGISwapChain::Present triggers
        // hardware overlays on startup.
        core.render();
        Ok(core)
    }

    pub fn is_active(&self) -> bool {
        self.status.lock().is_ok_and(|s| s.active)
    }

    pub fn status(&self) -> WgpuStatus {
        self.status
            .lock()
            .map(|s| s.clone())
            .unwrap_or_else(|_| WgpuStatus::inactive("lock-poisoned"))
    }

    pub fn resize(&self, width: u32, height: u32) {
        if let Ok(mut guard) = self.core.lock()
            && let Some(core) = guard.as_mut()
        {
            core.resize(width, height);
            core.render();
        }
    }

    pub fn update_viewport(&self, params: ViewportParams) {
        if let Ok(mut guard) = self.core.lock()
            && let Some(core) = guard.as_mut()
        {
            core.viewport = params;
            core.render();
        }
    }

    pub fn present_rgba(&self, width: u32, height: u32, rgba: &[u8]) -> bool {
        let Ok(mut guard) = self.core.lock() else {
            return false;
        };
        let Some(core) = guard.as_mut() else {
            return false;
        };
        core.upload_rgba(width, height, rgba);
        core.render();
        if let Ok(mut s) = self.status.lock() {
            s.has_frame = true;
            s.frame_width = width;
            s.frame_height = height;
        }
        true
    }

    pub fn clear_frame(&self) {
        if let Ok(mut guard) = self.core.lock()
            && let Some(core) = guard.as_mut()
        {
            core.frame_tex = None;
            core.render();
        }
        if let Ok(mut s) = self.status.lock() {
            s.has_frame = false;
            s.frame_width = 0;
            s.frame_height = 0;
        }
    }

    pub fn shutdown(&self) {
        if let Ok(mut guard) = self.core.lock() {
            guard.take();
        }
        if let Ok(mut s) = self.status.lock() {
            s.active = false;
        }
    }
}

#[tauri::command]
pub fn wgpu_status(stage: tauri::State<'_, WgpuStage>) -> WgpuStatus {
    stage.status()
}

#[tauri::command]
pub fn sync_wgpu_viewport(stage: tauri::State<'_, WgpuStage>, params: ViewportParams) {
    stage.update_viewport(params);
}

#[tauri::command]
pub fn clear_wgpu_frame(stage: tauri::State<'_, WgpuStage>) {
    stage.clear_frame();
}
