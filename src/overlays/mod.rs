//! Context menus, modals and the settings / environment / cookie dialogs.

mod menu;
mod modals;
mod settings;

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(super) fn modal_shell(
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

    pub fn render_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.pal;
        let modal = self.modal.clone()?;
        let cancel = |cx: &mut Context<Self>| {
            outline_button("m-cancel", "Cancel", &p).on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
        };

        Some(match modal {
            Modal::Name(kind) => self.modal_name(p, &cancel, kind, cx),
            Modal::Confirm(msg, _) => self.modal_confirm(p, &cancel, msg, cx),
            Modal::About => self.modal_about(p, cx),
            Modal::Text(title) => self.modal_text(p, title, cx),
            Modal::Certs => self.modal_certs(p, window, cx),
            Modal::Runner => self.modal_runner(p, cx),
            Modal::Git => self.modal_git(p, window, cx),
            Modal::Mock => self.modal_mock(p, window, cx),
            Modal::Code(code) => self.modal_code(p, code, cx),
            Modal::Import => self.modal_import(p, &cancel, cx),
            Modal::Cookies => self.modal_cookies(p, cx),
            Modal::Settings => self.render_settings(window, cx),
            Modal::RequestSettings(id) => self.modal_request_settings(p, &id, window, cx),
            Modal::FolderSettings(id) => self.modal_folder_settings(p, &id, cx),
            Modal::Env => self.render_env_modal(window, cx),
            Modal::QuickOpen => self.modal_quick_open(p, cx),
        })
    }
}
