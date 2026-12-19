//! Message tab: the request body editor for JSON, and the WebSocket send bar.

use super::*;

impl Insomnia {
    pub(super) fn tab_message(
        &mut self,
        p: Pal,
        proto: ReqProto,
        (ws_live, ws_connecting): (bool, bool),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let streaming = proto == ReqProto::Grpc && self.grpc_active_streams();
        let stream_live = self.active_id().is_some_and(|id| self.grpc_stream_live(&id));
        let note = if proto == ReqProto::Ws {
            "Type a message and press Send (or ⌘↵) while connected."
        } else if streaming {
            "Each Send adds a message to the open call · End stream closes the sending side."
        } else {
            "Request message as JSON · variables like {{ _.x }} are expanded."
        };
        v_flex()
            .size_full()
            .child(div().flex_1().min_h_0().child(Editor::new(&self.body).h(relative(1.))))
            .child(
                h_flex()
                    .h(lh_sm())
                    .flex_none()
                    .items_center()
                    .justify_between()
                    .px(sp(2.))
                    .border_t_1()
                    .border_color(p.hl_md)
                    .child(div().text_size(fs_xs()).text_color(p.muted).child(note))
                    .when(proto == ReqProto::Ws, |d| {
                        d.child(
                            div()
                                .id("ws-send")
                                .flex()
                                .items_center()
                                .h_full()
                                .px(sp(4.))
                                .text_size(fs_xs())
                                .cursor_pointer()
                                .bg(if ws_live && !ws_connecting { p.accent } else { p.hl_sm })
                                .text_color(if ws_live && !ws_connecting {
                                    p.accent_text
                                } else {
                                    p.muted
                                })
                                .child("Send message")
                                .on_click(cx.listener(|this, _, _w, cx| this.ws_send(cx))),
                        )
                    })
                    .when(streaming, |d| {
                        d.child(
                            h_flex()
                                .h_full()
                                .items_center()
                                .child(
                                    div()
                                        .id("grpc-send")
                                        .flex()
                                        .items_center()
                                        .h_full()
                                        .px(sp(4.))
                                        .text_size(fs_xs())
                                        .cursor_pointer()
                                        .bg(p.accent)
                                        .text_color(p.accent_text)
                                        .child("Send")
                                        .on_click(cx.listener(|this, _, w, cx| this.grpc_send(w, cx))),
                                )
                                .child(
                                    div()
                                        .id("grpc-end")
                                        .flex()
                                        .items_center()
                                        .h_full()
                                        .px(sp(4.))
                                        .text_size(fs_xs())
                                        .when(stream_live, |d| d.cursor_pointer())
                                        .bg(if stream_live { p.hl_sm } else { p.panel })
                                        .text_color(if stream_live { p.text } else { p.muted })
                                        .child("End stream")
                                        .on_click(cx.listener(move |this, _, _w, cx| {
                                            if stream_live {
                                                this.grpc_stream_end(cx);
                                            }
                                        })),
                                ),
                        )
                    }),
            )
            .into_any_element()
    }
}
