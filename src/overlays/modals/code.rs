//! Code preview, import and cookie dialogs.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Editor;
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(in crate::overlays) fn modal_code(&mut self, p: Pal, _code: String, cx: &mut Context<Self>) -> AnyElement {
        let mut langs = h_flex().gap_1().flex_wrap().px_3().py_2();
        for (i, name) in crate::codegen::LANGS.iter().enumerate() {
            let sel = self.code_lang == i;
            langs = langs.child(
                div()
                    .id(("lang", i))
                    .debug_selector(move || format!("lang-{i}"))
                    .px_2()
                    .h(lh_xxs())
                    .flex()
                    .items_center()
                    .rounded(px(3.))
                    .cursor_pointer()
                    .text_size(fs_sm())
                    .text_color(if sel { p.font_on_color } else { p.text })
                    .bg(if sel { p.accent } else { p.hl_xs })
                    .hover(|s| s.bg(if sel { p.accent } else { p.hl_sm }))
                    .child(*name)
                    .on_click(cx.listener(move |this, _, w, cx| {
                        this.code_lang = i;
                        this.render_code(w, cx);
                    })),
            );
        }
        let body = v_flex()
            .child(langs)
            .child(div().h(px(380.)).child(Editor::new(&self.modal_editor).h(relative(1.))));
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
            .child(
                primary_button("m-done", "Done", &p)
                    .debug_selector(|| "m-done".into())
                    .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))),
            )
            .into_any_element();
        self.modal_shell("Generate Client Code", 760.0, body, Some(footer), cx)
    }

    pub(in crate::overlays) fn modal_import(
        &mut self,
        p: Pal,
        cancel: &dyn Fn(&mut Context<Self>) -> Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = v_flex()
            .p_4()
            .gap_2()
            .child(div().text_sm().text_color(p.muted).child(
                "Paste an Insomnia, Postman v2.1, HAR or OpenAPI/Swagger (JSON or YAML) document, or a cURL command.",
            ))
            .child(
                div()
                    .h(px(320.))
                    .border_1()
                    .border_color(p.border)
                    .rounded_sm()
                    .child(Editor::new(&self.modal_editor).h(relative(1.))),
            );
        let footer = h_flex()
            .gap_2()
            .child(
                outline_button("m-paste", "Paste from clipboard", &p)
                    .debug_selector(|| "m-paste".into())
                    .on_click(cx.listener(|this, _, w, cx| {
                        if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                            this.modal_editor.update(cx, |s, cx| s.set_value(t, w, cx));
                        }
                    })),
            )
            .child(cancel(cx))
            .child(
                primary_button("m-ok", "Import", &p).on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))),
            )
            .into_any_element();
        self.modal_shell("Import", 640.0, body, Some(footer), cx)
    }

    pub(in crate::overlays) fn modal_cookies(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let mut rows: Vec<AnyElement> = vec![];
        for (i, c) in self.data.cookies.iter().enumerate() {
            rows.push(
                h_flex()
                    .id(("cookie", i))
                    .px_3()
                    .py_1()
                    .gap_3()
                    .items_center()
                    .text_sm()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(
                        div()
                            .w(px(150.))
                            .text_color(p.muted)
                            .overflow_hidden()
                            .child(c.domain.clone()),
                    )
                    .child(
                        div()
                            .w(px(120.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .overflow_hidden()
                            .child(c.name.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .font_family(crate::ui::MONO)
                            .text_xs()
                            .child(c.value.clone()),
                    )
                    .child(
                        div()
                            .id(("cookie-del", i))
                            .debug_selector(move || format!("cookie-del-{i}"))
                            .px_2()
                            .cursor_pointer()
                            .text_color(p.muted)
                            .hover(move |s| s.text_color(p.danger))
                            .child(icon(Ic::Close, fs_xs()))
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.run_action(MenuAction::DeleteCookie(i), w, cx)),
                            ),
                    )
                    .into_any_element(),
            );
        }
        let empty = rows.is_empty();
        let body = div()
            .id("cookie-list")
            .h(px(360.))
            .overflow_y_scroll()
            .children(rows)
            .when(empty, |d| {
                d.child(
                    v_flex()
                        .h_full()
                        .items_center()
                        .justify_center()
                        .text_color(p.muted)
                        .child("No cookies stored yet. Cookies set by responses appear here."),
                )
            });
        let footer = h_flex()
            .gap_2()
            .child(
                outline_button("m-clear", "Clear all", &p)
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::ClearCookies, w, cx))),
            )
            .child(primary_button("m-done", "Done", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))))
            .into_any_element();
        self.modal_shell("Manage Cookies", 720.0, body, Some(footer), cx)
    }
}
