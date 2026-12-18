//! Settings and environment dialogs.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::{Editor, Input};
use gpui_component::{h_flex, v_flex};

impl Insomnia {
    pub(super) fn render_settings(&mut self, _w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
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

    pub(super) fn render_env_modal(&mut self, cx: &mut Context<Self>) -> AnyElement {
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
