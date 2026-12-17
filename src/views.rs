//! Rendering for the shell, dashboard and debug view. Structure, metrics and
//! classes are ported from Insomnia's `routes/organization.tsx`,
//! `tabs/tab-list.tsx`, `workspace-pane-header.tsx`,
//! `project-navigation-sidebar/*`, `panes/request-pane.tsx` and
//! `panes/response-pane.tsx`.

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

fn logo(p: &Pal) -> Div {
    // Insomnia mark: a purple disc with a white crescent.
    let purple: Hsla = rgb(0x4000BF).into();
    div()
        .relative()
        .size(px(24.))
        .rounded_full()
        .bg(purple)
        .child(
            div()
                .absolute()
                .left(px(5.))
                .top(px(5.))
                .size(px(14.))
                .rounded_full()
                .bg(gpui::white()),
        )
        .child(
            div()
                .absolute()
                .left(px(8.))
                .top(px(7.))
                .size(px(13.))
                .rounded_full()
                .bg(purple),
        )
        .child(
            div()
                .absolute()
                .left(px(10.))
                .top(px(9.))
                .size(px(5.))
                .rounded_full()
                .bg(p.accent.opacity(0.0)),
        )
}

/// Horizontal ghost button used in pane headers (`h-7 gap-2 rounded-xs px-2 text-sm hover:bg-(--hl-xs)`).
fn header_button(id: impl Into<ElementId>, label: impl Into<SharedString>, p: &Pal) -> Stateful<Div> {
    let hover = p.hl_xs;
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .gap(sp(2.))
        .h(sp(7.))
        .px(sp(2.))
        .rounded(px(1.4))
        .text_size(fs_sm())
        .text_color(p.text)
        .cursor_pointer()
        .hover(move |s| s.bg(hover))
        .child(label.into())
}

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

impl Insomnia {
    // ===================================================================
    // Dashboard
    // ===================================================================

