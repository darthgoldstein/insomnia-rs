//! Proto tab: the gRPC service and method picker.

use super::*;

impl Rustomnia {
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
                    .pressable(m.label.clone(), &p)
                    .on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GrpcSelect(i), w, cx))),
            );
        }
        let reflect = req.grpc_reflect;
        let source = |id: &'static str, label: &'static str, on: bool| {
            div()
                .id(id)
                .pressable(label, &p)
                .debug_selector(move || id.to_string())
                .px(sp(3.))
                .h(lh_xxs())
                .flex()
                .items_center()
                .rounded(px(3.))
                .cursor_pointer()
                .text_size(fs_sm())
                .text_color(if on { p.accent_text } else { p.text })
                .bg(if on { p.accent } else { p.hl_xs })
                .child(label)
        };
        let heading = |text: &'static str| {
            div()
                .px(pad_md())
                .pt(pad_md())
                .text_size(fs_xs())
                .font_weight(FontWeight::BOLD)
                .text_color(p.muted)
                .child(text)
        };
        v_flex()
            .id("grpc-proto")
            .size_full()
            .overflow_y_scroll()
            .child(heading("SERVICES FROM"))
            .child(
                h_flex()
                    .gap_1()
                    .px(pad_md())
                    .pt(sp(2.))
                    .child(
                        source("grpc-src-files", "Proto files", !reflect)
                            .on_click(cx.listener(|this, _, w, cx| this.grpc_set_reflect(false, w, cx))),
                    )
                    .child(
                        source("grpc-src-reflect", "Server reflection", reflect)
                            .on_click(cx.listener(|this, _, w, cx| this.grpc_set_reflect(true, w, cx))),
                    ),
            )
            .when(reflect, |d| {
                d.child(
                    h_flex()
                        .gap(sp(2.))
                        .p(pad_md())
                        .child(
                            div()
                                .flex_1()
                                .text_size(fs_sm())
                                .text_color(p.muted)
                                .child("The server at the request's address lists its own services and messages."),
                        )
                        .child(
                            outline_button("grpc-reflect-load", "Ask Server", &p)
                                .debug_selector(|| "grpc-reflect-load".into())
                                .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcLoad, w, cx))),
                        ),
                )
            })
            .when(!reflect, |d| {
                d.child(heading("PROTO FILES"))
                    .child(
                        h_flex()
                            .gap(sp(2.))
                            .p(pad_md())
                            .child(div().flex_1().child(Input::new(&self.grpc_input)))
                            .child(
                                outline_button("grpc-pick", "Choose…", &p).on_click(
                                    cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcPick, w, cx)),
                                ),
                            )
                            .child(
                                outline_button("grpc-load", "Reload", &p).on_click(
                                    cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcLoad, w, cx)),
                                ),
                            ),
                    )
                    .child(heading("IMPORT FOLDERS"))
                    .child(
                        div()
                            .px(pad_md())
                            .pt(sp(2.))
                            .child(Input::new(&self.grpc_include_input)),
                    )
            })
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
                    .child("METHODS  (⇡ client-streaming · ⇣ server-streaming)"),
            )
            .child(chips)
            .into_any_element()
    }
}
