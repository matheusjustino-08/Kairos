//! 3D renderer (`wgpu` + `winit` + `.glb` GPU skinning + wireframe debug capsules + `egui` overlay).

pub mod arena;
pub mod camera;
pub mod skinned;
pub mod vfx;
pub mod wireframe;

pub use glam;

use std::collections::VecDeque;
use std::fmt;
use std::path::Path;
use std::sync::Arc;
use std::time::Instant;

use bytemuck::{Pod, Zeroable};
use glam::Vec3;
use kairos_math::Capsule3D;
use kairos_mod::VisualConfig;
use kairos_sim::{FighterState, GameState, SimConfig, SimEvent, SimEventKind};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::arena::{ArenaVertex, build_arena_mesh, build_contact_shadows_into};
use crate::camera::{ArenaCamera, CameraMode, RenderInterp};
use crate::skinned::{FighterVisualSmoothing, SkinUniform, SkinnedModelAsset, SkinnedVertex};
use crate::vfx::VfxSystem;
use crate::wireframe::{LineVertex, build_scene_lines_with_flags_into};
pub use wireframe::DebugRenderFlags;

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_eye: [f32; 4],
}

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct PostUniform {
    params: [f32; 4],
}

#[derive(Debug)]
pub enum RenderError {
    CreateSurface(wgpu::CreateSurfaceError),
    NoAdapter(wgpu::RequestAdapterError),
    UnsupportedSurface,
    RequestDevice(wgpu::RequestDeviceError),
    SurfaceValidation,
    ModelLoad(String),
}

impl fmt::Display for RenderError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::CreateSurface(e) => write!(f, "failed to create wgpu surface: {e}"),
            Self::NoAdapter(e) => write!(f, "failed to find compatible GPU adapter: {e}"),
            Self::UnsupportedSurface => write!(f, "surface is unsupported by adapter"),
            Self::RequestDevice(e) => write!(f, "failed to request GPU device: {e}"),
            Self::SurfaceValidation => write!(f, "surface validation error during frame acquire"),
            Self::ModelLoad(e) => write!(f, "failed to load .glb model: {e}"),
        }
    }
}

impl std::error::Error for RenderError {}

pub struct EguiPaintPayload<'a> {
    pub renderer: &'a mut egui_wgpu::Renderer,
    pub primitives: &'a [egui::ClippedPrimitive],
    pub textures_delta: &'a mut egui::TexturesDelta,
    pub screen_descriptor: egui_wgpu::ScreenDescriptor,
}

impl EguiPaintPayload<'_> {
    /// Applies any pending texture uploads and frees/clears remaining deltas so
    /// `epaint::TexturesDelta::drop` never panics even when a frame is aborted early.
    fn apply_set_deltas(&mut self, device: &wgpu::Device, queue: &wgpu::Queue) {
        for (id, deltas) in std::mem::take(&mut self.textures_delta.set) {
            for delta in deltas {
                self.renderer.update_texture(device, queue, id, &delta);
            }
        }
    }

    fn flush_free_and_clear(&mut self) {
        for id in std::mem::take(&mut self.textures_delta.free) {
            self.renderer.free_texture(&id);
        }
        self.textures_delta.clear();
    }
}

struct SkinnedGpuResources {
    asset: SkinnedModelAsset,
    vertex_buffer: wgpu::Buffer,
    index_buffer: wgpu::Buffer,
    index_count: u32,
}

pub type SceneRenderer = WireframeRenderer;

pub struct WireframeRenderer {
    surface: Option<wgpu::Surface<'static>>,
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth_view: wgpu::TextureView,
    scene_color_view: wgpu::TextureView,
    line_pipeline: wgpu::RenderPipeline,
    arena_pipeline: wgpu::RenderPipeline,
    shadow_pipeline: wgpu::RenderPipeline,
    skin_pipeline: wgpu::RenderPipeline,
    outline_pipeline: wgpu::RenderPipeline,
    post_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    arena_vertex_buffer: wgpu::Buffer,
    arena_vertex_capacity: usize,
    arena_index_buffer: wgpu::Buffer,
    arena_index_capacity: usize,
    arena_index_count: u32,
    arena_cached_sig: u64,
    shadow_vertex_buffer: wgpu::Buffer,
    skin_uniform_buffers: [wgpu::Buffer; 2],
    skin_bind_groups: [wgpu::BindGroup; 2],
    post_sampler: wgpu::Sampler,
    post_uniform_buffer: wgpu::Buffer,
    post_bind_group_layout: wgpu::BindGroupLayout,
    post_bind_group: wgpu::BindGroup,
    skinned_models: [Option<SkinnedGpuResources>; 2],
    fighter_smoothing: [FighterVisualSmoothing; 2],
    line_scratch: Vec<LineVertex>,
    shadow_scratch: [ArenaVertex; 12],
    impact_frame_queue: VecDeque<u8>,
    ko_dramatic_timer: f32,
    visual_idle_clock: f32,
    last_render_time: Option<Instant>,
    pub camera: ArenaCamera,
    pub vfx: VfxSystem,
    pub visuals: VisualConfig,
    pub impact_frames_enabled: bool,
    pub show_debug_capsules: bool,
    pub debug_flags: DebugRenderFlags,
    pub online_visual_lock: bool,
}

