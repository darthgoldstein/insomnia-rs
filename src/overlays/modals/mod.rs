//! Modal bodies: each dialog kind renders from its own function.

mod certs;
mod code;
mod git;
mod mock;
mod runner;

use super::settings;
use crate::app::*;
use crate::model::{AuthKind, ReqProto, RequestData};
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(super) fn modal_name(
        &mut self,
        p: Pal,
        cancel: &dyn Fn(&mut Context<Self>) -> Stateful<Div>,
        kind: NameKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, ok) = match &kind {
            NameKind::NewWorkspace => ("Create Collection", "Create"),
            NameKind::NewMock => ("Create Mock Server", "Create"),
            NameKind::RenameWorkspace(_) => ("Rename Collection", "Rename"),
            NameKind::NewRequest(..) => ("New Request", "Create"),
            NameKind::NewFolder(_) => ("New Folder", "Create"),
            NameKind::RenameItem(_) => ("Rename", "Rename"),
            NameKind::NewEnv => ("New Environment", "Create"),
            NameKind::RenameEnv(_) => ("Rename Environment", "Rename"),
            NameKind::SendDelay => ("Send After Delay (seconds)", "Send"),
            NameKind::SendRepeat => ("Repeat on Interval (seconds)", "Repeat"),
        };
        let body = v_flex()
            .p_4()
            .gap_2()
            .child(div().text_xs().text_color(p.muted).child("NAME"))
            .child(Input::new(&self.modal_input));
        let footer = h_flex()
            .gap_2()
            .child(cancel(cx))
            .child(primary_button("m-ok", ok, &p).on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))))
            .into_any_element();
        self.modal_shell(title, 420.0, body, Some(footer), cx)
    }

    pub(super) fn modal_confirm(
        &mut self,
        p: Pal,
        cancel: &dyn Fn(&mut Context<Self>) -> Stateful<Div>,
        msg: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div().p_4().text_sm().child(msg);
        let footer = h_flex()
            .gap_2()
            .child(cancel(cx))
            .child(
                primary_button("m-ok", "Delete", &p)
                    .bg(p.danger)
                    .on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))),
            )
            .into_any_element();
        self.modal_shell("Confirm", 420.0, body, Some(footer), cx)
    }

    pub(super) fn modal_about(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let body = v_flex()
            .p_6()
            .gap_2()
            .items_center()
            .child(div().text_3xl().text_color(p.accent).child("◐"))
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("rustomnia"))
            .child(
                div()
                    .text_sm()
                    .text_color(p.muted)
                    .child(format!("Version {} · built with GPUI", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child("A native API client written in Rust."),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child("Written by an AI coding agent under human direction; see docs/ai-usage.md."),
            )
            .child(div().text_xs().text_color(p.muted).child(format!(
                "File formats checked against Insomnia {}",
                crate::upstream::tag()
            )));
        self.modal_shell("About", 380.0, body, None, cx)
    }

    /// Folder settings: the headers, auth and scripts that the requests inside inherit.
    pub(super) fn modal_folder_settings(&mut self, p: Pal, _id: &str, cx: &mut Context<Self>) -> AnyElement {
        let auth_kinds = [
            (AuthKind::None, "Inherit from parent"),
            (AuthKind::Basic, "Basic"),
            (AuthKind::Bearer, "Bearer"),
        ];
        let mut picker = h_flex().gap_2();
        for (i, (kind, label)) in auth_kinds.into_iter().enumerate() {
            let active = self.folder_auth_kind == kind;
            let b = if active {
                primary_button(("fs-auth", i), label, &p)
            } else {
                outline_button(("fs-auth", i), label, &p)
            };
            picker = picker.child(b.debug_selector(move || format!("fs-auth-{i}")).on_click(cx.listener(
                move |this, _, _w, cx| {
                    this.folder_auth_kind = kind;
                    cx.notify();
                },
            )));
        }
        let mut auth = v_flex().gap_2().child(picker);
        match self.folder_auth_kind {
            AuthKind::Basic => {
                auth = auth
                    .child(Input::new(&self.folder_auth_a))
                    .child(Input::new(&self.folder_auth_b));
            }
            AuthKind::Bearer => auth = auth.child(Input::new(&self.folder_auth_b)),
            _ => {}
        }
        let label = |t: &str| div().text_xs().text_color(p.muted).child(t.to_string());
        let body = v_flex()
            .p_4()
            .gap_3()
            .child(label(
                "HEADERS · one per line as Name: value, sent with every request in the folder",
            ))
            .child(Editor::new(&self.folder_headers).h(px(96.)))
            .child(label("AUTH · requests set to Inherit use this"))
            .child(auth)
            .child(label("PRE-REQUEST SCRIPT · runs before each request's own script"))
            .child(Editor::new(&self.folder_pre).h(px(120.)))
            .child(label("AFTER-RESPONSE SCRIPT · runs after each request's own script"))
            .child(Editor::new(&self.folder_post).h(px(120.)))
            .child(label(
                "ENVIRONMENT · JSON variables for the requests in this folder; they override the base environment",
            ))
            .child(Editor::new(&self.folder_env).h(px(96.)));
        let footer = h_flex()
            .gap_2()
            .child(
                outline_button("fs-cancel", "Cancel", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))),
            )
            .child(
                primary_button("fs-save", "Save", &p)
                    .debug_selector(|| "fs-save".into())
                    .on_click(cx.listener(|this, _, _w, cx| this.save_folder_settings(cx))),
            )
            .into_any_element();
        self.modal_shell("Folder settings", 640.0, body, Some(footer), cx)
    }

    /// Quick Open: a search box over the collection's requests; a click or Enter opens one.
    pub(super) fn modal_quick_open(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let matches = self.quick_open_matches(cx);
        let empty = matches.is_empty();
        let rows: Vec<AnyElement> = matches
            .into_iter()
            .enumerate()
            .map(|(i, (id, name, badge))| {
                h_flex()
                    .id(("qo", i))
                    .debug_selector(move || format!("qo-{i}"))
                    .px_3()
                    .h(px(30.))
                    .gap_2()
                    .items_center()
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hover))
                    .child(div().w(px(56.)).flex_none().text_xs().text_color(p.muted).child(badge))
                    .child(div().flex_1().min_w_0().truncate().child(name))
                    .pressable("Open request", &p)
                    .on_click(cx.listener(move |this, _, w, cx| this.quick_open_pick(&id, w, cx)))
                    .into_any_element()
            })
            .collect();
        let list = if empty {
            div()
                .px_3()
                .py_2()
                .text_sm()
                .text_color(p.muted)
                .child("No requests match")
                .into_any_element()
        } else {
            div()
                .id("qo-list")
                .max_h(px(320.))
                .overflow_y_scroll()
                .children(rows)
                .into_any_element()
        };
        let body = v_flex().p_3().gap_2().child(Input::new(&self.quick_input)).child(list);
        self.modal_shell("Quick Open", 560.0, body, None, cx)
    }

    /// Per-request settings: the three switches that Insomnia keeps on each request.
    pub(super) fn modal_request_settings(
        &mut self,
        p: Pal,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(r) = self.ws().and_then(|w| w.item(id)).and_then(|i| i.req()).cloned() else {
            return self.modal_shell("Request settings", 460.0, div(), None, cx);
        };
        let rows = [
            (
                "rq-redir",
                "Follow redirects",
                "Follow HTTP 3xx responses for this request",
                r.follow_redirects,
                (|r: &mut RequestData| &mut r.follow_redirects) as fn(&mut RequestData) -> &mut bool,
            ),
            (
                "rq-sendc",
                "Send cookies",
                "Attach matching cookies from the jar to this request",
                r.send_cookies,
                |r| &mut r.send_cookies,
            ),
            (
                "rq-storec",
                "Store cookies",
                "Save Set-Cookie headers from this request's responses",
                r.store_cookies,
                |r| &mut r.store_cookies,
            ),
        ];
        let mut body = v_flex().child(
            div()
                .px_4()
                .py_3()
                .text_xs()
                .text_color(p.muted)
                .child("The cookie switches also need their app-wide setting turned on."),
        );
        for (sel, title, desc, on, field) in rows {
            let rid = id.to_string();
            body = body.child(settings::settings_row(
                &p,
                title,
                desc,
                switch(sel, on, &p, window, cx)
                    .debug_selector(move || sel.to_string())
                    .on_click(cx.listener(move |this, _, _w, cx| this.toggle_request_flag(&rid, field, cx))),
            ));
        }
        {
            let rid = id.to_string();
            let what = match r.proto {
                ReqProto::Ws => "wss://",
                ReqProto::Grpc => "https:// and grpcs://",
                ReqProto::Http => "https://",
            };
            body = body.child(settings::settings_row(
                &p,
                "Verify TLS certificate",
                &format!("Check {what} server certificates (off accepts any)."),
                switch("rq-verify", r.verify_tls, &p, window, cx)
                    .aria_label("Verify server certificates")
                    .debug_selector(|| "rq-verify".into())
                    .on_click(
                        cx.listener(move |this, _, _w, cx| this.toggle_request_flag(&rid, |r| &mut r.verify_tls, cx)),
                    ),
            ));
        }
        if r.proto == ReqProto::Http {
            body = body.child(self.request_proxy_row(&p, id, &r, cx));
        }
        self.modal_shell("Request settings", 460.0, body, None, cx)
    }

    /// The request's proxy: the app's setting, none, or an address of its own.
    fn request_proxy_row(&mut self, p: &Pal, id: &str, r: &RequestData, cx: &mut Context<Self>) -> AnyElement {
        let mode = match &r.proxy {
            None => 0,
            Some(_) if self.req_proxy_custom => 2,
            Some(px) if px.trim().is_empty() => 1,
            Some(_) => 2,
        };
        let choice = |i: usize, sel: &'static str, label: &'static str, cx: &mut Context<Self>| {
            let rid = id.to_string();
            let chosen = mode == i;
            div()
                .id(sel)
                .debug_selector(move || sel.to_string())
                .px_2()
                .py_1()
                .rounded(px(3.))
                .border_1()
                .border_color(if chosen { p.accent } else { p.border })
                .text_xs()
                .text_color(if chosen { p.accent } else { p.text })
                .cursor_pointer()
                .child(label)
                .pressable("Choose", p)
                .on_click(cx.listener(move |this, _, _w, cx| {
                    this.req_proxy_custom = i == 2;
                    let value = match i {
                        0 => None,
                        1 => Some(String::new()),
                        _ => Some(this.req_proxy_input.read(cx).value().to_string()),
                    };
                    this.set_request_proxy(&rid, value, cx);
                }))
        };
        let control = v_flex()
            .gap_2()
            .items_end()
            .child(
                h_flex()
                    .gap_1()
                    .child(choice(0, "rq-proxy-app", "App setting", cx))
                    .child(choice(1, "rq-proxy-none", "No proxy", cx))
                    .child(choice(2, "rq-proxy-custom", "This proxy", cx)),
            )
            .when(mode == 2, |c| {
                c.child(div().w(px(220.)).child(Input::new(&self.req_proxy_input)))
            });
        settings::settings_row(
            p,
            "Proxy",
            "The app's proxy from Preferences, a direct connection, or an address for this request alone",
            control,
        )
        .into_any_element()
    }

    /// Save a request's proxy choice.
    pub(crate) fn set_request_proxy(&mut self, id: &str, proxy: Option<String>, cx: &mut Context<Self>) {
        if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(id)).and_then(|i| i.req_mut()) {
            r.proxy = proxy;
        }
        self.data.save();
        cx.notify();
    }

    /// Flip one per-request switch and save.
    pub(crate) fn toggle_request_flag(
        &mut self,
        id: &str,
        field: fn(&mut RequestData) -> &mut bool,
        cx: &mut Context<Self>,
    ) {
        if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(id)).and_then(|i| i.req_mut()) {
            let f = field(r);
            *f = !*f;
        }
        self.data.save();
        cx.notify();
    }

    pub(super) fn modal_text(&mut self, p: Pal, title: String, cx: &mut Context<Self>) -> AnyElement {
        let body = div().h(px(420.)).child(Editor::new(&self.modal_editor).h(relative(1.)));
        let footer = h_flex()
            .gap_2()
            .child(
                outline_button("m-copy", "Copy to clipboard", &p)
                    .debug_selector(|| "m-copy".into())
                    .on_click(cx.listener(|this, _, _w, cx| {
                        let t = this.modal_editor.read(cx).value().to_string();
                        cx.write_to_clipboard(ClipboardItem::new_string(t));
                        this.toast("Copied", cx);
                    })),
            )
            .child(primary_button("m-done", "Done", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))))
            .into_any_element();
        self.modal_shell(&title, 720.0, body, Some(footer), cx)
    }
}
