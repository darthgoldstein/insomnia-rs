//! Dashboard: the workspace list shown when no workspace is open.
use super::*;

impl Insomnia {
    pub(super) fn render_dashboard(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.pal;
        let filter = self.dash_filter.read(cx).value().to_lowercase();
        let mut list: Vec<&Workspace> = self
            .data
            .workspaces
            .iter()
            .filter(|w| filter.is_empty() || w.name.to_lowercase().contains(&filter))
            .collect();
        list.sort_by_key(|w| std::cmp::Reverse(w.updated));
        let cards: Vec<AnyElement> = list
            .iter()
            .enumerate()
            .map(|(i, w)| {
                let running = self
                    .mock
                    .as_ref()
                    .filter(|_| self.mock_ws.as_deref() == Some(w.id.as_str()))
                    .map(|m| m.port);
                Self::workspace_card(p, i, w, running, cx)
            })
            .collect();

        h_flex().size_full().child(project_sidebar(p)).child(
            v_flex()
                .flex_1()
                .min_w_0()
                .h_full()
                .child(self.dashboard_toolbar(p, cx))
                .child(if cards.is_empty() {
                    empty_dashboard(p).into_any_element()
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

    /// One clickable workspace card: name, what it holds (requests, or a mock server's routes and whether it is
    /// running) and last-modified time.
    fn workspace_card(p: Pal, i: usize, w: &Workspace, running: Option<u16>, cx: &mut Context<Self>) -> AnyElement {
        let id = w.id.clone();
        let id2 = w.id.clone();
        let id3 = w.id.clone();
        let nreq = w.items.iter().filter(|i| !i.is_folder()).count();
        let mock = w.is_mock();
        let nroutes = w.mock_routes.len();
        let count = if mock {
            format!("Mock server · {nroutes} route{}", if nroutes == 1 { "" } else { "s" })
        } else {
            format!("{nreq} request{}", if nreq == 1 { "" } else { "s" })
        };
        div()
            .id(("ws-card", i))
            .debug_selector(move || format!("ws-card-{i}"))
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
            .pressable(w.name.clone(), &p)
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
                                    .bg(if mock { p.info } else { p.accent })
                                    .text_color(p.accent_text)
                                    .text_size(fs_xs())
                                    .child(if mock { "⇄" } else { "◫" }),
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
                            .debug_selector(move || format!("ws-more-{i}"))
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
                    .child(div().child(count))
                    .children(running.map(|port| {
                        div()
                            .debug_selector(move || format!("ws-running-{i}"))
                            .text_color(p.success)
                            .child(format!("Running on port {port}"))
                    }))
                    .child(div().child(format!("Modified {}", time_ago(w.updated)))),
            )
            .into_any_element()
    }

    /// The title row: heading, the filter box and the Import / Create buttons.
    fn dashboard_toolbar(&mut self, p: Pal, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
                    .child("Local collections"),
            )
            .child(
                h_flex()
                    .gap(pad_sm())
                    .items_center()
                    .child(div().w(rem(22.)).child(Input::new(&self.dash_filter)))
                    .child(
                        outline_button_i("dash-import", Ic::ArrowIn, "Import", &p)
                            .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::ImportDialog, w, cx))),
                    )
                    .child(
                        primary_button_i("dash-new", Ic::Plus, "Create", &p)
                            .debug_selector(|| "dash-new".into())
                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                this.open_menu(ev.position(), create_menu(), 180.0, cx)
                            })),
                    ),
            )
    }
}

/// The project list on the left of the dashboard.
fn project_sidebar(p: Pal) -> impl IntoElement {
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
                .child(div().text_size(rem(1.0)).child("Local collections")),
        )
}

/// Shown when there are no workspaces, or none match the filter.
fn empty_dashboard(p: Pal) -> impl IntoElement {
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
}
