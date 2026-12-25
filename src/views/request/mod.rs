//! Request editor: URL, parameters, headers, body and auth.
mod auth;
mod body;
mod kv;
mod tabs;

use super::*;

impl Insomnia {
    pub(super) fn render_request_pane(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let Some(req) = self.active_req().cloned() else {
            return empty_request_pane(p, &self.data.settings.shortcuts);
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
        let method_el = self.request_method(p, &req, proto, cx);
        let ws_live = self.ws_live(&id);
        let ws_connecting = ws_live && !self.ws_open(&id);
        let grpc_busy = self.grpc_busy.contains(&id);
        let send_el = self.request_send(p, proto, sending, (ws_live, ws_connecting), grpc_busy, cx);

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
        v_flex()
            .relative()
            .size_full()
            .bg(p.panel)
            .child(url_bar)
            .children(tls_off_line(p, &req, &id, cx))
            .children(self.pill_editor(p, cx))
            .children(self.pill_preview_line(p))
            .child(tabs)
            .child(div().flex_1().min_h_0().child(content))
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
        let url_popup = self
            .ac
            .clone()
            .filter(|ac| self.ac_shown && ac.target == self.url)
            .map(|ac| ac_popup(p, &ac, cx));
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
                        let url = this.url.clone();
                        if this.ac.as_ref().is_some_and(|ac| ac.target == url)
                            && this.autocomplete_key(ev.keystroke.key.as_str(), w, cx)
                        {
                            cx.stop_propagation();
                        }
                    }))
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w_0()
                            .debug_selector(|| "url-field".into())
                            .children(url_popup)
                            .child(
                                Input::new(&self.url)
                                    .appearance(false)
                                    .token(move |ctx, _w, _cx| {
                                        let t = gpui_component::input::InputToken::new(ctx);
                                        if ctx.token().id().as_ref() == "missing" {
                                            t.bg(danger_bg).text_color(danger_fg).border_color(danger_fg)
                                        } else {
                                            t.bg(pill_bg).text_color(pill_fg)
                                        }
                                    })
                                    // A click selects the pill's text, so typing replaces it.
                                    .on_token_click({
                                        let url = self.url.clone();
                                        let me = cx.entity().downgrade();
                                        move |ev, window, cx| {
                                            let range = ev.range();
                                            url.update(cx, |s, cx| s.set_selected_range(range.clone(), cx));
                                            let focus = url.read(cx).focus_handle(cx);
                                            window.focus(&focus, cx);
                                            // The pill's editor opens under it; typing still replaces the selected text.
                                            let edit = PillEdit {
                                                range,
                                                raw: ev.token().text().to_string(),
                                                at: ev.bounds().bottom_left(),
                                            };
                                            let _ = me.update(cx, |this, cx| {
                                                this.pill_edit = Some(edit);
                                                cx.notify();
                                            });
                                        }
                                    })
                                    // Hovering a pill shows what it resolves to under the URL bar.
                                    .on_token_hover({
                                        let me = cx.entity().downgrade();
                                        move |ev, _window, cx| {
                                            let hovered = ev.is_hovered();
                                            let raw = ev.token().text().to_string();
                                            let missing = ev.token().id().as_ref() == "missing";
                                            let _ = me.update(cx, |this, cx| {
                                                let env = this.env_value();
                                                this.pill_preview =
                                                    hovered.then(|| pill_preview_text(&raw, missing, &env));
                                                cx.notify();
                                            });
                                        }
                                    }),
                            ),
                    ),
            )
            .child(send_el)
    }

    /// The editor for a clicked pill: what it resolves to, the variables or tags it can become, and Remove.
    fn pill_editor(&mut self, p: Pal, cx: &mut Context<Self>) -> Option<AnyElement> {
        let edit = self.pill_edit.clone()?;
        let env = self.env_value();
        let tag = edit.raw.starts_with("{%");
        let missing = !tag && interpolate(&edit.raw, &env) == edit.raw;
        let options: Vec<String> = if tag {
            BUILT_IN_TAGS.iter().map(|t| format!("{{% {t} %}}")).collect()
        } else {
            let mut all = vec![];
            env_paths(&env, "", 0, &mut all);
            all.sort();
            all.into_iter().take(12).map(|v| format!("{{{{ {v} }}}}")).collect()
        };
        let mut list = v_flex().py(sp(1.));
        for (i, option) in options.into_iter().enumerate() {
            let current = option == edit.raw;
            let text = option.clone();
            list = list.child(
                div()
                    .id(("pill-opt", i))
                    .debug_selector(move || format!("pill-opt-{i}"))
                    .px(sp(3.))
                    .py(sp(1.))
                    .font_family(MONO)
                    .text_size(fs_sm())
                    .cursor_pointer()
                    .text_color(if current { p.accent } else { p.text })
                    .hover(move |s| s.bg(p.hl_sm))
                    .child(option)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, w, cx| {
                            this.replace_pill(&text, w, cx);
                            cx.stop_propagation();
                        }),
                    ),
            );
        }
        let panel = v_flex()
            .debug_selector(|| "pill-editor".into())
            .w(px(300.))
            .border_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .rounded(px(3.))
            .shadow_md()
            .child(
                div()
                    .px(sp(3.))
                    .py(sp(2.))
                    .text_size(fs_sm())
                    .text_color(if missing { p.danger } else { p.muted })
                    .border_b_1()
                    .border_color(p.hl_md)
                    .child(pill_preview_text(&edit.raw, missing, &env)),
            )
            .child(
                div()
                    .px(sp(3.))
                    .pt(sp(1.))
                    .text_size(fs_xs())
                    .text_color(p.muted)
                    .child(if tag {
                        "Change to another tag"
                    } else {
                        "Change to another variable"
                    }),
            )
            .child(list)
            .child(
                h_flex()
                    .px(sp(2.))
                    .py(sp(1.))
                    .gap(sp(2.))
                    .justify_end()
                    .border_t_1()
                    .border_color(p.hl_md)
                    .child(
                        header_button("pill-remove", "Remove", &p)
                            .debug_selector(|| "pill-remove".into())
                            .on_click(cx.listener(|this, _, w, cx| this.replace_pill("", w, cx))),
                    )
                    .child(
                        header_button("pill-close", "Close", &p)
                            .debug_selector(|| "pill-close".into())
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.pill_edit = None;
                                cx.notify();
                            })),
                    ),
            );
        Some(
            deferred(
                anchored()
                    .position(edit.at)
                    .snap_to_window_with_margin(px(8.))
                    .child(panel),
            )
            .with_priority(11)
            .into_any_element(),
        )
    }

    /// The pill explanation under the URL bar, while a pill is hovered.
    fn pill_preview_line(&self, p: Pal) -> Option<impl IntoElement + use<>> {
        let text = self.pill_preview.clone()?;
        Some(
            div()
                .px(sp(3.))
                .py(sp(1.))
                .font_family(MONO)
                .text_size(fs_sm())
                .text_color(p.muted)
                .child(text),
        )
    }

    fn request_method(&mut self, p: Pal, req: &RequestData, proto: ReqProto, cx: &mut Context<Self>) -> AnyElement {
        match proto {
            ReqProto::Http => div()
                .id("method")
                .debug_selector(|| "method".into())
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
                .pressable("Method", &p)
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
                    .debug_selector(|| "grpc-method".into())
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
                    .pressable("gRPC method", &p)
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
        }
    }

    fn request_send(
        &mut self,
        p: Pal,
        proto: ReqProto,
        sending: bool,
        (ws_live, ws_connecting): (bool, bool),
        grpc_busy: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        match proto {
            ReqProto::Http => h_flex()
                .self_stretch()
                .flex_none()
                .child(if sending {
                    div()
                        .id("send")
                        .debug_selector(|| "send".into())
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.danger)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .child("Cancel")
                        .pressable("Cancel", &p)
                        .on_click(cx.listener(|this, _, _w, cx| this.cancel_send(cx)))
                        .into_any_element()
                } else {
                    div()
                        .id("send")
                        .debug_selector(|| "send".into())
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent.opacity(0.9)))
                        .child("Send")
                        .pressable("Send", &p)
                        .on_click(cx.listener(|this, _, w, cx| this.send(w, cx)))
                        .into_any_element()
                })
                .child(
                    div()
                        .id("send-menu")
                        .debug_selector(|| "send-menu".into())
                        .flex()
                        .items_center()
                        .px(sp(1.))
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent.opacity(0.9)))
                        .child(icon(Ic::CaretDown, fs_sm()))
                        .pressable("Send options", &p)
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
                        .debug_selector(|| "send".into())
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
                        .pressable("Connect or disconnect", &p)
                        .on_click(cx.listener(|this, _, w, cx| this.ws_toggle(w, cx))),
                )
                .into_any_element(),
            ReqProto::Grpc => h_flex()
                .self_stretch()
                .flex_none()
                .child(
                    div()
                        .id("send")
                        .debug_selector(|| "send".into())
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(if grpc_busy { p.danger } else { p.accent })
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .child(if grpc_busy { "Cancel" } else { "Send" })
                        .pressable("Send or cancel", &p)
                        .on_click(cx.listener(move |this, _, w, cx| {
                            if grpc_busy {
                                this.grpc_cancel(cx)
                            } else {
                                this.grpc_send(w, cx)
                            }
                        })),
                )
                .into_any_element(),
        }
    }
}

