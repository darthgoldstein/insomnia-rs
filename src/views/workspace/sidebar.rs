//! Project navigation sidebar: the request tree and its filter.

use super::*;
use std::ops::Range;
use std::rc::Rc;

impl Rustomnia {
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
        let visible = Rc::new(ws.visible(&filter));
        let count = visible.len();
        let empty = count == 0;
        // Only the rows in view are built: a collection with thousands of requests would otherwise build every row
        // on every frame. The list is worked out once per frame and shared with the closure that builds the rows.
        let rows_filter = filter.clone();
        let rows = uniform_list(
            "tree-rows",
            count,
            cx.processor(move |this, range: Range<usize>, _w, cx| {
                let p = this.pal;
                let Some(ws) = this.ws() else { return vec![] };
                let active = ws.active_request.as_deref();
                range
                    .filter_map(|n| visible.get(n).map(|&(idx, depth)| (n, idx, depth)))
                    .map(|(n, idx, depth)| Self::sidebar_row(p, ws, n, idx, depth, active, &rows_filter, cx))
                    .collect()
            }),
        )
        .size_full();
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
                            .pressable("Back to the dashboard", &p)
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
                            .debug_selector(|| "sb-ws-more".into())
                            .flex()
                            .items_center()
                            .justify_center()
                            .h(sp(6.))
                            .px(sp(1.5))
                            .rounded(px(1.4))
                            .cursor_pointer()
                            .hover(move |s| s.bg(p.hl_xs))
                            .child(icon(Ic::Ellipsis, fs_sm()))
                            .pressable("Collection menu", &p)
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
                    .drag_over::<DragItem>(move |s, _, _, _| s.bg(p.hl_xxs))
                    .on_drop(cx.listener(|this, d: &DragItem, _w, cx| this.move_item_to_root(&d.id, cx)))
                    .when(!empty, |d| d.child(rows))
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
                                    d.child(
                                        primary_button("empty-new", "New Request", &p)
                                            .debug_selector(|| "empty-new".into())
                                            .on_click(cx.listener(|this, _, w, cx| {
                                                this.open_name_modal(
                                                    NameKind::NewRequest(None, ReqProto::Http),
                                                    "New Request",
                                                    w,
                                                    cx,
                                                )
                                            })),
                                    )
                                }),
                        )
                    }),
            )
    }

    // ===================================================================
    // Request pane
    // ===================================================================

    /// One row of the request tree: folder toggle, label, drag and drop, and the more menu.
    #[allow(
        clippy::too_many_arguments,
        reason = "one row needs all of these, and they come from different places"
    )]
    fn sidebar_row(
        p: Pal,
        ws: &Workspace,
        n: usize,
        idx: usize,
        depth: usize,
        active: Option<&str>,
        filter: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let it = &ws.items[idx];
        let id = it.id.clone();
        let is_active = active == Some(it.id.as_str());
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

        let expanded = it.expanded || !filter.is_empty();
        let toggle = Self::tree_toggle(p, n, id.clone(), expanded, is_folder, cx);
        let badge = it.req().map(|r| r.badge()).unwrap_or_default();
        let lead = tree_lead(p, is_folder, it.expanded, &badge);

        let row = div()
            .id(("item", n))
            .debug_selector(move || format!("sidebar-row-{n}"))
            .group(group.clone())
            .relative()
            .flex()
            .items_center()
            .gap(sp(1.))
            .w_full()
            .h(lh_xs())
            .pl(rem((depth as f32) + 3.0))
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
            .pressable(label.clone(), &p)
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
                    let mut items = item_menu(&id_menu, is_folder, is_http);
                    items.extend(this.move_menu_items(&id_menu));
                    this.open_menu(ev.position, items, 180.0, cx);
                }),
            )
            // active border (absolute left-0 w-0.5 bg-surprise)
            .child(div().absolute().top_0().left_0().h_full().w(px(2.)).bg(if is_active {
                p.accent
            } else {
                transparent_black()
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
                    .debug_selector(move || format!("item-more-{n}"))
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
                    .pressable("Item menu", &p)
                    .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
                        cx.stop_propagation();
                        let mut items = item_menu(&id_more, is_folder, is_http);
                        items.extend(this.move_menu_items(&id_more));
                        this.open_menu(ev.position(), items, 180.0, cx);
                    })),
            );
        row.into_any_element()
    }

    /// Chevron that expands or collapses a folder. Files get an empty spacer of the same width.
    fn tree_toggle(
        p: Pal,
        n: usize,
        id: String,
        expanded: bool,
        is_folder: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if !is_folder {
            return div().flex_none().size(sp(4.)).into_any_element();
        }
        let chevron = if expanded { Ic::ChevronDown } else { Ic::ChevronRight };
        div()
            .id(("toggle", n))
            .debug_selector(move || format!("toggle-{n}"))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(sp(4.))
            .text_size(fs_xs())
            .text_color(p.text.opacity(0.8))
            .hover(move |s| s.text_color(p.text))
            .child(icon(chevron, px(8.25)))
            .pressable("Expand or collapse", &p)
            .on_click(cx.listener(move |this, _, w, cx| {
                cx.stop_propagation();
                this.run_action(MenuAction::ItemToggle(id.clone()), w, cx)
            }))
            .into_any_element()
    }
}

/// The leading icon of a tree row: a folder icon, or the request's method badge.
fn tree_lead(p: Pal, is_folder: bool, folder_open: bool, badge: &str) -> AnyElement {
    if is_folder {
        div()
            .flex_none()
            .w(sp(5.))
            .text_color(p.text.opacity(0.8))
            .child(icon(if folder_open { Ic::FolderOpen } else { Ic::Folder }, px(8.25)))
            .into_any_element()
    } else {
        let (bg, fg) = p.method_pill(badge);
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
            .child(method_label(badge))
            .into_any_element()
    }
}
