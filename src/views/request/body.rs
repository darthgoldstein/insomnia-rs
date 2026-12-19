//! Body tab: raw, form, file and GraphQL body editors.

use super::*;

impl Insomnia {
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
}
