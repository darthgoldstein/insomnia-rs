use crate::app::*;
use crate::http::Response;
use crate::icons::*;
use crate::model::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};
const METHODS: [&str; 7] = ["GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS"];

mod chrome;
mod dashboard;
mod menus;
mod request;
mod response;
mod tabs;
mod workspace;
use chrome::{header_button, logo, shortcut_row};
pub use menus::{item_menu, new_request_items, ws_menu};

impl Render for Insomnia {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = self.pal;
        let in_ws = self.cur_ws.is_some();
        let content = if in_ws {
            self.render_workspace(window, cx).into_any_element()
        } else {
            self.render_dashboard(window, cx).into_any_element()
        };

        let header = h_flex()
            .h(px(45.))
            .flex_none()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(p.hl_md)
            .child(
                h_flex()
                    .items_center()
                    .gap(sp(2.))
                    .child(
                        div()
                            .flex()
                            .w(sp(12.5))
                            .flex_none()
                            .justify_center()
                            .py(sp(2.))
                            .child(logo(&p)),
                    )
                    .child(
                        div()
                            .id("org")
                            .px(sp(2.))
                            .h(sp(7.))
                            .flex()
                            .items_center()
                            .text_size(fs_sm())
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Local"),
                    ),
            )
            .child(h_flex().items_center().p(sp(2.)).gap(pad_sm()).child(
                header_button_i("hdr-prefs", Ic::Gear, "Preferences", &p).on_click(cx.listener(|this, _, w, cx| {
                    this.open_settings(w, cx);
                })),
            ));

        let statusbar = h_flex()
            .h(px(30.))
            .flex_none()
            .items_center()
            .justify_between()
            .child(
                h_flex().items_center().h_full().child(
                    div()
                        .id("status-prefs")
                        .ml(sp(3.))
                        .px(sp(2.))
                        .py(sp(1.))
                        .gap(sp(2.))
                        .flex()
                        .items_center()
                        .text_size(fs_xs())
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.hl_xs))
                        .child(icon(Ic::Gear, fs_xs()))
                        .child("Preferences")
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.open_settings(w, cx);
                        })),
                ),
            )
            .child(
                div()
                    .id("status-about")
                    .px(pad_md())
                    .text_size(fs_xs())
                    .cursor_pointer()
                    .child(format!("insomnia-rs v{}", env!("CARGO_PKG_VERSION")))
                    .on_click(cx.listener(|this, _, _w, cx| {
                        this.modal = Some(Modal::About);
                        cx.notify();
                    })),
            );

        div()
            .id("root")
            .size_full()
            .relative()
            .bg(p.bg)
            .text_color(p.text)
            .text_size(rem(1.0))
            .key_context("InsomniaApp")
            .track_focus(&self.focus)
            .on_action(cx.listener(|this, _: &SendRequest, w, cx| this.send(w, cx)))
            .on_action(cx.listener(|this, _: &NewRequest, w, cx| {
                if this.cur_ws.is_some() {
                    this.open_name_modal(NameKind::NewRequest(None, ReqProto::Http), "New Request", w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &NewFolder, w, cx| {
                if this.cur_ws.is_some() {
                    this.open_name_modal(NameKind::NewFolder(None), "New Folder", w, cx)
                }
            }))
            .on_action(cx.listener(|this, _: &FocusUrl, w, cx| this.url.update(cx, |s, cx| s.focus(w, cx))))
            .on_action(cx.listener(|this, _: &OpenSettings, w, cx| {
                this.open_settings(w, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleSidebar, _w, cx| {
                this.sidebar_visible = !this.sidebar_visible;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &DuplicateRequest, w, cx| {
                if let Some(id) = this.active_id() {
                    this.duplicate_item(&id, w, cx);
                }
            }))
            .on_action(cx.listener(|this, _: &CloseOverlay, _w, cx| {
                if this.menu.is_some() {
                    this.menu = None;
                } else if this.modal.is_some() {
                    this.close_modal(cx);
                }
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &GoDashboard, _w, cx| this.go_dashboard(cx)))
            .on_action(|_: &Quit, _w, cx| cx.quit())
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| {
                let Some(d) = this.drag else { return };
                if !ev.dragging() {
                    this.drag = None;
                    return;
                }
                let size = window.viewport_size();
                let (w, h) = (f32::from(size.width), f32::from(size.height));
                match d {
                    Drag::Sidebar => {
                        this.data.settings.sidebar_width = f32::from(ev.position.x).clamp(180.0, (w * 0.6).max(200.0))
                    }
                    Drag::Pane => {
                        let sw = if this.sidebar_visible {
                            this.data.settings.sidebar_width
                        } else {
                            0.0
                        };
                        let top = 45.0 + 2.0 * 31.68;
                        let r = if this.data.settings.horizontal_layout {
                            (f32::from(ev.position.x) - sw) / (w - sw).max(1.0)
                        } else {
                            (f32::from(ev.position.y) - top) / (h - top - 30.0).max(1.0)
                        };
                        this.data.settings.pane_ratio = r.clamp(0.15, 0.85);
                    }
                }
                cx.notify();
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _: &MouseUpEvent, _w, cx| {
                    if this.drag.take().is_some() {
                        this.data.save();
                        cx.notify();
                    }
                }),
            )
            .child(
                v_flex()
                    .size_full()
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .border_b_1()
                            .border_color(p.hl_md)
                            .child(content),
                    )
                    .child(statusbar),
            )
            .children(self.render_menu(window, cx))
            .children(self.render_modal(window, cx))
            .children(self.toast.clone().map(|t| {
                div().absolute().bottom(px(40.)).right(px(16.)).child(
                    div()
                        .px(pad_md())
                        .py(pad_sm())
                        .rounded(rem(0.3))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.hl_sm)
                        .shadow_lg()
                        .text_size(fs_sm())
                        .child(t),
                )
            }))
    }
}