    fn render_dashboard(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let filter = self.dash_filter.read(cx).value().to_lowercase();
        let mut cards: Vec<AnyElement> = vec![];
        let mut list: Vec<&Workspace> = self
            .data
            .workspaces
            .iter()
            .filter(|w| filter.is_empty() || w.name.to_lowercase().contains(&filter))
            .collect();
        list.sort_by_key(|w| std::cmp::Reverse(w.updated));
        for (i, w) in list.iter().enumerate() {
            let id = w.id.clone();
            let id2 = w.id.clone();
            let id3 = w.id.clone();
            let nreq = w.items.iter().filter(|i| !i.is_folder()).count();
            cards.push(
                div()
                    .id(("ws-card", i))
                    .w(rem(26.))
                    .h(rem(12.))
                    .flex()
                    .flex_col()
                    .justify_between()
                    .p(pad_md())
                    .rounded(rem(0.3))
                    .border_1()
                    .border_color(p.hl_md)
                    .bg(p.bg)
                    .cursor_pointer()
                    .hover(move |s| s.border_color(p.hl_lg).bg(p.hl_xxs))
                    .on_click(cx.listener(move |this, _, w, cx| this.open_workspace(&id, w, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                            let id = id2.clone();
                            this.open_menu(ev.position, ws_menu(&id), 160.0, cx);
                        }),
                    )
                    .child(
                        h_flex()
                            .justify_between()
                            .items_start()
                            .child(
                                h_flex()
                                    .gap(sp(2.))
                                    .items_center()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .size(sp(5.))
                                            .rounded(sp(1.))
                                            .bg(p.accent)
                                            .text_color(p.accent_text)
                                            .text_size(fs_xs())
                                            .child("◫"),
                                    )
                                    .child(
                                        div()
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .text_size(rem(1.1))
                                            .child(w.name.clone()),
                                    ),
                            )
                            .child(
                                button(("ws-more", i), "", &p)
                                    .child(icon(Ic::Ellipsis, fs_sm()))
                                    .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                                        cx.stop_propagation();
                                        this.open_menu(ev.position(), ws_menu(&id3), 160.0, cx);
                                    })),
                            ),
                    )
                    .child(
                        v_flex()
                            .gap(sp(1.))
                            .text_size(fs_sm())
                            .text_color(p.muted)
                            .child(div().child(format!("{nreq} request{}", if nreq == 1 { "" } else { "s" })))
                            .child(div().child(format!("Modified {}", time_ago(w.updated)))),
                    )
                    .into_any_element(),
            );
        }
        let empty = cards.is_empty();

        h_flex()
            .size_full()
            .child(
                // project navigation sidebar (left)
                v_flex()
                    .w(px(220.))
                    .flex_none()
                    .h_full()
                    .border_r_1()
                    .border_color(p.hl_md)
                    .child(
                        div().p(pad_sm()).child(
                            div()
                                .text_size(fs_xs())
                                .text_color(p.muted)
                                .font_weight(FontWeight::BOLD)
                                .child("PROJECTS"),
                        ),
                    )
                    .child(
                        h_flex()
                            .h(lh_xs())
                            .px(pad_md())
                            .gap(sp(2.))
                            .items_center()
                            .relative()
                            .bg(p.hl_xs)
                            .child(div().absolute().left_0().top_0().h_full().w(px(2.)).bg(p.accent))
                            .child(div().text_size(fs_sm()).child("▣"))
                            .child(div().text_size(rem(1.0)).child("Local Project")),
                    ),
            )
            .child(
                v_flex()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(
                        h_flex()
                            .h(lh_md())
                            .flex_none()
                            .px(pad_md())
                            .gap(pad_sm())
                            .items_center()
                            .justify_between()
                            .border_b_1()
                            .border_color(p.hl_md)
                            .child(
                                div()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_size(fs_xl())
                                    .child("Local Project"),
                            )
                            .child(
                                h_flex()
                                    .gap(pad_sm())
                                    .items_center()
                                    .child(div().w(rem(22.)).child(Input::new(&self.dash_filter)))
                                    .child(outline_button_i("dash-import", Ic::ArrowIn, "Import", &p).on_click(
                                        cx.listener(|this, _, w, cx| this.run_action(MenuAction::ImportDialog, w, cx)),
                                    ))
                                    .child(primary_button_i("dash-new", Ic::Plus, "Create", &p).on_click(
                                        cx.listener(|this, _, w, cx| this.run_action(MenuAction::NewWorkspace, w, cx)),
                                    )),
                            ),
                    )
                    .child(if empty {
                        v_flex()
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .gap(pad_sm())
                            .text_color(p.muted)
                            .child(div().text_size(rem(1.5)).child("No collections"))
                            .child(
                                div()
                                    .text_size(fs_sm())
                                    .child("Create a collection or import one to get started"),
                            )
                            .into_any_element()
                    } else {
                        div()
                            .id("cards")
                            .flex_1()
                            .min_h_0()
                            .p(pad_md())
                            .flex()
                            .flex_wrap()
                            .content_start()
                            .gap(pad_md())
                            .overflow_y_scroll()
                            .children(cards)
                            .into_any_element()
                    }),
            )
    }

    // ===================================================================
    // Workspace (debug view)
    // ===================================================================

    fn render_tab_strip(&mut self, ws: &Workspace, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let active = ws.active_request.clone();
        let mut tabs: Vec<AnyElement> = vec![];
        for (i, tid) in self.tabs.clone().iter().enumerate() {
            let Some(it) = ws.item(tid) else { continue };
            let selected = active.as_deref() == Some(tid.as_str());
            let (m, mc) = it
                .req()
                .map(|r| (method_label(&r.badge()), p.method_color(&r.badge())))
                .unwrap_or_default();
            let id_sel = tid.clone();
            let id_close = tid.clone();
            tabs.push(
                div()
                    .id(("tab", i))
                    .relative()
                    .flex()
                    .flex_none()
                    .items_center()
                    .h_full()
                    .max_w(px(200.))
                    .px(px(10.))
                    .border_r_1()
                    .border_color(p.hl_sm)
                    .cursor_pointer()
                    .text_size(rem(1.0))
                    .when(selected, |d| d.bg(p.hl_sm))
                    .when(!selected, |d| d.opacity(0.7).hover(move |s| s.bg(p.hl_xs).opacity(1.0)))
                    .on_click(cx.listener(move |this, _, w, cx| this.select_request(&id_sel, w, cx)))
                    .child(
                        div()
                            .text_size(fs_xs())
                            .font_weight(FontWeight::BOLD)
                            .text_color(mc)
                            .child(m),
                    )
                    .child(
                        div()
                            .mx(px(8.))
                            .max_w(px(130.))
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .child(it.name.clone()),
                    )
                    .child(
                        div()
                            .id(("tab-close", i))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(15.))
                            .text_size(fs_xs())
                            .hover(move |s| s.bg(p.hl_md))
                            .child(icon(Ic::Close, fs_xs()))
                            .on_click(cx.listener(move |this, _, w, cx| {
                                cx.stop_propagation();
                                this.close_tab(&id_close, w, cx)
                            })),
                    )
                    .child(
                        div()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0()
                            .h(px(1.))
                            .bg(if selected { p.bg } else { p.hl_sm }),
                    )
                    .into_any_element(),
            );
        }
        h_flex()
            .h(lh_sm())
            .flex_none()
            .bg(p.bg)
            .child(h_flex().h_full().flex_none().children(tabs))
            .child(
                h_flex()
                    .flex_1()
                    .h_full()
                    .items_center()
                    .justify_start()
                    .border_b_1()
                    .border_color(p.hl_sm)
                    .child(
                        div()
                            .id("tab-plus")
                            .mx(px(10.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(icon(Ic::Plus, fs_sm()))
                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                let mut items = new_request_items(None);
                                items.push(
                                    MenuItemDef::new("Add folder to current collection", MenuAction::NewFolderIn(None))
                                        .sep(),
                                );
                                this.open_menu(
                                    point(ev.position().x - px(10.), ev.position().y + px(14.)),
                                    items,
                                    230.0,
                                    cx,
                                );
                            })),
                    ),
            )
    }

    fn render_pane_header(&mut self, ws: &Workspace, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let env_label = ws
            .active_env
            .as_ref()
            .and_then(|id| ws.environments.iter().find(|e| &e.id == id))
            .map(|e| e.name.clone());
        let ncookies = self.data.cookies.len();
        let envs = ws.environments.clone();
        let active_env = ws.active_env.clone();

        let crumb = |label: String, last: bool| {
            div()
                .px(sp(1.))
                .py(px(1.4))
                .font_weight(FontWeight::NORMAL)
                .opacity(0.7)
                .text_color(if last { p.text } else { p.muted })
                .text_size(fs_sm())
                .child(label)
        };

        h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .gap(sp(2.))
            .px(pad_sm())
            .border_b_1()
            .border_color(p.hl_md)
            .child(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap(sp(1.))
                    .child(
                        div()
                            .id("crumb-back")
                            .cursor_pointer()
                            .rounded(px(1.4))
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(crumb("Local".into(), false))
                            .on_click(cx.listener(|this, _, _w, cx| this.go_dashboard(cx))),
                    )
                    .child(
                        div()
                            .mr(sp(2.))
                            .text_color(p.muted)
                            .child(icon(Ic::ChevronRight, px(8.25))),
                    )
                    .child(crumb(ws.name.clone(), true)),
            )
            .child(
                h_flex()
                    .ml_auto()
                    .h_full()
                    .flex_none()
                    .items_center()
                    .gap(sp(2.))
                    .border_l_1()
                    .border_color(p.hl_md)
                    .pl(sp(2.))
                    .child(
                        header_button("env", env_label.clone().unwrap_or_else(|| "No Environment".into()), &p)
                            .child(icon(Ic::CaretDown, fs_xs()))
                            .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                                let mut items = vec![
                                    MenuItemDef::new("No Environment", MenuAction::SelectEnv(None))
                                        .checked(active_env.is_none()),
                                ];
                                for e in &envs {
                                    items.push(
                                        MenuItemDef::new(e.name.clone(), MenuAction::SelectEnv(Some(e.id.clone())))
                                            .checked(active_env.as_deref() == Some(e.id.as_str())),
                                    );
                                }
                                items.push(MenuItemDef::new("Manage Environments", MenuAction::EditEnvs).sep());
                                this.open_menu(
                                    point(ev.position().x - px(40.), ev.position().y + px(14.)),
                                    items,
                                    200.0,
                                    cx,
                                );
                            })),
                    )
                    .child(
                        header_button_i("git", Ic::Code, "Git Sync", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.open_git(w, cx))),
                    )
                    .child(
                        header_button_i("run", Ic::Check, "Run", &p).on_click(cx.listener(|this, _, w, cx| {
                            this.modal = Some(Modal::Runner);
                            this.run_all(w, cx);
                        })),
                    )
                    .child(
                        header_button_i(
                            "mock",
                            Ic::Cloud,
                            if self.mock.is_some() { "Mock ●" } else { "Mock" },
                            &p,
                        )
                        .on_click(cx.listener(|this, _, w, cx| this.open_mock(w, cx))),
                    )
                    .child(
                        header_button_i("certs", Ic::Lock, "Certificates", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.open_certs(w, cx))),
                    )
                    .child(
                        header_button_i(
                            "cookies",
                            Ic::CookieBite,
                            format!(
                                "Cookies{}",
                                if ncookies > 0 {
                                    format!(" ({ncookies})")
                                } else {
                                    String::new()
                                }
                            ),
                            &p,
                        )
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.modal = Some(Modal::Cookies);
                            cx.notify();
                        })),
                    ),
            )
    }

    #[allow(
        clippy::expect_used,
        reason = "the caller renders this view only when a workspace is selected"
    )]
    fn render_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let horizontal = self.data.settings.horizontal_layout;
        let ratio = self.data.settings.pane_ratio;
        let sw = self.data.settings.sidebar_width;
        let ws = self
            .ws()
            .cloned()
            .expect("render_workspace is only called with a selected workspace");

        let tabstrip = self.render_tab_strip(&ws, cx);
        let pane_header = self.render_pane_header(&ws, cx);
        let sidebar = self.render_sidebar(&ws, window, cx);
        let request = self.render_request_pane(window, cx);
        let response = self.render_response_pane(window, cx);
        let has_req = self.active_id().is_some();

        let handle_h = div()
            .id("pane-split")
            .w(px(1.))
            .h_full()
            .flex_none()
            .bg(p.hl_md)
            .relative()
            .child(
                div()
                    .id("pane-split-hit")
                    .absolute()
                    .left(px(-3.))
                    .w(px(7.))
                    .h_full()
                    .cursor_col_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                            this.drag = Some(Drag::Pane);
                            cx.notify();
                        }),
                    ),
            );
        let handle_v = div()
            .id("pane-split-v")
            .h(px(1.))
            .w_full()
            .flex_none()
            .bg(p.hl_md)
            .relative()
            .child(
                div()
                    .id("pane-split-v-hit")
                    .absolute()
                    .top(px(-3.))
                    .h(px(7.))
                    .w_full()
                    .cursor_row_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                            this.drag = Some(Drag::Pane);
                            cx.notify();
                        }),
                    ),
            );

        let panes = if !has_req {
            div().size_full().bg(p.panel).child(request).into_any_element()
        } else if horizontal {
            h_flex()
                .size_full()
                .child(
                    div()
                        .w(relative(ratio))
                        .h_full()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(request),
                )
                .child(handle_h)
                .child(
                    div()
                        .flex_1()
                        .h_full()
                        .min_w_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(response),
                )
                .into_any_element()
        } else {
            v_flex()
                .size_full()
                .child(
                    div()
                        .h(relative(ratio))
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(request),
                )
                .child(handle_v)
                .child(
                    div()
                        .flex_1()
                        .w_full()
                        .min_h_0()
                        .overflow_hidden()
                        .bg(p.panel)
                        .child(response),
                )
                .into_any_element()
        };

        v_flex().size_full().child(tabstrip).child(pane_header).child(
            h_flex()
                .flex_1()
                .min_h_0()
                .when(self.sidebar_visible, |d| {
                    d.child(div().w(px(sw)).h_full().flex_none().child(sidebar)).child(
                        div()
                            .id("sidebar-split")
                            .w(px(1.))
                            .h_full()
                            .flex_none()
                            .bg(p.hl_md)
                            .relative()
                            .child(
                                div()
                                    .id("sidebar-split-hit")
                                    .absolute()
                                    .left(px(-3.))
                                    .w(px(7.))
                                    .h_full()
                                    .cursor_col_resize()
                                    .on_mouse_down(
                                        MouseButton::Left,
                                        cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                                            this.drag = Some(Drag::Sidebar);
                                            cx.notify();
                                        }),
                                    ),
                            ),
                    )
                })
                .child(div().flex_1().min_w_0().h_full().child(panes)),
        )
    }

    // ===================================================================
    // Project navigation sidebar
    // ===================================================================

    fn render_sidebar(
        &mut self,
        ws: &Workspace,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let filter = self.filter.read(cx).value().to_string();
        let visible = ws.visible(&filter);
        let active = ws.active_request.clone();

        let mut rows: Vec<AnyElement> = vec![];
        for (n, (idx, depth)) in visible.iter().enumerate() {
            let it = &ws.items[*idx];
            let id = it.id.clone();
            let is_active = active.as_deref() == Some(it.id.as_str());
            let is_folder = it.is_folder();
            let is_http = it.req().map(|r| r.proto == ReqProto::Http).unwrap_or(true);
            let group = format!("row-{n}");
            let label = it.name.clone();
            let drag_label = it.name.clone();

            let id_click = id.clone();
            let id_menu = id.clone();
            let id_more = id.clone();
            let id_drag = id.clone();
            let id_drop = id.clone();
            let id_toggle = id.clone();

            // toggle chevron (w-4 h-4) for folders, spacer otherwise
            let expanded = it.expanded || !filter.is_empty();
            let toggle: AnyElement = if is_folder {
                div()
                    .id(("toggle", n))
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .size(sp(4.))
                    .text_size(fs_xs())
                    .text_color(p.text.opacity(0.8))
                    .hover(move |s| s.text_color(p.text))
                    .child(icon(
                        if expanded { Ic::ChevronDown } else { Ic::ChevronRight },
                        px(8.25),
                    ))
                    .on_click(cx.listener(move |this, _, w, cx| {
                        cx.stop_propagation();
                        this.run_action(MenuAction::ItemToggle(id_toggle.clone()), w, cx)
                    }))
                    .into_any_element()
            } else {
                div().flex_none().size(sp(4.)).into_any_element()
            };

            let lead: AnyElement = if is_folder {
                div()
                    .flex_none()
                    .w(sp(5.))
                    .text_color(p.text.opacity(0.8))
                    .child(icon(if it.expanded { Ic::FolderOpen } else { Ic::Folder }, px(8.25)))
                    .into_any_element()
            } else {
                let m = it.req().map(|r| r.badge()).unwrap_or_default();
                let (bg, fg) = p.method_pill(&m);
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .justify_center()
                    .w(sp(10.))
                    .h(px(14.))
                    .rounded(px(1.4))
                    .border_1()
                    .border_color(p.hl_sm)
                    .bg(bg)
                    .text_color(fg)
                    .text_size(rem(0.65))
                    .child(method_label(&m))
                    .into_any_element()
            };

            let row = div()
                .id(("item", n))
                .group(group.clone())
                .relative()
                .flex()
                .items_center()
                .gap(sp(1.))
                .w_full()
                .h(lh_xs())
                .pl(rem((*depth as f32) + 3.0))
                .pr(sp(4.))
                .overflow_hidden()
                .cursor_pointer()
                .text_color(if is_active { p.text } else { p.text.opacity(0.8) })
                .when(is_active, |d| d.bg(p.hl_xs))
                .hover(move |s| s.bg(p.hl_xs))
                .drag_over::<DragItem>(move |s, _, _, _| s.bg(p.accent.opacity(0.25)))
                .on_drag(
                    DragItem {
                        id: id_drag,
                        label: drag_label,
                    },
                    |d, _, _, cx| {
                        cx.new(|_| DragItem {
                            id: d.id.clone(),
                            label: d.label.clone(),
                        })
                    },
                )
                .on_drop(cx.listener(move |this, d: &DragItem, w, cx| this.move_item(&d.id, &id_drop, w, cx)))
                .on_click(cx.listener(move |this, _, w, cx| {
                    if is_folder {
                        this.run_action(MenuAction::ItemToggle(id_click.clone()), w, cx);
                    } else {
                        this.select_request(&id_click, w, cx);
                    }
                }))
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(move |this, ev: &MouseDownEvent, _w, cx| {
                        this.open_menu(ev.position, item_menu(&id_menu, is_folder, is_http), 180.0, cx);
                    }),
                )
                // active border (absolute left-0 w-0.5 bg-surprise)
                .child(div().absolute().top_0().left_0().h_full().w(px(2.)).bg(if is_active {
                    p.accent
                } else {
                    gpui::transparent_black()
                }))
                .child(toggle)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap(sp(2.))
                        .overflow_hidden()
                        .px(sp(2.))
                        .py(sp(1.))
                        .child(lead)
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .overflow_hidden()
                                .text_ellipsis()
                                .whitespace_nowrap()
                                .text_size(rem(1.0))
                                .child(label),
                        ),
                )
                .child(
                    div()
                        .id(("item-more", n))
                        .invisible()
                        .group_hover(group, |s| s.visible())
                        .flex()
                        .items_center()
                        .justify_center()
                        .h(sp(6.))
                        .px(sp(1.5))
                        .rounded(px(1.4))
                        .hover(move |s| s.bg(p.hl_sm))
                        .child(icon(Ic::Ellipsis, fs_sm()))
                        .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                            cx.stop_propagation();
                            this.open_menu(ev.position(), item_menu(&id_more, is_folder, is_http), 180.0, cx);
                        })),
                );
            rows.push(row.into_any_element());
        }

        let empty = rows.is_empty();
        let ws_id = ws.id.clone();
        v_flex()
            .size_full()
            .bg(p.sidebar)
            .child(
                // focused workspace header
                h_flex()
                    .gap(sp(1.))
                    .items_center()
                    .px(pad_sm())
                    .pt(pad_sm())
                    .child(
                        div()
                            .id("sb-back")
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(sp(6.))
                            .flex_none()
                            .rounded(px(1.4))
                            .text_size(fs_sm())
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(icon(Ic::ChevronLeft, px(8.25)))
                            .on_click(cx.listener(|this, _, _w, cx| this.go_dashboard(cx))),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .flex_none()
                            .size(sp(5.))
                            .rounded(sp(1.))
                            .bg(p.accent)
                            .text_color(p.accent_text)
                            .text_size(fs_xs())
                            .child("◫"),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .overflow_hidden()
                            .text_ellipsis()
                            .whitespace_nowrap()
                            .p(sp(1.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(ws.name.clone()),
                    )
                    .child(
                        div()
                            .id("sb-ws-more")
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(sp(6.))
                            .px(sp(1.5))
                            .rounded(px(1.4))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(icon(Ic::Ellipsis, fs_sm()))
                            .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                                let items = vec![
                                    MenuItemDef::new(
                                        "New HTTP Request",
                                        MenuAction::NewRequestIn(None, ReqProto::Http),
                                    ),
                                    MenuItemDef::new(
                                        "New WebSocket Request",
                                        MenuAction::NewRequestIn(None, ReqProto::Ws),
                                    ),
                                    MenuItemDef::new(
                                        "New gRPC Request",
                                        MenuAction::NewRequestIn(None, ReqProto::Grpc),
                                    ),
                                    MenuItemDef::new("New Folder", MenuAction::NewFolderIn(None)),
                                    MenuItemDef::new("Import…", MenuAction::ImportDialog).sep(),
                                    MenuItemDef::new("Import from clipboard", MenuAction::ImportClipboard),
                                    MenuItemDef::new("Rename", MenuAction::WsRename(ws_id.clone())).sep(),
                                    MenuItemDef::new("Collapse all folders", MenuAction::CollapseAll),
                                    MenuItemDef::new("Expand all folders", MenuAction::ExpandAll),
                                    MenuItemDef::new("Export", MenuAction::WsExport(ws_id.clone())).sep(),
                                    MenuItemDef::new("Delete", MenuAction::WsDelete(ws_id.clone())).danger(),
                                ];
                                this.open_menu(
                                    point(ev.position().x - px(140.), ev.position().y + px(14.)),
                                    items,
                                    210.0,
                                    cx,
                                );
                            })),
                    ),
            )
            .child(
                // SidebarSearchField
                h_flex()
                    .justify_between()
                    .gap(sp(1.))
                    .p(pad_sm())
                    .child(div().flex_1().child(Input::new(&self.filter))),
            )
            .child(
                div()
                    .id("tree")
                    .flex_1()
                    .min_h_0()
                    .pb(pad_sm())
                    .overflow_y_scroll()
                    .drag_over::<DragItem>(move |s, _, _, _| s.bg(p.hl_xxs))
                    .on_drop(cx.listener(|this, d: &DragItem, _w, cx| this.move_item_to_root(&d.id, cx)))
                    .child(v_flex().children(rows))
                    .when(empty, |d| {
                        d.child(
                            v_flex()
                                .p(pad_md())
                                .gap(pad_sm())
                                .items_center()
                                .text_size(fs_sm())
                                .text_color(p.muted)
                                .child(if filter.is_empty() {
                                    "No requests yet"
                                } else {
                                    "No matches"
                                })
                                .when(filter.is_empty(), |d| {
                                    d.child(primary_button("empty-new", "New Request", &p).on_click(cx.listener(
                                        |this, _, w, cx| {
                                            this.open_name_modal(
                                                NameKind::NewRequest(None, ReqProto::Http),
                                                "New Request",
                                                w,
                                                cx,
                                            )
                                        },
                                    )))
                                }),
                        )
                    }),
            )
    }

    // ===================================================================
    // Request pane
    // ===================================================================

    fn render_request_pane(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let Some(req) = self.active_req().cloned() else {
            // EmptyStatePane
            return v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(pad_md())
                .bg(p.panel)
                .text_color(p.muted)
                .child(logo(&p))
                .child(
                    v_flex()
                        .gap(sp(2.))
                        .text_size(fs_sm())
                        .child(shortcut_row("Send Request", "⌘ ↵", &p))
                        .child(shortcut_row("New Request", "⌘ N", &p))
                        .child(shortcut_row("New Folder", "⇧ ⌘ N", &p))
                        .child(shortcut_row("Focus URL Bar", "⌘ L", &p))
                        .child(shortcut_row("Duplicate Request", "⌘ D", &p))
                        .child(shortcut_row("Toggle Sidebar", "⌘ \\", &p))
                        .child(shortcut_row("Preferences", "⌘ ,", &p)),
                )
                .into_any_element();
        };
        let id = self.active_id().unwrap_or_default();
        let sending = self.sending.contains(&id);

        let nparams = req.params.iter().filter(|x| x.enabled && !x.name.is_empty()).count();
        let nheaders = req.headers.iter().filter(|x| x.enabled && !x.name.is_empty()).count();
        let body_set = req.body_kind != BodyKind::None && (!req.body_text.is_empty() || !req.body_form.is_empty());
        let auth_set = req.auth.kind != AuthKind::None;
        let docs_set = !req.description.is_empty();

        let (danger_bg, danger_fg, pill_bg, pill_fg) =
            (p.danger.opacity(0.18), p.danger, p.accent.opacity(0.18), p.accent);
        let proto = req.proto;
        let method_el: AnyElement = match proto {
            ReqProto::Http => div()
                .id("method")
                .flex()
                .flex_none()
                .items_center()
                .gap(sp(1.))
                .px(sp(1.))
                .h(sp(7.))
                .rounded(px(1.4))
                .cursor_pointer()
                .text_size(rem(1.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.method_color(&req.method))
                .hover(move |s| s.bg(p.hl_xs))
                .child(req.method.clone())
                .child(icon(Ic::CaretDown, fs_xs()))
                .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                    let cur = this.active_req().map(|r| r.method.clone()).unwrap_or_default();
                    let items = METHODS
                        .iter()
                        .map(|m| MenuItemDef::new(*m, MenuAction::SetMethod(m.to_string())).checked(*m == cur))
                        .collect();
                    this.open_menu(
                        point(ev.position().x - px(20.), ev.position().y + px(14.)),
                        items,
                        150.0,
                        cx,
                    );
                }))
                .into_any_element(),
            ReqProto::Ws => div()
                .flex()
                .flex_none()
                .items_center()
                .px(sp(2.))
                .h(sp(7.))
                .text_size(rem(1.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(p.method_color("WS"))
                .child("WS")
                .into_any_element(),
            ReqProto::Grpc => {
                let sel = self
                    .grpc_methods()
                    .into_iter()
                    .find(|m| m.path == req.grpc_method)
                    .map(|m| m.label);
                div()
                    .id("grpc-method")
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(sp(1.))
                    .px(sp(1.))
                    .h(sp(7.))
                    .rounded(px(1.4))
                    .cursor_pointer()
                    .text_size(rem(1.0))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(if sel.is_some() { p.method_color("GRPC") } else { p.muted })
                    .hover(move |s| s.bg(p.hl_xs))
                    .child(sel.unwrap_or_else(|| "Select method".to_string()))
                    .child(icon(Ic::CaretDown, fs_xs()))
                    .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                        let cur = this.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default();
                        let items: Vec<MenuItemDef> = this
                            .grpc_methods()
                            .iter()
                            .enumerate()
                            .map(|(i, m)| {
                                MenuItemDef::new(
                                    format!("{}{}", m.label, if m.server_streaming { " ⇣" } else { "" }),
                                    MenuAction::GrpcSelect(i),
                                )
                                .checked(m.path == cur)
                            })
                            .collect();
                        if items.is_empty() {
                            this.req_tab = ReqTab::Proto;
                            cx.notify();
                        } else {
                            this.open_menu(
                                point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                items,
                                240.0,
                                cx,
                            );
                        }
                    }))
                    .into_any_element()
            }
        };
        let ws_live = self.ws_live(&id);
        let ws_connecting = ws_live && !self.ws_open(&id);
        let grpc_busy = self.grpc_busy.contains(&id);
        let send_el: AnyElement = match proto {
            ReqProto::Http => h_flex()
                .self_stretch()
                .flex_none()
                .child(if sending {
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.danger)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .child("Cancel")
                        .on_click(cx.listener(|this, _, _w, cx| this.cancel_send(cx)))
                        .into_any_element()
                } else {
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent.opacity(0.9)))
                        .child("Send")
                        .on_click(cx.listener(|this, _, w, cx| this.send(w, cx)))
                        .into_any_element()
                })
                .child(
                    div()
                        .id("send-menu")
                        .flex()
                        .items_center()
                        .px(sp(1.))
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .hover(move |s| s.bg(p.accent.opacity(0.9)))
                        .child(icon(Ic::CaretDown, fs_sm()))
                        .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                            let mut items = vec![
                                MenuItemDef::new("Send Now", MenuAction::SendNow),
                                MenuItemDef::new("Send After Delay…", MenuAction::SendDelay),
                            ];
                            if this.repeat_secs.is_some() {
                                items.push(MenuItemDef::new("Stop Repeating", MenuAction::StopRepeat).danger());
                            } else {
                                items.push(MenuItemDef::new("Repeat on Interval…", MenuAction::SendRepeat));
                            }
                            items.push(MenuItemDef::new("Generate Client Code", MenuAction::GenerateCode).sep());
                            items.push(MenuItemDef::new("Copy as cURL", MenuAction::CopyCurl));
                            this.open_menu(
                                point(ev.position().x - px(160.), ev.position().y + px(14.)),
                                items,
                                220.0,
                                cx,
                            );
                        })),
                )
                .into_any_element(),
            ReqProto::Ws => h_flex()
                .self_stretch()
                .flex_none()
                .child(
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(if ws_live { p.danger } else { p.accent })
                        .text_color(p.accent_text)
                        .cursor_pointer()
                        .child(if ws_connecting {
                            "Cancel"
                        } else if ws_live {
                            "Disconnect"
                        } else {
                            "Connect"
                        })
                        .on_click(cx.listener(|this, _, w, cx| this.ws_toggle(w, cx))),
                )
                .into_any_element(),
            ReqProto::Grpc => h_flex()
                .self_stretch()
                .flex_none()
                .child(
                    div()
                        .id("send")
                        .flex()
                        .items_center()
                        .px(pad_md())
                        .bg(p.accent)
                        .text_color(p.accent_text)
                        .when(grpc_busy, |d| d.opacity(0.6))
                        .cursor_pointer()
                        .child(if grpc_busy { "Calling…" } else { "Send" })
                        .on_click(cx.listener(|this, _, w, cx| this.grpc_send(w, cx))),
                )
                .into_any_element(),
        };

        // RequestUrlBar inside PaneHeader
        let url_bar = h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .gap(sp(2.))
            .pl(pad_sm())
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(method_el)
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .capture_key_down(cx.listener(|this, ev: &KeyDownEvent, w, cx| {
                        let Some(ac) = this.ac.clone() else { return };
                        let n = ac.items.len();
                        match ev.keystroke.key.as_str() {
                            "down" => {
                                this.ac = Some(Autocomplete {
                                    sel: (ac.sel + 1) % n,
                                    ..ac
                                })
                            }
                            "up" => {
                                this.ac = Some(Autocomplete {
                                    sel: (ac.sel + n - 1) % n,
                                    ..ac
                                })
                            }
                            "enter" | "tab" => this.accept_autocomplete(ac.sel, w, cx),
                            "escape" => this.ac = None,
                            _ => return,
                        }
                        cx.stop_propagation();
                        cx.notify();
                    }))
                    .child(Input::new(&self.url).appearance(false).token(move |ctx, _w, _cx| {
                        let t = gpui_component::input::InputToken::new(ctx);
                        if ctx.token().id().as_ref() == "missing" {
                            t.bg(danger_bg).text_color(danger_fg).border_color(danger_fg)
                        } else {
                            t.bg(pill_bg).text_color(pill_fg)
                        }
                    })),
            )
            .child(send_el);

        let t =
            |id: &'static str, label: &str, count: Option<usize>, dot: bool, tab: ReqTab, cx: &mut Context<Self>| {
                let mut d = tab_label(id, label.to_string(), count, self.req_tab == tab, &p).on_click(cx.listener(
                    move |this, _, _w, cx| {
                        this.req_tab = tab;
                        cx.notify();
                    },
                ));
                if dot {
                    d = d.child(tab_dot(&p));
                }
                d
            };
        let tabs = h_flex()
            .h(lh_sm())
            .flex_none()
            .w_full()
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-params", "Params", Some(nparams), false, ReqTab::Query, cx))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-body", "Body", None, body_set, ReqTab::Body, cx))
            })
            .when(proto != ReqProto::Http, |d| {
                d.child(t(
                    "t-body",
                    "Message",
                    None,
                    !req.body_text.is_empty(),
                    ReqTab::Body,
                    cx,
                ))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-auth", "Auth", None, auth_set, ReqTab::Auth, cx))
            })
            .child(t(
                "t-headers",
                if proto == ReqProto::Grpc { "Metadata" } else { "Headers" },
                Some(nheaders),
                false,
                ReqTab::Headers,
                cx,
            ))
            .when(proto == ReqProto::Grpc, |d| {
                d.child(t(
                    "t-proto",
                    "Proto",
                    None,
                    !req.grpc_proto.is_empty(),
                    ReqTab::Proto,
                    cx,
                ))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t(
                    "t-scripts",
                    "Scripts",
                    None,
                    !(req.pre_script.is_empty() && req.post_script.is_empty()),
                    ReqTab::Scripts,
                    cx,
                ))
            })
            .child(t("t-docs", "Docs", None, docs_set, ReqTab::Docs, cx));

        let content: AnyElement = match self.req_tab {
            ReqTab::Body if proto != ReqProto::Http => {
                let note = if proto == ReqProto::Ws {
                    "Type a message and press Send (or ⌘↵) while connected."
                } else {
                    "Request message as JSON · variables like {{ _.x }} are expanded."
                };
                v_flex()
                    .size_full()
                    .child(div().flex_1().min_h_0().child(Editor::new(&self.body).h(relative(1.))))
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .items_center()
                            .justify_between()
                            .px(sp(2.))
                            .border_t_1()
                            .border_color(p.hl_md)
                            .child(div().text_size(fs_xs()).text_color(p.muted).child(note))
                            .when(proto == ReqProto::Ws, |d| {
                                d.child(
                                    div()
                                        .id("ws-send")
                                        .flex()
                                        .items_center()
                                        .h_full()
                                        .px(sp(4.))
                                        .text_size(fs_xs())
                                        .cursor_pointer()
                                        .bg(if ws_live && !ws_connecting { p.accent } else { p.hl_sm })
                                        .text_color(if ws_live && !ws_connecting {
                                            p.accent_text
                                        } else {
                                            p.muted
                                        })
                                        .child("Send message")
                                        .on_click(cx.listener(|this, _, _w, cx| this.ws_send(cx))),
                                )
                            }),
                    )
                    .into_any_element()
            }
            ReqTab::Proto => {
                let methods = self.grpc_methods();
                let note = self.grpc_note();
                let cur = req.grpc_method.clone();
                let mut chips = h_flex().gap_1().flex_wrap().px(pad_md()).py(sp(2.));
                for (i, m) in methods.iter().enumerate() {
                    let sel = m.path == cur;
                    chips = chips.child(
                        div()
                            .id(("gm", i))
                            .px(sp(2.))
                            .h(lh_xxs())
                            .flex()
                            .items_center()
                            .rounded(px(3.))
                            .cursor_pointer()
                            .text_size(fs_sm())
                            .text_color(if sel { p.accent_text } else { p.text })
                            .bg(if sel { p.accent } else { p.hl_xs })
                            .hover(|s| s.bg(if sel { p.accent } else { p.hl_sm }))
                            .child(format!(
                                "{}{}{}",
                                m.label,
                                if m.client_streaming { " ⇡" } else { "" },
                                if m.server_streaming { " ⇣" } else { "" }
                            ))
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.run_action(MenuAction::GrpcSelect(i), w, cx)),
                            ),
                    );
                }
                v_flex()
                    .id("grpc-proto")
                    .size_full()
                    .overflow_y_scroll()
                    .child(
                        div()
                            .px(pad_md())
                            .pt(pad_md())
                            .text_size(fs_xs())
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.muted)
                            .child("PROTO FILE"),
                    )
                    .child(
                        h_flex()
                            .gap(sp(2.))
                            .p(pad_md())
                            .child(div().flex_1().child(Input::new(&self.grpc_input)))
                            .child(
                                outline_button("grpc-pick", "Choose…", &p).on_click(
                                    cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcPick, w, cx)),
                                ),
                            )
                            .child(
                                outline_button("grpc-load", "Reload", &p).on_click(
                                    cx.listener(|this, _, w, cx| this.run_action(MenuAction::GrpcLoad, w, cx)),
                                ),
                            ),
                    )
                    .when_some(note, |d, (msg, bad)| {
                        d.child(
                            div()
                                .px(pad_md())
                                .text_size(fs_sm())
                                .text_color(if bad { p.danger } else { p.muted })
                                .child(msg),
                        )
                    })
                    .child(
                        div()
                            .px(pad_md())
                            .pt(pad_md())
                            .text_size(fs_xs())
                            .font_weight(FontWeight::BOLD)
                            .text_color(p.muted)
                            .child("METHODS  (⇡ client-streaming, unsupported · ⇣ server-streaming)"),
                    )
                    .child(chips)
                    .into_any_element()
            }
            ReqTab::Body => self.render_body_tab(&req, window, cx).into_any_element(),
            ReqTab::Auth => self.render_auth_tab(&req, cx).into_any_element(),
            ReqTab::Query => {
                let env = self.env_value();
                let preview = crate::http::build_url(&req, &env);
                let has_query = req.url.contains('?');
                let bulk = self.bulk;
                let heading = |label: &str| {
                    div()
                        .text_size(fs_xs())
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.muted)
                        .child(label.to_uppercase())
                };
                let path_names: Vec<(String, Entity<gpui_component::input::InputState>)> = self.path_rows.clone();
                v_flex()
                    .size_full()
                    .child(
                        div().flex_none().p(pad_md()).child(
                            v_flex()
                                .max_h(rem(10.))
                                .px(sp(2.))
                                .py(sp(1.))
                                .border_1()
                                .border_color(p.hl_sm)
                                .bg(p.hl_xs)
                                .text_size(fs_xs())
                                .child(div().text_size(fs_xs()).text_color(p.muted).child("URL PREVIEW"))
                                .child(
                                    div()
                                        .overflow_hidden()
                                        .font_family(MONO)
                                        .text_size(fs_xs())
                                        .child(preview),
                                ),
                        ),
                    )
                    .child(
                        h_flex()
                            .flex_none()
                            .h(rem(1.2) + sp(8.))
                            .px(pad_md())
                            .items_center()
                            .justify_between()
                            .child(heading("Query parameters"))
                            .child(
                                h_flex()
                                    .gap(sp(2.))
                                    .items_center()
                                    .child({
                                        let b = header_button("import-url", "Import from URL", &p)
                                            .min_w(rem(14.))
                                            .justify_start();
                                        if has_query {
                                            b.on_click(cx.listener(|this, _, w, cx| this.import_query_from_url(w, cx)))
                                        } else {
                                            b.opacity(0.5).cursor_default()
                                        }
                                    })
                                    .child(
                                        header_button_i(
                                            "bulk-toggle",
                                            if bulk { Ic::ToggleOn } else { Ic::ToggleOff },
                                            if bulk { "Regular Edit" } else { "Bulk Edit" },
                                            &p,
                                        )
                                        .min_w(rem(14.))
                                        .justify_start()
                                        .on_click(
                                            cx.listener(|this, _, w, cx| this.toggle_bulk(KvKind::Params, w, cx)),
                                        ),
                                    ),
                            ),
                    )
                    .child(div().flex_1().min_h_0().child(if bulk {
                        self.render_bulk(cx).into_any_element()
                    } else {
                        self.render_kv(KvKind::Params, cx).into_any_element()
                    }))
                    .child(div().flex_none().h(px(1.)).w_full().bg(p.hl_md))
                    .child(
                        v_flex()
                            .flex_none()
                            .max_h(relative(0.4))
                            .child(div().p(pad_md()).child(heading("Path parameters")))
                            .child(if path_names.is_empty() {
                                h_flex()
                                    .mx(pad_md())
                                    .mb(pad_md())
                                    .gap(sp(2.))
                                    .items_center()
                                    .p(sp(2.))
                                    .rounded(px(1.4))
                                    .border_1()
                                    .border_color(p.hl_md)
                                    .text_size(fs_sm())
                                    .text_color(p.muted)
                                    .child(icon(Ic::Info, fs_sm()))
                                    .child(div().child(
                                        "Path parameters are url path segments that start with a colon ':' e.g. ':id'",
                                    ))
                                    .into_any_element()
                            } else {
                                div()
                                    .id("path-params")
                                    .overflow_y_scroll()
                                    .px(pad_md())
                                    .pb(pad_md())
                                    .child(v_flex().children(path_names.into_iter().enumerate().map(
                                        |(i, (name, input))| {
                                            h_flex()
                                                .id(("pp", i))
                                                .items_center()
                                                .gap(rem(1.9))
                                                .border_b_1()
                                                .border_color(p.hl_md)
                                                .child(
                                                    div()
                                                        .w(relative(0.5))
                                                        .p(sp(2.))
                                                        .flex()
                                                        .justify_end()
                                                        .overflow_hidden()
                                                        .text_ellipsis()
                                                        .child(name),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .px(sp(2.))
                                                        .child(Input::new(&input).appearance(false)),
                                                )
                                        },
                                    )))
                                    .into_any_element()
                            }),
                    )
                    .into_any_element()
            }
            ReqTab::Headers => {
                let bulk = self.bulk;
                v_flex()
                    .size_full()
                    .child(div().flex_1().min_h_0().child(if bulk {
                        self.render_bulk(cx).into_any_element()
                    } else {
                        self.render_kv(KvKind::Headers, cx).into_any_element()
                    }))
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .border_t_1()
                            .border_color(p.hl_md)
                            .child(
                                div()
                                    .id("bulk-headers")
                                    .flex()
                                    .items_center()
                                    .h_full()
                                    .px(sp(4.))
                                    .text_size(fs_xs())
                                    .cursor_pointer()
                                    .hover(move |s| s.bg(p.hl_xs))
                                    .child(if bulk { "Regular Edit" } else { "Bulk Edit" })
                                    .on_click(cx.listener(|this, _, w, cx| this.toggle_bulk(KvKind::Headers, w, cx))),
                            ),
                    )
                    .into_any_element()
            }
            ReqTab::Scripts => {
                let post = self.script_post;
                let sub = |id: &'static str, label: &str, active: bool, to_post: bool, cx: &mut Context<Self>| {
                    tab_label(id, label.to_string(), None, active, &p).on_click(cx.listener(move |this, _, _w, cx| {
                        this.script_post = to_post;
                        cx.notify();
                    }))
                };
                v_flex()
                    .size_full()
                    .child(h_flex().h(lh_sm()).flex_none().px(sp(2.)).items_center().border_b_1().border_color(p.hl_md).child(sub("sc-pre", "Pre-request", !post, false, cx)).child(sub("sc-post", "After-response", post, true, cx)))
                    .child(div().flex_1().min_h_0().child(Editor::new(if post { &self.post_script } else { &self.pre_script }).h(relative(1.))))
                    .child(
                        div().flex_none().px(pad_md()).py(sp(1.)).border_t_1().border_color(p.hl_md).text_size(fs_xs()).text_color(p.muted).child(if post {
                            "insomnia.response · insomnia.test(name, fn) · insomnia.expect(v) · insomnia.environment.set(k, v) · console.log"
                        } else {
                            "insomnia.request.url / .method / .headers.add({key, value}) / .body.raw · insomnia.environment.get(k) · console.log"
                        }),
                    )
                    .into_any_element()
            }
            ReqTab::Docs => div()
                .size_full()
                .child(Editor::new(&self.docs).h(relative(1.)))
                .into_any_element(),
        };

        let url_focused = self.url.read(cx).focus_handle(cx).is_focused(window);
        let popup = self.ac.clone().filter(|_| url_focused).map(|ac| {
            let mut list = v_flex().py(sp(1.));
            for (i, name) in ac.items.iter().enumerate() {
                let sel = i == ac.sel;
                list = list.child(
                    div()
                        .id(("ac", i))
                        .px(sp(3.))
                        .py(sp(1.))
                        .font_family(MONO)
                        .text_size(fs_sm())
                        .cursor_pointer()
                        .bg(if sel { p.accent } else { p.bg })
                        .text_color(if sel { p.accent_text } else { p.text })
                        .hover(move |s| s.bg(p.hl_sm))
                        .child(name.clone())
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(move |this, _, w, cx| {
                                this.accept_autocomplete(i, w, cx);
                                cx.stop_propagation();
                            }),
                        ),
                );
            }
            deferred(
                div()
                    .absolute()
                    .top(lh_sm() + px(2.))
                    .left(px(72.))
                    .min_w(px(260.))
                    .border_1()
                    .border_color(p.hl_md)
                    .bg(p.bg)
                    .rounded(px(3.))
                    .shadow_md()
                    .child(list),
            )
            .with_priority(10)
        });
        v_flex()
            .relative()
            .size_full()
            .bg(p.panel)
            .child(url_bar)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(content))
            .children(popup)
            .into_any_element()
    }

    fn render_body_tab(
        &mut self,
        req: &RequestData,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let kind = req.body_kind;
        let bar = h_flex()
            .h(lh_sm())
            .flex_none()
            .px(sp(2.))
            .gap(sp(2.))
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .child(
                header_button("body-kind", kind.label(), &p)
                    .child(icon(Ic::CaretDown, fs_xs()))
                    .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                        let cur = this.active_req().map(|r| r.body_kind).unwrap_or_default();
                        let items = BodyKind::ALL
                            .iter()
                            .map(|k| {
                                let mut m = MenuItemDef::new(k.label(), MenuAction::SetBody(*k)).checked(*k == cur);
                                if matches!(*k, BodyKind::FormUrlEncoded | BodyKind::Graphql | BodyKind::None) {
                                    m = m.sep();
                                }
                                if *k == BodyKind::None {
                                    m.separator_before = false;
                                }
                                m
                            })
                            .collect();
                        this.open_menu(
                            point(ev.position().x - px(20.), ev.position().y + px(14.)),
                            items,
                            200.0,
                            cx,
                        );
                    })),
            );

        let beautify = h_flex()
            .h(lh_sm())
            .flex_none()
            .border_t_1()
            .border_color(p.hl_md)
            .child(
                div()
                    .id("beautify")
                    .flex()
                    .items_center()
                    .h_full()
                    .px(sp(4.))
                    .text_size(fs_xs())
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hl_xs))
                    .child("Beautify JSON")
                    .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::PrettifyBody, w, cx))),
            );

        let body: AnyElement = match kind {
            BodyKind::None => v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(sp(1.))
                .text_color(p.muted)
                .child(div().child("No body"))
                .child(
                    div()
                        .text_size(fs_xs())
                        .child("Select a body type from the dropdown above"),
                )
                .into_any_element(),
            BodyKind::FormUrlEncoded | BodyKind::Multipart => self.render_kv(KvKind::Form, cx).into_any_element(),
            BodyKind::Graphql => v_flex()
                .size_full()
                .child(div().flex_1().min_h_0().child(Editor::new(&self.body).h(relative(1.))))
                .child(
                    div()
                        .px(pad_sm())
                        .py(sp(1.))
                        .text_size(fs_xs())
                        .font_weight(FontWeight::BOLD)
                        .text_color(p.muted)
                        .border_t_1()
                        .border_color(p.hl_md)
                        .child("VARIABLES"),
                )
                .child(div().h(px(140.)).child(Editor::new(&self.gql_vars).h(relative(1.))))
                .into_any_element(),
            _ => div()
                .size_full()
                .child(Editor::new(&self.body).h(relative(1.)))
                .into_any_element(),
        };
        v_flex()
            .size_full()
            .child(bar)
            .child(div().flex_1().min_h_0().child(body))
            .when(kind == BodyKind::Json, |d| d.child(beautify))
    }

    fn render_auth_tab(&mut self, req: &RequestData, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let kind = req.auth.kind;
        let field = |label: &str, input: &Entity<gpui_component::input::InputState>| {
            v_flex()
                .gap(sp(1.))
                .child(div().text_size(fs_xs()).text_color(p.muted).child(label.to_string()))
                .child(Input::new(input))
        };
        let enabled = !req.auth.disabled;
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .h(lh_sm())
                    .flex_none()
                    .px(sp(2.))
                    .gap(sp(2.))
                    .items_center()
                    .border_b_1()
                    .border_color(p.hl_md)
                    .child(
                        header_button("auth-kind", kind.label(), &p)
                            .child(icon(Ic::CaretDown, fs_xs()))
                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                let cur = this.active_req().map(|r| r.auth.kind).unwrap_or_default();
                                let items = AuthKind::ALL
                                    .iter()
                                    .map(|k| MenuItemDef::new(k.label(), MenuAction::SetAuth(*k)).checked(*k == cur))
                                    .collect();
                                this.open_menu(
                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                    items,
                                    210.0,
                                    cx,
                                );
                            })),
                    )
                    .when(kind != AuthKind::None, |d| {
                        d.child(
                            h_flex()
                                .id("auth-enabled")
                                .gap(sp(2.))
                                .items_center()
                                .cursor_pointer()
                                .child(checkbox("auth-cb", enabled, &p))
                                .child(div().text_size(fs_sm()).child("Enabled"))
                                .on_click(cx.listener(|this, _, _w, cx| {
                                    this.mutate_req(cx, |r| r.auth.disabled = !r.auth.disabled)
                                })),
                        )
                    }),
            )
            .child(
                v_flex()
                    .id("auth-body")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(pad_md())
                    .gap(pad_md())
                    .max_w(rem(50.))
                    .map(|d| match kind {
                        AuthKind::None => d.child(
                            div()
                                .text_color(p.muted)
                                .child("No authentication will be sent with this request."),
                        ),
                        AuthKind::Basic | AuthKind::Digest => d
                            .child(field("Username", &self.auth_a))
                            .child(field("Password", &self.auth_b)),
                        AuthKind::OAuth2 => {
                            let grant = if req.auth.g.is_empty() {
                                "client_credentials".to_string()
                            } else {
                                req.auth.g.clone()
                            };
                            let label = match grant.as_str() {
                                "password" => "Resource Owner Password Credentials",
                                "authorization_code" => "Authorization Code",
                                _ => "Client Credentials",
                            };
                            let d = d.child(
                                v_flex()
                                    .gap(sp(1.))
                                    .child(div().text_size(fs_xs()).text_color(p.muted).child("Grant type"))
                                    .child(
                                        header_button("oauth-grant", label, &p)
                                            .child(icon(Ic::CaretDown, fs_xs()))
                                            .border_1()
                                            .border_color(p.hl_md)
                                            .w(rem(24.))
                                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                                let cur =
                                                    this.active_req().map(|r| r.auth.g.clone()).unwrap_or_default();
                                                let items = vec![
                                                    MenuItemDef::new(
                                                        "Client Credentials",
                                                        MenuAction::SetOAuthGrant("client_credentials".into()),
                                                    )
                                                    .checked(cur.is_empty() || cur == "client_credentials"),
                                                    MenuItemDef::new(
                                                        "Authorization Code",
                                                        MenuAction::SetOAuthGrant("authorization_code".into()),
                                                    )
                                                    .checked(cur == "authorization_code"),
                                                    MenuItemDef::new(
                                                        "Resource Owner Password Credentials",
                                                        MenuAction::SetOAuthGrant("password".into()),
                                                    )
                                                    .checked(cur == "password"),
                                                ];
                                                this.open_menu(
                                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                                    items,
                                                    260.0,
                                                    cx,
                                                );
                                            })),
                                    ),
                            );
                            let d = d
                                .child(field("Access Token URL", &self.auth_a))
                                .child(field("Client ID", &self.auth_b))
                                .child(field("Client Secret", &self.auth_c));
                            let d = match grant.as_str() {
                                "password" => d
                                    .child(field("Username", &self.auth_e))
                                    .child(field("Password", &self.auth_f)),
                                "authorization_code" => d.child(field("Authorization URL", &self.auth_e)).child(field(
                                    "Redirect URL (loopback, e.g. http://127.0.0.1:8085/callback)",
                                    &self.auth_f,
                                )),
                                _ => d,
                            };
                            d.child(field("Scope", &self.auth_d))
                        }
                        AuthKind::Bearer => d
                            .child(field("Token", &self.auth_b))
                            .child(field("Prefix", &self.auth_c)),
                        AuthKind::ApiKey => d
                            .child(field("Key", &self.auth_a))
                            .child(field("Value", &self.auth_b))
                            .child(
                                v_flex()
                                    .gap(sp(1.))
                                    .child(div().text_size(fs_xs()).text_color(p.muted).child("Add to"))
                                    .child(
                                        header_button(
                                            "apikey-in",
                                            if req.auth.c == "query" {
                                                "Query Params"
                                            } else {
                                                "Header"
                                            },
                                            &p,
                                        )
                                        .child(icon(Ic::CaretDown, fs_xs()))
                                        .border_1()
                                        .border_color(p.hl_md)
                                        .w(rem(14.))
                                        .on_click(cx.listener(
                                            |this, ev: &ClickEvent, _w, cx| {
                                                let items = vec![
                                                    MenuItemDef::new(
                                                        "Header",
                                                        MenuAction::SetApiKeyIn("header".into()),
                                                    ),
                                                    MenuItemDef::new(
                                                        "Query Params",
                                                        MenuAction::SetApiKeyIn("query".into()),
                                                    ),
                                                ];
                                                this.open_menu(
                                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                                    items,
                                                    150.0,
                                                    cx,
                                                );
                                            },
                                        )),
                                    ),
                            ),
                    }),
            )
    }

    fn render_bulk(&mut self, _cx: &mut Context<Self>) -> impl IntoElement + use<> {
        div().size_full().child(Editor::new(&self.bulk_editor).h(relative(1.)))
    }

    /// Key/value table (`key-value-editor.tsx`): toolbar, rows, trailing blank row.
    fn render_kv(&mut self, kind: KvKind, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let k = match kind {
            KvKind::Params => 0usize,
            KvKind::Headers => 1,
            KvKind::Form => 2,
        };
        let show_desc = self.show_desc;
        let nrows = self.rows(kind).len();

        let tool = |id: ElementId, label: &str, ic: Ic| {
            div()
                .id(id)
                .flex()
                .items_center()
                .justify_center()
                .gap(sp(2.))
                .h_full()
                .px(sp(4.))
                .py(sp(1.))
                .text_size(fs_xs())
                .text_color(p.text)
                .cursor_pointer()
                .hover(move |s| s.bg(p.hl_xs))
                .child(icon(ic, fs_xs()))
                .child(label.to_string())
        };
        let toolbar = h_flex()
            .h(lh_sm())
            .flex_none()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                tool(("kv-add", k).into(), "Add", Ic::Plus)
                    .on_click(cx.listener(move |this, _, w, cx| this.add_row(kind, w, cx))),
            )
            .child({
                let t = tool(("kv-delall", k).into(), "Delete all", Ic::Trash);
                if nrows == 0 {
                    t.opacity(0.5).cursor_default()
                } else {
                    t.on_click(cx.listener(move |this, _, w, cx| this.delete_all_rows(kind, w, cx)))
                }
            })
            .child({
                let t = tool(
                    ("kv-desc", k).into(),
                    "Description",
                    if show_desc { Ic::ToggleOn } else { Ic::ToggleOff },
                );
                t.on_click(cx.listener(|this, _, _w, cx| {
                    this.show_desc = !this.show_desc;
                    cx.notify();
                }))
            });

        let square = |id: ElementId, ic: Ic, visible: bool| {
            let d = div()
                .id(id)
                .flex()
                .flex_none()
                .items_center()
                .justify_center()
                .size(sp(7.))
                .rounded(px(1.4))
                .text_size(fs_sm())
                .text_color(p.text)
                .cursor_pointer()
                .hover(move |s| s.bg(p.hl_xs))
                .child(icon(ic, fs_sm()));
            if visible { d } else { d.invisible() }
        };

        let row_shell = |blank: bool| {
            h_flex()
                .h(lh_sm())
                .flex_none()
                .items_center()
                .gap(sp(2.))
                .px(sp(2.))
                .bg(p.bg)
                .when(blank, |d| d)
        };

        let mut rows: Vec<AnyElement> = vec![];
        for (i, r) in self.rows(kind).iter().enumerate() {
            let enabled = r.enabled;
            rows.push(
                row_shell(false)
                    .id(("kv-row", k * 1000 + i))
                    .opacity(if enabled { 1.0 } else { 0.4 })
                    .child(
                        div()
                            .flex()
                            .w(sp(5.))
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .p(sp(2.))
                            .text_color(p.muted)
                            .child(icon(Ic::GripVertical, px(5.5))),
                    )
                    .child(div().flex_1().min_w_0().child(Input::new(&r.name).appearance(false)))
                    .child(div().flex_1().min_w_0().child(Input::new(&r.value).appearance(false)))
                    .when(show_desc, |d| {
                        d.child(div().flex_1().min_w_0().child(Input::new(&r.desc).appearance(false)))
                    })
                    .child(
                        h_flex()
                            .gap(sp(1.))
                            .items_center()
                            .child(
                                square(
                                    ("kv-cb", k * 1000 + i).into(),
                                    if enabled { Ic::SquareCheck } else { Ic::Square },
                                    true,
                                )
                                .on_click(cx.listener(move |this, _, _w, cx| this.toggle_row(kind, i, cx))),
                            )
                            .child(
                                square(("kv-del", k * 1000 + i).into(), Ic::Trash, true)
                                    .on_click(cx.listener(move |this, _, w, cx| this.remove_row(kind, i, w, cx))),
                            ),
                    )
                    .into_any_element(),
            );
        }
        // trailing blank row
        let blank = &self.blanks[k];
        rows.push(
            row_shell(true)
                .id(("kv-blank", k))
                .child(
                    div()
                        .flex()
                        .w(sp(5.))
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .p(sp(2.))
                        .invisible()
                        .child(icon(Ic::GripVertical, px(5.5))),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&blank.name).appearance(false)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&blank.value).appearance(false)),
                )
                .when(show_desc, |d| d.child(div().flex_1().min_w_0().child(div().h(px(1.)))))
                .child(
                    h_flex()
                        .gap(sp(1.))
                        .child(square(("kv-bcb", k).into(), Ic::SquareCheck, false))
                        .child(square(("kv-bdel", k).into(), Ic::Trash, false)),
                )
                .into_any_element(),
        );

        v_flex().size_full().child(toolbar).child(
            div()
                .id(("kv-scroll", k))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll()
                .pt(sp(1.))
                .children(rows),
        )
    }

    // ===================================================================
    // Response pane
    // ===================================================================

    fn render_ws_log(&mut self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let id = self.active_id().unwrap_or_default();
        let live = self.ws_live(&id);
        let open = self.ws_open(&id);
        let (label, color) = if open {
            ("Connected", p.success)
        } else if live {
            ("Connecting…", p.warning)
        } else if self.ws_conns.contains_key(&id) {
            ("Disconnected", p.muted)
        } else {
            ("Not connected", p.muted)
        };
        let mut rows: Vec<AnyElement> = vec![];
        let mut count = 0;
        if let Some(c) = self.ws_conns.get(&id) {
            for (i, (d, m)) in c
                .log
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .iter()
                .enumerate()
            {
                let (glyph, col) = match d {
                    crate::ws::Dir::In => ("↓", p.accent),
                    crate::ws::Dir::Out => ("↑", p.success),
                    crate::ws::Dir::Info => ("•", p.muted),
                    crate::ws::Dir::Err => ("!", p.danger),
                };
                if matches!(d, crate::ws::Dir::In | crate::ws::Dir::Out) {
                    count += 1;
                }
                rows.push(
                    h_flex()
                        .id(("wsl", i))
                        .px(pad_md())
                        .py(sp(1.))
                        .gap(sp(2.))
                        .border_b_1()
                        .border_color(p.hl_sm)
                        .font_family(MONO)
                        .text_size(fs_sm())
                        .child(div().w(px(12.)).flex_none().text_color(col).child(glyph))
                        .child(div().flex_1().min_w_0().child(m.clone()))
                        .into_any_element(),
                );
            }
        }
        let header = h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .justify_between()
            .pl(pad_sm())
            .pr(sp(2.))
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                h_flex()
                    .items_center()
                    .child(tag(label.to_string(), color, &p))
                    .child(plain_tag(
                        format!("{count} message{}", if count == 1 { "" } else { "s" }),
                        &p,
                    )),
            )
            .child(
                header_button("ws-clear", "Clear", &p).on_click(cx.listener(|this, _, _w, cx| {
                    if let Some(id) = this.active_id()
                        && let Some(c) = this.ws_conns.get(&id)
                    {
                        c.log.lock().unwrap_or_else(std::sync::PoisonError::into_inner).clear();
                    }
                    cx.notify();
                })),
            );
        let body: AnyElement = if rows.is_empty() {
            v_flex()
                .size_full()
                .items_center()
                .justify_center()
                .gap(pad_md())
                .text_color(p.muted)
                .child(logo(&p))
                .child(
                    div()
                        .text_size(fs_sm())
                        .child("Connect to a WebSocket server to see messages"),
                )
                .into_any_element()
        } else {
            div()
                .id("ws-log")
                .size_full()
                .overflow_y_scroll()
                .children(rows)
                .into_any_element()
        };
        v_flex()
            .size_full()
            .bg(p.panel)
            .child(header)
            .child(div().flex_1().min_h_0().child(body))
    }

    fn render_response_pane(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let id = self.active_id();
        let sending = id.as_ref().map(|i| self.sending.contains(i)).unwrap_or(false);
        let res: Option<Response> = id.as_ref().and_then(|i| self.responses.get(i)).cloned();

        match self.active_req().map(|r| r.proto) {
            Some(ReqProto::Ws) => return self.render_ws_log(cx).into_any_element(),
            Some(ReqProto::Grpc) => {
                let busy = id.as_ref().map(|i| self.grpc_busy.contains(i)).unwrap_or(false);
                let result = id.as_ref().and_then(|i| self.grpc_results.get(i)).cloned();
                let Some((note, _, bad)) = result else {
                    return v_flex()
                        .size_full()
                        .bg(p.panel)
                        .items_center()
                        .justify_center()
                        .gap(pad_md())
                        .text_color(p.muted)
                        .child(logo(&p))
                        .child(div().text_size(fs_sm()).child("Send a request to see the response"))
                        .child(shortcut_row("Send Request", "⌘ ↵", &p))
                        .into_any_element();
                };
                let header = h_flex()
                    .h(lh_sm())
                    .flex_none()
                    .items_center()
                    .pl(pad_sm())
                    .border_b_1()
                    .border_color(p.hl_md)
                    .bg(p.bg)
                    .child(tag(
                        note,
                        if busy {
                            p.muted
                        } else if bad {
                            p.danger
                        } else {
                            p.success
                        },
                        &p,
                    ));
                return v_flex()
                    .size_full()
                    .bg(p.panel)
                    .child(header)
                    .child(
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(Editor::new(&self.resp_view).readonly(true).h(relative(1.))),
                    )
                    .into_any_element();
            }
            _ => {}
        }

        let Some(res) = res else {
            return v_flex()
                .size_full()
                .bg(p.panel)
                .items_center()
                .justify_center()
                .gap(pad_md())
                .text_color(p.muted)
                .child(logo(&p))
                .child(div().text_size(fs_sm()).child(if sending {
                    "Sending request…"
                } else {
                    "Send a request to see the response"
                }))
                .when(!sending && id.is_some(), |d| {
                    d.child(shortcut_row("Send Request", "⌘ ↵", &p))
                })
                .into_any_element();
        };

        let (status_label, color) = if res.error.is_some() && res.status == 0 {
            ("Error".to_string(), p.danger)
        } else {
            (
                format!("{} {}", res.status, res.status_text).trim().to_string(),
                p.status_color(res.status),
            )
        };

        let header = h_flex()
            .h(lh_sm())
            .flex_none()
            .items_center()
            .justify_between()
            .pl(pad_sm())
            .pr(sp(2.))
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(
                h_flex()
                    .items_center()
                    .child(tag(status_label, color, &p))
                    .child(plain_tag(format_time(res.elapsed_ms), &p))
                    .child(plain_tag(format_size(res.size), &p))
                    .when(sending, |d| {
                        d.child(div().text_size(fs_xs()).text_color(p.muted).child("sending…"))
                    }),
            )
            .child(
                header_button("resp-history", time_ago(res.at), &p)
                    .child(icon(Ic::CaretDown, fs_xs()))
                    .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                        let mut items: Vec<MenuItemDef> = vec![];
                        if let Some(id) = this.active_id() {
                            for (i, r) in this.history.get(&id).into_iter().flatten().enumerate() {
                                let status = if r.error.is_some() && r.status == 0 {
                                    "Error".to_string()
                                } else {
                                    r.status.to_string()
                                };
                                items.push(
                                    MenuItemDef::new(
                                        format!("{} · {} · {}", time_ago(r.at), status, format_time(r.elapsed_ms)),
                                        MenuAction::ShowHistory(i),
                                    )
                                    .checked(i == 0),
                                );
                            }
                        }
                        let first = items.len();
                        items.push(MenuItemDef::new("Copy response body", MenuAction::CopyResponse));
                        items.push(MenuItemDef::new("Copy request as cURL", MenuAction::CopyCurl));
                        if first > 0 {
                            items[first].separator_before = true;
                        }
                        this.open_menu(
                            point(ev.position().x - px(160.), ev.position().y + px(14.)),
                            items,
                            260.0,
                            cx,
                        );
                    })),
            );

        let t = |id: &'static str, label: &str, count: Option<usize>, tab: RespTab, cx: &mut Context<Self>| {
            tab_label(id, label.to_string(), count, self.resp_tab == tab, &p).on_click(cx.listener(
                move |this, _, _w, cx| {
                    this.resp_tab = tab;
                    cx.notify();
                },
            ))
        };
        let tabs = h_flex()
            .h(lh_sm())
            .flex_none()
            .w_full()
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .child(t("r-preview", "Preview", None, RespTab::Preview, cx))
            .child(t("r-headers", "Headers", Some(res.headers.len()), RespTab::Headers, cx))
            .child(t("r-cookies", "Cookies", Some(res.cookies.len()), RespTab::Cookies, cx))
            .child(t("r-timeline", "Console", None, RespTab::Timeline, cx));

        let content: AnyElement = match self.resp_tab {
            RespTab::Preview => {
                let mode = if self.resp_raw { "Raw Data" } else { "Preview" };
                v_flex()
                    .size_full()
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .w_full()
                            .items_center()
                            .px(sp(2.))
                            .border_b_1()
                            .border_color(p.hl_md)
                            .child(
                                header_button("preview-mode", format!("{mode} ▾"), &p).on_click(cx.listener(
                                    |this, ev: &ClickEvent, _w, cx| {
                                        let items = vec![
                                            MenuItemDef::new("Preview", MenuAction::SetPreview(false))
                                                .checked(!this.resp_raw),
                                            MenuItemDef::new("Raw Data", MenuAction::SetPreview(true))
                                                .checked(this.resp_raw),
                                            MenuItemDef::new("Copy Body to Clipboard", MenuAction::CopyResponse).sep(),
                                            MenuItemDef::new("Save Response to Downloads", MenuAction::SaveResponse),
                                        ];
                                        this.open_menu(
                                            point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                            items,
                                            210.0,
                                            cx,
                                        );
                                    },
                                )),
                            ),
                    )
                    .child(match (self.resp_raw, res.image_format()) {
                        (false, Some(fmt)) => div()
                            .id("resp-image")
                            .flex_1()
                            .min_h_0()
                            .overflow_scroll()
                            .p(pad_md())
                            .child(
                                img(std::sync::Arc::new(gpui::Image::from_bytes(fmt, res.body.clone()))).max_w_full(),
                            )
                            .into_any_element(),
                        _ => div()
                            .flex_1()
                            .min_h_0()
                            .child(Editor::new(&self.resp_view).readonly(true).h(relative(1.)))
                            .into_any_element(),
                    })
                    .child(
                        h_flex()
                            .h(lh_sm())
                            .flex_none()
                            .items_center()
                            .px(pad_sm())
                            .border_t_1()
                            .border_color(p.hl_md)
                            .child(div().flex_1().child(Input::new(&self.resp_filter).appearance(false)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .size(sp(5.))
                                    .rounded_full()
                                    .bg(p.hl_md)
                                    .child(icon(Ic::Info, fs_xs())),
                            ),
                    )
                    .into_any_element()
            }
            RespTab::Headers => {
                let rows: Vec<AnyElement> = res
                    .headers
                    .iter()
                    .enumerate()
                    .map(|(i, (k, v))| {
                        h_flex()
                            .id(("rh", i))
                            .px(pad_md())
                            .py(sp(1.))
                            .gap(pad_sm())
                            .border_b_1()
                            .border_color(p.hl_sm)
                            .child(
                                div()
                                    .w(rem(16.))
                                    .flex_none()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(p.muted)
                                    .child(k.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .font_family(MONO)
                                    .text_size(fs_sm())
                                    .child(v.clone()),
                            )
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id("resp-headers")
                    .size_full()
                    .overflow_y_scroll()
                    .children(rows)
                    .into_any_element()
            }
            RespTab::Cookies => {
                let rows: Vec<AnyElement> = res
                    .cookies
                    .iter()
                    .enumerate()
                    .map(|(i, c)| {
                        h_flex()
                            .id(("rc", i))
                            .px(pad_md())
                            .py(sp(1.))
                            .gap(pad_sm())
                            .border_b_1()
                            .border_color(p.hl_sm)
                            .child(
                                div()
                                    .w(rem(12.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(c.name.clone()),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .font_family(MONO)
                                    .text_size(fs_sm())
                                    .child(c.value.clone()),
                            )
                            .child(
                                div()
                                    .text_size(fs_xs())
                                    .text_color(p.muted)
                                    .child(format!("{}{}", c.domain, c.path)),
                            )
                            .into_any_element()
                    })
                    .collect();
                if rows.is_empty() {
                    v_flex()
                        .size_full()
                        .items_center()
                        .justify_center()
                        .text_color(p.muted)
                        .child("No cookies in this response")
                        .into_any_element()
                } else {
                    div()
                        .id("resp-cookies")
                        .size_full()
                        .overflow_y_scroll()
                        .children(rows)
                        .into_any_element()
                }
            }
            RespTab::Timeline => {
                let rows: Vec<AnyElement> = res
                    .timeline
                    .iter()
                    .enumerate()
                    .map(|(i, (kind, line))| {
                        let col = match kind {
                            '>' | '+' => p.success,
                            '!' => p.danger,
                            '<' => p.accent,
                            '|' => p.warning,
                            _ => p.muted,
                        };
                        h_flex()
                            .id(("tl", i))
                            .px(pad_md())
                            .gap(sp(2.))
                            .font_family(MONO)
                            .text_size(fs_sm())
                            .child(div().w(px(10.)).flex_none().text_color(col).child(kind.to_string()))
                            .child(div().flex_1().min_w_0().child(line.clone()))
                            .into_any_element()
                    })
                    .collect();
                div()
                    .id("resp-timeline")
                    .size_full()
                    .overflow_y_scroll()
                    .py(pad_sm())
                    .children(rows)
                    .into_any_element()
            }
        };

        v_flex()
            .size_full()
            .bg(p.panel)
            .child(header)
            .child(tabs)
            .child(div().flex_1().min_h_0().child(content))
            .into_any_element()
    }
}

fn shortcut_row(label: &str, keys: &str, p: &Pal) -> impl IntoElement + use<> {
    h_flex()
        .gap(rem(3.))
        .justify_between()
        .w(rem(22.))
        .child(div().child(label.to_string()))
        .child(
            div()
                .px(sp(1.5))
                .rounded(px(1.4))
                .bg(p.hl_sm)
                .text_color(p.text)
                .text_size(fs_xs())
                .child(keys.to_string()),
        )
}

pub fn ws_menu(id: &str) -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("Rename", MenuAction::WsRename(id.into())),
        MenuItemDef::new("Duplicate", MenuAction::WsDuplicate(id.into())),
        MenuItemDef::new("Export", MenuAction::WsExport(id.into())),
        MenuItemDef::new("Delete", MenuAction::WsDelete(id.into()))
            .danger()
            .sep(),
    ]
}

pub fn new_request_items(parent: Option<String>) -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("HTTP Request", MenuAction::NewRequestIn(parent.clone(), ReqProto::Http)),
        MenuItemDef::new(
            "WebSocket Request",
            MenuAction::NewRequestIn(parent.clone(), ReqProto::Ws),
        ),
        MenuItemDef::new("gRPC Request", MenuAction::NewRequestIn(parent, ReqProto::Grpc)),
    ]
}

pub fn item_menu(id: &str, folder: bool, http: bool) -> Vec<MenuItemDef> {
    let mut v = vec![];
    if folder {
        v.extend(new_request_items(Some(id.to_string())));
        v.push(MenuItemDef::new("New Folder", MenuAction::NewFolderIn(Some(id.into()))));
    }
    v.push(MenuItemDef::new("Duplicate", MenuAction::ItemDuplicate(id.into())).sep());
    if !folder && http {
        v.push(MenuItemDef::new(
            "Generate Client Code",
            MenuAction::ItemGenerateCode(id.into()),
        ));
        v.push(MenuItemDef::new("Copy as cURL", MenuAction::ItemCopyCurl(id.into())));
    }
    v.push(MenuItemDef::new("Rename", MenuAction::ItemRename(id.into())).sep());
    v.push(MenuItemDef::new("Delete", MenuAction::ItemDelete(id.into())).danger());
    v
}
