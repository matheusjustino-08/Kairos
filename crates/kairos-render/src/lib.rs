//! 3D renderer (`wgpu` + `winit` + `.glb` GPU skinning + wireframe debug capsules + `egui` overlay).

pub mod camera;
pub mod skinned;
pub mod wireframe;

use std::fmt;
use std::path::Path;
use std::sync::Arc;

use bytemuck::{Pod, Zeroable};
use kairos_math::Capsule3D;
use kairos_sim::{GameState, SimConfig};
use wgpu::util::DeviceExt;
use winit::window::Window;

use crate::camera::{ArenaCamera, CameraMode};
use crate::skinned::{SkinUniform, SkinnedModelAsset, SkinnedVertex};
use crate::wireframe::{LineVertex, build_scene_lines};

const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

#[repr(C)]
#[derive(Copy, Clone, Pod, Zeroable)]
struct CameraUniform {
    view_proj: [[f32; 4]; 4],
    camera_eye: [f32; 4],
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
    surface: wgpu::Surface<'static>,
    device: wgpu::Device,
    queue: wgpu::Queue,
    config: wgpu::SurfaceConfiguration,
    depth_view: wgpu::TextureView,
    line_pipeline: wgpu::RenderPipeline,
    skin_pipeline: wgpu::RenderPipeline,
    camera_buffer: wgpu::Buffer,
    camera_bind_group: wgpu::BindGroup,
    vertex_buffer: wgpu::Buffer,
    vertex_capacity: usize,
    skin_uniform_buffers: [wgpu::Buffer; 2],
    skin_bind_groups: [wgpu::BindGroup; 2],
    skinned_models: [Option<SkinnedGpuResources>; 2],
    pub camera: ArenaCamera,
    pub show_debug_capsules: bool,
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

        let vertex_capacity = 4096;
        let vertex_buffer = create_vertex_buffer(&device, vertex_capacity);

        Ok(Self {
            surface,
            device,
            queue,
            config,
            depth_view,
            line_pipeline,
            skin_pipeline,
            camera_buffer,
            camera_bind_group,
            vertex_buffer,
            vertex_capacity,
            skin_uniform_buffers,
            skin_bind_groups,
            skinned_models: [None, None],
            camera: ArenaCamera::new(),
            show_debug_capsules: true,
            online_visual_lock: false,
        })
    }

    pub fn set_camera_mode(&mut self, mode: CameraMode) {
        if self.camera.mode != mode {
            self.camera.mode = mode;
            self.camera.snap();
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
        self.show_debug_capsules = false;
        Ok(())
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        if width == 0 || height == 0 {
            return;
        }
        self.config.width = width;
        self.config.height = height;
        self.surface.configure(&self.device, &self.config);
        self.depth_view = create_depth_view(&self.device, width, height);
    }

    pub fn render(&mut self, state: &GameState, cfg: &SimConfig) -> Result<(), RenderError> {
        self.render_frame(state, cfg, None, None)
    }

    pub fn render_frame(
        &mut self,
        state: &GameState,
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

        let surface_texture = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(tex)
            | wgpu::CurrentSurfaceTexture::Suboptimal(tex) => tex,
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                self.surface.configure(&self.device, &self.config);
                self.depth_view =
                    create_depth_view(&self.device, self.config.width, self.config.height);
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

        let aspect = self.config.width as f32 / self.config.height as f32;
        let (view_proj, eye) = self.camera.update_and_view_proj(state, aspect);
        let camera_uniform = CameraUniform {
            view_proj: view_proj.to_cols_array_2d(),
            camera_eye: [eye.x, eye.y, eye.z, 1.0],
        };
        self.queue
            .write_buffer(&self.camera_buffer, 0, bytemuck::bytes_of(&camera_uniform));

        for p in 0..2 {
            if let Some(skinned) = &self.skinned_models[p] {
                let skin_uni = skinned
                    .asset
                    .build_skin_uniform(&state.fighters[p], cfg, state.frame, p);
                self.queue.write_buffer(
                    &self.skin_uniform_buffers[p],
                    0,
                    bytemuck::bytes_of(&skin_uni),
                );
            }
        }

        // Visual Anti-Cheat lock forces debug capsules and preview hitboxes OFF online.
        let both_skinned_ready = self.skinned_models[0].is_some() && self.skinned_models[1].is_some();
        let draw_capsules = !self.online_visual_lock
            && (self.show_debug_capsules || !both_skinned_ready);
        let safe_preview = if self.online_visual_lock {
            None
        } else {
            preview_hitbox
        };
        let vertices = build_scene_lines(state, cfg, draw_capsules, safe_preview);
        if vertices.len() > self.vertex_capacity {
            self.vertex_capacity = vertices.len().next_power_of_two();
            self.vertex_buffer = create_vertex_buffer(&self.device, self.vertex_capacity);
        }
        if !vertices.is_empty() {
            self.queue
                .write_buffer(&self.vertex_buffer, 0, bytemuck::cast_slice(&vertices));
        }

        let color_view = surface_texture
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());

        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("KAIROS Render Encoder"),
            });

        // 1. 3D Scene Render Pass (grid, arena, skinned .glb fighters, optional wireframe capsules)
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("Scene 3D Render Pass"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &color_view,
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

            for p in 0..2 {
                if let Some(skinned) = &self.skinned_models[p] {
                    pass.set_pipeline(&self.skin_pipeline);
                    pass.set_bind_group(0, &self.camera_bind_group, &[]);
                    pass.set_vertex_buffer(0, skinned.vertex_buffer.slice(..));
                    pass.set_index_buffer(skinned.index_buffer.slice(..), wgpu::IndexFormat::Uint32);
                    pass.set_bind_group(1, &self.skin_bind_groups[p], &[]);
                    pass.draw_indexed(0..skinned.index_count, 0, 0..1);
                }
            }

            if !vertices.is_empty() {
                pass.set_pipeline(&self.line_pipeline);
                pass.set_bind_group(0, &self.camera_bind_group, &[]);
                pass.set_vertex_buffer(0, self.vertex_buffer.slice(..));
                pass.draw(0..vertices.len() as u32, 0..1);
            }
        }

        // 2. egui UI Overlay Pass (if provided)
        let mut user_cmd_bufs = Vec::new();
        if let Some(ref mut ui) = egui_overlay {
            ui.apply_set_deltas(&self.device, &self.queue);
            user_cmd_bufs = ui.renderer.update_buffers(
                &self.device,
                &self.queue,
                &mut encoder,
                ui.primitives,
                &ui.screen_descriptor,
            );

            {
                let mut ui_pass = encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("egui Overlay Render Pass"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: &color_view,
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

        user_cmd_bufs.push(encoder.finish());
        self.queue.submit(user_cmd_bufs);
        self.queue.present(surface_texture);

        if let Some(ref mut ui) = egui_overlay {
            ui.flush_free_and_clear();
        }

        Ok(())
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
