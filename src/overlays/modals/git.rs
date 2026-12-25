//! Git sync dialog: the repository, branches, commit and sync actions, the diff, and saving a login.

use crate::app::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(in crate::overlays) fn modal_git(&mut self, p: Pal, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let btn = |id: &'static str, label: &'static str, op: &'static str, cx: &mut Context<Self>| {
            outline_button(id, label, &p)
                .debug_selector(move || id.to_string())
                .on_click(cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GitRun(op), w, cx)))
        };
        let caption = |text: &'static str| div().text_xs().text_color(p.muted).child(text);
        let heading = |text: &'static str| {
            div()
                .pt_2()
                .text_xs()
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.muted)
                .child(text)
        };

        let mut branch_row = h_flex().gap_1().flex_wrap().items_center();
        match &self.git_branches {
            None => branch_row = branch_row.child(caption("Choose Branches to list them.")),
            Some(b) => {
                let current = b.current.clone();
                for name in b.local.iter().chain(b.remote.iter()) {
                    let on = *name == current;
                    let id = SharedString::from(format!("git-branch-{name}"));
                    let target = name.clone();
                    branch_row = branch_row.child(
                        div()
                            .id(id.clone())
                            .debug_selector(move || id.to_string())
                            .px_2()
                            .py(px(2.))
                            .rounded(px(3.))
                            .text_xs()
                            .cursor_pointer()
                            .bg(if on { p.accent } else { p.hl_xs })
                            .text_color(if on { p.accent_text } else { p.text })
                            .child(name.clone())
                            .when(!on, |d| {
                                d.pressable(name.clone(), &p)
                                    .on_click(cx.listener(move |this, _, w, cx| {
                                        this.run_action(MenuAction::GitSwitch(target.clone()), w, cx)
                                    }))
                            }),
                    );
                }
            }
        }

        let log: AnyElement = match &self.git_diff {
            Some(d) if !d.summary.is_empty() || !d.text.is_empty() => {
                let mut col = v_flex().gap(px(1.));
                for line in &d.summary {
                    col = col.child(diff_line(line, &p));
                }
                if !d.summary.is_empty() && !d.text.is_empty() {
                    col = col.child(diff_line("", &p));
                }
                for line in d.text.lines() {
                    col = col.child(diff_line(line, &p));
                }
                col.into_any_element()
            }
            _ => div()
                .child(if self.git_log.is_empty() {
                    "Collections are stored as <name>.rustomnia.json in the repository.".to_string()
                } else {
                    self.git_log.clone()
                })
                .into_any_element(),
        };

        let keychain = self.data.settings.git_keychain;
        let body = v_flex()
            .id("git-body")
            .h(px(520.))
            .overflow_y_scroll()
            .child(
                v_flex()
                    .gap_2()
                    .p_4()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(caption(
                        "Repository folder (a git repository; pull and push need a remote)",
                    ))
                    .child(Input::new(&self.git_inputs[0]))
                    .child(caption("Commit message"))
                    .child(Input::new(&self.git_inputs[1]))
                    .child(
                        h_flex()
                            .gap_2()
                            .flex_wrap()
                            .child(btn("git-commit", "Save & Commit", "commit", cx))
                            .child(btn("git-pull", "Pull", "pull", cx))
                            .child(btn("git-push", "Push", "push", cx))
                            .child(btn("git-status", "Status", "status", cx))
                            .child(btn("git-diff", "Diff", "diff", cx))
                            .child(btn("git-keep-mine", "Keep mine", "keep-mine", cx))
                            .child(btn("git-take-theirs", "Take theirs", "take-theirs", cx)),
                    )
                    .child(heading("BRANCHES"))
                    .child(branch_row)
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.git_inputs[2])))
                            .child(btn("git-new-branch", "New Branch", "new-branch", cx))
                            .child(btn("git-branches", "Branches", "branches", cx)),
                    )
                    .child(heading("LOGIN FOR AN HTTPS REMOTE"))
                    .child(
                        h_flex()
                            .gap_2()
                            .child(div().flex_1().child(Input::new(&self.git_inputs[3])))
                            .child(div().flex_1().child(Input::new(&self.git_inputs[4])))
                            .child(btn("git-save-login", "Save Login", "save-login", cx)),
                    )
                    .child(
                        h_flex()
                            .gap_2()
                            .items_center()
                            .child(
                                switch("git-keychain", keychain, &p, window, cx)
                                    .aria_label("Keep Git logins in the system keychain")
                                    .debug_selector(|| "git-keychain".into())
                                    .on_click(
                                        cx.listener(|this, _, w, cx| this.run_action(MenuAction::GitKeychain, w, cx)),
                                    ),
                            )
                            .child(caption(
                                "Keep logins in the system keychain when the repository has no credential helper",
                            )),
                    ),
            )
            .child(
                div()
                    .id("git-log")
                    .debug_selector(|| "git-log".into())
                    .p_4()
                    .font_family(MONO)
                    .text_xs()
                    .text_color(p.muted)
                    .child(log),
            );
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Git Sync", 720.0, body, Some(footer), cx)
    }
}

/// One line of a diff, coloured by whether it was added or removed.
fn diff_line(line: &str, p: &Pal) -> Div {
    let color = match line.chars().next() {
        Some('+') => p.success,
        Some('-') => p.danger,
        Some('@' | '~') => p.info,
        _ => p.muted,
    };
    div().text_color(color).child(if line.is_empty() {
        " ".to_string()
    } else {
        line.to_string()
    })
}
