//! Buttons, tags, tab labels, checkboxes and switches.

use super::*;

/// Makes a clickable element usable from the keyboard and named for screen readers: a tab stop (Enter or Space
/// presses it), a visible focus ring, and an accessible label with the button role.
pub trait Pressable: Sized {
    fn pressable(self, label: impl Into<SharedString>, p: &Pal) -> Self;
}

impl Pressable for Stateful<Div> {
    fn pressable(self, label: impl Into<SharedString>, p: &Pal) -> Self {
        let ring = p.accent;
        self.focusable()
            .tab_stop(true)
            .focus_visible(move |s| s.border_1().border_color(ring))
            .aria_label(label.into())
            .role(Role::Button)
    }
}

/// Ghost button used throughout Insomnia:
/// `rounded-xs px-2 hover:bg-(--hl-xs) aria-pressed:bg-(--hl-sm)`.
pub fn button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let label: SharedString = label.into();
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(2.))
        .h(sp(7.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .aria_label(label.clone())
        .child(label)
}

/// `rounded-xs bg-(--color-surprise) px-4 py-1 text-sm font-semibold text-(--color-font-surprise)`
pub fn primary_button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let label: SharedString = label.into();
    let accent = p.accent;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .bg(p.accent)
        .text_color(p.accent_text)
        .cursor_pointer()
        .hover(move |s| s.bg(accent.opacity(0.9)))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .aria_label(label.clone())
        .child(label)
}

/// `rounded-xs border border-(--hl-md) px-4 py-1 text-sm font-semibold hover:bg-(--hl-xs)`
pub fn outline_button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let label: SharedString = label.into();
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .border_1()
        .border_color(p.hl_md)
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .aria_label(label.clone())
        .child(label)
}

/// Response header tag (`.tag` / StatusTag / TimeTag / SizeTag).
pub fn tag(label: impl Into<SharedString>, color: Hsla, p: &Pal) -> Div {
    div()
        .flex()
        .items_center()
        .h(lh_xxs())
        .px(pad_sm())
        .mr(pad_xs())
        .rounded(rem(0.2))
        .text_size(fs_sm())
        .font_weight(FontWeight::MEDIUM)
        .bg(color)
        .text_color(if color == p.muted { p.text } else { p.font_on_color })
        .child(label.into())
}

/// Neutral time/size tag.
pub fn plain_tag(label: impl Into<SharedString>, p: &Pal) -> Div {
    div()
        .flex()
        .items_center()
        .h(lh_xxs())
        .px(pad_sm())
        .mr(pad_xs())
        .rounded(rem(0.2))
        .text_size(fs_sm())
        .bg(p.hl_sm)
        .text_color(p.text)
        .child(label.into())
}

/// Request/response pane tab (react-aria `Tab` classes from request-pane.tsx).
pub fn tab_label(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    count: Option<usize>,
    active: bool,
    p: &Pal,
) -> Stateful<Div> {
    let (hl_sm, text) = (p.hl_sm, p.text);
    let mut d = div()
        .id(id)
        .flex()
        .flex_none()
        .items_center()
        .justify_between()
        .gap(sp(2.))
        .h_full()
        .px(sp(3.))
        .py(sp(1.))
        .cursor_pointer()
        .child(label.into());
    d = if active {
        d.bg(p.hl_xs).text_color(p.text).hover(move |s| s.bg(hl_sm))
    } else {
        d.text_color(p.muted).hover(move |s| s.bg(hl_sm).text_color(text))
    };
    if let Some(n) = count
        && n > 0
    {
        d = d.child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .h(sp(6.))
                .min_w(sp(6.))
                .p(sp(1.))
                .rounded(sp(4.))
                .border_1()
                .border_color(p.muted)
                .text_size(fs_xs())
                .child(n.to_string()),
        );
    }
    d
}

/// Green "has content" dot shown next to a tab label.
pub fn tab_dot(p: &Pal) -> Div {
    let _ = p;
    div()
        .flex()
        .items_center()
        .justify_center()
        .h(sp(6.))
        .min_w(sp(6.))
        .p(sp(1.))
        .rounded(sp(4.))
        .border_1()
        .border_color(gray(1.0))
        .child(div().size(sp(2.)).rounded_full().bg(c(0x22c55e)))
}

pub fn checkbox(id: impl Into<ElementId>, on: bool, p: &Pal) -> Stateful<Div> {
    let mut d = div()
        .id(id)
        .role(Role::CheckBox)
        .flex()
        .items_center()
        .justify_center()
        .size(rem(1.2))
        .rounded(px(2.))
        .border_1()
        .cursor_pointer()
        .text_size(fs_xs());
    if on {
        d = d
            .bg(p.accent)
            .border_color(p.accent)
            .text_color(p.accent_text)
            .child(crate::icons::icon(crate::icons::Ic::Check, fs_xs()));
    } else {
        d = d.border_color(p.hl_lg);
    }
    d
}

/// The focus handle a switch keeps between frames, so the switch can be reached with Tab.
#[derive(Debug)]
pub struct SwitchFocus(pub FocusHandle);

/// An on/off switch. It is a tab stop with its own focus handle; a focused switch fires its click handler
/// on Space or Enter, as gpui does for any focused element.
pub fn switch(id: impl Into<ElementId>, on: bool, p: &Pal, window: &mut Window, cx: &mut App) -> Stateful<Div> {
    let id: ElementId = id.into();
    let focus = window
        .use_keyed_state(id.clone(), cx, |_, cx| SwitchFocus(cx.focus_handle()))
        .read(cx)
        .0
        .clone();
    let knob = div().size(px(12.)).rounded_full().bg(white());
    let mut d = div()
        .id(id)
        .track_focus(&focus)
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .role(Role::Switch)
        .flex()
        .items_center()
        .w(px(30.))
        .h(px(16.))
        .px(px(2.))
        .rounded_full()
        .cursor_pointer();
    if on {
        d = d.bg(p.success).justify_end();
    } else {
        d = d.bg(p.hl_lg).justify_start();
    }
    d.child(knob)
}

/// Variants with a leading icon.
pub fn primary_button_i(
    id: impl Into<ElementId>,
    ic: crate::icons::Ic,
    label: impl Into<SharedString>,
    p: &Pal,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let accent = p.accent;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .bg(p.accent)
        .text_color(p.accent_text)
        .cursor_pointer()
        .hover(move |s| s.bg(accent.opacity(0.9)))
        .child(crate::icons::icon(ic, fs_sm()))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .aria_label(label.clone())
        .child(label)
}

pub fn outline_button_i(
    id: impl Into<ElementId>,
    ic: crate::icons::Ic,
    label: impl Into<SharedString>,
    p: &Pal,
) -> Stateful<Div> {
    let label: SharedString = label.into();
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .px(sp(4.))
        .py(sp(1.))
        .h(sp(8.))
        .rounded(px(1.4))
        .border_1()
        .border_color(p.hl_md)
        .text_size(fs_sm())
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(crate::icons::icon(ic, fs_sm()))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .aria_label(label.clone())
        .child(label)
}

pub fn header_button_i(
    id: impl Into<ElementId>,
    ic: crate::icons::Ic,
    label: impl Into<SharedString>,
    p: &Pal,
) -> Stateful<Div> {
    let label: SharedString = label.into();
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
        .child(crate::icons::icon(ic, fs_sm()))
        .focusable()
        .tab_stop(true)
        .focus_visible(|s| s.border_1().border_color(p.accent))
        .aria_label(label.clone())
        .child(label)
}
