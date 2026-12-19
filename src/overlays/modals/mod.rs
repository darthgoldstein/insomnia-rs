//! Modal bodies: each dialog kind renders from its own function.

mod certs;
mod code;
mod git;
mod mock;
mod runner;

use super::settings;
use crate::app::*;
use crate::model::RequestData;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(super) fn modal_name(
        &mut self,
        p: Pal,
        cancel: &dyn Fn(&mut Context<Self>) -> Stateful<Div>,
        kind: NameKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, ok) = match &kind {
            NameKind::NewWorkspace => ("Create Collection", "Create"),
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
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("insomnia-rs"))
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
                    .child("A native API client modelled on Insomnia."),
            );
        self.modal_shell("About", 380.0, body, None, cx)
    }

    /// Per-request settings: the three switches that Insomnia keeps on each request.
    pub(super) fn modal_request_settings(&mut self, p: Pal, id: &str, cx: &mut Context<Self>) -> AnyElement {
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
                .child("Each switch also needs its app-wide setting turned on."),
        );
        for (sel, title, desc, on, field) in rows {
            let rid = id.to_string();
            body = body.child(settings::settings_row(
                &p,
                title,
                desc,
                switch(sel, on, &p)
                    .debug_selector(move || sel.to_string())
                    .on_click(cx.listener(move |this, _, _w, cx| this.toggle_request_flag(&rid, field, cx))),
            ));
        }
        self.modal_shell("Request settings", 460.0, body, None, cx)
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
