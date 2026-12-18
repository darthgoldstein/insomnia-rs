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
        let note = if proto == ReqProto::Ws {
            "Type a message and press Send (or ⌘↵) while connected."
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
                    }),
            )
            .into_any_element()
    }
}
