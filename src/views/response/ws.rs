//! WebSocket message log shown in the response pane for WebSocket requests.
use super::*;

impl Insomnia {
    pub(super) fn render_ws_log(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let id = self.active_id().unwrap_or_default();
        let live = self.ws_live(&id);
        let open = self.ws_open(&id);
        let (label, color) = if open {
            ("Connected", p.success)
        } else if live {
            ("Connecting…", p.warning)
        } else if self.ws_conns.contains_key(&id) {
            ("Disconnected", p.muted)
        } else {
            ("Not connected", p.muted)
        };
        let mut rows: Vec<AnyElement> = vec![];
        let mut count = 0;
        if let Some(c) = self.ws_conns.get(&id) {
            for (i, (d, m)) in c
                .log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .enumerate()
            {
                let (glyph, col) = match d {
                    crate::ws::Dir::In => ("↓", p.accent),
                    crate::ws::Dir::Out => ("↑", p.success),
                    crate::ws::Dir::Info => ("•", p.muted),
                    crate::ws::Dir::Err => ("!", p.danger),
                };
                if matches!(d, crate::ws::Dir::In | crate::ws::Dir::Out) {
                    count += 1;
                }
                rows.push(
                    h_flex()
                        .id(("wsl", i))
                        .px(pad_md())
                        .py(sp(1.))
                        .gap(sp(2.))
                        .border_b_1()
                        .border_color(p.hl_sm)
                        .font_family(MONO)
                        .text_size(fs_sm())
                        .child(div().w(px(12.)).flex_none().text_color(col).child(glyph))
                        .child(div().flex_1().min_w_0().child(m.clone()))
                        .into_any_element(),
                );
            }
        }
        let header = h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .justify_between()
            .pl(pad_sm())
            .pr(sp(2.))
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                h_flex()
                    .items_center()
                    .child(tag(label.to_string(), color, &p))
                    .child(plain_tag(
                        format!("{count} message{}", if count == 1 { "" } else { "s" }),
                        &p,
                    )),
            )
            .child(
                header_button("ws-clear", "Clear", &p)
                    .debug_selector(|| "ws-clear".into())
                    .on_click(cx.listener(|this, _, _w, cx| {
                        if let Some(id) = this.active_id()
                            && let Some(c) = this.ws_conns.get(&id)
                        {
                            c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
                        }
                        cx.notify();
                    })),
            );
        let body: AnyElement = if rows.is_empty() {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(pad_md())
                .text_color(p.muted)
                .child(logo(&p))
                .child(
                    div()
                        .text_size(fs_sm())
                        .child("Connect to a WebSocket server to see messages"),
                )
                .into_any_element()
        } else {
            div()
                .id("ws-log")
                .size_full()
                .overflow_y_scroll()
                .children(rows)
                .into_any_element()
        };
        v_flex()
            .size_full()
            .bg(p.panel)
            .child(header)
            .child(div().flex_1().min_h_0().child(body))
    }
}
