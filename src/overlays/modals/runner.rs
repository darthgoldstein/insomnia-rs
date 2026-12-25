//! Collection runner: its settings (iterations, delay, data file), then a row per request per iteration whose
//! details list each script test.

use crate::app::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(in crate::overlays) fn modal_runner(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let total = self.runner.len();
        let bad = |r: &RunRow| r.fail > 0 || r.error.is_some() || r.status >= 500;
        let failed = self.runner.iter().filter(|r| bad(r)).count();
        let iterations = self.runner_iterations.max(1);
        let mut rows = v_flex();
        let mut last_iteration = None;
        for (i, r) in self.runner.iter().enumerate() {
            if iterations > 1 && last_iteration != Some(r.iteration) {
                last_iteration = Some(r.iteration);
                rows = rows.child(
                    div()
                        .px_4()
                        .pt_3()
                        .pb_1()
                        .text_xs()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(p.muted)
                        .child(format!("ITERATION {} OF {iterations}", r.iteration + 1)),
                );
            }
            let open = self.runner_open == Some(i);
            let has_details = !r.tests.is_empty() || r.error.is_some();
            rows = rows.child(
                h_flex()
                    .id(("run", i))
                    .debug_selector(move || format!("run-row-{i}"))
                    .gap_3()
                    .px_4()
                    .py_2()
                    .items_center()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .when(has_details, |d| {
                        d.pressable("Show or hide details", &p)
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.run_action(MenuAction::RunnerToggle(i), w, cx)),
                            )
                    })
                    .child(
                        div()
                            .w(px(14.))
                            .text_color(if bad(r) { p.danger } else { p.success })
                            .child(if bad(r) { "✗" } else { "✓" }),
                    )
                    .child(
                        div()
                            .w(px(52.))
                            .text_xs()
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.method_color(&r.method))
                            .child(r.method.clone()),
                    )
                    .child(div().flex_1().min_w_0().text_sm().child(r.name.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(if r.error.is_some() {
                                p.danger
                            } else {
                                p.status_color(r.status)
                            })
                            .child(match &r.error {
                                Some(_) if r.status == 0 => "Error".to_string(),
                                _ => format!("{}", r.status),
                            }),
                    )
                    .child(div().w(px(64.)).text_xs().text_color(p.muted).child(format_time(r.ms)))
                    .child(
                        div()
                            .w(px(80.))
                            .text_xs()
                            .text_color(if r.fail > 0 { p.danger } else { p.success })
                            .child(if r.pass + r.fail > 0 {
                                format!("{}/{} tests", r.pass, r.pass + r.fail)
                            } else {
                                String::new()
                            }),
                    )
                    .child(div().w(px(10.)).text_xs().text_color(p.muted).child(if !has_details {
                        ""
                    } else if open {
                        "▾"
                    } else {
                        "▸"
                    })),
            );
            if open {
                let mut details = v_flex()
                    .id(("run-details", i))
                    .debug_selector(move || format!("run-details-{i}"))
                    .gap(px(2.))
                    .pl(px(44.))
                    .pr_4()
                    .py_2()
                    .bg(p.hl_xs)
                    .border_b_1()
                    .border_color(p.border.opacity(0.5));
                if let Some(e) = &r.error {
                    details = details.child(div().text_xs().text_color(p.danger).child(e.clone()));
                }
                for (ok, name) in &r.tests {
                    details = details.child(
                        h_flex()
                            .gap_2()
                            .text_xs()
                            .child(div().text_color(if *ok { p.success } else { p.danger }).child(if *ok {
                                "✓"
                            } else {
                                "✗"
                            }))
                            .child(div().text_color(p.text).child(name.clone())),
                    );
                }
                rows = rows.child(details);
            }
        }
        if total == 0 {
            rows = rows.child(div().p_4().text_sm().text_color(p.muted).child(if self.runner_running {
                "Running…"
            } else {
                "Set the iterations, delay and data file, then choose Run."
            }));
        }
        let field = |label: &'static str, ix: usize, width: f32| {
            v_flex()
                .gap_1()
                .w(px(width))
                .child(div().text_xs().text_color(p.muted).child(label))
                .child(Input::new(&self.runner_inputs[ix]))
        };
        let settings = h_flex()
            .gap_3()
            .px_4()
            .py_3()
            .items_end()
            .border_b_1()
            .border_color(p.border.opacity(0.5))
            .child(field("Iterations", 0, 90.))
            .child(field("Delay (ms)", 1, 100.))
            .child(div().flex_1().child(field("Data file (CSV or JSON)", 2, 300.)))
            .child(
                outline_button("run-pick-data", "Choose…", &p)
                    .debug_selector(|| "run-pick-data".into())
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::RunnerPickData, w, cx))),
            );
        let action = if self.runner_running {
            outline_button("run-stop", "Stop", &p)
                .debug_selector(|| "run-stop".into())
                .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::RunnerStop, w, cx)))
        } else {
            primary_button("run-again", if total == 0 { "Run" } else { "Run again" }, &p)
                .debug_selector(|| "run-again".into())
                .on_click(cx.listener(|this, _, w, cx| this.run_all(w, cx)))
        };
        let body = v_flex()
            .h(px(520.))
            .child(settings)
            .child(
                h_flex()
                    .px_4()
                    .py_3()
                    .gap_3()
                    .items_center()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(div().flex_1().text_sm().child(if self.runner_running {
                        format!("Running… {total} done")
                    } else if total == 0 {
                        String::new()
                    } else {
                        format!(
                            "{total} requests · {} passed · {failed} failed",
                            total - failed.min(total)
                        )
                    }))
                    .child(action),
            )
            .child(div().id("run-rows").flex_1().min_h_0().overflow_y_scroll().child(rows));
        let footer = primary_button("m-done", "Done", &p)
            .debug_selector(|| "m-done".into())
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Collection Runner", 800.0, body, Some(footer), cx)
    }
}
