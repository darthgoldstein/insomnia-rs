//! Modal bodies: each dialog kind renders from its own function.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(super) fn modal_name(
        &mut self,
        p: Pal,
        cancel: &dyn Fn(&mut Context<Self>) -> Stateful<Div>,
        kind: NameKind,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (title, ok) = match &kind {
            NameKind::NewWorkspace => ("Create Collection", "Create"),
            NameKind::RenameWorkspace(_) => ("Rename Collection", "Rename"),
            NameKind::NewRequest(..) => ("New Request", "Create"),
            NameKind::NewFolder(_) => ("New Folder", "Create"),
            NameKind::RenameItem(_) => ("Rename", "Rename"),
            NameKind::NewEnv => ("New Environment", "Create"),
            NameKind::RenameEnv(_) => ("Rename Environment", "Rename"),
            NameKind::SendDelay => ("Send After Delay (seconds)", "Send"),
            NameKind::SendRepeat => ("Repeat on Interval (seconds)", "Repeat"),
        };
        let body = v_flex()
            .p_4()
            .gap_2()
            .child(div().text_xs().text_color(p.muted).child("NAME"))
            .child(Input::new(&self.modal_input));
        let footer = h_flex()
            .gap_2()
            .child(cancel(cx))
            .child(primary_button("m-ok", ok, &p).on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))))
            .into_any_element();
        self.modal_shell(title, 420.0, body, Some(footer), cx)
    }

    pub(super) fn modal_confirm(
        &mut self,
        p: Pal,
        cancel: &dyn Fn(&mut Context<Self>) -> Stateful<Div>,
        msg: String,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let body = div().p_4().text_sm().child(msg);
        let footer = h_flex()
            .gap_2()
            .child(cancel(cx))
            .child(
                primary_button("m-ok", "Delete", &p)
                    .bg(p.danger)
                    .on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))),
            )
            .into_any_element();
        self.modal_shell("Confirm", 420.0, body, Some(footer), cx)
    }

    pub(super) fn modal_about(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let body = v_flex()
            .p_6()
            .gap_2()
            .items_center()
            .child(div().text_3xl().text_color(p.accent).child("◐"))
            .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("insomnia-rs"))
            .child(
                div()
                    .text_sm()
                    .text_color(p.muted)
                    .child(format!("Version {} · built with GPUI", env!("CARGO_PKG_VERSION"))),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(p.muted)
                    .child("A native API client modelled on Insomnia."),
            );
        self.modal_shell("About", 380.0, body, None, cx)
    }

    pub(super) fn modal_text(&mut self, p: Pal, title: String, cx: &mut Context<Self>) -> AnyElement {
        let body = div().h(px(420.)).child(Editor::new(&self.modal_editor).h(relative(1.)));
        let footer = h_flex()
            .gap_2()
            .child(
                outline_button("m-copy", "Copy to clipboard", &p).on_click(cx.listener(|this, _, _w, cx| {
                    let t = this.modal_editor.read(cx).value().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    this.toast("Copied", cx);
                })),
            )
            .child(primary_button("m-done", "Done", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))))
            .into_any_element();
        self.modal_shell(&title, 720.0, body, Some(footer), cx)
    }

    pub(super) fn modal_certs(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let ws = self.ws().cloned();
        let certs = ws.as_ref().map(|w| w.client_certs.clone()).unwrap_or_default();
        let field =
            |label: &str, ix: usize, pick: bool, cx: &mut Context<Self>| {
                h_flex()
                    .gap_2()
                    .items_center()
                    .child(div().w(px(90.)).text_sm().text_color(p.muted).child(label.to_string()))
                    .child(div().flex_1().child(Input::new(&self.cert_inputs[ix])))
                    .when(pick, |d| {
                        d.child(outline_button(("pick", ix), "Choose…", &p).on_click(
                            cx.listener(move |this, _, w, cx| this.run_action(MenuAction::PickFile(ix), w, cx)),
                        ))
                    })
            };
        let mut list = v_flex();
        for c in certs {
            let (id1, id2) = (c.id.clone(), c.id.clone());
            list = list.child(
                h_flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .items_center()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(
                        switch(SharedString::from(format!("ct-{}", c.id)), c.enabled, &p).on_click(cx.listener(
                            move |this, _, w, cx| this.run_action(MenuAction::ToggleCert(id1.clone()), w, cx),
                        )),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().child(if c.host.is_empty() {
                                "All hosts".to_string()
                            } else {
                                c.host.clone()
                            }))
                            .child(div().text_xs().text_color(p.muted).child(c.cert.clone())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("ctd-{}", c.id)))
                            .px_2()
                            .cursor_pointer()
                            .text_color(p.muted)
                            .hover(move |s| s.text_color(p.danger))
                            .child(icon(Ic::Trash, fs_xs()))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run_action(MenuAction::DeleteCert(id2.clone()), w, cx)
                            })),
                    ),
            );
        }
        let body = v_flex()
            .id("certs-body")
            .h(px(460.))
            .overflow_y_scroll()
            .child(
                div()
                    .px_4()
                    .pt_3()
                    .pb_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child("CA CERTIFICATE"),
            )
            .child(div().px_4().pb_3().child(field("CA file", 0, true, cx)))
            .child(
                div()
                    .px_4()
                    .pt_2()
                    .pb_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child("CLIENT CERTIFICATES"),
            )
            .child(list)
            .child(
                v_flex()
                    .gap_2()
                    .p_4()
                    .child(field("Host", 1, false, cx))
                    .child(field("Certificate", 2, true, cx))
                    .child(field("Key", 3, true, cx))
                    .child(
                        h_flex().justify_end().child(
                            primary_button("cert-add", "Add Certificate", &p)
                                .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::AddCert, w, cx))),
                        ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child("PEM files only. Password-protected keys are not supported."),
                    ),
            );
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Client Certificates", 640.0, body, Some(footer), cx)
    }

    pub(super) fn modal_runner(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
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
                        .on_click(cx.listener(|this, _, w, cx| this.run_all(w, cx))),
                    ),
            )
            .child(div().id("run-rows").flex_1().min_h_0().overflow_y_scroll().child(rows));
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Collection Runner", 760.0, body, Some(footer), cx)
    }

    pub(super) fn modal_git(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let btn = |id: &'static str, label: &'static str, op: &'static str, cx: &mut Context<Self>| {
            outline_button(id, label, &p)
                .on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GitRun(op), w, cx)))
        };
        let body = v_flex()
            .h(px(460.))
            .child(
                v_flex()
                    .gap_2()
                    .p_4()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(
                        div()
                            .text_xs()
                            .text_color(p.muted)
                            .child("Repository folder (must already be a git repo with a remote for pull/push)"),
                    )
                    .child(Input::new(&self.git_inputs[0]))
                    .child(div().text_xs().text_color(p.muted).child("Commit message"))
                    .child(Input::new(&self.git_inputs[1]))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(btn("git-commit", "Save & Commit", "commit", cx))
                            .child(btn("git-pull", "Pull", "pull", cx))
                            .child(btn("git-push", "Push", "push", cx))
                            .child(btn("git-status", "Status", "status", cx)),
                    ),
            )
            .child(
                div()
                    .id("git-log")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .font_family("Menlo")
                    .text_xs()
                    .text_color(p.muted)
                    .child(if self.git_log.is_empty() {
                        "Collections are stored as <name>.insomnia.json in the repository.".to_string()
                    } else {
                        self.git_log.clone()
                    }),
            );
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Git Sync", 680.0, body, Some(footer), cx)
    }

    pub(super) fn modal_mock(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
        let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
        let running = self.mock.as_ref().map(|m| m.port);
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
                None => "Stopped".to_string(),
            }))
            .when(running.is_none(), |d| {
                d.child(
                    outline_button("mock-p-", "−", &p)
                        .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockPort(-1), w, cx))),
                )
                .child(div().w(px(48.)).text_center().text_sm().child(format!("{port}")))
                .child(
                    outline_button("mock-p+", "+", &p)
                        .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockPort(1), w, cx))),
                )
            })
            .child(if running.is_some() {
                outline_button("mock-toggle", "Stop", &p)
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockToggle, w, cx)))
                    .into_any_element()
            } else {
                primary_button("mock-toggle", "Start", &p)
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
                        switch(SharedString::from(format!("mr-{}", r.id)), r.enabled, &p).on_click(cx.listener(
                            move |this, _, w, cx| this.run_action(MenuAction::ToggleMockRoute(a.clone()), w, cx),
                        )),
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
                            .font_family("Menlo")
                            .text_sm()
                            .child(r.path.clone()),
                    )
                    .child(div().text_xs().text_color(p.muted).child(format!("{}", r.status)))
                    .child(
                        div()
                            .id(SharedString::from(format!("mrd-{}", r.id)))
                            .px_2()
                            .cursor_pointer()
                            .text_color(p.muted)
                            .hover(move |s| s.text_color(p.danger))
                            .child(icon(Ic::Trash, fs_xs()))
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
                        .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::AddMockRoute, w, cx))),
                ),
            );
        let body = v_flex()
            .id("mock-body")
            .h(px(500.))
            .overflow_y_scroll()
            .child(status_row)
            .child(list)
            .child(form);
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Mock Server", 680.0, body, Some(footer), cx)
    }

    pub(super) fn modal_code(&mut self, p: Pal, _code: String, cx: &mut Context<Self>) -> AnyElement {
        let mut langs = h_flex().gap_1().flex_wrap().px_3().py_2();
        for (i, name) in crate::codegen::LANGS.iter().enumerate() {
            let sel = self.code_lang == i;
            langs = langs.child(
                div()
                    .id(("lang", i))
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
                outline_button("m-copy", "Copy to clipboard", &p).on_click(cx.listener(|this, _, _w, cx| {
                    let t = this.modal_editor.read(cx).value().to_string();
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    this.toast("Copied", cx);
                })),
            )
            .child(primary_button("m-done", "Done", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))))
            .into_any_element();
        self.modal_shell("Generate Client Code", 760.0, body, Some(footer), cx)
    }

    pub(super) fn modal_import(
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
                outline_button("m-paste", "Paste from clipboard", &p).on_click(cx.listener(|this, _, w, cx| {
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

    pub(super) fn modal_cookies(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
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
                            .font_family("Menlo")
                            .text_xs()
                            .child(c.value.clone()),
                    )
                    .child(
                        div()
                            .id(("cookie-del", i))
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
