//! Disabled-control explanations.
//!
//! egui hides `on_hover_text` tooltips on disabled widgets, so a control that
//! is greyed out without an `on_disabled_hover_text` reason is a dead end for
//! the operator. `DisabledHint` keeps those reasons short and uniform.

use eframe::egui;

pub trait DisabledHint {
    /// Show `reason` as a tooltip while this control is disabled.
    fn disabled_hint(self, reason: &str) -> Self;
}

impl DisabledHint for egui::Response {
    fn disabled_hint(self, reason: &str) -> Self {
        if reason.is_empty() {
            self
        } else {
            self.on_disabled_hover_text(reason)
        }
    }
}

/// The standard reason for controls that need an active schedule.
pub const NEED_SCHEDULE: &str = "Belum ada jadwal aktif. Buat atau buka jadwal dulu.";
/// The standard reason for controls that need a selected schedule item.
pub const NEED_ITEM: &str = "Pilih item jadwal dulu.";
/// The standard reason for controls that need a Live item.
pub const NEED_LIVE: &str = "Belum ada item Live.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_are_non_empty_and_informative() {
        assert!(!NEED_SCHEDULE.is_empty());
        assert!(!NEED_ITEM.is_empty());
        assert!(!NEED_LIVE.is_empty());
    }

    #[test]
    fn disabled_hint_attaches_without_panic() {
        let ctx = egui::Context::default();
        let mut pass = ctx.run_pass(Default::default(), |ctx| {
            egui::Area::new(egui::Id::unique("test_hints")).show(ctx, |ui| {
                ui.add_enabled(false, egui::Button::new("Test"))
                    .disabled_hint(NEED_SCHEDULE);
                ui.add_enabled(false, egui::Button::new("Test 2"))
                    .disabled_hint("");
            });
        });
        pass.textures_delta.clear();
    }
}
