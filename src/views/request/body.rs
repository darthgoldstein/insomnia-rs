//! Body tab: raw, form, file and GraphQL body editors.

use super::*;

impl Rustomnia {
    pub(super) fn render_body_tab(
        &mut self,
        req: &RequestData,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let kind = req.body_kind;
        let schema = self.active_id().and_then(|id| self.gql_schemas.get(&id).cloned());
        *self.body_hints.borrow_mut() = BodyHints {
            env: self.env_value(),
            schema: schema.clone().filter(|_| kind == BodyKind::Graphql),
        };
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
                    .debug_selector(|| "body-kind".into())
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
                    .debug_selector(|| "beautify".into())
                    .flex()
                    .items_center()
                    .h_full()
                    .px(sp(4.))
                    .text_size(fs_xs())
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hl_xs))
                    .child("Beautify JSON")
                    .pressable("Beautify JSON", &p)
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
                .child(
                    h_flex()
                        .h(lh_sm())
                        .flex_none()
                        .px(pad_sm())
                        .gap(sp(2.))
                        .items_center()
                        .border_b_1()
                        .border_color(p.hl_md)
                        .text_size(fs_xs())
                        .text_color(p.muted)
                        .child(div().flex_1().debug_selector(|| "gql-schema-status".into()).child(
                            match (&schema, self.gql_fetching.is_some()) {
                                (_, true) => "Fetching the schema…".to_string(),
                                (Some(s), _) => {
                                    format!("Schema: {} types; fields are suggested as you type", s.types.len())
                                }
                                (None, _) => "No schema yet. Fetch it to get field suggestions.".to_string(),
                            },
                        ))
                        .child(
                            header_button(
                                "gql-fetch-schema",
                                if schema.is_some() {
                                    "Refresh Schema"
                                } else {
                                    "Fetch Schema"
                                },
                                &p,
                            )
                            .debug_selector(|| "gql-fetch-schema".into())
                            .on_click(cx.listener(|this, _, w, cx| this.fetch_graphql_schema(w, cx))),
                        ),
                )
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
            BodyKind::File => v_flex()
                .size_full()
                .gap(sp(2.))
                .p(pad_sm())
                .text_size(fs_xs())
                .text_color(p.muted)
                .child(div().child("The request sends the bytes of this file as its body."))
                .child(
                    h_flex()
                        .gap(sp(2.))
                        .child(div().flex_1().min_w_0().child(Editor::new(&self.body).h(lh_sm())))
                        .child(
                            div()
                                .id("body-file-pick")
                                .debug_selector(|| "body-file-pick".into())
                                .px(sp(3.))
                                .h(lh_sm())
                                .flex()
                                .items_center()
                                .rounded(px(4.))
                                .border_1()
                                .border_color(p.hl_md)
                                .cursor_pointer()
                                .hover(move |s| s.bg(p.hl_xs))
                                .child("Choose file…")
                                .pressable("Choose file", &p)
                                .on_click(cx.listener(|this, _, w, cx| this.pick_body_file(w, cx))),
                        ),
                )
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

    /// Asks for a file and puts its path in the body editor; the send reads the file then.
    pub(crate) fn pick_body_file(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let rx = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(Ok(Some(paths))) = rx.await
                && let Some(p) = paths.first()
            {
                let v = p.display().to_string();
                let _ = this.update_in(cx, |this, w, cx| {
                    this.body.update(cx, |s, cx| s.set_value(v, w, cx));
                    this.on_edit(cx);
                });
            }
        })
        .detach();
    }
}
