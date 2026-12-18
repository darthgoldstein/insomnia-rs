//! Proto tab: the gRPC service and method picker.

use super::*;

impl Insomnia {
    pub(super) fn tab_proto(&mut self, p: Pal, req: &RequestData, cx: &mut Context<Self>) -> AnyElement {
        let methods = self.grpc_methods();
        let note = self.grpc_note();
        let cur = req.grpc_method.clone();
        let mut chips = h_flex().gap_1().flex_wrap().px(pad_md()).py(sp(2.));
        for (i, m) in methods.iter().enumerate() {
            let sel = m.path == cur;
            chips = chips.child(
                div()
                    .id(("gm", i))
                    .px(sp(2.))
                    .h(lh_xxs())
                    .flex()
                    .items_center()
                    .rounded(px(3.))
                    .cursor_pointer()
                    .text_size(fs_sm())
                    .text_color(if sel { p.accent_text } else { p.text })
                    .bg(if sel { p.accent } else { p.hl_xs })
                    .hover(|s| s.bg(if sel { p.accent } else { p.hl_sm }))
                    .child(format!(
                        "{}{}{}",
                        m.label,
                        if m.client_streaming { " ⇡" } else { "" },
                        if m.server_streaming { " ⇣" } else { "" }
                    ))
                    .on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GrpcSelect(i), w, cx))),
            );
        }
        v_flex()
            .id("grpc-proto")
            .size_full()
            .overflow_y_scroll()
            .child(
                div()
                    .px(pad_md())
                    .pt(pad_md())
                    .text_size(fs_xs())
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.muted)
                    .child("PROTO FILE"),
            )
            .child(
                h_flex()
                    .gap(sp(2.))
                    .p(pad_md())
                    .child(div().flex_1().child(Input::new(&self.grpc_input)))
                    .child(
                        outline_button("grpc-pick", "Choose…", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcPick, w, cx))),
                    )
                    .child(
                        outline_button("grpc-load", "Reload", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcLoad, w, cx))),
                    ),
            )
            .when_some(note, |d, (msg, bad)| {
                d.child(
                    div()
                        .px(pad_md())
                        .text_size(fs_sm())
                        .text_color(if bad { p.danger } else { p.muted })
                        .child(msg),
                )
            })
            .child(
                div()
                    .px(pad_md())
                    .pt(pad_md())
                    .text_size(fs_xs())
                    .font_weight(FontWeight::BOLD)
                    .text_color(p.muted)
                    .child("METHODS  (⇡ client-streaming, unsupported · ⇣ server-streaming)"),
            )
            .child(chips)
            .into_any_element()
    }
}
