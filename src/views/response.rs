//! Response pane and the WebSocket message log.
use super::*;

impl Insomnia {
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
                let busy = id.as_ref().map(|i| self.grpc_busy.contains(i)).unwrap_or(false);
                let result = id.as_ref().and_then(|i| self.grpc_results.get(i)).cloned();
                let Some((note, _, bad)) = result else {
                    return v_flex()
                        .size_full()
                        .bg(p.panel)
                        .items_center()
                        .justify_center()
                        .gap(pad_md())
                        .text_color(p.muted)
                        .child(logo(&p))
                        .child(div().text_size(fs_sm()).child("Send a request to see the response"))
                        .child(shortcut_row("Send Request", "⌘ ↵", &p))
                        .into_any_element();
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
                return v_flex()
                    .size_full()
                    .bg(p.panel)
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(Editor::new(&self.resp_view).readonly(true).h(relative(1.))),
                    )
                    .into_any_element();
            }
            _ => {}
        }

        let Some(res) = res else {
            return v_flex()
                .size_full()
                .bg(p.panel)
                .items_center()
                .justify_center()
                .gap(pad_md())
                .text_color(p.muted)
                .child(logo(&p))
                .child(div().text_size(fs_sm()).child(if sending {
                    "Sending request…"
                } else {
                    "Send a request to see the response"
                }))
                .when(!sending && id.is_some(), |d| {
                    d.child(shortcut_row("Send Request", "⌘ ↵", &p))
                })
                .into_any_element();
        };

        let (status_label, color) = if res.error.is_some() && res.status == 0 {
            ("Error".to_string(), p.danger)
        } else {
            (
                format!("{} {}", res.status, res.status_text).trim().to_string(),
                p.status_color(res.status),
            )
        };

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
                    .child(tag(status_label, color, &p))
                    .child(plain_tag(format_time(res.elapsed_ms), &p))
                    .child(plain_tag(format_size(res.size), &p))
                    .when(sending, |d| {
                        d.child(div().text_size(fs_xs()).text_color(p.muted).child("sending…"))
                    }),
            )
            .child(
                header_button("resp-history", time_ago(res.at), &p)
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
            );

        let t = |id: &'static str, label: &str, count: Option<usize>, tab: RespTab, cx: &mut Context<Self>| {
            tab_label(id, label.to_string(), count, self.resp_tab == tab, &p).on_click(cx.listener(
                move |this, _, _w, cx| {
                    this.resp_tab = tab;
                    cx.notify();
                },
            ))
        };
        let tabs = h_flex()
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
            .child(t("r-timeline", "Console", None, RespTab::Timeline, cx));

        let content: AnyElement = match self.resp_tab {
            RespTab::Preview => {
                let mode = if self.resp_raw { "Raw Data" } else { "Preview" };
                v_flex()
                    .size_full()
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .w_full()
                            .items_center()
                            .px(sp(2.))
                            .border_b_1()
                            .border_color(p.hl_md)
                            .child(
                                header_button("preview-mode", format!("{mode} ▾"), &p).on_click(cx.listener(
                                    |this, ev: &ClickEvent, _w, cx| {
                                        let items = vec![
                                            MenuItemDef::new("Preview", MenuAction::SetPreview(false))
                                                .checked(!this.resp_raw),
                                            MenuItemDef::new("Raw Data", MenuAction::SetPreview(true))
                                                .checked(this.resp_raw),
                                            MenuItemDef::new("Copy Body to Clipboard", MenuAction::CopyResponse).sep(),
                                            MenuItemDef::new("Save Response to Downloads", MenuAction::SaveResponse),
                                        ];
                                        this.open_menu(
                                            point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                            items,
                                            210.0,
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    )
                    .child(match (self.resp_raw, res.image_format()) {
                        (false, Some(fmt)) => div()
                            .id("resp-image")
                            .flex_1()
                            .min_h_0()
                            .overflow_scroll()
                            .p(pad_md())
                            .child(
                                img(std::sync::Arc::new(gpui::Image::from_bytes(fmt, res.body.clone()))).max_w_full(),
                            )
                            .into_any_element(),
                        _ => div()
                            .flex_1()
                            .min_h_0()
                            .child(Editor::new(&self.resp_view).readonly(true).h(relative(1.)))
                            .into_any_element(),
                    })
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .items_center()
                            .px(pad_sm())
                            .border_t_1()
                            .border_color(p.hl_md)
                            .child(div().flex_1().child(Input::new(&self.resp_filter).appearance(false)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(sp(5.))
                                    .rounded_full()
                                    .bg(p.hl_md)
                                    .child(icon(Ic::Info, fs_xs())),
                            ),
                    )
                    .into_any_element()
            }
            RespTab::Headers => {
                let rows: Vec<AnyElement> = res
                    .headers
                    .iter()
                    .enumerate()
                    .map(|(i, (k, v))| {
                        h_flex()
                            .id(("rh", i))
                            .px(pad_md())
                            .py(sp(1.))
                            .gap(pad_sm())
                            .border_b_1()
                            .border_color(p.hl_sm)
                            .child(
                                div()
                                    .w(rem(16.))
                                    .flex_none()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.muted)
                                    .child(k.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(MONO)
                                    .text_size(fs_sm())
                                    .child(v.clone()),
                            )
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id("resp-headers")
                    .size_full()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
            RespTab::Cookies => {
                let rows: Vec<AnyElement> = res
                    .cookies
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        h_flex()
                            .id(("rc", i))
                            .px(pad_md())
                            .py(sp(1.))
                            .gap(pad_sm())
                            .border_b_1()
                            .border_color(p.hl_sm)
                            .child(
                                div()
                                    .w(rem(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(c.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .font_family(MONO)
                                    .text_size(fs_sm())
                                    .child(c.value.clone()),
                            )
                            .child(
                                div()
                                    .text_size(fs_xs())
                                    .text_color(p.muted)
                                    .child(format!("{}{}", c.domain, c.path)),
                            )
                            .into_any_element()
                    })
                    .collect();
                if rows.is_empty() {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .text_color(p.muted)
                        .child("No cookies in this response")
                        .into_any_element()
                } else {
                    div()
                        .id("resp-cookies")
                        .size_full()
                        .overflow_y_scroll()
                        .children(rows)
                        .into_any_element()
                }
            }
            RespTab::Timeline => {
                let rows: Vec<AnyElement> = res
                    .timeline
                    .iter()
                    .enumerate()
                    .map(|(i, (kind, line))| {
                        let col = match kind {
                            '>' | '+' => p.success,
                            '!' => p.danger,
                            '<' => p.accent,
                            '|' => p.warning,
                            _ => p.muted,
                        };
                        h_flex()
                            .id(("tl", i))
                            .px(pad_md())
                            .gap(sp(2.))
                            .font_family(MONO)
                            .text_size(fs_sm())
                            .child(div().w(px(10.)).flex_none().text_color(col).child(kind.to_string()))
                            .child(div().flex_1().min_w_0().child(line.clone()))
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id("resp-timeline")
                    .size_full()
                    .overflow_y_scroll()
                    .py(pad_sm())
                    .children(rows)
                    .into_any_element()
            }
        };

        v_flex()
            .size_full()
            .bg(p.panel)
            .child(header)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }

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
                header_button("ws-clear", "Clear", &p).on_click(cx.listener(|this, _, _w, cx| {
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
