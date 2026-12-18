//! Request editor: URL, parameters, headers, body and auth.
use super::*;

impl Insomnia {
    pub(super) fn render_request_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let Some(req) = self.active_req().cloned() else {
            // EmptyStatePane
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(pad_md())
                .bg(p.panel)
                .text_color(p.muted)
                .child(logo(&p))
                .child(
                    v_flex()
                        .gap(sp(2.))
                        .text_size(fs_sm())
                        .child(shortcut_row("Send Request", "⌘ ↵", &p))
                        .child(shortcut_row("New Request", "⌘ N", &p))
                        .child(shortcut_row("New Folder", "⇧ ⌘ N", &p))
                        .child(shortcut_row("Focus URL Bar", "⌘ L", &p))
                        .child(shortcut_row("Duplicate Request", "⌘ D", &p))
                        .child(shortcut_row("Toggle Sidebar", "⌘ \\", &p))
                        .child(shortcut_row("Preferences", "⌘ ,", &p)),
                )
                .into_any_element();
        };
        let id = self.active_id().unwrap_or_default();
        let sending = self.sending.contains(&id);

        let nparams = req.params.iter().filter(|x| x.enabled && !x.name.is_empty()).count();
        let nheaders = req.headers.iter().filter(|x| x.enabled && !x.name.is_empty()).count();
        let body_set = req.body_kind != BodyKind::None && (!req.body_text.is_empty() || !req.body_form.is_empty());
        let auth_set = req.auth.kind != AuthKind::None;
        let docs_set = !req.description.is_empty();

