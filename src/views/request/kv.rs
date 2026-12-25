//! Key/value editors: params, headers and form rows, plus bulk edit.

use super::*;

impl Rustomnia {
    pub(super) fn render_bulk(&mut self, _cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().size_full().child(Editor::new(&self.bulk_editor).h(relative(1.)))
    }

    /// Key/value table (`key-value-editor.tsx`): toolbar, rows, trailing blank row.
    pub(super) fn render_kv(&mut self, kind: KvKind, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let k = kv_index(kind);
        let show_desc = self.show_desc;
        let mut rows: Vec<AnyElement> = self
            .rows(kind)
            .iter()
            .enumerate()
            .map(|(i, r)| {
                let popup = self
                    .ac
                    .clone()
                    .filter(|ac| self.ac_shown && ac.target == r.value)
                    .map(|ac| ac_popup(p, &ac, cx));
                kv_row(p, r, (kind, k, i), show_desc, popup, cx)
            })
            .collect();
        rows.push(kv_blank_row(p, &self.blanks[k], k, show_desc));

        v_flex().size_full().child(self.kv_toolbar(p, kind, cx)).child(
            div()
                .id(("kv-scroll", k))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt(sp(1.))
                .children(rows),
        )
    }

    /// Add, Delete all and the Description toggle above the table.
    fn kv_toolbar(&mut self, p: Pal, kind: KvKind, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let k = kv_index(kind);
        let nrows = self.rows(kind).len();
        let show_desc = self.show_desc;
        h_flex()
            .h(lh_sm())
            .flex_none()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                kv_tool(p, ("kv-add", k).into(), "Add", Ic::Plus)
                    .on_click(cx.listener(move |this, _, w, cx| this.add_row(kind, w, cx))),
            )
            .child({
                let t = kv_tool(p, ("kv-delall", k).into(), "Delete all", Ic::Trash);
                if nrows == 0 {
                    t.opacity(0.5).cursor_default()
                } else {
                    t.on_click(cx.listener(move |this, _, w, cx| this.delete_all_rows(kind, w, cx)))
                }
            })
            .child(
                kv_tool(
                    p,
                    ("kv-desc", k).into(),
                    "Description",
                    if show_desc { Ic::ToggleOn } else { Ic::ToggleOff },
                )
                .debug_selector(move || format!("kv-desc-{k}"))
                .on_click(cx.listener(|this, _, _w, cx| {
                    this.show_desc = !this.show_desc;
                    cx.notify();
                })),
            )
    }
}

/// Index of a key/value table, used to keep element ids unique per table.
fn kv_index(kind: KvKind) -> usize {
    match kind {
        KvKind::Params => 0,
        KvKind::Headers => 1,
        KvKind::Form => 2,
    }
}

/// One toolbar button: icon and label.
fn kv_tool(p: Pal, id: ElementId, label: &str, ic: Ic) -> Stateful<Div> {
    div()
        .id(id)
        .pressable(label.to_string(), &p)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .h_full()
        .px(sp(4.))
        .py(sp(1.))
        .text_size(fs_xs())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(p.hl_xs))
        .child(icon(ic, fs_xs()))
        .child(label.to_string())
}

/// A square icon button at the end of a row. Hidden (but still laid out) when `visible` is false.
fn kv_square(p: Pal, id: ElementId, ic: Ic, visible: bool) -> Stateful<Div> {
    let label = if matches!(ic, Ic::Trash) {
        "Delete row"
    } else {
        "Enable or disable row"
    };
    let d = div()
        .id(id)
        .pressable(label, &p)
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(sp(7.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(p.hl_xs))
        .child(icon(ic, fs_sm()));
    if visible { d } else { d.invisible() }
}

/// The shared row layout: grip, name, value, optional description, then the row's buttons.
fn kv_row_shell(p: Pal) -> Div {
    h_flex()
        .h(lh_sm())
        .flex_none()
        .items_center()
        .gap(sp(2.))
        .px(sp(2.))
        .bg(p.bg)
}

/// A saved row: editable inputs plus the enable and delete buttons.
fn kv_row(
    p: Pal,
    r: &KvRow,
    (kind, k, i): (KvKind, usize, usize),
    show_desc: bool,
    popup: Option<AnyElement>,
    cx: &mut Context<Rustomnia>,
) -> AnyElement {
    let value = r.value.clone();
    let enabled = r.enabled;
    kv_row_shell(p)
        .id(("kv-row", k * 1000 + i))
        .opacity(if enabled { 1.0 } else { 0.4 })
        .child(grip(p, false))
        .child(div().flex_1().min_w_0().child(Input::new(&r.name).appearance(false)))
        .child(
            div()
                .relative()
                .flex_1()
                .min_w_0()
                .debug_selector(move || format!("kv-value-{k}-{i}"))
                .capture_key_down(cx.listener(move |this, ev: &KeyDownEvent, w, cx| {
                    if this.ac.as_ref().is_some_and(|ac| ac.target == value)
                        && this.autocomplete_key(ev.keystroke.key.as_str(), w, cx)
                    {
                        cx.stop_propagation();
                    }
                }))
                .child(Input::new(&r.value).appearance(false))
                .children(popup),
        )
        .when(show_desc, |d| {
            d.child(div().flex_1().min_w_0().child(Input::new(&r.desc).appearance(false)))
        })
        .child(
            h_flex()
                .gap(sp(1.))
                .items_center()
                .child(
                    kv_square(
                        p,
                        ("kv-cb", k * 1000 + i).into(),
                        if enabled { Ic::SquareCheck } else { Ic::Square },
                        true,
                    )
                    .on_click(cx.listener(move |this, _, _w, cx| this.toggle_row(kind, i, cx))),
                )
                .child(
                    kv_square(p, ("kv-del", k * 1000 + i).into(), Ic::Trash, true)
                        .on_click(cx.listener(move |this, _, w, cx| this.remove_row(kind, i, w, cx))),
                ),
        )
        .into_any_element()
}

/// The trailing blank row that new entries are typed into. Its buttons are invisible.
fn kv_blank_row(p: Pal, blank: &KvRow, k: usize, show_desc: bool) -> AnyElement {
    kv_row_shell(p)
        .id(("kv-blank", k))
        .child(grip(p, true))
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(&blank.name).appearance(false)),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .child(Input::new(&blank.value).appearance(false)),
        )
        .when(show_desc, |d| d.child(div().flex_1().min_w_0().child(div().h(px(1.)))))
        .child(
            h_flex()
                .gap(sp(1.))
                .child(kv_square(p, ("kv-bcb", k).into(), Ic::SquareCheck, false))
                .child(kv_square(p, ("kv-bdel", k).into(), Ic::Trash, false)),
        )
        .into_any_element()
}

/// The drag grip at the start of a row. Invisible on the blank row.
fn grip(p: Pal, invisible: bool) -> impl IntoElement {
    let d = div()
        .flex()
        .w(sp(5.))
        .flex_none()
        .items_center()
        .justify_center()
        .p(sp(2.))
        .text_color(p.muted)
        .child(icon(Ic::GripVertical, px(5.5)));
    if invisible { d.invisible() } else { d }
}
