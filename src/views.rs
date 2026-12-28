use crate::app::*;
use crate::http::{ImageKind, Response};
use crate::icons::*;
use crate::model::*;
use crate::strings::t;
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
pub(crate) use chrome::logo_at;
use chrome::{header_button, logo, shortcut_row};
pub use menus::{app_menu, create_menu, item_menu, new_request_items, ws_menu};

impl Render for Rustomnia {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // Interface zoom: gpui sizes every rem-based length from the window's rem size.
        window.set_rem_size(px(16.0 * self.data.settings.ui_scale.clamp(0.7, 2.0)));
        self.apply_editor_options(window, cx);
        self.ac_shown = self
            .ac
            .as_ref()
            .is_some_and(|ac| ac.target.read(cx).focus_handle(cx).is_focused(window));
        // Keys reach the app's actions (shortcuts, and Escape closing a dialog) only when something in the window
        // has focus, so when nothing has, focus the root. Without this, shortcuts did nothing after opening a
        // collection until something in the window was clicked.
        if window.focused(cx).is_none() {
            window.focus(&self.focus, cx);
        }
        let p = self.pal;
        let content = if self.ws().is_some() {
            self.render_workspace(window, cx).into_any_element()
        } else {
            self.render_dashboard(window, cx).into_any_element()
        };
        let root = div()
            .id("root")
            .size_full()
            .relative()
            .bg(p.bg)
            .text_color(p.text)
            .text_size(rem(1.0))
            .key_context("App")
            .track_focus(&self.focus);
        self.bind_root_actions(root, cx)
            .on_mouse_move(cx.listener(|this, ev: &MouseMoveEvent, window, cx| this.drag_to(ev, window, cx)))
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
                    .child(self.title_bar(p, cx))
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .border_b_1()
                            .border_color(p.hl_md)
                            .child(content),
                    )
                    .child(self.status_bar(p, cx)),
            )
            // The menu goes after the modal so that a menu opened from inside a dialog is not under its backdrop.
            .children(self.render_modal(window, cx))
            .children(self.render_menu(window, cx))
            .children(self.toast.clone().map(|t| toast_view(p, t)))
    }
}

/// The logo and organisation name at the left of the title bar.
fn brand() -> impl IntoElement {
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
                .child(logo()),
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
                .child("rustomnia"),
        )
}

/// The transient confirmation shown in the bottom-right corner.
/// The status bar's note that a newer release exists; it opens the release's page.
fn update_link(p: Pal, version: String, cx: &mut Context<Rustomnia>) -> impl IntoElement + use<> {
    let label = format!("{} {version}", t("update.available"));
    div()
        .id("status-update")
        .debug_selector(|| "status-update".into())
        .px(pad_md())
        .text_size(fs_xs())
        .text_color(p.accent)
        .cursor_pointer()
        .child(label.clone())
        .pressable(label, &p)
        .on_click(cx.listener(move |this, _, _w, cx| {
            if let Err(e) = this.host.browse(&crate::updates::page(&version)) {
                this.toast(format!("Could not open the browser: {e}"), cx);
            }
        }))
}

fn toast_view(p: Pal, msg: String) -> impl IntoElement {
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
            .child(msg),
    )
}

impl Rustomnia {
    fn title_bar(&mut self, p: Pal, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .h(px(45.))
            .flex_none()
            .items_center()
            .justify_between()
            .border_b_1()
            .border_color(p.hl_md)
            .child(brand())
            .child(
                h_flex()
                    .items_center()
                    .p(sp(2.))
                    .gap(pad_sm())
                    .when(crate::bootstrap::in_window_menu(), |d| {
                        d.child(
                            header_button_i("hdr-menu", Ic::Bars, t("chrome.menu"), &p)
                                .debug_selector(|| "hdr-menu".into())
                                .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                    let items = app_menu(&this.data.settings.shortcuts, this.cur_ws.is_some());
                                    this.open_menu(
                                        point(ev.position().x - px(200.), ev.position().y + px(14.)),
                                        items,
                                        240.0,
                                        cx,
                                    );
                                })),
                        )
                    })
                    .child(
                        header_button_i("hdr-prefs", Ic::Gear, t("chrome.preferences"), &p)
                            .debug_selector(|| "hdr-prefs".into())
                            .on_click(cx.listener(|this, _, w, cx| {
                                this.open_settings(w, cx);
                            })),
                    ),
            )
    }

    fn status_bar(&mut self, p: Pal, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        h_flex()
            .h(px(30.))
            .flex_none()
            .items_center()
            .justify_between()
            .child(
                h_flex().items_center().h_full().child(
                    div()
                        .id("status-prefs")
                        .debug_selector(|| "status-prefs".into())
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
                        .child(t("chrome.preferences"))
                        .pressable(t("chrome.preferences"), &p)
                        .on_click(cx.listener(|this, _, w, cx| {
                            this.open_settings(w, cx);
                        })),
                ),
            )
            .child(
                h_flex()
                    .items_center()
                    .h_full()
                    .children(self.newer_version.clone().map(|version| update_link(p, version, cx)))
                    .child(
                        div()
                            .id("status-about")
                            .debug_selector(|| "status-about".into())
                            .px(pad_md())
                            .text_size(fs_xs())
                            .cursor_pointer()
                            .child(format!("rustomnia v{}", env!("CARGO_PKG_VERSION")))
                            .pressable(t("chrome.about"), &p)
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.modal = Some(Modal::About);
                                cx.notify();
                            })),
                    ),
            )
    }

    /// Keyboard actions for the whole window. Each one is a thin forward to a method on `Rustomnia`.
    fn bind_root_actions(&mut self, root: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        root.on_action(cx.listener(|this, _: &SendRequest, w, cx| this.send(w, cx)))
            .on_action(cx.listener(|_, _: &FocusNext, w, cx| w.focus_next(cx)))
            .on_action(cx.listener(|_, _: &FocusPrev, w, cx| w.focus_prev(cx)))
            .on_action(cx.listener(|this, _: &QuickOpen, w, cx| this.open_quick_open(w, cx)))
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
            .on_action(cx.listener(|this, _: &Quit, _w, cx| {
                // Typing waiting to be saved is written first.
                this.flush_save();
                cx.quit();
            }))
    }

    /// Resize the sidebar or the request/response split while a divider is being dragged.
    fn drag_to(&mut self, ev: &MouseMoveEvent, window: &Window, cx: &mut Context<Self>) {
        let Some(d) = self.drag else { return };
        if !ev.dragging() {
            self.drag = None;
            return;
        }
        let size = window.viewport_size();
        let (w, h) = (f32::from(size.width), f32::from(size.height));
        match d {
            Drag::Sidebar => {
                self.data.settings.sidebar_width = f32::from(ev.position.x).clamp(180.0, (w * 0.6).max(200.0))
            }
            Drag::Pane => {
                let sw = if self.sidebar_visible {
                    self.data.settings.sidebar_width
                } else {
                    0.0
                };
                let top = 45.0 + 2.0 * 31.68;
                let r = if self.data.settings.horizontal_layout {
                    (f32::from(ev.position.x) - sw) / (w - sw).max(1.0)
                } else {
                    (f32::from(ev.position.y) - top) / (h - top - 30.0).max(1.0)
                };
                self.data.settings.pane_ratio = r.clamp(0.15, 0.85);
            }
        }
        cx.notify();
    }
}
