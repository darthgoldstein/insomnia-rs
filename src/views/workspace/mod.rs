//! Workspace layout and the request tree sidebar.
use super::*;

mod sidebar;

/// A draggable divider. Vertical dividers separate columns; horizontal ones separate rows.
fn divider(
    p: Pal,
    ids: (&'static str, &'static str),
    vertical: bool,
    drag: Drag,
    cx: &mut Context<Rustomnia>,
) -> impl IntoElement {
    let (id, hit) = ids;
    let line = div().id(id).flex_none().bg(p.hl_md).relative();
    let line = if vertical {
        line.w(px(1.)).h_full()
    } else {
        line.h(px(1.)).w_full()
    };
    let grab = div().id(hit).absolute();
    let grab = if vertical {
        grab.left(px(-3.)).w(px(7.)).h_full().cursor_col_resize()
    } else {
        grab.top(px(-3.)).h(px(7.)).w_full().cursor_row_resize()
    };
    line.child(grab.debug_selector(move || hit.to_string()).on_mouse_down(
        MouseButton::Left,
        cx.listener(move |this, _: &MouseDownEvent, _w, cx| {
            this.drag = Some(drag);
            cx.notify();
        }),
    ))
}

/// The request and response panes, side by side or stacked, split at `ratio`.
fn split_panes(
    p: Pal,
    horizontal: bool,
    ratio: f32,
    request: AnyElement,
    response: AnyElement,
    cx: &mut Context<Rustomnia>,
) -> AnyElement {
    if horizontal {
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
            .child(divider(p, ("pane-split", "pane-split-hit"), true, Drag::Pane, cx))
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
            .child(divider(p, ("pane-split-v", "pane-split-v-hit"), false, Drag::Pane, cx))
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
    }
}

impl Rustomnia {
    #[allow(
        clippy::expect_used,
        reason = "the caller renders this view only when a workspace is selected"
    )]
    pub(super) fn render_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let horizontal = self.data.settings.horizontal_layout;
        let ratio = self.data.settings.pane_ratio;
        let sw = self.data.settings.sidebar_width;
        if self.ws().is_some_and(Workspace::is_mock) {
            // A mock server workspace is one page: its controls and routes.
            return div()
                .size_full()
                .bg(p.panel)
                .flex()
                .justify_center()
                .child(self.mock_body(p, window, cx).w_full().max_w(px(900.)).h_full())
                .into_any_element();
        }

        // These three views read the collection while also needing `self`. The collection's requests are moved
        // out for the moment they take, not copied: a copy of a collection with thousands of requests on every
        // frame was a large part of the time each typed key took to appear.
        let mut ws = {
            let cur = self
                .ws_mut()
                .expect("render_workspace is only called with a selected workspace");
            let items = std::mem::take(&mut cur.items);
            let mut ws = cur.clone();
            ws.items = items;
            ws
        };
        let tabstrip = self.render_tab_strip(&ws, cx);
        let pane_header = self.render_pane_header(&ws, cx);
        let sidebar = self.render_sidebar(&ws, window, cx);
        self.ws_mut()
            .expect("render_workspace is only called with a selected workspace")
            .items = std::mem::take(&mut ws.items);
        let request = self.render_request_pane(window, cx).into_any_element();
        let response = self.render_response_pane(window, cx).into_any_element();
        let panes = if self.active_id().is_none() {
            div().size_full().bg(p.panel).child(request).into_any_element()
        } else {
            split_panes(p, horizontal, ratio, request, response, cx)
        };

        v_flex()
            .size_full()
            .child(tabstrip)
            .child(pane_header)
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(self.sidebar_visible, |d| {
                        d.child(div().w(px(sw)).h_full().flex_none().child(sidebar))
                            .child(divider(
                                p,
                                ("sidebar-split", "sidebar-split-hit"),
                                true,
                                Drag::Sidebar,
                                cx,
                            ))
                    })
                    .child(div().flex_1().min_w_0().h_full().child(panes)),
            )
            .into_any_element()
    }
}