impl WireframeRenderer {
    pub fn new(window: Arc<Window>) -> Result<Self, RenderError> {
        let size = window.inner_size();
        let width = size.width.max(1);
        let height = size.height.max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let surface = instance
            .create_surface(window)
            .map_err(RenderError::CreateSurface)?;

        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: Some(&surface),
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        }))
        .map_err(RenderError::NoAdapter)?;

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("KAIROS GPU Device"),
            ..Default::default()
        }))
        .map_err(RenderError::RequestDevice)?;

        let mut config = surface
            .get_default_config(&adapter, width, height)
            .ok_or(RenderError::UnsupportedSurface)?;
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);

        Ok(Self::from_parts(Some(surface), adapter, device, queue, config))
    }

    /// Creates an offscreen headless renderer capable of rendering RGBA8 PNG/WebP frames without a window.
    pub fn new_headless(width: u32, height: u32) -> Result<Self, RenderError> {
        let width = width.max(1);
        let height = height.max(1);

        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
        let adapter = match pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: None,
            force_fallback_adapter: false,
            apply_limit_buckets: false,
        })) {
            Ok(a) => a,
            Err(_) => pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                compatible_surface: None,
                force_fallback_adapter: true,
                apply_limit_buckets: false,
            }))
            .map_err(RenderError::NoAdapter)?,
        };

        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("KAIROS Headless GPU Device"),
            ..Default::default()
        }))
        .map_err(RenderError::RequestDevice)?;

        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            format: wgpu::TextureFormat::Rgba8UnormSrgb,
            width,
            height,
            present_mode: wgpu::PresentMode::Fifo,
            desired_maximum_frame_latency: 2,
            alpha_mode: wgpu::CompositeAlphaMode::Opaque,
            color_space: wgpu::SurfaceColorSpace::Auto,
            view_formats: vec![],
        };

        Ok(Self::from_parts(None, adapter, device, queue, config))
    }

    fn from_parts(
        surface: Option<wgpu::Surface<'static>>,
        adapter: wgpu::Adapter,
        device: wgpu::Device,
        queue: wgpu::Queue,
        config: wgpu::SurfaceConfiguration,
    ) -> Self {
        let width = config.width.max(1);
        let height = config.height.max(1);
        let depth_view = create_depth_view(&device, width, height);

        let camera_uniform = CameraUniform {
            view_proj: glam::Mat4::IDENTITY.to_cols_array_2d(),
            camera_eye: [0.0, 2.0, 4.0, 1.0],
        };
        let camera_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Camera Uniform Buffer"),
            contents: bytemuck::bytes_of(&camera_uniform),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });

        let camera_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Camera BindGroupLayout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let camera_bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Camera BindGroup"),
            layout: &camera_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: camera_buffer.as_entire_binding(),
            }],
        });

        let line_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Wireframe Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("shader.wgsl").into()),
        });

        let line_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Wireframe Pipeline Layout"),
            bind_group_layouts: &[Some(&camera_bind_group_layout)],
            immediate_size: 0,
        });

        let line_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Wireframe LineList Pipeline"),
            layout: Some(&line_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &line_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(LineVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::LineList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &line_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        // Skinning pipeline for .glb character meshes
        let skin_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Skin BindGroupLayout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::VERTEX | wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                }],
            });

        let skin_uniform_default = SkinUniform::default();
        let make_skin_buf = |label: &str| {
            device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                label: Some(label),
                contents: bytemuck::bytes_of(&skin_uniform_default),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            })
        };
        let skin_uniform_buffers = [
            make_skin_buf("Skin Uniform P1"),
            make_skin_buf("Skin Uniform P2"),
        ];
        let skin_bind_groups = [
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Skin BindGroup P1"),
                layout: &skin_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: skin_uniform_buffers[0].as_entire_binding(),
                }],
            }),
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Skin BindGroup P2"),
                layout: &skin_bind_group_layout,
                entries: &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: skin_uniform_buffers[1].as_entire_binding(),
                }],
            }),
        ];

        let skin_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Skinned Mesh Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("skin_shader.wgsl").into()),
        });

        let skin_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Skinned Pipeline Layout"),
            bind_group_layouts: &[
                Some(&camera_bind_group_layout),
                Some(&skin_bind_group_layout),
            ],
            immediate_size: 0,
        });

        let skin_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Skinned Mesh Pipeline"),
            layout: Some(&skin_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &skin_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(SkinnedVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Back),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &skin_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let outline_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Toon Outline Inverted-Hull Pipeline"),
            layout: Some(&skin_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &skin_shader,
                entry_point: Some("vs_outline"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(SkinnedVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: Some(wgpu::Face::Front),
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &skin_shader,
                entry_point: Some("fs_outline"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let scene_color_view = create_scene_color_view(&device, width, height, config.format);
        let post_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Post Process Sampler"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let visuals = VisualConfig::default();
        let post_uniform_init = PostUniform {
            params: [
                visuals.filter_preset.as_u32() as f32,
                1.0 / width as f32,
                1.0 / height as f32,
                0.0,
            ],
        };
        let post_uniform_buffer = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Post Uniform Buffer"),
            contents: bytemuck::bytes_of(&post_uniform_init),
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let post_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("Post BindGroupLayout"),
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
                        visibility: wgpu::ShaderStages::FRAGMENT,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: false,
                            min_binding_size: None,
                        },
                        count: None,
                    },
                ],
            });
        let post_bind_group = create_post_bind_group(
            &device,
            &post_bind_group_layout,
            &scene_color_view,
            &post_sampler,
            &post_uniform_buffer,
        );
        let post_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Post Process Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("post_shader.wgsl").into()),
        });
        let post_pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Post Pipeline Layout"),
            bind_group_layouts: &[Some(&post_bind_group_layout)],
            immediate_size: 0,
        });
        let post_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Post Process Pipeline"),
            layout: Some(&post_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &post_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &post_shader,
                entry_point: Some("fs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let arena_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Swiss Brutalist Arena Shader"),
            source: wgpu::ShaderSource::Wgsl(include_str!("arena_shader.wgsl").into()),
        });
        let arena_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Arena TriangleList Pipeline"),
            layout: Some(&line_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &arena_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(ArenaVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Less),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &arena_shader,
                entry_point: Some("fs_arena"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let shadow_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Contact Shadow Pipeline"),
            layout: Some(&line_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &arena_shader,
                entry_point: Some("vs_main"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                buffers: &[Some(ArenaVertex::LAYOUT)],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleList,
                strip_index_format: None,
                front_face: wgpu::FrontFace::Ccw,
                cull_mode: None,
                unclipped_depth: false,
                polygon_mode: wgpu::PolygonMode::Fill,
                conservative: false,
            },
            depth_stencil: Some(wgpu::DepthStencilState {
                format: DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::LessEqual),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &arena_shader,
                entry_point: Some("fs_shadow"),
                compilation_options: wgpu::PipelineCompilationOptions::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format: config.format,
                    blend: Some(wgpu::BlendState::ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });

        let vertex_capacity = 4096;
        let vertex_buffer = create_vertex_buffer(&device, vertex_capacity);
        let arena_vertex_capacity = 1024;
        let arena_index_capacity = 2048;
        let arena_vertex_buffer = create_arena_vertex_buffer(&device, arena_vertex_capacity);
        let arena_index_buffer = create_arena_index_buffer(&device, arena_index_capacity);
        let shadow_vertex_buffer = create_arena_vertex_buffer(&device, 12);

        Self {
            surface,
            adapter,
            device,
            queue,
            config,
            depth_view,
            scene_color_view,
            line_pipeline,
            arena_pipeline,
            shadow_pipeline,
            skin_pipeline,
            outline_pipeline,
            post_pipeline,
            camera_buffer,
            camera_bind_group,
            vertex_buffer,
            vertex_capacity,
            arena_vertex_buffer,
            arena_vertex_capacity,
            arena_index_buffer,
            arena_index_capacity,
            arena_index_count: 0,
            arena_cached_sig: 0,
            shadow_vertex_buffer,
            skin_uniform_buffers,
            skin_bind_groups,
            post_sampler,
            post_uniform_buffer,
            post_bind_group_layout,
            post_bind_group,
            skinned_models: [None, None],
            fighter_smoothing: [FighterVisualSmoothing::default(), FighterVisualSmoothing::default()],
            line_scratch: Vec::with_capacity(2048),
            shadow_scratch: [ArenaVertex {
                pos: [0.0; 3],
                normal: [0.0; 3],
                color: [0.0; 4],
                kind_dist: [0.0; 2],
            }; 12],
            impact_frame_queue: VecDeque::with_capacity(8),
            ko_dramatic_timer: 0.0,
            visual_idle_clock: 0.0,
            last_render_time: None,
            camera: ArenaCamera::new(),
            vfx: VfxSystem::new(),
            visuals,
            impact_frames_enabled: true,
            show_debug_capsules: true,
            debug_flags: DebugRenderFlags::all(),
            online_visual_lock: false,
        }
    }

    pub fn set_vsync(&mut self, vsync: bool) {
        let Some(surface) = &self.surface else {
            return;
        };
        let caps = surface.get_capabilities(&self.adapter);
        let desired = if vsync {
            if caps.present_modes.contains(&wgpu::PresentMode::AutoVsync) {
                wgpu::PresentMode::AutoVsync
            } else {
                wgpu::PresentMode::Fifo
            }
        } else if caps.present_modes.contains(&wgpu::PresentMode::AutoNoVsync) {
            wgpu::PresentMode::AutoNoVsync
        } else if caps.present_modes.contains(&wgpu::PresentMode::Mailbox) {
            wgpu::PresentMode::Mailbox
        } else if caps.present_modes.contains(&wgpu::PresentMode::Immediate) {
            wgpu::PresentMode::Immediate
        } else {
            wgpu::PresentMode::Fifo
        };
        if self.config.present_mode != desired {
            self.config.present_mode = desired;
            if self.is_surface_ready() {
                surface.configure(&self.device, &self.config);
            }
        }
    }

    pub fn set_camera_mode(&mut self, mode: CameraMode) {
        if self.camera.mode != mode {
            self.camera.mode = mode;
            self.camera.snap();
        }
    }

    pub fn active_anim_track(
        &self,
        player_idx: usize,
        fighter: &kairos_sim::Fighter,
        cfg: &SimConfig,
        sim_frame: u32,
    ) -> String {
        if let Some(skinned) = &self.skinned_models[player_idx.min(1)] {
            skinned
                .asset
                .resolve_anim_clip(fighter, cfg, sim_frame, player_idx)
                .0
                .to_owned()
        } else {
            skinned::fallback_anim_track_name(fighter, cfg, player_idx)
        }
    }

    pub fn ko_dramatic_active(&self) -> bool {
        self.ko_dramatic_timer > 0.0
    }

    pub fn apply_vfx_config(&mut self, cfg: kairos_mod::VfxConfig) {
        self.vfx.config = cfg.clamped();
    }

    pub fn ingest_sim_events(&mut self, events: &[SimEvent]) {
        let impact_intensity = self.vfx.config.impact_frame_intensity;
        let impact_active = self.impact_frames_enabled && impact_intensity > 0.05;
        if !impact_active {
            self.impact_frame_queue.clear();
        }
        if events.is_empty() {
            return;
        }
        self.vfx.ingest_events(events);
        for evt in events {
            match evt.kind {
                SimEventKind::AttackHit { damage, .. } => {
                    let heavy = damage >= 100;
                    self.camera.add_trauma(if heavy { 0.55 } else { 0.34 });
                    if heavy && impact_active && self.impact_frame_queue.is_empty() {
                        self.impact_frame_queue.extend([1, 2, 2]);
                        if impact_intensity >= 1.3 {
                            self.impact_frame_queue.push_back(2);
                        }
                    }
                }
                SimEventKind::AttackBlocked { .. } => self.camera.add_trauma(0.18),
                SimEventKind::PerfectParry { .. } => {
                    self.camera.add_trauma(0.30);
                    if impact_active && self.impact_frame_queue.is_empty() {
                        self.impact_frame_queue.extend([1, 3]);
                        if impact_intensity >= 1.3 {
                            self.impact_frame_queue.push_back(1);
                        }
                    }
                }
                SimEventKind::GuardBroken { .. } => {
                    self.camera.add_trauma(0.82);
                    if impact_active && self.impact_frame_queue.is_empty() {
                        self.impact_frame_queue.extend([1, 2, 2]);
                        if impact_intensity >= 1.3 {
                            self.impact_frame_queue.push_back(2);
                        }
                    }
                }
                SimEventKind::KairosCancel { .. } => {
                    self.camera.add_trauma(0.38);
                    if impact_active && self.impact_frame_queue.is_empty() {
                        self.impact_frame_queue.extend([1, 3, 3]);
                        if impact_intensity >= 1.3 {
                            self.impact_frame_queue.push_back(3);
                        }
                    }
                }
                SimEventKind::ProjectileClash { .. } => self.camera.add_trauma(0.28),
                SimEventKind::ExActivated { .. } => self.camera.add_trauma(0.25),
                SimEventKind::ThrowTech { .. } => self.camera.add_trauma(0.26),
                SimEventKind::ThrowCompleted { .. } | SimEventKind::GroundBounce { .. } => {
                    self.camera.add_trauma(0.55);
                }
                SimEventKind::Trade { .. } => self.camera.add_trauma(0.40),
                SimEventKind::SuperActivated { .. } => {
                    self.camera.dramatic_zoom_timer = 0.45;
                    self.camera.add_trauma(0.50);
                    if impact_active && self.impact_frame_queue.is_empty() {
                        self.impact_frame_queue.extend([1, 3, 2, 1]);
                    }
                }
                SimEventKind::RoundKo { .. } | SimEventKind::TimeOver { .. } => {
                    self.ko_dramatic_timer = 0.80;
                    self.camera.dramatic_zoom_timer = 0.85;
                    self.camera.add_trauma(0.86);
                    if impact_active {
                        self.impact_frame_queue.clear();
                        self.impact_frame_queue.extend([1, 2, 2, 1]);
                        if impact_intensity >= 1.3 {
                            self.impact_frame_queue.push_back(2);
                        }
                    }
                }
                _ => {}
            }
        }
    }

    pub fn device(&self) -> &wgpu::Device {
        &self.device
    }

    pub fn queue(&self) -> &wgpu::Queue {
        &self.queue
    }

    pub fn surface_format(&self) -> wgpu::TextureFormat {
        self.config.format
    }

    pub fn surface_size(&self) -> [u32; 2] {
        [self.config.width, self.config.height]
    }

    #[inline]
    pub fn is_surface_ready(&self) -> bool {
        self.config.width > 0 && self.config.height > 0
    }

    /// Loads or hot-reloads the `.glb` skinned fighter model onto the GPU for both fighter slots.
    pub fn reload_model(&mut self, glb_path: &Path) -> Result<(), RenderError> {
        self.reload_fighter_model(0, glb_path)?;
        self.reload_fighter_model(1, glb_path)?;
        Ok(())
    }

    /// Loads or hot-reloads a `.glb` skinned fighter model for a single fighter slot (`0` or `1`).
    pub fn reload_fighter_model(
        &mut self,
        player_index: usize,
        glb_path: &Path,
    ) -> Result<(), RenderError> {
        let slot = player_index.min(1);
        let asset = SkinnedModelAsset::load_from_glb(glb_path)?;
        let vertex_buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Fighter Vertex Buffer"),
            contents: bytemuck::cast_slice(&asset.vertices),
            usage: wgpu::BufferUsages::VERTEX,
        });
        let index_buffer = self.device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("Skinned Fighter Index Buffer"),
            contents: bytemuck::cast_slice(&asset.indices),
            usage: wgpu::BufferUsages::INDEX,
        });
        let index_count = asset.indices.len() as u32;
        self.skinned_models[slot] = Some(SkinnedGpuResources {
            asset,
            vertex_buffer,
            index_buffer,
            index_count,
        });
        self.fighter_smoothing[slot] = FighterVisualSmoothing::default();
        self.show_debug_capsules = false;
        Ok(())
    }

    fn rebuild_framebuffers(&mut self, width: u32, height: u32) {
        self.depth_view = create_depth_view(&self.device, width, height);
        self.scene_color_view =
            create_scene_color_view(&self.device, width, height, self.config.format);
        self.post_bind_group = create_post_bind_group(
            &self.device,
            &self.post_bind_group_layout,
            &self.scene_color_view,
            &self.post_sampler,
            &self.post_uniform_buffer,
        );
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        if let Some(surface) = &self.surface {
            surface.configure(&self.device, &self.config);
        }
        self.rebuild_framebuffers(width, height);
    }

    pub fn render(&mut self, state: &GameState, cfg: &SimConfig) -> Result<(), RenderError> {
        self.render_frame(state, cfg, None, None)
    }

    pub fn render_frame(
        &mut self,
        state: &GameState,
        cfg: &SimConfig,
        preview_hitbox: Option<Capsule3D>,
        egui_overlay: Option<EguiPaintPayload<'_>>,
    ) -> Result<(), RenderError> {
        self.render_frame_interpolated(
            state,
            RenderInterp::from_state(state),
            cfg,
            preview_hitbox,
            egui_overlay,
        )
    }

    pub fn render_frame_interpolated(
        &mut self,
        state: &GameState,
        interp: RenderInterp,
        cfg: &SimConfig,
        preview_hitbox: Option<Capsule3D>,
        mut egui_overlay: Option<EguiPaintPayload<'_>>,
    ) -> Result<(), RenderError> {
        if let Some(ref mut ui) = egui_overlay {
            // Apply any texture uploads immediately so epaint font-atlas deltas are never lost,
            // even if surface acquisition returns Outdated/Lost/Occluded on this frame.
            ui.apply_set_deltas(&self.device, &self.queue);
        }

        if !self.is_surface_ready() {
            if let Some(ref mut ui) = egui_overlay {
                ui.flush_free_and_clear();
            }
            return Ok(());
        }

        let Some(surface) = &self.surface else {
            if let Some(ref mut ui) = egui_overlay {
                ui.flush_free_and_clear();
            }
            return Ok(());
        };

        let surface_texture = match surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                surface.configure(&self.device, &self.config);
                self.rebuild_framebuffers(self.config.width, self.config.height);
                if let Some(ref mut ui) = egui_overlay {
                    ui.flush_free_and_clear();
                }
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                if let Some(ref mut ui) = egui_overlay {
                    ui.flush_free_and_clear();
                }
                return Ok(());
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                if let Some(ref mut ui) = egui_overlay {
                    ui.flush_free_and_clear();
                }
                return Err(RenderError::SurfaceValidation);
            }
        };

        let now = Instant::now();
        let dt = self
            .last_render_time
            .map(|prev| now.saturating_duration_since(prev).as_secs_f32())
            .unwrap_or(1.0 / 60.0)
            .clamp(1.0 / 240.0, 0.05);
        self.last_render_time = Some(now);

        let color_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("KAIROS Render Encoder"),
            });
        let mut user_cmd_bufs = self.encode_frame_into(
            &mut encoder,
            &color_view,
            state,
            interp,
            cfg,
            preview_hitbox,
            &mut egui_overlay,
            dt,
        );
        user_cmd_bufs.push(encoder.finish());
        self.queue.submit(user_cmd_bufs);
        self.queue.present(surface_texture);

        if let Some(ref mut ui) = egui_overlay {
            ui.flush_free_and_clear();
        }

        Ok(())
    }

    /// Renders a single frame offscreen using the exact same 3D + post + `egui` pipeline
    /// and reads back tightly-packed RGBA8 pixels (`width * height * 4` bytes).
    pub fn render_to_rgba8(
        &mut self,
        state: &GameState,
        interp: RenderInterp,
        cfg: &SimConfig,
        preview_hitbox: Option<Capsule3D>,
        mut egui_overlay: Option<EguiPaintPayload<'_>>,
        dt: f32,
    ) -> Result<Vec<u8>, RenderError> {
        if let Some(ref mut ui) = egui_overlay {
            ui.apply_set_deltas(&self.device, &self.queue);
        }

        let width = self.config.width.max(1);
        let height = self.config.height.max(1);
        let dt = dt.clamp(1.0 / 240.0, 0.05);

        let offscreen_tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Headless Capture Target"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: self.config.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let color_view = offscreen_tex.create_view(&wgpu::TextureViewDescriptor::default());

        let unpadded_bytes_per_row = width * 4;
        let align = wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
        let padded_bytes_per_row = unpadded_bytes_per_row.div_ceil(align) * align;
        let staging_size = (padded_bytes_per_row as u64) * (height as u64);
        let staging_buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Headless Capture Readback Buffer"),
            size: staging_size,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("KAIROS Headless Render Encoder"),
            });
        let mut user_cmd_bufs = self.encode_frame_into(
            &mut encoder,
            &color_view,
            state,
            interp,
            cfg,
            preview_hitbox,
            &mut egui_overlay,
            dt,
        );
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture: &offscreen_tex,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &staging_buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded_bytes_per_row),
                    rows_per_image: Some(height),
                },
            },
            wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
        );
        user_cmd_bufs.push(encoder.finish());
        self.queue.submit(user_cmd_bufs);

        let slice = staging_buf.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(wgpu::MapMode::Read, move |res| {
            let _ = tx.send(res);
        });
        let _ = self.device.poll(wgpu::PollType::wait_indefinitely());
        rx.recv()
            .map_err(|_| RenderError::SurfaceValidation)?
            .map_err(|_| RenderError::SurfaceValidation)?;

        let mapped = slice
            .get_mapped_range()
            .map_err(|_| RenderError::SurfaceValidation)?;
        let mut pixels = Vec::with_capacity((unpadded_bytes_per_row * height) as usize);
        for row in 0..(height as usize) {
            let start = row * (padded_bytes_per_row as usize);
            let end = start + (unpadded_bytes_per_row as usize);
            pixels.extend_from_slice(&mapped[start..end]);
        }
        drop(mapped);
        staging_buf.unmap();

        if let Some(ref mut ui) = egui_overlay {
            ui.flush_free_and_clear();
        }

        Ok(pixels)
    }

    #[allow(clippy::too_many_arguments)]
    fn encode_frame_into(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        color_view: &wgpu::TextureView,
        state: &GameState,
        interp: RenderInterp,
        cfg: &SimConfig,
        preview_hitbox: Option<Capsule3D>,
        egui_overlay: &mut Option<EguiPaintPayload<'_>>,
        dt: f32,
    ) -> Vec<wgpu::CommandBuffer> {
        if self.ko_dramatic_timer > 0.0 {
            self.ko_dramatic_timer = (self.ko_dramatic_timer - dt).max(0.0);
        }
        self.visual_idle_clock = (self.visual_idle_clock + dt * 60.0) % 36_000.0;
        let anim_frame = if state.frame == 0 {
            self.visual_idle_clock as u32
        } else {
            state.frame
        };

        let aspect = self.config.width as f32 / self.config.height.max(1) as f32;
        let (view_proj, eye) = self
            .camera
            .update_and_view_proj_interpolated(state, interp, aspect, dt);
        let camera_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_eye: [eye.x, eye.y, eye.z, 1.0],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        for p in 0..2 {
            if let Some(skinned) = &self.skinned_models[p] {
                let hit_shake = if state.hitstop_remaining > 0
                    && matches!(
                        state.fighters[p].state,
                        FighterState::Hitstun { .. }
                            | FighterState::Blockstun { .. }
                            | FighterState::GuardBreak { .. }
                            | FighterState::Knockdown { .. }
                            | FighterState::Thrown { .. }
                    ) {
                    let phase = (state.frame as f32) * 2.3 + (p as f32) * 1.1;
                    Vec3::new(phase.sin() * 0.026, 0.0, phase.cos() * 0.018)
                } else {
                    Vec3::ZERO
                };
                let mut skin_uni = skinned.asset.build_skin_uniform_with_phase_at(
                    &state.fighters[p],
                    cfg,
                    anim_frame,
                    p,
                    &mut self.fighter_smoothing[p],
                    dt,
                    interp.fighter_pos[p],
                    interp.fighter_yaw[p],
                    hit_shake,
                    Some(state.round_phase),
                );
                skin_uni.apply_visuals(&self.visuals);
                self.queue.write_buffer(
                    &self.skin_uniform_buffers[p],
                    0,
                    bytemuck::bytes_of(&skin_uni),
                );
            }
        }

        let impact_mode = if self.impact_frames_enabled {
            self.impact_frame_queue.pop_front().unwrap_or(0) as f32
        } else {
            self.impact_frame_queue.clear();
            0.0
        };
        let post_uniform = PostUniform {
            params: [
                self.visuals.filter_preset.as_u32() as f32,
                1.0 / (self.config.width.max(1) as f32),
                1.0 / (self.config.height.max(1) as f32),
                impact_mode,
            ],
        };
        self.queue
            .write_buffer(&self.post_uniform_buffer, 0, bytemuck::bytes_of(&post_uniform));

        // Visual Anti-Cheat lock forces debug capsules and preview hitboxes OFF online.
        let both_skinned_ready = self.skinned_models[0].is_some() && self.skinned_models[1].is_some();
        let draw_capsules = !self.online_visual_lock
            && (self.show_debug_capsules || !both_skinned_ready);
        let safe_preview = if self.online_visual_lock {
            None
        } else {
            preview_hitbox
        };
        let arena_sig = arena_config_sig(cfg);
        if arena_sig != self.arena_cached_sig || self.arena_index_count == 0 {
            let (arena_verts, arena_indices) = build_arena_mesh(cfg);
            if arena_verts.len() > self.arena_vertex_capacity {
                self.arena_vertex_capacity = arena_verts.len().next_power_of_two();
                self.arena_vertex_buffer =
                    create_arena_vertex_buffer(&self.device, self.arena_vertex_capacity);
            }
            if arena_indices.len() > self.arena_index_capacity {
                self.arena_index_capacity = arena_indices.len().next_power_of_two();
                self.arena_index_buffer =
                    create_arena_index_buffer(&self.device, self.arena_index_capacity);
            }
            if !arena_verts.is_empty() && !arena_indices.is_empty() {
                self.queue.write_buffer(
                    &self.arena_vertex_buffer,
                    0,
                    bytemuck::cast_slice(&arena_verts),
                );
                self.queue.write_buffer(
                    &self.arena_index_buffer,
                    0,
                    bytemuck::cast_slice(&arena_indices),
                );
            }
            self.arena_index_count = arena_indices.len() as u32;
            self.arena_cached_sig = arena_sig;
        }

        build_contact_shadows_into(interp.fighter_pos, cfg, &mut self.shadow_scratch);
        self.queue.write_buffer(
            &self.shadow_vertex_buffer,
            0,
            bytemuck::cast_slice(&self.shadow_scratch),
        );

        build_scene_lines_with_flags_into(
            state,
            cfg,
            if self.online_visual_lock {
                DebugRenderFlags::off()
            } else if draw_capsules {
                self.debug_flags
            } else {
                DebugRenderFlags::off()
            },
            safe_preview,
            &mut self.line_scratch,
        );
        self.vfx.update(dt, state);
        self.vfx.build_lines(&mut self.line_scratch);
        if self.line_scratch.len() > self.vertex_capacity {
            self.vertex_capacity = self.line_scratch.len().next_power_of_two();
            self.vertex_buffer = create_vertex_buffer(&self.device, self.vertex_capacity);
        }
        if !self.line_scratch.is_empty() {
            self.queue.write_buffer(
                &self.vertex_buffer,
                0,
                bytemuck::cast_slice(&self.line_scratch),
            );
        }
        let line_vertex_count = self.line_scratch.len() as u32;

        // 1. 3D Scene Render Pass into offscreen target (Swiss-Brutalist arena, contact shadows, cel-shaded fighters, toon outline, VFX/capsules)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Scene 3D Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &self.scene_color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: 0.05,
                            g: 0.06,
                            b: 0.09,
                            a: 1.0,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: &self.depth_view,
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Clear(1.0),
                        store: wgpu::StoreOp::Discard,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });

            if self.arena_index_count > 0 {
                pass.set_pipeline(&self.arena_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.arena_vertex_buffer.slice(..));
                pass.set_index_buffer(self.arena_index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed(0..self.arena_index_count, 0, 0..1);
            }

            pass.set_pipeline(&self.shadow_pipeline);
            pass.set_bind_group(0, &self.camera_bind_group, &[]);
            pass.set_vertex_buffer(0, self.shadow_vertex_buffer.slice(..));
            pass.draw(0..self.shadow_scratch.len() as u32, 0..1);

            let draw_outline =
                self.visuals.outline_enabled && self.visuals.outline_thickness > 0.0001;
            for p in 0..2 {
                if let Some(skinned) = &self.skinned_models[p] {
                    pass.set_pipeline(&self.skin_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, skinned.vertex_buffer.slice(..));
                    pass.set_index_buffer(skinned.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.set_bind_group(1, &self.skin_bind_groups[p], &[]);
                    pass.draw_indexed(0..skinned.index_count, 0, 0..1);

                    if draw_outline {
                        pass.set_pipeline(&self.outline_pipeline);
                        pass.set_bind_group(0, &self.camera_bind_group, &[]);
                        pass.set_bind_group(1, &self.skin_bind_groups[p], &[]);
                        pass.draw_indexed(0..skinned.index_count, 0, 0..1);
                    }
                }
            }

            if line_vertex_count > 0 {
                pass.set_pipeline(&self.line_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                pass.draw(0..line_vertex_count, 0..1);
            }
        }

        // 2. Screen-space Post-Process Pass (None / SwissBrutalist / AnimeCel / ComicHalftone) -> color_view
        {
            let mut post_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Post Process Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: color_view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            post_pass.set_pipeline(&self.post_pipeline);
            post_pass.set_bind_group(0, &self.post_bind_group, &[]);
            post_pass.draw(0..3, 0..1);
        }

        // 3. egui UI Overlay Pass (if provided)
        let mut user_cmd_bufs = Vec::new();
        if let Some(ui) = egui_overlay.as_mut() {
            ui.apply_set_deltas(&self.device, &self.queue);
            user_cmd_bufs = ui.renderer.update_buffers(
                &self.device,
                &self.queue,
                encoder,
                ui.primitives,
                &ui.screen_descriptor,
            );

            {
                let mut ui_pass = encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("egui Overlay Render Pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: color_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    })
                    .forget_lifetime();

                ui.renderer
                    .render(&mut ui_pass, ui.primitives, &ui.screen_descriptor);
            }
        }

        user_cmd_bufs
    }
}

fn create_vertex_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Wireframe Vertex Buffer"),
        size: (capacity * size_of::<LineVertex>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_depth_view(device: &wgpu::Device, width: u32, height: u32) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Wireframe Depth Texture"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_scene_color_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Offscreen Scene Color Texture"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    texture.create_view(&wgpu::TextureViewDescriptor::default())
}

fn create_post_bind_group(
    device: &wgpu::Device,
    layout: &wgpu::BindGroupLayout,
    scene_color_view: &wgpu::TextureView,
    sampler: &wgpu::Sampler,
    uniform_buffer: &wgpu::Buffer,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("Post BindGroup"),
        layout,
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(scene_color_view),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: uniform_buffer.as_entire_binding(),
            },
        ],
    })
}

fn arena_config_sig(cfg: &SimConfig) -> u64 {
    let mut h = 0xcbf2_9ce4_8422_2325_u64;
    let n = cfg.arena.vertex_count;
    h ^= n as u64;
    h = h.wrapping_mul(0x100_0000_01b3);
    for v in cfg.arena.vertices.iter().take(n) {
        h ^= v.x.to_bits() as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
        h ^= v.z.to_bits() as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    for prop in cfg.arena.edge_props.iter().take(n) {
        h ^= *prop as u64;
        h = h.wrapping_mul(0x100_0000_01b3);
    }
    h
}

fn create_arena_vertex_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Arena Vertex Buffer"),
        size: (capacity.max(1) * size_of::<ArenaVertex>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn create_arena_index_buffer(device: &wgpu::Device, capacity: usize) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("Arena Index Buffer"),
        size: (capacity.max(1) * size_of::<u32>()) as wgpu::BufferAddress,
        usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
