//! Light and dark themes and the Insomnia palette.
use super::*;

impl Insomnia {
    pub fn set_dark(&mut self, dark: bool, window: &mut Window, cx: &mut Context<Self>) {
        let name = if dark { "default" } else { "studio-light" };
        self.set_theme(name, window, cx);
    }

    /// Select a theme by name and re-skin the whole app.
    pub fn set_theme(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.data.settings.theme = name.to_string();
        self.refresh_theme(window, cx);
    }

    /// Recompute the palette from settings (+ system appearance when auto-detect is on).
    pub fn refresh_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let sys_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        self.pal = Pal::by_name(&effective_theme(&self.data.settings, sys_dark));
        self.data.settings.dark = self.pal.dark;
        gpui_component::Theme::change(
            if self.pal.dark {
                gpui_component::ThemeMode::Dark
            } else {
                gpui_component::ThemeMode::Light
            },
            Some(window),
            cx,
        );
        apply_theme(&self.pal, cx);
        self.data.save();
        cx.notify();
    }
}

pub fn apply_theme(pal: &Pal, cx: &mut gpui::App) {
    let theme = gpui_component::Theme::global_mut(cx);
    theme.font_size = crate::ui::rem(1.0);
    theme.mono_font_size = crate::ui::rem(1.0);
    theme.radius = gpui::px(1.4);
    theme.background = pal.bg;
    theme.foreground = pal.text;
    theme.border = pal.hl_sm;
    theme.input = pal.hl_sm;
    theme.muted_foreground = pal.muted;
    theme.popover = pal.bg;
    theme.ring = pal.hl_md;
}
