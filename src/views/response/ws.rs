//! WebSocket message log shown in the response pane for WebSocket requests.
use super::*;
use crate::ws::Dir;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex, PoisonError};

type Log = Arc<Mutex<Vec<(Dir, String)>>>;

impl Rustomnia {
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
        let log = self.ws_conns.get(&id).map(|c| c.log.clone());
        self.message_log(
            (label, color),
            log,
            "Connect to a WebSocket server to see messages",
            "ws-clear",
            cx,
        )
    }

    /// The log of a live gRPC call (client-streaming or bidirectional), with the call's state in the header.
    pub(super) fn render_grpc_stream_log(&mut self, id: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let (label, color) = match self.grpc_streams.get(id) {
            Some(s) if s.done.load(Ordering::SeqCst) => ("Closed", p.muted),
            Some(s) if s.open.load(Ordering::SeqCst) && !s.accepting() => ("Waiting for the reply", p.warning),
            Some(s) if s.open.load(Ordering::SeqCst) => ("Open", p.success),
            _ => ("Connecting…", p.warning),
        };
        let log = self.grpc_streams.get(id).map(|s| s.log.clone());
        self.message_log((label, color), log, "Send a message to open the call", "grpc-clear", cx)
    }

    /// A status tag, the message count and the rows of a message log, with a Clear button.
    fn message_log(
        &mut self,
        (label, color): (&str, Hsla),
        log: Option<Log>,
        empty: &str,
        clear_id: &'static str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let (len, count) = log.as_ref().map_or((0, 0), |log| {
            let log = log.lock().unwrap_or_else(PoisonError::into_inner);
            (
                log.len(),
                log.iter().filter(|(d, _)| matches!(d, Dir::In | Dir::Out)).count(),
            )
        });
        // Lay the list out again for another log, or when lines were cleared or trimmed from the start.
        let key = log.as_ref().map_or(0, |l| Arc::as_ptr(l) as usize);
        let known = self.log_list.item_count();
        if key != self.log_key || len < known {
            self.log_key = key;
            self.log_list.reset(len);
            self.log_list.set_follow_mode(FollowMode::Tail);
        } else if len > known {
            self.log_list.splice(known..known, len - known);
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
            .child({
                let log = log.clone();
                header_button(clear_id, "Clear", &p)
                    .debug_selector(move || clear_id.into())
                    .on_click(cx.listener(move |_this, _, _w, cx| {
                        if let Some(log) = &log {
                            log.lock().unwrap_or_else(PoisonError::into_inner).clear();
                        }
                        cx.notify();
                    }))
            });
        let body: AnyElement = match log.filter(|_| len > 0) {
            None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(pad_md())
                .text_color(p.muted)
                .child(logo(&p))
                .child(div().text_size(fs_sm()).child(empty.to_string()))
                .into_any_element(),
            Some(log) => {
                let this = cx.entity().downgrade();
                list(self.log_list.clone(), move |i, _w, _cx| {
                    let entry = log.lock().unwrap_or_else(PoisonError::into_inner).get(i).cloned();
                    // A line cleared between the count and the draw draws as nothing.
                    entry.map_or_else(
                        || div().into_any_element(),
                        |(d, m)| log_row(p, clear_id, i, &d, m, this.clone()),
                    )
                })
                .size_full()
                .into_any_element()
            }
        };
        v_flex()
            .size_full()
            .bg(p.panel)
            .child(header)
            .child(div().flex_1().min_h_0().child(body))
    }
}

/// One line of a message log. A message sent on a gRPC call can be put back in the editor or sent again.
fn log_row(p: Pal, clear_id: &'static str, i: usize, d: &Dir, m: String, this: WeakEntity<Rustomnia>) -> AnyElement {
    let (glyph, col) = match d {
        Dir::In => ("↓", p.accent),
        Dir::Out => ("↑", p.success),
        Dir::Info => ("•", p.muted),
        Dir::Err => ("!", p.danger),
    };
    let actions = (clear_id == "grpc-clear" && matches!(d, Dir::Out)).then(|| {
        let (edit, resend) = (m.clone(), m.clone());
        let (this2, this) = (this.clone(), this);
        h_flex()
            .flex_none()
            .gap(sp(1.))
            .child(
                header_button(("grpc-edit", i), "Edit", &p)
                    .debug_selector(move || format!("grpc-edit-{i}"))
                    .on_click(move |_, w, cx| {
                        let _ = this.update(cx, |this, cx| this.grpc_edit_message(edit.clone(), w, cx));
                    }),
            )
            .child(
                header_button(("grpc-resend", i), "Send again", &p)
                    .debug_selector(move || format!("grpc-resend-{i}"))
                    .on_click(move |_, w, cx| {
                        let _ = this2.update(cx, |this, cx| this.grpc_resend(resend.clone(), w, cx));
                    }),
            )
    });
    h_flex()
        .id((clear_id, i))
        .px(pad_md())
        .py(sp(1.))
        .gap(sp(2.))
        .border_b_1()
        .border_color(p.hl_sm)
        .font_family(MONO)
        .text_size(fs_sm())
        .child(div().w(px(12.)).flex_none().text_color(col).child(glyph))
        .child(div().flex_1().min_w_0().child(m))
        .children(actions)
        .into_any_element()
}