        let (danger_bg, danger_fg, pill_bg, pill_fg) =
            (p.danger.opacity(0.18), p.danger, p.accent.opacity(0.18), p.accent);
        let proto = req.proto;
        let method_el: AnyElement = match proto {
            ReqProto::Http => div()
                .id("method")
                .flex()
                .flex_none()
                .items_center()
                .gap(sp(1.))
                .px(sp(1.))
                .h(sp(7.))
                .rounded(px(1.4))
                .cursor_pointer()
                .text_size(rem(1.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.method_color(&req.method))
                .hover(move |s| s.bg(p.hl_xs))
                .child(req.method.clone())
                .child(icon(Ic::CaretDown, fs_xs()))
                .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                    let cur = this.active_req().map(|r| r.method.clone()).unwrap_or_default();
                    let items = METHODS
                        .iter()
                        .map(|m| MenuItemDef::new(*m, MenuAction::SetMethod(m.to_string())).checked(*m == cur))
                        .collect();
                    this.open_menu(
                        point(ev.position().x - px(20.), ev.position().y + px(14.)),
                        items,
                        150.0,
                        cx,
                    );
                }))
                .into_any_element(),
            ReqProto::Ws => div()
                .flex()
                .flex_none()
                .items_center()
                .px(sp(2.))
                .h(sp(7.))
                .text_size(rem(1.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.method_color("WS"))
                .child("WS")
                .into_any_element(),
            ReqProto::Grpc => {
                let sel = self
                    .grpc_methods()
                    .into_iter()
                    .find(|m| m.path == req.grpc_method)
                    .map(|m| m.label);
                div()
                    .id("grpc-method")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(sp(1.))
                    .px(sp(1.))
                    .h(sp(7.))
                    .rounded(px(1.4))
                    .cursor_pointer()
                    .text_size(rem(1.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if sel.is_some() { p.method_color("GRPC") } else { p.muted })
                    .hover(move |s| s.bg(p.hl_xs))
                    .child(sel.unwrap_or_else(|| "Select method".to_string()))
                    .child(icon(Ic::CaretDown, fs_xs()))
                    .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                        let cur = this.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default();
                        let items: Vec<MenuItemDef> = this
                            .grpc_methods()
                            .iter()
                            .enumerate()
                            .map(|(i, m)| {
                                MenuItemDef::new(
                                    format!("{}{}", m.label, if m.server_streaming { " ⇣" } else { "" }),
                                    MenuAction::GrpcSelect(i),
                                )
                                .checked(m.path == cur)
                            })
                            .collect();
                        if items.is_empty() {
                            this.req_tab = ReqTab::Proto;
                            cx.notify();
                        } else {
                            this.open_menu(
                                point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                items,
                                240.0,
                                cx,
                            );
                        }
                    }))
                    .into_any_element()
            }
        };
        let ws_live = self.ws_live(&id);
        let ws_connecting = ws_live && !self.ws_open(&id);
        let grpc_busy = self.grpc_busy.contains(&id);
        let send_el: AnyElement = match proto {
            ReqProto::Http => h_flex()
                .self_stretch()
                .flex_none()
                .child(if sending {
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.danger)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .child("Cancel")
                        .on_click(cx.listener(|this, _, _w, cx| this.cancel_send(cx)))
                        .into_any_element()
                } else {
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent.opacity(0.9)))
                        .child("Send")
                        .on_click(cx.listener(|this, _, w, cx| this.send(w, cx)))
                        .into_any_element()
                })
                .child(
                    div()
                        .id("send-menu")
                        .flex()
                        .items_center()
                        .px(sp(1.))
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent.opacity(0.9)))
                        .child(icon(Ic::CaretDown, fs_sm()))
                        .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                            let mut items = vec![
                                MenuItemDef::new("Send Now", MenuAction::SendNow),
                                MenuItemDef::new("Send After Delay…", MenuAction::SendDelay),
                            ];
                            if this.repeat_secs.is_some() {
                                items.push(MenuItemDef::new("Stop Repeating", MenuAction::StopRepeat).danger());
                            } else {
                                items.push(MenuItemDef::new("Repeat on Interval…", MenuAction::SendRepeat));
                            }
                            items.push(MenuItemDef::new("Generate Client Code", MenuAction::GenerateCode).sep());
                            items.push(MenuItemDef::new("Copy as cURL", MenuAction::CopyCurl));
                            this.open_menu(
                                point(ev.position().x - px(160.), ev.position().y + px(14.)),
                                items,
                                220.0,
                                cx,
                            );
                        })),
                )
                .into_any_element(),
            ReqProto::Ws => h_flex()
                .self_stretch()
                .flex_none()
                .child(
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(if ws_live { p.danger } else { p.accent })
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .child(if ws_connecting {
                            "Cancel"
                        } else if ws_live {
                            "Disconnect"
                        } else {
                            "Connect"
                        })
                        .on_click(cx.listener(|this, _, w, cx| this.ws_toggle(w, cx))),
                )
                .into_any_element(),
            ReqProto::Grpc => h_flex()
                .self_stretch()
                .flex_none()
                .child(
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .when(grpc_busy, |d| d.opacity(0.6))
                        .cursor_pointer()
                        .child(if grpc_busy { "Calling…" } else { "Send" })
                        .on_click(cx.listener(|this, _, w, cx| this.grpc_send(w, cx))),
                )
                .into_any_element(),
        };

        let url_bar = self.request_url_bar(p, method_el, send_el, (danger_bg, danger_fg, pill_bg, pill_fg), cx);
        let (tabs, content) = self.request_tabs(
            p,
            proto,
            &req,
            (nparams, nheaders, body_set, auth_set, docs_set),
            (ws_live, ws_connecting),
            window,
            cx,
        );
        let popup = self.request_popup(p, window, cx);
        v_flex()
            .relative()
            .size_full()
            .bg(p.panel)
            .child(url_bar)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(content))
            .children(popup)
            .into_any_element()
    }

    fn request_url_bar(
        &mut self,
        p: Pal,
        method_el: AnyElement,
        send_el: AnyElement,
        (danger_bg, danger_fg, pill_bg, pill_fg): (Hsla, Hsla, Hsla, Hsla),
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .gap(sp(2.))
            .pl(pad_sm())
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(method_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                        let Some(ac) = this.ac.clone() else { return };
                        let n = ac.items.len();
                        match ev.keystroke.key.as_str() {
                            "down" => {
                                this.ac = Some(Autocomplete {
                                    sel: (ac.sel + 1) % n,
                                    ..ac
                                })
                            }
                            "up" => {
                                this.ac = Some(Autocomplete {
                                    sel: (ac.sel + n - 1) % n,
                                    ..ac
                                })
                            }
                            "enter" | "tab" => this.accept_autocomplete(ac.sel, w, cx),
                            "escape" => this.ac = None,
                            _ => return,
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(Input::new(&self.url).appearance(false).token(move |ctx, _w, _cx| {
                        let t = gpui_component::input::InputToken::new(ctx);
                        if ctx.token().id().as_ref() == "missing" {
                            t.bg(danger_bg).text_color(danger_fg).border_color(danger_fg)
                        } else {
                            t.bg(pill_bg).text_color(pill_fg)
                        }
                    })),
            )
            .child(send_el)
    }

    fn request_tabs(
        &mut self,
        p: Pal,
        proto: ReqProto,
        req: &RequestData,
        (nparams, nheaders, body_set, auth_set, docs_set): (usize, usize, bool, bool, bool),
        (ws_live, ws_connecting): (bool, bool),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (impl IntoElement + use<>, AnyElement) {
        let t =
            |id: &'static str, label: &str, count: Option<usize>, dot: bool, tab: ReqTab, cx: &mut Context<Self>| {
                let mut d = tab_label(id, label.to_string(), count, self.req_tab == tab, &p).on_click(cx.listener(
                    move |this, _, _w, cx| {
                        this.req_tab = tab;
                        cx.notify();
                    },
                ));
                if dot {
                    d = d.child(tab_dot(&p));
                }
                d
            };
        let tabs = h_flex()
            .h(lh_sm())
            .flex_none()
            .w_full()
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-params", "Params", Some(nparams), false, ReqTab::Query, cx))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-body", "Body", None, body_set, ReqTab::Body, cx))
            })
            .when(proto != ReqProto::Http, |d| {
                d.child(t(
                    "t-body",
                    "Message",
                    None,
                    !req.body_text.is_empty(),
                    ReqTab::Body,
                    cx,
                ))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-auth", "Auth", None, auth_set, ReqTab::Auth, cx))
            })
            .child(t(
                "t-headers",
                if proto == ReqProto::Grpc { "Metadata" } else { "Headers" },
                Some(nheaders),
                false,
                ReqTab::Headers,
                cx,
            ))
            .when(proto == ReqProto::Grpc, |d| {
                d.child(t(
                    "t-proto",
                    "Proto",
                    None,
                    !req.grpc_proto.is_empty(),
                    ReqTab::Proto,
                    cx,
                ))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t(
                    "t-scripts",
                    "Scripts",
                    None,
                    !(req.pre_script.is_empty() && req.post_script.is_empty()),
                    ReqTab::Scripts,
                    cx,
                ))
            })
            .child(t("t-docs", "Docs", None, docs_set, ReqTab::Docs, cx));

        let content: AnyElement = match self.req_tab {
            ReqTab::Body if proto != ReqProto::Http => {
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
            ReqTab::Proto => {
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
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GrpcSelect(i), w, cx)),
                            ),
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
            ReqTab::Body => self.render_body_tab(req, window, cx).into_any_element(),
            ReqTab::Auth => self.render_auth_tab(req, cx).into_any_element(),
            ReqTab::Query => {
                let env = self.env_value();
                let preview = crate::http::build_url(req, &env);
                let has_query = req.url.contains('?');
                let bulk = self.bulk;
                let heading = |label: &str| {
                    div()
                        .text_size(fs_xs())
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.muted)
                        .child(label.to_uppercase())
                };
                let path_names: Vec<(String, Entity<gpui_component::input::InputState>)> = self.path_rows.clone();
                v_flex()
                    .size_full()
                    .child(
                        div().flex_none().p(pad_md()).child(
                            v_flex()
                                .max_h(rem(10.))
                                .px(sp(2.))
                                .py(sp(1.))
                                .border_1()
                                .border_color(p.hl_sm)
                                .bg(p.hl_xs)
                                .text_size(fs_xs())
                                .child(div().text_size(fs_xs()).text_color(p.muted).child("URL PREVIEW"))
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .font_family(MONO)
                                        .text_size(fs_xs())
                                        .child(preview),
                                ),
                        ),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .h(rem(1.2) + sp(8.))
                            .px(pad_md())
                            .items_center()
                            .justify_between()
                            .child(heading("Query parameters"))
                            .child(
                                h_flex()
                                    .gap(sp(2.))
                                    .items_center()
                                    .child({
                                        let b = header_button("import-url", "Import from URL", &p)
                                            .min_w(rem(14.))
                                            .justify_start();
                                        if has_query {
                                            b.on_click(cx.listener(|this, _, w, cx| this.import_query_from_url(w, cx)))
                                        } else {
                                            b.opacity(0.5).cursor_default()
                                        }
                                    })
                                    .child(
                                        header_button_i(
                                            "bulk-toggle",
                                            if bulk { Ic::ToggleOn } else { Ic::ToggleOff },
                                            if bulk { "Regular Edit" } else { "Bulk Edit" },
                                            &p,
                                        )
                                        .min_w(rem(14.))
                                        .justify_start()
                                        .on_click(
                                            cx.listener(|this, _, w, cx| this.toggle_bulk(KvKind::Params, w, cx)),
                                        ),
                                    ),
                            ),
                    )
                    .child(div().flex_1().min_h_0().child(if bulk {
                        self.render_bulk(cx).into_any_element()
                    } else {
                        self.render_kv(KvKind::Params, cx).into_any_element()
                    }))
                    .child(div().flex_none().h(px(1.)).w_full().bg(p.hl_md))
                    .child(
                        v_flex()
                            .flex_none()
                            .max_h(relative(0.4))
                            .child(div().p(pad_md()).child(heading("Path parameters")))
                            .child(if path_names.is_empty() {
                                h_flex()
                                    .mx(pad_md())
                                    .mb(pad_md())
                                    .gap(sp(2.))
                                    .items_center()
                                    .p(sp(2.))
                                    .rounded(px(1.4))
                                    .border_1()
                                    .border_color(p.hl_md)
                                    .text_size(fs_sm())
                                    .text_color(p.muted)
                                    .child(icon(Ic::Info, fs_sm()))
                                    .child(div().child(
                                        "Path parameters are url path segments that start with a colon ':' e.g. ':id'",
                                    ))
                                    .into_any_element()
                            } else {
                                div()
                                    .id("path-params")
                                    .overflow_y_scroll()
                                    .px(pad_md())
                                    .pb(pad_md())
                                    .child(v_flex().children(path_names.into_iter().enumerate().map(
                                        |(i, (name, input))| {
                                            h_flex()
                                                .id(("pp", i))
                                                .items_center()
                                                .gap(rem(1.9))
                                                .border_b_1()
                                                .border_color(p.hl_md)
                                                .child(
                                                    div()
                                                        .w(relative(0.5))
                                                        .p(sp(2.))
                                                        .flex()
                                                        .justify_end()
                                                        .overflow_hidden()
                                                        .text_ellipsis()
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .px(sp(2.))
                                                        .child(Input::new(&input).appearance(false)),
                                                )
                                        },
                                    )))
                                    .into_any_element()
                            }),
                    )
                    .into_any_element()
            }
            ReqTab::Headers => {
                let bulk = self.bulk;
                v_flex()
                    .size_full()
                    .child(div().flex_1().min_h_0().child(if bulk {
                        self.render_bulk(cx).into_any_element()
                    } else {
                        self.render_kv(KvKind::Headers, cx).into_any_element()
                    }))
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .border_t_1()
                            .border_color(p.hl_md)
                            .child(
                                div()
                                    .id("bulk-headers")
                                    .flex()
                                    .items_center()
                                    .h_full()
                                    .px(sp(4.))
                                    .text_size(fs_xs())
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.hl_xs))
                                    .child(if bulk { "Regular Edit" } else { "Bulk Edit" })
                                    .on_click(cx.listener(|this, _, w, cx| this.toggle_bulk(KvKind::Headers, w, cx))),
                            ),
                    )
                    .into_any_element()
            }
            ReqTab::Scripts => {
                let post = self.script_post;
                let sub = |id: &'static str, label: &str, active: bool, to_post: bool, cx: &mut Context<Self>| {
                    tab_label(id, label.to_string(), None, active, &p).on_click(cx.listener(move |this, _, _w, cx| {
                        this.script_post = to_post;
                        cx.notify();
                    }))
                };
                v_flex()
                .size_full()
                .child(h_flex().h(lh_sm()).flex_none().px(sp(2.)).items_center().border_b_1().border_color(p.hl_md).child(sub("sc-pre", "Pre-request", !post, false, cx)).child(sub("sc-post", "After-response", post, true, cx)))
                .child(div().flex_1().min_h_0().child(Editor::new(if post { &self.post_script } else { &self.pre_script }).h(relative(1.))))
                .child(
                    div().flex_none().px(pad_md()).py(sp(1.)).border_t_1().border_color(p.hl_md).text_size(fs_xs()).text_color(p.muted).child(if post {
                        "insomnia.response · insomnia.test(name, fn) · insomnia.expect(v) · insomnia.environment.set(k, v) · console.log"
                    } else {
                        "insomnia.request.url / .method / .headers.add({key, value}) / .body.raw · insomnia.environment.get(k) · console.log"
                    }),
                )
                .into_any_element()
            }
            ReqTab::Docs => div()
                .size_full()
                .child(Editor::new(&self.docs).h(relative(1.)))
                .into_any_element(),
        };
        (tabs, content)
    }

    fn request_popup(
        &mut self,
        p: Pal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let url_focused = self.url.read(cx).focus_handle(cx).is_focused(window);
        self.ac.clone().filter(|_| url_focused).map(|ac| {
            let mut list = v_flex().py(sp(1.));
            for (i, name) in ac.items.iter().enumerate() {
                let sel = i == ac.sel;
                list = list.child(
                    div()
                        .id(("ac", i))
                        .px(sp(3.))
                        .py(sp(1.))
                        .font_family(MONO)
                        .text_size(fs_sm())
                        .cursor_pointer()
                        .bg(if sel { p.accent } else { p.bg })
                        .text_color(if sel { p.accent_text } else { p.text })
                        .hover(move |s| s.bg(p.hl_sm))
                        .child(name.clone())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, w, cx| {
                                this.accept_autocomplete(i, w, cx);
                                cx.stop_propagation();
                            }),
                        ),
                );
            }
            deferred(
                div()
                    .absolute()
                    .top(lh_sm() + px(2.))
                    .left(px(72.))
                    .min_w(px(260.))
                    .border_1()
                    .border_color(p.hl_md)
                    .bg(p.bg)
                    .rounded(px(3.))
                    .shadow_md()
                    .child(list),
            )
            .with_priority(10)
        })
    }

    pub(super) fn render_body_tab(
        &mut self,
        req: &RequestData,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let kind = req.body_kind;
        let bar = h_flex()
            .h(lh_sm())
            .flex_none()
            .px(sp(2.))
            .gap(sp(2.))
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .child(
                header_button("body-kind", kind.label(), &p)
                    .child(icon(Ic::CaretDown, fs_xs()))
                    .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                        let cur = this.active_req().map(|r| r.body_kind).unwrap_or_default();
                        let items = BodyKind::ALL
                            .iter()
                            .map(|k| {
                                let mut m = MenuItemDef::new(k.label(), MenuAction::SetBody(*k)).checked(*k == cur);
                                if matches!(*k, BodyKind::FormUrlEncoded | BodyKind::Graphql | BodyKind::None) {
                                    m = m.sep();
                                }
                                if *k == BodyKind::None {
                                    m.separator_before = false;
                                }
                                m
                            })
                            .collect();
                        this.open_menu(
                            point(ev.position().x - px(20.), ev.position().y + px(14.)),
                            items,
                            200.0,
                            cx,
                        );
                    })),
            );

        let beautify = h_flex()
            .h(lh_sm())
            .flex_none()
            .border_t_1()
            .border_color(p.hl_md)
            .child(
                div()
                    .id("beautify")
                    .flex()
                    .items_center()
                    .h_full()
                    .px(sp(4.))
                    .text_size(fs_xs())
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hl_xs))
                    .child("Beautify JSON")
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::PrettifyBody, w, cx))),
            );

        let body: AnyElement = match kind {
            BodyKind::None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(sp(1.))
                .text_color(p.muted)
                .child(div().child("No body"))
                .child(
                    div()
                        .text_size(fs_xs())
                        .child("Select a body type from the dropdown above"),
                )
                .into_any_element(),
            BodyKind::FormUrlEncoded | BodyKind::Multipart => self.render_kv(KvKind::Form, cx).into_any_element(),
            BodyKind::Graphql => v_flex()
                .size_full()
                .child(div().flex_1().min_h_0().child(Editor::new(&self.body).h(relative(1.))))
                .child(
                    div()
                        .px(pad_sm())
                        .py(sp(1.))
                        .text_size(fs_xs())
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.muted)
                        .border_t_1()
                        .border_color(p.hl_md)
                        .child("VARIABLES"),
                )
                .child(div().h(px(140.)).child(Editor::new(&self.gql_vars).h(relative(1.))))
                .into_any_element(),
            _ => div()
                .size_full()
                .child(Editor::new(&self.body).h(relative(1.)))
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .when(kind == BodyKind::Json, |d| d.child(beautify))
    }

    pub(super) fn render_auth_tab(&mut self, req: &RequestData, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let kind = req.auth.kind;
        let field = |label: &str, input: &Entity<gpui_component::input::InputState>| {
            v_flex()
                .gap(sp(1.))
                .child(div().text_size(fs_xs()).text_color(p.muted).child(label.to_string()))
                .child(Input::new(input))
        };
        let enabled = !req.auth.disabled;
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .h(lh_sm())
                    .flex_none()
                    .px(sp(2.))
                    .gap(sp(2.))
                    .items_center()
                    .border_b_1()
                    .border_color(p.hl_md)
                    .child(
                        header_button("auth-kind", kind.label(), &p)
                            .child(icon(Ic::CaretDown, fs_xs()))
                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                let cur = this.active_req().map(|r| r.auth.kind).unwrap_or_default();
                                let items = AuthKind::ALL
                                    .iter()
                                    .map(|k| MenuItemDef::new(k.label(), MenuAction::SetAuth(*k)).checked(*k == cur))
                                    .collect();
                                this.open_menu(
                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                    items,
                                    210.0,
                                    cx,
                                );
                            })),
                    )
                    .when(kind != AuthKind::None, |d| {
                        d.child(
                            h_flex()
                                .id("auth-enabled")
                                .gap(sp(2.))
                                .items_center()
                                .cursor_pointer()
                                .child(checkbox("auth-cb", enabled, &p))
                                .child(div().text_size(fs_sm()).child("Enabled"))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.mutate_req(cx, |r| r.auth.disabled = !r.auth.disabled)
                                })),
                        )
                    }),
            )
            .child(
                v_flex()
                    .id("auth-body")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(pad_md())
                    .gap(pad_md())
                    .max_w(rem(50.))
                    .map(|d| match kind {
                        AuthKind::None => d.child(
                            div()
                                .text_color(p.muted)
                                .child("No authentication will be sent with this request."),
                        ),
                        AuthKind::Basic | AuthKind::Digest => d
                            .child(field("Username", &self.auth_a))
                            .child(field("Password", &self.auth_b)),
                        AuthKind::OAuth2 => {
                            let grant = if req.auth.g.is_empty() {
                                "client_credentials".to_string()
                            } else {
                                req.auth.g.clone()
                            };
                            let label = match grant.as_str() {
                                "password" => "Resource Owner Password Credentials",
                                "authorization_code" => "Authorization Code",
                                _ => "Client Credentials",
                            };
                            let d = d.child(
                                v_flex()
                                    .gap(sp(1.))
                                    .child(div().text_size(fs_xs()).text_color(p.muted).child("Grant type"))
                                    .child(
                                        header_button("oauth-grant", label, &p)
                                            .child(icon(Ic::CaretDown, fs_xs()))
                                            .border_1()
                                            .border_color(p.hl_md)
                                            .w(rem(24.))
                                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                                let cur =
                                                    this.active_req().map(|r| r.auth.g.clone()).unwrap_or_default();
                                                let items = vec![
                                                    MenuItemDef::new(
                                                        "Client Credentials",
                                                        MenuAction::SetOAuthGrant("client_credentials".into()),
                                                    )
                                                    .checked(cur.is_empty() || cur == "client_credentials"),
                                                    MenuItemDef::new(
                                                        "Authorization Code",
                                                        MenuAction::SetOAuthGrant("authorization_code".into()),
                                                    )
                                                    .checked(cur == "authorization_code"),
                                                    MenuItemDef::new(
                                                        "Resource Owner Password Credentials",
                                                        MenuAction::SetOAuthGrant("password".into()),
                                                    )
                                                    .checked(cur == "password"),
                                                ];
                                                this.open_menu(
                                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                                    items,
                                                    260.0,
                                                    cx,
                                                );
                                            })),
                                    ),
                            );
                            let d = d
                                .child(field("Access Token URL", &self.auth_a))
                                .child(field("Client ID", &self.auth_b))
                                .child(field("Client Secret", &self.auth_c));
                            let d = match grant.as_str() {
                                "password" => d
                                    .child(field("Username", &self.auth_e))
                                    .child(field("Password", &self.auth_f)),
                                "authorization_code" => d.child(field("Authorization URL", &self.auth_e)).child(field(
                                    "Redirect URL (loopback, e.g. http://127.0.0.1:8085/callback)",
                                    &self.auth_f,
                                )),
                                _ => d,
                            };
                            d.child(field("Scope", &self.auth_d))
                        }
                        AuthKind::Bearer => d
                            .child(field("Token", &self.auth_b))
                            .child(field("Prefix", &self.auth_c)),
                        AuthKind::ApiKey => d
                            .child(field("Key", &self.auth_a))
                            .child(field("Value", &self.auth_b))
                            .child(
                                v_flex()
                                    .gap(sp(1.))
                                    .child(div().text_size(fs_xs()).text_color(p.muted).child("Add to"))
                                    .child(
                                        header_button(
                                            "apikey-in",
                                            if req.auth.c == "query" {
                                                "Query Params"
                                            } else {
                                                "Header"
                                            },
                                            &p,
                                        )
                                        .child(icon(Ic::CaretDown, fs_xs()))
                                        .border_1()
                                        .border_color(p.hl_md)
                                        .w(rem(14.))
                                        .on_click(cx.listener(
                                            |this, ev: &ClickEvent, _w, cx| {
                                                let items = vec![
                                                    MenuItemDef::new(
                                                        "Header",
                                                        MenuAction::SetApiKeyIn("header".into()),
                                                    ),
                                                    MenuItemDef::new(
                                                        "Query Params",
                                                        MenuAction::SetApiKeyIn("query".into()),
                                                    ),
                                                ];
                                                this.open_menu(
                                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                                    items,
                                                    150.0,
                                                    cx,
                                                );
                                            },
                                        )),
                                    ),
                            ),
                    }),
            )
    }

    pub(super) fn render_bulk(&mut self, _cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().size_full().child(Editor::new(&self.bulk_editor).h(relative(1.)))
    }

    /// Key/value table (`key-value-editor.tsx`): toolbar, rows, trailing blank row.
    pub(super) fn render_kv(&mut self, kind: KvKind, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let k = match kind {
            KvKind::Params => 0usize,
            KvKind::Headers => 1,
            KvKind::Form => 2,
        };
        let show_desc = self.show_desc;
        let nrows = self.rows(kind).len();

        let tool = |id: ElementId, label: &str, ic: Ic| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .gap(sp(2.))
                .h_full()
                .px(sp(4.))
                .py(sp(1.))
                .text_size(fs_xs())
                .text_color(p.text)
                .cursor_pointer()
                .hover(move |s| s.bg(p.hl_xs))
                .child(icon(ic, fs_xs()))
                .child(label.to_string())
        };
        let toolbar = h_flex()
            .h(lh_sm())
            .flex_none()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                tool(("kv-add", k).into(), "Add", Ic::Plus)
                    .on_click(cx.listener(move |this, _, w, cx| this.add_row(kind, w, cx))),
            )
            .child({
                let t = tool(("kv-delall", k).into(), "Delete all", Ic::Trash);
                if nrows == 0 {
                    t.opacity(0.5).cursor_default()
                } else {
                    t.on_click(cx.listener(move |this, _, w, cx| this.delete_all_rows(kind, w, cx)))
                }
            })
            .child({
                let t = tool(
                    ("kv-desc", k).into(),
                    "Description",
                    if show_desc { Ic::ToggleOn } else { Ic::ToggleOff },
                );
                t.on_click(cx.listener(|this, _, _w, cx| {
                    this.show_desc = !this.show_desc;
                    cx.notify();
                }))
            });

        let square = |id: ElementId, ic: Ic, visible: bool| {
            let d = div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(7.))
                .rounded(px(1.4))
                .text_size(fs_sm())
                .text_color(p.text)
                .cursor_pointer()
                .hover(move |s| s.bg(p.hl_xs))
                .child(icon(ic, fs_sm()));
            if visible { d } else { d.invisible() }
        };

        let row_shell = |blank: bool| {
            h_flex()
                .h(lh_sm())
                .flex_none()
                .items_center()
                .gap(sp(2.))
                .px(sp(2.))
                .bg(p.bg)
                .when(blank, |d| d)
        };

        let mut rows: Vec<AnyElement> = vec![];
        for (i, r) in self.rows(kind).iter().enumerate() {
            let enabled = r.enabled;
            rows.push(
                row_shell(false)
                    .id(("kv-row", k * 1000 + i))
                    .opacity(if enabled { 1.0 } else { 0.4 })
                    .child(
                        div()
                            .flex()
                            .w(sp(5.))
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .p(sp(2.))
                            .text_color(p.muted)
                            .child(icon(Ic::GripVertical, px(5.5))),
                    )
                    .child(div().flex_1().min_w_0().child(Input::new(&r.name).appearance(false)))
                    .child(div().flex_1().min_w_0().child(Input::new(&r.value).appearance(false)))
                    .when(show_desc, |d| {
                        d.child(div().flex_1().min_w_0().child(Input::new(&r.desc).appearance(false)))
                    })
                    .child(
                        h_flex()
                            .gap(sp(1.))
                            .items_center()
                            .child(
                                square(
                                    ("kv-cb", k * 1000 + i).into(),
                                    if enabled { Ic::SquareCheck } else { Ic::Square },
                                    true,
                                )
                                .on_click(cx.listener(move |this, _, _w, cx| this.toggle_row(kind, i, cx))),
                            )
                            .child(
                                square(("kv-del", k * 1000 + i).into(), Ic::Trash, true)
                                    .on_click(cx.listener(move |this, _, w, cx| this.remove_row(kind, i, w, cx))),
                            ),
                    )
                    .into_any_element(),
            );
        }
        // trailing blank row
        let blank = &self.blanks[k];
        rows.push(
            row_shell(true)
                .id(("kv-blank", k))
                .child(
                    div()
                        .flex()
                        .w(sp(5.))
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .p(sp(2.))
                        .invisible()
                        .child(icon(Ic::GripVertical, px(5.5))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&blank.name).appearance(false)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&blank.value).appearance(false)),
                )
                .when(show_desc, |d| d.child(div().flex_1().min_w_0().child(div().h(px(1.)))))
                .child(
                    h_flex()
                        .gap(sp(1.))
                        .child(square(("kv-bcb", k).into(), Ic::SquareCheck, false))
                        .child(square(("kv-bdel", k).into(), Ic::Trash, false)),
                )
                .into_any_element(),
        );

        v_flex().size_full().child(toolbar).child(
            div()
                .id(("kv-scroll", k))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt(sp(1.))
                .children(rows),
        )
    }

    // ===================================================================
    // Response pane
    // ===================================================================
}
