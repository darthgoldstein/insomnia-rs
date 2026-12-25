//! Window chrome: the logo, header buttons and shortcut help.
use super::*;

pub(super) fn logo(p: &Pal) -> Div {
    // Placeholder mark until the logo is redesigned: still the purple disc and crescent taken from Insomnia.
    let purple: Hsla = rgb(0x4000BF).into();
    div()
        .relative()
        .size(px(24.))
        .rounded_full()
        .bg(purple)
        .child(
            div()
                .absolute()
                .left(px(5.))
                .top(px(5.))
                .size(px(14.))
                .rounded_full()
                .bg(white()),
        )
        .child(
            div()
                .absolute()
                .left(px(8.))
                .top(px(7.))
                .size(px(13.))
                .rounded_full()
                .bg(purple),
        )
        .child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(9.))
                .size(px(5.))
                .rounded_full()
                .bg(p.accent.opacity(0.0)),
        )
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
