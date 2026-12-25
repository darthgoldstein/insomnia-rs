//! Headers tab: the header rows (or gRPC metadata).

use super::*;

impl Rustomnia {
    pub(super) fn tab_headers(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let bulk = self.bulk;
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().child(if bulk {
                self.render_bulk(cx).into_any_element()
            } else {
                self.render_kv(KvKind::Headers, cx).into_any_element()
            }))
            .child(
                h_flex()
                    .h(lh_sm())
                    .flex_none()
                    .border_t_1()
                    .border_color(p.hl_md)
                    .child(
                        div()
                            .id("bulk-headers")
                            .debug_selector(|| "bulk-headers".into())
                            .flex()
                            .items_center()
                            .h_full()
                            .px(sp(4.))
                            .text_size(fs_xs())
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(if bulk { "Regular Edit" } else { "Bulk Edit" })
                            .pressable("Switch between bulk and regular editing", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.toggle_bulk(KvKind::Headers, w, cx))),
                    ),
            )
            .into_any_element()
    }
}
