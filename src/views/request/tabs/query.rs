//! Params tab: query parameters with the URL preview and bulk edit.

use super::*;

impl Rustomnia {
    pub(super) fn tab_query(&mut self, p: Pal, req: &RequestData, cx: &mut Context<Self>) -> AnyElement {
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
                                    b.debug_selector(|| "import-url".into())
                                        .on_click(cx.listener(|this, _, w, cx| this.import_query_from_url(w, cx)))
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
                                .on_click(cx.listener(|this, _, w, cx| this.toggle_bulk(KvKind::Params, w, cx))),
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
                            .child(
                                div().child(
                                    "Path parameters are url path segments that start with a colon ':' e.g. ':id'",
                                ),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .id("path-params")
                            .overflow_y_scroll()
                            .px(pad_md())
                            .pb(pad_md())
                            .child(
                                v_flex().children(path_names.into_iter().enumerate().map(|(i, (name, input))| {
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
                                        .child(div().flex_1().px(sp(2.)).child(Input::new(&input).appearance(false)))
                                })),
                            )
                            .into_any_element()
                    }),
            )
            .into_any_element()
    }
}
