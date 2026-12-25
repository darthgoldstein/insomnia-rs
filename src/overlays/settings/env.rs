//! Environment editor dialog: variables for the base and sub-environments.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Editor;
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(crate) fn render_env_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.pal;
        let Some(ws) = self.ws().cloned() else {
            return div().into_any_element();
        };
        let sel = self.env_sel.clone();

        let mut list: Vec<AnyElement> = vec![];
        let entry = |id: &'static str,
                     label: String,
                     dot: Option<u32>,
                     active: bool,
                     target: Option<String>,
                     cx: &mut Context<Self>| {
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
                .when_some(dot, |d, c| {
                    d.child(div().size(px(8.)).rounded_full().flex_none().bg(rgb(c)))
                })
                .child(label)
                .pressable("Select environment", &p)
                .on_click(cx.listener(move |this, _, w, cx| {
                    this.env_sel = target.clone();
                    this.sync_env_editor(w, cx);
                    cx.notify();
                }))
                .into_any_element()
        };
        list.push(entry(
            "env-base",
            "Base Environment".into(),
            None,
            sel.is_none(),
            None,
            cx,
        ));
        for e in &ws.environments {
            let active = sel.as_deref() == Some(e.id.as_str());
            list.push(entry(
                "env-sub",
                e.name.clone(),
                Some(e.color),
                active,
                Some(e.id.clone()),
                cx,
            ));
        }
        let options = sel
            .as_ref()
            .and_then(|id| ws.environments.iter().find(|e| &e.id == id))
            .map(|e| (e.id.clone(), e.color, e.private));
        let options_row = options.map(|(id, color, private)| self.env_options(&p, id, color, private, window, cx));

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
                    .when_some(options_row, |d, row| d.child(row))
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

    /// Colour swatches and the private switch for the selected sub environment.
    fn env_options(
        &self,
        p: &Pal,
        id: String,
        color: u32,
        private: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (parent_name, candidates) = match self.ws() {
            Some(w) => {
                let parent = w
                    .environments
                    .iter()
                    .find(|e| e.id == id)
                    .and_then(|e| e.parent.clone());
                let name = parent
                    .as_ref()
                    .and_then(|p| w.environments.iter().find(|e| &e.id == p))
                    .map(|e| e.name.clone())
                    .unwrap_or_else(|| "Base Environment".to_string());
                // Every other environment that does not sit inside this one, so no loop can be chosen.
                let candidates: Vec<(String, String)> = w
                    .environments
                    .iter()
                    .filter(|e| e.id != id && !w.env_ancestors(&e.id).contains(&id))
                    .map(|e| (e.id.clone(), e.name.clone()))
                    .collect();
                (name, candidates)
            }
            None => ("Base Environment".to_string(), vec![]),
        };
        let nest_id = id.clone();
        let nest = div()
            .id("env-parent")
            .debug_selector(|| "env-parent".into())
            .flex()
            .items_center()
            .h(px(24.))
            .px_2()
            .gap_1()
            .rounded(px(4.))
            .border_1()
            .border_color(p.border)
            .text_xs()
            .cursor_pointer()
            .child(format!("Nested in: {parent_name} ▾"))
            .pressable("Nested in", p)
            .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                let mut items = vec![MenuItemDef::new(
                    "Base Environment",
                    MenuAction::SetEnvParent(nest_id.clone(), None),
                )];
                for (cid, name) in &candidates {
                    items.push(MenuItemDef::new(
                        name.clone(),
                        MenuAction::SetEnvParent(nest_id.clone(), Some(cid.clone())),
                    ));
                }
                this.open_menu(ev.position(), items, 220.0, cx);
            }));
        let mut swatches = h_flex().gap_1();
        for (i, c) in crate::model::ENV_COLORS.into_iter().enumerate() {
            let target = id.clone();
            swatches = swatches.child(
                div()
                    .id(("env-color", i))
                    .debug_selector(move || format!("env-color-{i}"))
                    .size(px(16.))
                    .rounded_full()
                    .bg(rgb(c))
                    .border_2()
                    .border_color(if c == color { p.text } else { p.border })
                    .cursor_pointer()
                    .pressable("Choose colour", p)
                    .on_click(cx.listener(move |this, _, _w, cx| this.set_env_color(&target, c, cx))),
            );
        }
        h_flex()
            .flex_wrap()
            .py_1()
            .px_3()
            .gap_x_4()
            .gap_y_1()
            .items_center()
            .border_b_1()
            .border_color(p.border)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().text_xs().text_color(p.muted).child("Colour"))
                    .child(swatches),
            )
            .child(nest)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child("Private · kept out of git sync"),
                    )
                    .child(
                        switch("env-private", private, p, window, cx)
                            .aria_label("Private environment")
                            .debug_selector(|| "env-private".into())
                            .on_click(cx.listener(move |this, _, _w, cx| this.toggle_env_private(&id, cx))),
                    ),
            )
            .into_any_element()
    }
}
