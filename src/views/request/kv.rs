//! Key/value editors: params, headers and form rows, plus bulk edit.

use super::*;

impl Insomnia {
    pub(super) fn render_bulk(&mut self, _cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().size_full().child(Editor::new(&self.bulk_editor).h(relative(1.)))
    }

    /// Key/value table (`key-value-editor.tsx`): toolbar, rows, trailing blank row.
    pub(super) fn render_kv(&mut self, kind: KvKind, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let k = match kind {
            KvKind::Params => 0usize,
            KvKind::Headers => 1,
            KvKind::Form => 2,
        };
        let show_desc = self.show_desc;
        let nrows = self.rows(kind).len();

        let tool = |id: ElementId, label: &str, ic: Ic| {
            div()
                .id(id)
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
        };
        let toolbar = h_flex()
            .h(lh_sm())
            .flex_none()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                tool(("kv-add", k).into(), "Add", Ic::Plus)
                    .on_click(cx.listener(move |this, _, w, cx| this.add_row(kind, w, cx))),
            )
            .child({
                let t = tool(("kv-delall", k).into(), "Delete all", Ic::Trash);
                if nrows == 0 {
                    t.opacity(0.5).cursor_default()
                } else {
                    t.on_click(cx.listener(move |this, _, w, cx| this.delete_all_rows(kind, w, cx)))
                }
            })
            .child({
                let t = tool(
                    ("kv-desc", k).into(),
                    "Description",
                    if show_desc { Ic::ToggleOn } else { Ic::ToggleOff },
                );
                t.on_click(cx.listener(|this, _, _w, cx| {
                    this.show_desc = !this.show_desc;
                    cx.notify();
                }))
            });

        let square = |id: ElementId, ic: Ic, visible: bool| {
            let d = div()
                .id(id)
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
        };

        let row_shell = |blank: bool| {
            h_flex()
                .h(lh_sm())
                .flex_none()
                .items_center()
                .gap(sp(2.))
                .px(sp(2.))
                .bg(p.bg)
                .when(blank, |d| d)
        };

        let mut rows: Vec<AnyElement> = vec![];
        for (i, r) in self.rows(kind).iter().enumerate() {
            let enabled = r.enabled;
            rows.push(
                row_shell(false)
                    .id(("kv-row", k * 1000 + i))
                    .opacity(if enabled { 1.0 } else { 0.4 })
                    .child(
                        div()
                            .flex()
                            .w(sp(5.))
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .p(sp(2.))
                            .text_color(p.muted)
                            .child(icon(Ic::GripVertical, px(5.5))),
                    )
                    .child(div().flex_1().min_w_0().child(Input::new(&r.name).appearance(false)))
                    .child(div().flex_1().min_w_0().child(Input::new(&r.value).appearance(false)))
                    .when(show_desc, |d| {
                        d.child(div().flex_1().min_w_0().child(Input::new(&r.desc).appearance(false)))
                    })
                    .child(
                        h_flex()
                            .gap(sp(1.))
                            .items_center()
                            .child(
                                square(
                                    ("kv-cb", k * 1000 + i).into(),
                                    if enabled { Ic::SquareCheck } else { Ic::Square },
                                    true,
                                )
                                .on_click(cx.listener(move |this, _, _w, cx| this.toggle_row(kind, i, cx))),
                            )
                            .child(
                                square(("kv-del", k * 1000 + i).into(), Ic::Trash, true)
                                    .on_click(cx.listener(move |this, _, w, cx| this.remove_row(kind, i, w, cx))),
                            ),
                    )
                    .into_any_element(),
            );
        }
        // trailing blank row
        let blank = &self.blanks[k];
        rows.push(
            row_shell(true)
                .id(("kv-blank", k))
                .child(
                    div()
                        .flex()
                        .w(sp(5.))
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .p(sp(2.))
                        .invisible()
                        .child(icon(Ic::GripVertical, px(5.5))),
                )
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
                        .child(square(("kv-bcb", k).into(), Ic::SquareCheck, false))
                        .child(square(("kv-bdel", k).into(), Ic::Trash, false)),
                )
                .into_any_element(),
        );

        v_flex().size_full().child(toolbar).child(
            div()
                .id(("kv-scroll", k))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt(sp(1.))
                .children(rows),
        )
    }

    // ===================================================================
    // Response pane
    // ===================================================================
}
