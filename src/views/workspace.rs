//! Workspace layout and the request tree sidebar.
use super::*;

impl Insomnia {
    #[allow(
        clippy::expect_used,
        reason = "the caller renders this view only when a workspace is selected"
    )]
    pub(super) fn render_workspace(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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

    pub(super) fn render_sidebar(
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
}
