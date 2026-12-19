//! Collection runner: run a folder and show the results.

use crate::app::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(in crate::overlays) fn modal_runner(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let total = self.runner.len();
        let failed = self
            .runner
            .iter()
            .filter(|r| r.fail > 0 || r.error.is_some() || r.status >= 500)
            .count();
        let mut rows = v_flex();
        for (i, r) in self.runner.iter().enumerate() {
            let bad = r.fail > 0 || r.error.is_some();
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
                    .child(
                        div()
                            .w(px(14.))
                            .text_color(if bad { p.danger } else { p.success })
                            .child(if bad { "✗" } else { "✓" }),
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
                                Some(e) => e.clone(),
                                None => format!("{}", r.status),
                            }),
                    )
                    .child(
                        div()
                            .w(px(64.))
                            .text_xs()
                            .text_color(p.muted)
                            .child(crate::ui::format_time(r.ms)),
                    )
                    .when(r.pass + r.fail > 0, |d| {
                        d.child(
                            div()
                                .w(px(80.))
                                .text_xs()
                                .text_color(if r.fail > 0 { p.danger } else { p.success })
                                .child(format!("{}/{} tests", r.pass, r.pass + r.fail)),
                        )
                    }),
            );
        }
        if total == 0 {
            rows = rows.child(div().p_4().text_sm().text_color(p.muted).child(if self.runner_running {
                "Running…"
            } else {
                "Nothing run yet."
            }));
        }
        let body = v_flex()
            .h(px(480.))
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
                    } else {
                        format!(
                            "{total} requests · {} passed · {failed} failed",
                            total - failed.min(total)
                        )
                    }))
                    .child(
                        primary_button(
                            "run-again",
                            if self.runner_running { "Running…" } else { "Run again" },
                            &p,
                        )
                        .debug_selector(|| "run-again".into())
                        .on_click(cx.listener(|this, _, w, cx| this.run_all(w, cx))),
                    ),
            )
            .child(div().id("run-rows").flex_1().min_h_0().overflow_y_scroll().child(rows));
        let footer = primary_button("m-done", "Done", &p)
            .debug_selector(|| "m-done".into())
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Collection Runner", 760.0, body, Some(footer), cx)
    }
}
