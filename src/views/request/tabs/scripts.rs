//! Scripts tab: pre-request and after-response script editors.

use super::*;

impl Rustomnia {
    pub(super) fn tab_scripts(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let post = self.script_post;
        let sub = |id: &'static str, label: &str, active: bool, to_post: bool, cx: &mut Context<Self>| {
            tab_label(id, label.to_string(), None, active, &p)
                .debug_selector(move || id.to_string())
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.script_post = to_post;
                    cx.notify();
                }))
        };
        v_flex()
        .size_full()
        .child(h_flex().h(lh_sm()).flex_none().px(sp(2.)).items_center().border_b_1().border_color(p.hl_md).child(sub("sc-pre", "Pre-request", !post, false, cx)).child(sub("sc-post", "After-response", post, true, cx)))
        .child(div().flex_1().min_h_0().child(Editor::new(if post { &self.post_script } else { &self.pre_script }).h(relative(1.))))
        .child(
            div().flex_none().px(pad_md()).py(sp(1.)).border_t_1().border_color(p.hl_md).text_size(fs_xs()).text_color(p.muted).child(if post {
                "api.response · api.test(name, fn) · api.expect(v) · api.environment.set(k, v) · console.log (also as insomnia.* and pm.*)"
            } else {
                "api.request.url / .method / .headers.add({key, value}) / .body.raw · api.environment.get(k) · console.log (also as insomnia.* and pm.*)"
            }),
        )
        .into_any_element()
    }
}