/// Shown when no request is selected: the keyboard shortcuts in effect, written as this platform writes them.
fn empty_request_pane(p: Pal, keys: &std::collections::BTreeMap<String, String>) -> AnyElement {
    let row = |label: &str, name: &str| {
        shortcut_row(
            label,
            &crate::bootstrap::key_label(&crate::bootstrap::key_in_effect(name, keys)),
            &p,
        )
    };
    v_flex()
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
                .child(row("Send Request", "SendRequest"))
                .child(row("New Request", "NewRequest"))
                .child(row("New Folder", "NewFolder"))
                .child(row("Focus URL Bar", "FocusUrl"))
                .child(row("Duplicate Request", "DuplicateRequest"))
                .child(row("Toggle Sidebar", "ToggleSidebar"))
                .child(row("Preferences", "OpenSettings")),
        )
        .into_any_element()
}

/// A warning under the URL bar while the request skips certificate checks, with a button that turns them back on.
fn tls_off_line(p: Pal, req: &RequestData, id: &str, cx: &mut Context<Insomnia>) -> Option<AnyElement> {
    if req.verify_tls {
        return None;
    }
    let id = id.to_string();
    Some(
        h_flex()
            .debug_selector(|| "tls-off-warning".into())
            .px(sp(3.))
            .py(sp(1.))
            .gap(sp(2.))
            .items_center()
            .bg(p.warning.opacity(0.14))
            .border_b_1()
            .border_color(p.warning.opacity(0.4))
            .text_size(fs_sm())
            .text_color(p.text)
            .child(icon(Ic::Info, fs_sm()).text_color(p.warning))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child("Certificate checking is off for this request, so any server certificate is accepted."),
            )
            .child(
                header_button("tls-on", "Turn On", &p)
                    .debug_selector(|| "tls-on".into())
                    .on_click(
                        cx.listener(move |this, _, _w, cx| this.toggle_request_flag(&id, |r| &mut r.verify_tls, cx)),
                    ),
            )
            .into_any_element(),
    )
}

/// The suggestion list under the field it completes. It is drawn after everything else, so it sits above the request
/// tabs and the panes below.
pub(crate) fn ac_popup(p: Pal, ac: &Autocomplete, cx: &mut Context<Insomnia>) -> AnyElement {
    let mut list = v_flex().py(sp(1.));
    for (i, name) in ac.items.iter().enumerate() {
        let sel = i == ac.sel;
        list = list.child(
            div()
                .id(("ac", i))
                .debug_selector(move || format!("ac-{i}"))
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
    div()
        .absolute()
        .top_full()
        .left_0()
        .child(
            deferred(
                div()
                    .debug_selector(|| "ac-popup".into())
                    .mt(px(2.))
                    .min_w(px(260.))
                    .border_1()
                    .border_color(p.hl_md)
                    .bg(p.bg)
                    .rounded(px(3.))
                    .shadow_md()
                    .child(list),
            )
            .with_priority(10),
        )
        .into_any_element()
}
