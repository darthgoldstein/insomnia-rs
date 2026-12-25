//! Request tabs and the pane header above the editor.
use super::*;

impl Rustomnia {
    pub(super) fn render_tab_strip(&mut self, ws: &Workspace, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
                    .pressable(it.name.clone(), &p)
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
                            .debug_selector(move || format!("tab-close-{i}"))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(15.))
                            .text_size(fs_xs())
                            .hover(move |s| s.bg(p.hl_md))
                            .child(icon(Ic::Close, fs_xs()))
                            .pressable("Close tab", &p)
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
                            .debug_selector(|| "tab-plus".into())
                            .mx(px(10.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(px(20.))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(icon(Ic::Plus, fs_sm()))
                            .pressable("New request", &p)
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

    pub(super) fn render_pane_header(&mut self, ws: &Workspace, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let env_label = ws
            .active_env
            .as_ref()
            .and_then(|id| ws.environments.iter().find(|e| &e.id == id))
            .map(|e| e.name.clone());
        let ncookies = ws.cookies.len();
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
                            .child(crumb("Collections".into(), false))
                            .pressable("Back to the dashboard", &p)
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
                            .debug_selector(|| "env".into())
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
                            .debug_selector(|| "git".into())
                            .on_click(cx.listener(|this, _, w, cx| this.open_git(w, cx))),
                    )
                    .child(
                        header_button_i("tools", Ic::Gear, "Tools", &p)
                            .debug_selector(|| "tools".into())
                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                let mock = if this.mock.is_some() {
                                    "Mock Server ●"
                                } else {
                                    "Mock Server"
                                };
                                let items = vec![
                                    MenuItemDef::new("Collection Runner", MenuAction::OpenRunner),
                                    MenuItemDef::new(mock, MenuAction::OpenMock),
                                    MenuItemDef::new("Certificates", MenuAction::OpenCerts),
                                ];
                                this.open_menu(
                                    point(ev.position().x - px(40.), ev.position().y + px(14.)),
                                    items,
                                    200.0,
                                    cx,
                                );
                            })),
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
                        .debug_selector(|| "cookies".into())
                        .on_click(cx.listener(|this, _, _w, cx| {
                            this.modal = Some(Modal::Cookies);
                            cx.notify();
                        })),
                    ),
            )
    }
}
