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
            Some(winit::window::Theme::Dark),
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

    /// Releases any pointer buttons that were pressed inside `egui` right before entering
    /// active combat (e.g. clicking "Start Fight" / "Resume") so `wants_pointer_input()`
    /// never remains stuck `true` when `WindowEvent::MouseInput(Released)` is withheld.
    pub fn release_all_inputs(&mut self) {
        self.clear_focus();
        if let Some(egui_state) = &mut self.state {
            egui_state
                .egui_input_mut()
                .events
                .extend(synthetic_release_events());
        }
    }

    pub fn synthetic_release_events() -> Vec<egui::Event> {
        synthetic_release_events()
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

fn synthetic_release_events() -> Vec<egui::Event> {
    let mut out = Vec::with_capacity(4);
    for button in [
        egui::PointerButton::Primary,
        egui::PointerButton::Secondary,
        egui::PointerButton::Middle,
    ] {
        out.push(egui::Event::PointerButton {
            pos: egui::Pos2::ZERO,
            button,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
    }
    out.push(egui::Event::PointerGone);
    out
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

    #[test]
    fn synthetic_release_events_clear_stuck_pointer_pressed_state() {
        let ctx = egui::Context::default();
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(800.0, 600.0));
        let mut btn_center = egui::pos2(40.0, 20.0);

        // Pass 1: lay out the interactive button
        let init_raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.0),
            ..Default::default()
        };
        let mut out0 = ctx.run_pass(init_raw, |ui_ctx| {
            egui::Area::new(egui::Id::unique("test_btn_area"))
                .fixed_pos(egui::pos2(10.0, 10.0))
                .show(ui_ctx, |ui| {
                    btn_center = ui.button("START FIGHT").rect.center();
                });
        });
        out0.textures_delta.clear();

        // Pass 2: hover over the button so egui registers pointer-over-widget
        let mut hover_raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.016),
            ..Default::default()
        };
        hover_raw.events.push(egui::Event::PointerMoved(btn_center));
        let mut out_hover = ctx.run_pass(hover_raw, |ui_ctx| {
            egui::Area::new(egui::Id::unique("test_btn_area"))
                .fixed_pos(egui::pos2(10.0, 10.0))
                .show(ui_ctx, |ui| {
                    let _ = ui.button("START FIGHT");
                });
        });
        out_hover.textures_delta.clear();

        // Pass 3: press Primary on the hovered button and withhold Release
        let mut press_raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.032),
            ..Default::default()
        };
        press_raw.events.push(egui::Event::PointerButton {
            pos: btn_center,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        let mut out1 = ctx.run_pass(press_raw, |ui_ctx| {
            egui::Area::new(egui::Id::unique("test_btn_area"))
                .fixed_pos(egui::pos2(10.0, 10.0))
                .show(ui_ctx, |ui| {
                    let _ = ui.button("START FIGHT");
                });
        });
        out1.textures_delta.clear();
        assert!(
            ctx.egui_wants_pointer_input(),
            "pointer should be claimed while primary button stays pressed without release"
        );

        // Pass 4: switch to non-interactive HUD and flush synthetic release events
        ctx.memory_mut(|mem| mem.surrender_focus(egui::Id::NULL));
        let mut release_raw = egui::RawInput {
            screen_rect: Some(screen),
            time: Some(0.048),
            ..Default::default()
        };
        release_raw.events.extend(synthetic_release_events());
        let mut out2 = ctx.run_pass(release_raw, |ui_ctx| {
            egui::Area::new(egui::Id::unique("non_interactive_hud"))
                .interactable(false)
                .show(ui_ctx, |ui| {
                    ui.label("HUD");
                });
        });
        out2.textures_delta.clear();
        assert!(
            !ctx.egui_wants_pointer_input(),
            "synthetic release flush must clear wants_pointer_input immediately on combat entry"
        );
    }
}
