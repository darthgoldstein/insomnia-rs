//! Response pane: status header, tabs and the response body views.
mod body;
mod ws;

use super::*;
use crate::strings::t;
use body::{cookies_view, headers_view};

impl Rustomnia {
    pub(super) fn render_response_pane(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let id = self.active_id();
        let sending = id.as_ref().map(|i| self.sending.contains(i)).unwrap_or(false);
        let res: Option<Response> = id.as_ref().and_then(|i| self.responses.get(i)).cloned();

        match self.active_req().map(|r| r.proto) {
            Some(ReqProto::Ws) => return self.render_ws_log(cx).into_any_element(),
            Some(ReqProto::Grpc) => {
                if let Some(call) = id.clone().filter(|i| self.grpc_streams.contains_key(i)) {
                    return self.render_grpc_stream_log(&call, cx).into_any_element();
                }
                return self.render_grpc_response(id, p).into_any_element();
            }
            _ => {}
        }

        let Some(res) = res else {
            return empty_state(p, sending, id.is_some(), &self.send_key_label()).into_any_element();
        };

        v_flex()
            .size_full()
            .bg(p.panel)
            .child(self.response_header(p, &res, sending, cx))
            .child(self.response_tabs(p, &res, cx))
            .child(div().flex_1().min_h_0().child(self.response_content(p, &res, cx)))
            .into_any_element()
    }

    /// The gRPC result pane: the status line for the last call and the response editor.
    fn render_grpc_response(&mut self, id: Option<String>, p: Pal) -> AnyElement {
        let busy = id.as_ref().map(|i| self.grpc_busy.contains(i)).unwrap_or(false);
        let result = id.as_ref().and_then(|i| self.grpc_results.get(i)).cloned();
        let Some((note, _, bad)) = result else {
            return empty_state(p, false, true, &self.send_key_label()).into_any_element();
        };
        let header = h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .pl(pad_sm())
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(tag(
                note,
                if busy {
                    p.muted
                } else if bad {
                    p.danger
                } else {
                    p.success
                },
                &p,
            ));
        v_flex()
            .size_full()
            .bg(p.panel)
            .child(header)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(Editor::new(&self.resp_view).readonly(true).h(relative(1.))),
            )
            .into_any_element()
    }

    /// Status code or error, timing and size, and the history menu button.
    fn response_header(
        &mut self,
        p: Pal,
        res: &Response,
        sending: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let (status_label, color) = if res.error.is_some() && res.status == 0 {
            ("Error".to_string(), p.danger)
        } else {
            (
                format!("{} {}", res.status, res.status_text).trim().to_string(),
                p.status_color(res.status),
            )
        };
        h_flex()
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
                    .child(tag(status_label, color, &p))
                    .child(plain_tag(format_time(res.elapsed_ms), &p))
                    .child(plain_tag(format_size(res.size), &p))
                    .when(sending, |d| {
                        d.child(div().text_size(fs_xs()).text_color(p.muted).child("sending…"))
                    }),
            )
            .child(
                header_button("resp-history", time_ago(res.at), &p)
                    .debug_selector(|| "resp-history".into())
                    .child(icon(Ic::CaretDown, fs_xs()))
                    .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                        let mut items: Vec<MenuItemDef> = vec![];
                        if let Some(id) = this.active_id() {
                            for (i, r) in this.history.get(&id).into_iter().flatten().enumerate() {
                                let status = if r.error.is_some() && r.status == 0 {
                                    "Error".to_string()
                                } else {
                                    r.status.to_string()
                                };
                                items.push(
                                    MenuItemDef::new(
                                        format!("{} · {} · {}", time_ago(r.at), status, format_time(r.elapsed_ms)),
                                        MenuAction::ShowHistory(i),
                                    )
                                    .checked(i == 0),
                                );
                            }
                        }
                        let first = items.len();
                        items.push(MenuItemDef::new("Copy response body", MenuAction::CopyResponse));
                        items.push(MenuItemDef::new("Copy request as cURL", MenuAction::CopyCurl));
                        if first > 0 {
                            items[first].separator_before = true;
                        }
                        this.open_menu(
                            point(ev.position().x - px(160.), ev.position().y + px(14.)),
                            items,
                            260.0,
                            cx,
                        );
                    })),
            )
    }

    /// Preview, Headers, Cookies and Console tab strip.
    fn response_tabs(&mut self, p: Pal, res: &Response, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let t = |id: &'static str, label: &str, count: Option<usize>, tab: RespTab, cx: &mut Context<Self>| {
            tab_label(id, label.to_string(), count, self.resp_tab == tab, &p)
                .debug_selector(move || id.to_string())
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.resp_tab = tab;
                    cx.notify();
                }))
        };
        h_flex()
            .h(lh_sm())
            .flex_none()
            .w_full()
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(t("r-preview", "Preview", None, RespTab::Preview, cx))
            .child(t("r-headers", "Headers", Some(res.headers.len()), RespTab::Headers, cx))
            .child(t("r-cookies", "Cookies", Some(res.cookies.len()), RespTab::Cookies, cx))
            .child(t("r-timeline", "Console", None, RespTab::Timeline, cx))
    }

    fn response_content(&mut self, p: Pal, res: &Response, cx: &mut Context<Self>) -> AnyElement {
        match self.resp_tab {
            RespTab::Preview => self.preview_view(p, res, cx),
            RespTab::Headers => headers_view(p, res),
            RespTab::Cookies => cookies_view(p, res),
            RespTab::Timeline => self.console_view(p, res, cx),
        }
    }
}

/// Shown when there is no response yet. The shortcut hint appears once a request is selected.
fn empty_state(p: Pal, sending: bool, selected: bool, send_key: &str) -> impl IntoElement + use<> {
    v_flex()
        .size_full()
        .bg(p.panel)
        .items_center()
        .justify_center()
        .gap(pad_md())
        .text_color(p.muted)
        .child(logo(&p))
        .child(div().text_size(fs_sm()).child(if sending {
            t("response.sending")
        } else {
            t("response.empty")
        }))
        .when(!sending && selected, |d| {
            d.child(shortcut_row(t("empty.send_request"), send_key, &p))
        })
}
