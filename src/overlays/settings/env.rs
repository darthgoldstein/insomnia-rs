//! Environment editor dialog: variables for the base and sub-environments.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Editor;
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(crate) fn render_env_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.pal;
        let Some(ws) = self.ws().cloned() else {
            return div().into_any_element();
        };
        let sel = self.env_sel.clone();

        let mut list: Vec<AnyElement> = vec![];
        let entry = |id: &'static str, label: String, active: bool, target: Option<String>, cx: &mut Context<Self>| {
            let key = format!("{id}-{}", target.clone().unwrap_or_default());
            div()
                .id(SharedString::from(key.clone()))
                .debug_selector(move || key.clone())
                .px_3()
                .h(px(30.))
                .flex()
                .items_center()
                .gap_2()
                .text_sm()
                .cursor_pointer()
                .when(active, |d| d.bg(p.active))
                .when(!active, |d| d.hover(move |s| s.bg(p.hover)))
                .child(label)
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.env_sel = target.clone();
                    this.sync_env_editor(w, cx);
                    cx.notify();
                }))
                .into_any_element()
        };
        list.push(entry("env-base", "Base Environment".into(), sel.is_none(), None, cx));
        for e in &ws.environments {
            let active = sel.as_deref() == Some(e.id.as_str());
            list.push(entry("env-sub", e.name.clone(), active, Some(e.id.clone()), cx));
        }

        let sel_name = match &sel {
            None => "Base Environment".to_string(),
            Some(id) => ws
                .environments
                .iter()
                .find(|e| &e.id == id)
                .map(|e| e.name.clone())
                .unwrap_or_default(),
        };
        let sel_id = sel.clone();
        let sel_id2 = sel.clone();

        let body = h_flex()
            .h(px(440.))
            .child(
                v_flex()
                    .w(px(200.))
                    .flex_none()
                    .h_full()
                    .bg(p.sidebar)
                    .border_r_1()
                    .border_color(p.border)
                    .child(div().id("env-list").flex_1().overflow_y_scroll().children(list))
                    .child(div().p_2().border_t_1().border_color(p.border).child(outline_button_i("env-new", Ic::Plus, "New Environment", &p).w_full().debug_selector(|| "env-new".into()).on_click(cx.listener(|this, _, w, cx| {
                        this.open_name_modal(NameKind::NewEnv, "New Environment", w, cx);
                    })))),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        h_flex()
                            .h(px(40.))
                            .px_3()
                            .items_center()
                            .justify_between()
                            .border_b_1()
                            .border_color(p.border)
                            .child(div().font_weight(FontWeight::SEMIBOLD).child(sel_name))
                            .when_some(sel_id, |d, id| {
                                let id_rename = id.clone();
                                d.child(
                                    h_flex()
                                        .gap_1()
                                        .child(button("env-rename", "Rename", &p).debug_selector(|| "env-rename".into()).on_click(cx.listener(move |this, _, w, cx| {
                                            let name = this.ws().and_then(|ws| ws.environments.iter().find(|e| e.id == id_rename)).map(|e| e.name.clone()).unwrap_or_default();
                                            this.open_name_modal(NameKind::RenameEnv(id_rename.clone()), &name, w, cx);
                                        })))
                                        .child(button("env-delete", "Delete", &p).debug_selector(|| "env-delete".into()).text_color(p.danger).on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::DeleteEnv(id.clone()), w, cx)))),
                                )
                            }),
                    )
                    .child(div().flex_1().min_h_0().child(Editor::new(&self.modal_editor).h(relative(1.))))
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .text_xs()
                            .bg(p.header)
                            .text_color(if self.env_error.is_some() { p.danger } else { p.muted })
                            .child(match &self.env_error {
                                Some(e) => format!("Invalid JSON: {e}"),
                                None => "Use {{ _.name }} in requests to reference these values. Sub environments override the base.".to_string(),
                            }),
                    ),
            );
        let _ = sel_id2;
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Manage Environments", 860.0, body, Some(footer), cx)
    }
}
