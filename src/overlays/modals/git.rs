//! Git sync dialog: status, commit and branch actions.

use crate::app::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(in crate::overlays) fn modal_git(&mut self, p: Pal, cx: &mut Context<Self>) -> AnyElement {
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
                            .child(btn("git-status", "Status", "status", cx))
                            .child(btn("git-keep-mine", "Keep mine", "keep-mine", cx))
                            .child(btn("git-take-theirs", "Take theirs", "take-theirs", cx)),
                    ),
            )
            .child(
                div()
                    .id("git-log")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p_4()
                    .font_family(crate::ui::MONO)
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
}
