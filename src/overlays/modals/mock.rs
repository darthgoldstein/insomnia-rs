//! Mock server: route editor and server controls.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(in crate::overlays) fn modal_mock(
        &mut self,
        p: Pal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = self.mock_body(p, window, cx).h(px(500.));
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Mock Server", 680.0, body, Some(footer), cx)
    }

    /// The mock server's controls, routes and route form: the Mock Server dialog's body, and the whole page of a
    /// mock server workspace.
    pub(crate) fn mock_body(&mut self, p: Pal, window: &mut Window, cx: &mut Context<Self>) -> Stateful<Div> {
        let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
        // The server runs for one workspace at a time; another workspace's page shows it stopped.
        let running = self
            .mock
            .as_ref()
            .filter(|_| self.mock_ws.is_none() || self.mock_ws == self.cur_ws)
            .map(|m| m.port);
        let elsewhere = self.mock.is_some() && running.is_none();
        let port = self.data.settings.mock_port;
        let status_row = h_flex()
            .gap_3()
            .px_4()
            .py_3()
            .items_center()
            .border_b_1()
            .border_color(p.border.opacity(0.5))
            .child(
                div()
                    .w(px(8.))
                    .h(px(8.))
                    .rounded_full()
                    .bg(if running.is_some() { p.success } else { p.hl_lg }),
            )
            .child(div().flex_1().text_sm().child(match running {
                Some(pt) => format!("Listening on http://127.0.0.1:{pt}"),
                None if elsewhere => "Stopped here: the mock server is running for another workspace".to_string(),
                None => "Stopped".to_string(),
            }))
            .when(running.is_none(), |d| {
                d.child(
                    outline_button("mock-p-", "−", &p)
                        .debug_selector(|| "mock-p-".into())
                        .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockPort(-1), w, cx))),
                )
                .child(div().w(px(48.)).text_center().text_sm().child(format!("{port}")))
                .child(
                    outline_button("mock-p+", "+", &p)
                        .debug_selector(|| "mock-p+".into())
                        .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockPort(1), w, cx))),
                )
            })
            .child(if running.is_some() {
                outline_button("mock-toggle", "Stop", &p)
                    .debug_selector(|| "mock-stop".into())
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockToggle, w, cx)))
                    .into_any_element()
            } else {
                primary_button("mock-toggle", "Start", &p)
                    .debug_selector(|| "mock-start".into())
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockToggle, w, cx)))
                    .into_any_element()
            });
        let mut list = v_flex();
        if routes.is_empty() {
            list = list.child(
                div()
                    .p_4()
                    .text_sm()
                    .text_color(p.muted)
                    .child("No routes yet. Add one below, then send requests to the mock server from any request."),
            );
        }
        for r in routes {
            let (a, b) = (r.id.clone(), r.id.clone());
            list = list.child(
                h_flex()
                    .gap_3()
                    .px_4()
                    .py_2()
                    .items_center()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(
                        switch(SharedString::from(format!("mr-{}", r.id)), r.enabled, &p, window, cx)
                            .aria_label("Route enabled")
                            .debug_selector({
                                let id = r.id.clone();
                                move || format!("mr-{id}")
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run_action(MenuAction::ToggleMockRoute(a.clone()), w, cx)
                            })),
                    )
                    .child(
                        div()
                            .w(px(56.))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.accent)
                            .child(r.method.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .font_family(MONO)
                            .text_sm()
                            .child(r.path.clone()),
                    )
                    .child(div().text_xs().text_color(p.muted).child(format!("{}", r.status)))
                    .child(
                        div()
                            .id(SharedString::from(format!("mrd-{}", r.id)))
                            .debug_selector({
                                let id = r.id.clone();
                                move || format!("mrd-{id}")
                            })
                            .px_2()
                            .cursor_pointer()
                            .text_color(p.muted)
                            .hover(move |s| s.text_color(p.danger))
                            .child(icon(Ic::Trash, fs_xs()))
                            .pressable("Delete route", &p)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run_action(MenuAction::DeleteMockRoute(b.clone()), w, cx)
                            })),
                    ),
            );
        }
        let form = v_flex()
            .gap_2()
            .p_4()
            .child(
                div()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child("ADD ROUTE"),
            )
            .child(
                h_flex()
                    .gap_2()
                    .child(div().w(px(90.)).child(Input::new(&self.mock_inputs[0])))
                    .child(div().flex_1().child(Input::new(&self.mock_inputs[1])))
                    .child(div().w(px(80.)).child(Input::new(&self.mock_inputs[2]))),
            )
            .child(div().h(px(130.)).child(Editor::new(&self.modal_editor).h(relative(1.))))
            .child(
                h_flex().justify_end().child(
                    primary_button("mock-add", "Add Route", &p)
                        .debug_selector(|| "mock-add".into())
                        .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::AddMockRoute, w, cx))),
                ),
            );
        v_flex()
            .id("mock-body")
            .debug_selector(|| "mock-body".into())
            .overflow_y_scroll()
            .child(status_row)
            .child(list)
            .child(form)
    }
}
