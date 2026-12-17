//! Context menus, modals and the settings / environment / cookie dialogs.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub fn render_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.pal;
        let m = self.menu.as_ref()?;
        let vp = window.viewport_size();
        let height = m.items.len() as f32 * 27.0 + 24.0;
        let x = f32::from(m.pos.x).min(f32::from(vp.width) - m.min_width - 8.0).max(4.0);
        let y = f32::from(m.pos.y).min(f32::from(vp.height) - height - 8.0).max(4.0);

        let mut items: Vec<AnyElement> = vec![];
        for (i, it) in m.items.iter().enumerate() {
            if it.separator_before && i > 0 {
                items.push(div().h(px(1.)).my(sp(1.)).bg(p.hl_md).into_any_element());
            }
            let action = it.action.clone();
            let col = if it.danger { p.danger } else { p.text };
            let danger = it.danger;
            items.push(
                div()
                    .id(("menu-item", i))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(lh_xs())
                    .w_full()
                    .px(pad_md())
                    .whitespace_nowrap()
                    .text_size(fs_sm())
                    .text_color(col)
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hl_sm))
                    .child(
                        div()
                            .w(px(14.))
                            .text_color(if danger { p.danger } else { p.text })
                            .children(it.checked.then(|| icon(Ic::Check, fs_xs()))),
                    )
                    .child(div().flex_1().child(it.label.clone()))
                    .on_click(cx.listener(move |this, _, w, cx| this.run_action(action.clone(), w, cx)))
                    .into_any_element(),
            );
        }

        Some(
            div()
                .id("menu-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .min_w(px(m.min_width))
                        .py(sp(2.))
                        .rounded(rem(0.375))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.hl_sm)
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(items),
                )
                .into_any_element(),
        )
    }

    fn modal_shell(
        &self,
        title: &str,
        width: f32,
        body: impl IntoElement,
        footer: Option<AnyElement>,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = self.pal;
        div()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .occlude()
            .bg(p.overlay)
            .flex()
            .items_center()
            .justify_center()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _: &MouseDownEvent, _w, cx| this.close_modal(cx)),
            )
            .child(
                v_flex()
                    .w(px(width))
                    .max_h(relative(0.9))
                    .rounded(rem(0.3))
                    .bg(p.dialog)
                    .border_1()
                    .border_color(p.hl_sm)
                    .shadow_lg()
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .child(
                        h_flex()
                            .h(lh_md())
                            .px(pad_md())
                            .items_center()
                            .justify_between()
                            .border_b_1()
                            .border_color(p.hl_sm)
                            .child(
                                div()
                                    .font_weight(FontWeight::BOLD)
                                    .text_size(fs_lg())
                                    .child(title.to_string()),
                            )
                            .child(
                                button("modal-x", "", &p)
                                    .child(icon(Ic::Close, fs_sm()))
                                    .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))),
                            ),
                    )
                    .child(div().flex_1().min_h_0().child(body))
                    .children(footer.map(|f| {
                        h_flex()
                            .h(lh_md())
                            .px(pad_md())
                            .gap(sp(2.))
                            .items_center()
                            .justify_end()
                            .border_t_1()
                            .border_color(p.hl_sm)
                            .child(f)
                    })),
            )
            .into_any_element()
    }

    pub fn render_modal(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.pal;
        let modal = self.modal.clone()?;
        let cancel = |cx: &mut Context<Self>| {
            outline_button("m-cancel", "Cancel", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
        };

        Some(match modal {
            Modal::Name(kind) => {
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
                    .child(
                        primary_button("m-ok", ok, &p)
                            .on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))),
                    )
                    .into_any_element();
                self.modal_shell(title, 420.0, body, Some(footer), cx)
            }
            Modal::Confirm(msg, _) => {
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
            Modal::About => {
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
            Modal::Text(title) => {
                let body = div().h(px(420.)).child(Editor::new(&self.modal_editor).h(relative(1.)));
                let footer = h_flex()
                    .gap_2()
                    .child(outline_button("m-copy", "Copy to clipboard", &p).on_click(cx.listener(
                        |this, _, _w, cx| {
                            let t = this.modal_editor.read(cx).value().to_string();
                            cx.write_to_clipboard(ClipboardItem::new_string(t));
                            this.toast("Copied", cx);
                        },
                    )))
                    .child(
                        primary_button("m-done", "Done", &p)
                            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))),
                    )
                    .into_any_element();
                self.modal_shell(&title, 720.0, body, Some(footer), cx)
            }
            Modal::Certs => {
                let ws = self.ws().cloned();
                let certs = ws.as_ref().map(|w| w.client_certs.clone()).unwrap_or_default();
                let field = |label: &str, ix: usize, pick: bool, cx: &mut Context<Self>| {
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
                                switch(SharedString::from(format!("ct-{}", c.id)), c.enabled, &p).on_click(
                                    cx.listener(move |this, _, w, cx| {
                                        this.run_action(MenuAction::ToggleCert(id1.clone()), w, cx)
                                    }),
                                ),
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
                            .child(h_flex().justify_end().child(
                                primary_button("cert-add", "Add Certificate", &p).on_click(
                                    cx.listener(|this, _, w, cx| this.run_action(MenuAction::AddCert, w, cx)),
                                ),
                            ))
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
            Modal::Runner => {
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
            Modal::Git => {
                let btn = |id: &'static str, label: &'static str, op: &'static str, cx: &mut Context<Self>| {
                    outline_button(id, label, &p)
                        .on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GitRun(op), w, cx)))
                };
                let body =
                    v_flex()
                        .h(px(460.))
                        .child(
                            v_flex()
                                .gap_2()
                                .p_4()
                                .border_b_1()
                                .border_color(p.border.opacity(0.5))
                                .child(div().text_xs().text_color(p.muted).child(
                                    "Repository folder (must already be a git repo with a remote for pull/push)",
                                ))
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
            Modal::Mock => {
                let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
                let running = self.mock.as_ref().map(|m| m.port);
                let port = self.data.settings.mock_port;
                let status_row =
                    h_flex()
                        .gap_3()
                        .px_4()
                        .py_3()
                        .items_center()
                        .border_b_1()
                        .border_color(p.border.opacity(0.5))
                        .child(div().w(px(8.)).h(px(8.)).rounded_full().bg(if running.is_some() {
                            p.success
                        } else {
                            p.hl_lg
                        }))
                        .child(div().flex_1().text_sm().child(match running {
                            Some(pt) => format!("Listening on http://127.0.0.1:{pt}"),
                            None => "Stopped".to_string(),
                        }))
                        .when(running.is_none(), |d| {
                            d.child(outline_button("mock-p-", "−", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockPort(-1), w, cx)),
                            ))
                            .child(div().w(px(48.)).text_center().text_sm().child(format!("{port}")))
                            .child(outline_button("mock-p+", "+", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::MockPort(1), w, cx)),
                            ))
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
                    list = list.child(div().p_4().text_sm().text_color(p.muted).child(
                        "No routes yet. Add one below, then send requests to the mock server from any request.",
                    ));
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
                                switch(SharedString::from(format!("mr-{}", r.id)), r.enabled, &p).on_click(
                                    cx.listener(move |this, _, w, cx| {
                                        this.run_action(MenuAction::ToggleMockRoute(a.clone()), w, cx)
                                    }),
                                ),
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
                let form =
                    v_flex()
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
                        .child(h_flex().justify_end().child(
                            primary_button("mock-add", "Add Route", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::AddMockRoute, w, cx)),
                            ),
                        ));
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
            Modal::Code(_) => {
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
                    .child(outline_button("m-copy", "Copy to clipboard", &p).on_click(cx.listener(
                        |this, _, _w, cx| {
                            let t = this.modal_editor.read(cx).value().to_string();
                            cx.write_to_clipboard(ClipboardItem::new_string(t));
                            this.toast("Copied", cx);
                        },
                    )))
                    .child(
                        primary_button("m-done", "Done", &p)
                            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))),
                    )
                    .into_any_element();
                self.modal_shell("Generate Client Code", 760.0, body, Some(footer), cx)
            }
            Modal::Import => {
                let body = v_flex()
                    .p_4()
                    .gap_2()
                    .child(div().text_sm().text_color(p.muted).child("Paste an Insomnia, Postman v2.1, HAR or OpenAPI/Swagger (JSON or YAML) document, or a cURL command."))
                    .child(div().h(px(320.)).border_1().border_color(p.border).rounded_sm().child(Editor::new(&self.modal_editor).h(relative(1.))));
                let footer = h_flex()
                    .gap_2()
                    .child(
                        outline_button("m-paste", "Paste from clipboard", &p).on_click(cx.listener(
                            |this, _, w, cx| {
                                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                                    this.modal_editor.update(cx, |s, cx| s.set_value(t, w, cx));
                                }
                            },
                        )),
                    )
                    .child(cancel(cx))
                    .child(
                        primary_button("m-ok", "Import", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.confirm_modal(w, cx))),
                    )
                    .into_any_element();
                self.modal_shell("Import", 640.0, body, Some(footer), cx)
            }
            Modal::Cookies => {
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
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.run_action(MenuAction::DeleteCookie(i), w, cx)
                                    })),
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
                    .child(
                        primary_button("m-done", "Done", &p)
                            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx))),
                    )
                    .into_any_element();
                self.modal_shell("Manage Cookies", 720.0, body, Some(footer), cx)
            }
            Modal::Settings => self.render_settings(_window, cx),
            Modal::Env => self.render_env_modal(cx),
        })
    }

    fn render_settings(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let p = self.pal;
        let s = self.data.settings.clone();

        fn row(p: &Pal, title: &str, desc: &str, control: impl IntoElement) -> Div {
            h_flex()
                .px_4()
                .py_3()
                .gap_4()
                .items_center()
                .justify_between()
                .border_b_1()
                .border_color(p.border.opacity(0.5))
                .child(
                    v_flex()
                        .gap(px(2.))
                        .child(div().text_sm().child(title.to_string()))
                        .child(div().text_xs().text_color(p.muted).child(desc.to_string())),
                )
                .child(control)
        }

        let body =
            v_flex()
                .id("settings-body")
                .h(px(440.))
                .overflow_y_scroll()
                .child(row(
                    &p,
                    "Dark theme",
                    "Use the dark colour scheme",
                    switch("s-dark", p.dark, &p).on_click(cx.listener(|this, _, w, cx| {
                        this.data.settings.auto_theme = false;
                        let d = !this.data.settings.dark;
                        this.set_dark(d, w, cx);
                    })),
                ))
                .child(row(
                    &p,
                    "Sync with system appearance",
                    "Use the light/dark theme below to match macOS",
                    switch("s-auto", s.auto_theme, &p).on_click(cx.listener(|this, _, w, cx| {
                        this.data.settings.auto_theme = !this.data.settings.auto_theme;
                        this.refresh_theme(w, cx);
                    })),
                ))
                .child({
                    let mut grid = h_flex()
                        .flex_wrap()
                        .gap_2()
                        .px_4()
                        .py_3()
                        .border_b_1()
                        .border_color(p.border.opacity(0.5));
                    let current = crate::app::effective_theme(
                        &s,
                        matches!(_w.appearance(), WindowAppearance::Dark | WindowAppearance::VibrantDark),
                    );
                    for (i, t) in crate::ui::themes().iter().enumerate() {
                        let sel = t.name == current;
                        let name = t.name.clone();
                        let swatch = |col: &str| div().w(px(10.)).h(px(18.)).bg(crate::ui::hex(col));
                        grid = grid.child(
                            h_flex()
                                .id(("theme", i))
                                .gap_2()
                                .items_center()
                                .px_2()
                                .h(px(32.))
                                .cursor_pointer()
                                .rounded(px(3.))
                                .border_1()
                                .border_color(if sel { p.accent } else { p.border })
                                .hover(|d| d.bg(p.hl_xs))
                                .child(
                                    h_flex()
                                        .rounded(px(2.))
                                        .overflow_hidden()
                                        .child(swatch(&t.bg))
                                        .child(swatch(&t.surprise))
                                        .child(swatch(&t.success))
                                        .child(swatch(&t.danger)),
                                )
                                .child(div().text_size(fs_sm()).child(t.display.clone()))
                                .on_click(cx.listener(move |this, _, w, cx| {
                                    if this.data.settings.auto_theme {
                                        // In auto mode a click assigns the theme to the matching light/dark slot.
                                        let dark = crate::ui::themes()
                                            .iter()
                                            .find(|x| x.name == name)
                                            .map(|x| x.dark)
                                            .unwrap_or(true);
                                        if dark {
                                            this.data.settings.dark_theme = name.clone()
                                        } else {
                                            this.data.settings.light_theme = name.clone()
                                        }
                                    } else {
                                        this.data.settings.theme = name.clone();
                                    }
                                    this.refresh_theme(w, cx);
                                })),
                        );
                    }
                    v_flex()
                        .child(div().px_4().pt_3().text_xs().text_color(p.muted).child("Theme"))
                        .child(grid)
                })
                .child(row(
                    &p,
                    "Follow redirects",
                    "Automatically follow HTTP 3xx responses",
                    switch("s-redir", s.follow_redirects, &p).on_click(cx.listener(|this, _, _w, cx| {
                        this.data.settings.follow_redirects = !this.data.settings.follow_redirects;
                        this.data.save();
                        cx.notify();
                    })),
                ))
                .child(row(
                    &p,
                    "Validate SSL certificates",
                    "Disable to talk to servers with self-signed certificates",
                    switch("s-ssl", s.validate_ssl, &p).on_click(cx.listener(|this, _, _w, cx| {
                        this.data.settings.validate_ssl = !this.data.settings.validate_ssl;
                        this.data.save();
                        cx.notify();
                    })),
                ))
                .child(row(
                    &p,
                    "Send cookies",
                    "Attach matching cookies from the cookie jar to requests",
                    switch("s-sendc", s.send_cookies, &p).on_click(cx.listener(|this, _, _w, cx| {
                        this.data.settings.send_cookies = !this.data.settings.send_cookies;
                        this.data.save();
                        cx.notify();
                    })),
                ))
                .child(row(
                    &p,
                    "Store cookies",
                    "Save Set-Cookie headers into the cookie jar",
                    switch("s-storec", s.store_cookies, &p).on_click(cx.listener(|this, _, _w, cx| {
                        this.data.settings.store_cookies = !this.data.settings.store_cookies;
                        this.data.save();
                        cx.notify();
                    })),
                ))
                .child(row(
                    &p,
                    "Horizontal layout",
                    "Show the request and response side by side",
                    switch("s-layout", s.horizontal_layout, &p).on_click(cx.listener(|this, _, _w, cx| {
                        this.data.settings.horizontal_layout = !this.data.settings.horizontal_layout;
                        this.data.save();
                        cx.notify();
                    })),
                ))
                .child(row(
                    &p,
                    "Request timeout",
                    "Seconds to wait before giving up",
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(outline_button("s-t-", "−", &p).on_click(cx.listener(|this, _, _w, cx| {
                            let t = &mut this.data.settings.timeout_secs;
                            *t = t.saturating_sub(5).max(1);
                            this.data.save();
                            cx.notify();
                        })))
                        .child(
                            div()
                                .w(px(56.))
                                .text_center()
                                .text_sm()
                                .child(format!("{} s", s.timeout_secs)),
                        )
                        .child(outline_button("s-t+", "+", &p).on_click(cx.listener(|this, _, _w, cx| {
                            let t = &mut this.data.settings.timeout_secs;
                            *t = (*t + 5).min(600);
                            this.data.save();
                            cx.notify();
                        }))),
                ))
                .child(row(
                    &p,
                    "Maximum redirects",
                    "How many redirects to follow",
                    h_flex()
                        .gap_2()
                        .items_center()
                        .child(outline_button("s-r-", "−", &p).on_click(cx.listener(|this, _, _w, cx| {
                            let t = &mut this.data.settings.max_redirects;
                            *t = t.saturating_sub(1);
                            this.data.save();
                            cx.notify();
                        })))
                        .child(
                            div()
                                .w(px(40.))
                                .text_center()
                                .text_sm()
                                .child(format!("{}", s.max_redirects)),
                        )
                        .child(outline_button("s-r+", "+", &p).on_click(cx.listener(|this, _, _w, cx| {
                            let t = &mut this.data.settings.max_redirects;
                            *t = (*t + 1).min(50);
                            this.data.save();
                            cx.notify();
                        }))),
                ))
                .child(row(
                    &p,
                    "HTTP proxy",
                    "Proxy for all requests, e.g. http://localhost:8888",
                    div().w(px(240.)).child(Input::new(&self.proxy_input)),
                ))
                .child(row(
                    &p,
                    "No proxy",
                    "Comma-separated hosts that bypass the proxy",
                    div().w(px(240.)).child(Input::new(&self.noproxy_input)),
                ))
                .child({
                    let n = crate::plugins::load().len();
                    row(
                        &p,
                        "Plugins",
                        &format!(
                            "{n} installed · JavaScript files in {}",
                            crate::plugins::dir().display()
                        ),
                        h_flex()
                            .gap_2()
                            .child(outline_button("pl-example", "Add example", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::PluginsExample, w, cx)),
                            ))
                            .child(outline_button("pl-open", "Open folder", &p).on_click(
                                cx.listener(|this, _, w, cx| this.run_action(MenuAction::PluginsOpen, w, cx)),
                            )),
                    )
                })
                .child(row(
                    &p,
                    "User agent",
                    "Sent with every request unless a header overrides it",
                    div()
                        .text_xs()
                        .font_family("Menlo")
                        .text_color(p.muted)
                        .child(s.user_agent.clone()),
                ));
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Preferences", 600.0, body, Some(footer), cx)
    }

    fn render_env_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = self.pal;
        let Some(ws) = self.ws().cloned() else {
            return div().into_any_element();
        };
        let sel = self.env_sel.clone();

        let mut list: Vec<AnyElement> = vec![];
        let entry = |id: &'static str, label: String, active: bool, target: Option<String>, cx: &mut Context<Self>| {
            div()
                .id(SharedString::from(format!(
                    "{id}-{}",
                    target.clone().unwrap_or_default()
                )))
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
                    .child(div().p_2().border_t_1().border_color(p.border).child(outline_button_i("env-new", Ic::Plus, "New Environment", &p).w_full().on_click(cx.listener(|this, _, w, cx| {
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
                                        .child(button("env-rename", "Rename", &p).on_click(cx.listener(move |this, _, w, cx| {
                                            let name = this.ws().and_then(|ws| ws.environments.iter().find(|e| e.id == id_rename)).map(|e| e.name.clone()).unwrap_or_default();
                                            this.open_name_modal(NameKind::RenameEnv(id_rename.clone()), &name, w, cx);
                                        })))
                                        .child(button("env-delete", "Delete", &p).text_color(p.danger).on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::DeleteEnv(id.clone()), w, cx)))),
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
