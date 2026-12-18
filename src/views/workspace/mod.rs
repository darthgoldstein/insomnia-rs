//! Workspace layout and the request tree sidebar.
use super::*;

mod sidebar;

impl Insomnia {
    #[allow(
        clippy::expect_used,
        reason = "the caller renders this view only when a workspace is selected"
    )]
    pub(super) fn render_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let horizontal = self.data.settings.horizontal_layout;
        let ratio = self.data.settings.pane_ratio;
        let sw = self.data.settings.sidebar_width;
        let ws = self
            .ws()
            .cloned()
            .expect("render_workspace is only called with a selected workspace");

        let tabstrip = self.render_tab_strip(&ws, cx);
        let pane_header = self.render_pane_header(&ws, cx);
        let sidebar = self.render_sidebar(&ws, window, cx);
        let request = self.render_request_pane(window, cx);
        let response = self.render_response_pane(window, cx);
        let has_req = self.active_id().is_some();

        let handle_h = div()
            .id("pane-split")
            .w(px(1.))
            .h_full()
            .flex_none()
            .bg(p.hl_md)
            .relative()
            .child(
                div()
                    .id("pane-split-hit")
                    .absolute()
                    .left(px(-3.))
                    .w(px(7.))
                    .h_full()
                    .cursor_col_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                            this.drag = Some(Drag::Pane);
                            cx.notify();
                        }),
                    ),
            );
        let handle_v = div()
            .id("pane-split-v")
            .h(px(1.))
            .w_full()
            .flex_none()
            .bg(p.hl_md)
            .relative()
            .child(
                div()
                    .id("pane-split-v-hit")
                    .absolute()
                    .top(px(-3.))
                    .h(px(7.))
                    .w_full()
                    .cursor_row_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                            this.drag = Some(Drag::Pane);
                            cx.notify();
                        }),
                    ),
            );

        let panes = if !has_req {
            div().size_full().bg(p.panel).child(request).into_any_element()
        } else if horizontal {
            h_flex()
                .size_full()
                .child(
                    div()
                        .w(relative(ratio))
                        .h_full()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(request),
                )
                .child(handle_h)
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(response),
                )
                .into_any_element()
        } else {
            v_flex()
                .size_full()
                .child(
                    div()
                        .h(relative(ratio))
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(request),
                )
                .child(handle_v)
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(response),
                )
                .into_any_element()
        };

        v_flex().size_full().child(tabstrip).child(pane_header).child(
            h_flex()
                .flex_1()
                .min_h_0()
                .when(self.sidebar_visible, |d| {
                    d.child(div().w(px(sw)).h_full().flex_none().child(sidebar)).child(
                        div()
                            .id("sidebar-split")
                            .w(px(1.))
                            .h_full()
                            .flex_none()
                            .bg(p.hl_md)
                            .relative()
                            .child(
                                div()
                                    .id("sidebar-split-hit")
                                    .absolute()
                                    .left(px(-3.))
                                    .w(px(7.))
                                    .h_full()
                                    .cursor_col_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                                            this.drag = Some(Drag::Sidebar);
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    )
                })
                .child(div().flex_1().min_w_0().h_full().child(panes)),
        )
    }
}
