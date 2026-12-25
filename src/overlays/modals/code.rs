//! Code preview, import and cookie dialogs.

use crate::app::*;
use crate::icons::*;
use crate::model::Cookie;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Editor;
use gpui_component::input::Input;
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
                    .pressable(*name, &p)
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
        let (jar, ws_name) = self
            .ws()
            .map(|w| (w.cookies.clone(), w.name.clone()))
            .unwrap_or_default();
        let mut rows: Vec<AnyElement> = vec![];
        for (i, c) in jar.iter().enumerate() {
            let editing = self.cookie_edit == Some(i);
            rows.push(
                h_flex()
                    .id(("cookie", i))
                    .debug_selector(move || format!("cookie-{i}"))
                    .px_3()
                    .py_1()
                    .gap_3()
                    .items_center()
                    .text_sm()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .cursor_pointer()
                    .when(editing, |r| r.bg(p.hl_sm))
                    .hover(move |s| s.bg(p.hl_xs))
                    .pressable("Edit cookie", &p)
                    .on_click(cx.listener(move |this, _, w, cx| this.edit_cookie(Some(i), w, cx)))
                    .child(
                        div()
                            .w(px(150.))
                            .text_color(p.muted)
                            .overflow_hidden()
                            .child(format!("{}{}", c.domain, c.path)),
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
                            .font_family(MONO)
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
                            .pressable("Delete cookie", &p)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.run_action(MenuAction::DeleteCookie(i), w, cx)
                            })),
                    )
                    .into_any_element(),
            );
        }
        let empty = rows.is_empty();
        let list = div()
            .id("cookie-list")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .children(rows)
            .when(empty, |d| {
                d.child(
                    v_flex()
                        .h_full()
                        .items_center()
                        .justify_center()
                        .text_color(p.muted)
                        .child("No cookies in this collection's jar. Cookies set by its responses appear here."),
                )
            });
        let form = self.cookie_edit.map(|i| {
            let labels = ["Domain", "Path", "Name", "Value"];
            let fields = self.cookie_inputs.clone();
            v_flex()
                .debug_selector(|| "cookie-form".into())
                .p_3()
                .gap_2()
                .border_t_1()
                .border_color(p.border)
                .child(div().text_xs().text_color(p.muted).child(if i >= jar.len() {
                    "New cookie"
                } else {
                    "Edit cookie"
                }))
                .children(labels.into_iter().zip(fields).map(|(label, field)| {
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(div().w(px(60.)).text_xs().text_color(p.muted).child(label))
                        .child(div().flex_1().child(Input::new(&field)))
                }))
                .child(
                    h_flex()
                        .gap_2()
                        .justify_end()
                        .child(
                            outline_button("cookie-cancel", "Cancel", &p)
                                .debug_selector(|| "cookie-cancel".into())
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.cookie_edit = None;
                                    cx.notify();
                                })),
                        )
                        .child(
                            primary_button("cookie-save", "Save Cookie", &p)
                                .debug_selector(|| "cookie-save".into())
                                .on_click(cx.listener(|this, _, _w, cx| this.save_cookie(cx))),
                        ),
                )
        });
        let body = v_flex().h(px(420.)).child(list).children(form);
        let footer = h_flex()
            .gap_2()
            .child(
                outline_button("cookie-add", "Add Cookie", &p)
                    .debug_selector(|| "cookie-add".into())
                    .on_click(cx.listener(|this, _, w, cx| this.edit_cookie(None, w, cx))),
            )
            .child(
                outline_button("m-clear", "Clear all", &p)
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::ClearCookies, w, cx))),
            )
            .child(primary_button("m-done", "Done", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))))
            .into_any_element();
        self.modal_shell(&format!("Cookies: {ws_name}"), 720.0, body, Some(footer), cx)
    }

    /// Open the cookie form on cookie `i` of the jar, or on a new cookie.
    pub(crate) fn edit_cookie(&mut self, i: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let jar = self.ws().map(|w| w.cookies.clone()).unwrap_or_default();
        let i = i.filter(|i| *i < jar.len()).unwrap_or(jar.len());
        let c = jar.get(i).cloned().unwrap_or_else(|| Cookie {
            path: "/".into(),
            ..Default::default()
        });
        for (field, value) in self
            .cookie_inputs
            .clone()
            .into_iter()
            .zip([c.domain, c.path, c.name, c.value])
        {
            field.update(cx, |s, cx| s.set_value(value, window, cx));
        }
        self.cookie_edit = Some(i);
        cx.notify();
    }

    /// Store the cookie form in the jar. A cookie needs a domain and a name; one with the same domain, path and
    /// name as another is merged into it.
    pub(crate) fn save_cookie(&mut self, cx: &mut Context<Self>) {
        let Some(i) = self.cookie_edit else { return };
        let v: Vec<String> = self
            .cookie_inputs
            .iter()
            .map(|f| f.read(cx).value().trim().to_string())
            .collect();
        let c = Cookie {
            domain: v[0].trim_start_matches('.').to_lowercase(),
            path: if v[1].is_empty() { "/".into() } else { v[1].clone() },
            name: v[2].clone(),
            value: v[3].clone(),
        };
        if c.domain.is_empty() || c.name.is_empty() {
            self.toast("A cookie needs a domain and a name", cx);
            return;
        }
        self.with_ws(|w| {
            if i < w.cookies.len() {
                w.cookies.remove(i);
            }
            let same = |e: &Cookie| e.domain == c.domain && e.path == c.path && e.name == c.name;
            match w.cookies.iter().position(same) {
                Some(j) => w.cookies[j] = c,
                None => w.cookies.insert(i.min(w.cookies.len()), c),
            }
        });
        self.cookie_edit = None;
        self.data.save();
        cx.notify();
    }
}
