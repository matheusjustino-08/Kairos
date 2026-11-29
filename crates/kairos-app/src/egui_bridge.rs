use kairos_render::{EguiPaintPayload, WireframeRenderer};
use winit::event::WindowEvent;
use winit::window::Window;

/// Owned `egui` frame output whose `TexturesDelta` is automatically cleared on drop
/// so `epaint` never panics if a frame is skipped or discarded.
pub struct EguiFrame {
    pub primitives: Vec<egui::ClippedPrimitive>,
    pub textures_delta: egui::TexturesDelta,
    pub pixels_per_point: f32,
}

impl EguiFrame {
    pub fn discard(mut self) {
        self.textures_delta.clear();
    }
}

impl Drop for EguiFrame {
    fn drop(&mut self) {
        self.textures_delta.clear();
    }
}

/// Manages `egui::Context`, `egui_winit::State`, and `egui_wgpu::Renderer` lifecycle.
pub struct EguiBridge {
    pub ctx: egui::Context,
    state: Option<egui_winit::State>,
    renderer: Option<egui_wgpu::Renderer>,
}

impl Default for EguiBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl EguiBridge {
    pub fn new() -> Self {
        Self {
            ctx: egui::Context::default(),
            state: None,
            renderer: None,
        }
    }

    pub fn init(&mut self, window: &Window, renderer: &WireframeRenderer) {
        let egui_state = egui_winit::State::new(
            self.ctx.clone(),
            egui::ViewportId::ROOT,
            window,
            Some(window.scale_factor() as f32),
            window.theme(),
            None,
        );
        let egui_renderer = egui_wgpu::Renderer::new(
            renderer.device(),
            renderer.surface_format(),
            egui_wgpu::RendererOptions::default(),
        );
        self.state = Some(egui_state);
        self.renderer = Some(egui_renderer);
        crate::ui_theme::configure_theme_and_fonts(&self.ctx);
    }

    pub fn on_window_event(&mut self, window: &Window, event: &WindowEvent) {
        if let Some(egui_state) = &mut self.state {
            let _ = egui_state.on_window_event(window, event);
        }
    }

    pub fn wants_keyboard_input(&self) -> bool {
        self.ctx.egui_wants_keyboard_input()
    }

    pub fn wants_pointer_input(&self) -> bool {
        self.ctx.egui_wants_pointer_input()
    }

    /// Clears any retained widget keyboard/pointer focus inside `egui` when entering combat.
    pub fn clear_focus(&self) {
        self.ctx
            .memory_mut(|mem| mem.surrender_focus(egui::Id::NULL));
    }

    /// Runs one `egui` pass only when window, winit state, wgpu renderer, and surface are ready.
    pub fn run_frame(
        &mut self,
        window: &Window,
        surface_ready: bool,
        add_contents: impl FnMut(&egui::Context),
    ) -> Option<EguiFrame> {
        if !surface_ready || self.renderer.is_none() {
            return None;
        }
        let egui_state = self.state.as_mut()?;
        let raw_input = egui_state.take_egui_input(window);
        let full_output = self.ctx.run_pass(raw_input, add_contents);
        egui_state.handle_platform_output(window, full_output.platform_output);
        let primitives = self
            .ctx
            .tessellate(full_output.shapes, full_output.pixels_per_point);
        Some(EguiFrame {
            primitives,
            textures_delta: full_output.textures_delta,
            pixels_per_point: full_output.pixels_per_point,
        })
    }

    /// Builds an [`EguiPaintPayload`] borrowing the `egui_wgpu::Renderer` and mutable [`EguiFrame`].
    pub fn paint_payload<'a>(
        &'a mut self,
        frame: &'a mut EguiFrame,
        surface_size: [u32; 2],
    ) -> Option<EguiPaintPayload<'a>> {
        let renderer = self.renderer.as_mut()?;
        Some(EguiPaintPayload {
            renderer,
            primitives: &frame.primitives,
            textures_delta: &mut frame.textures_delta,
            screen_descriptor: egui_wgpu::ScreenDescriptor {
                size_in_pixels: surface_size,
                pixels_per_point: frame.pixels_per_point,
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn egui_frame_discard_and_drop_never_panic_with_pending_font_atlas_deltas() {
        let ctx = egui::Context::default();
        let full_output = ctx.run_pass(egui::RawInput::default(), |ui_ctx| {
            egui::Window::new("kairos_test").show(ui_ctx, |ui| {
                ui.label("KAIROS");
            });
        });

        assert!(
            !full_output.textures_delta.is_empty(),
            "first egui frame must generate font atlas TexturesDelta entries"
        );

        let frame = EguiFrame {
            primitives: Vec::new(),
            textures_delta: full_output.textures_delta,
            pixels_per_point: full_output.pixels_per_point,
        };
        // Explicit discard and implicit drop must clear TexturesDelta without epaint panic.
        frame.discard();
    }
}
