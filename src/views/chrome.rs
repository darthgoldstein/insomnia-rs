//! Window chrome: the logo, header buttons and shortcut help.
use super::*;

/// The app's mark (a cog around an eye) at the usual 24 px.
pub(super) fn logo() -> Div {
    logo_at(24.)
}

/// The app's mark at `size` px, drawn from a PNG rendered from `assets/icon/rustomnia.svg`.
pub(crate) fn logo_at(size: f32) -> Div {
    static MARK: std::sync::OnceLock<std::sync::Arc<Image>> = std::sync::OnceLock::new();
    let mark = MARK.get_or_init(|| {
        std::sync::Arc::new(Image::from_bytes(
            ImageFormat::Png,
            include_bytes!("../../assets/icon/mark-96.png").to_vec(),
        ))
    });
    div().size(px(size)).flex_none().child(img(mark.clone()).size_full())
}

pub(super) fn header_button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .h(sp(7.))
        .px(sp(2.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

pub(super) fn shortcut_row(label: &str, keys: &str, p: &Pal) -> impl IntoElement + use<> {
    h_flex()
        .gap(rem(3.))
        .justify_between()
        .w(rem(22.))
        .child(div().child(label.to_string()))
        .child(
            div()
                .px(sp(1.5))
                .rounded(px(1.4))
                .bg(p.hl_sm)
                .text_color(p.text)
                .text_size(fs_xs())
                .child(keys.to_string()),
        )
}
