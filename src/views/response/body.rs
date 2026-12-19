//! Response body tabs: the preview editor and the header, cookie and console lists.
use super::*;

impl Insomnia {
    /// Preview tab: image or highlighted body, with the mode menu and body filter.
    pub(super) fn preview_view(&mut self, p: Pal, res: &Response, cx: &mut Context<Self>) -> AnyElement {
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
                        header_button("preview-mode", format!("{mode} ▾"), &p)
                            .debug_selector(|| "preview-mode".into())
                            .on_click(cx.listener(|this, ev: &ClickEvent, _w, cx| {
                                let items = vec![
                                    MenuItemDef::new("Preview", MenuAction::SetPreview(false)).checked(!this.resp_raw),
                                    MenuItemDef::new("Raw Data", MenuAction::SetPreview(true)).checked(this.resp_raw),
                                    MenuItemDef::new("Copy Body to Clipboard", MenuAction::CopyResponse).sep(),
                                    MenuItemDef::new("Save Response to Downloads", MenuAction::SaveResponse),
                                ];
                                this.open_menu(
                                    point(ev.position().x - px(20.), ev.position().y + px(14.)),
                                    items,
                                    210.0,
                                    cx,
                                );
                            })),
                    ),
            )
            .child(match (self.resp_raw, res.image_format()) {
                (false, Some(fmt)) => div()
                    .id("resp-image")
                    .debug_selector(|| "resp-image".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .p(pad_md())
                    .child(img(std::sync::Arc::new(gpui::Image::from_bytes(fmt, res.body.clone()))).max_w_full())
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
}

/// Response headers as name/value rows.
pub(super) fn headers_view(p: Pal, res: &Response) -> AnyElement {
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

/// Cookies set by the response, or a placeholder when there are none.
pub(super) fn cookies_view(p: Pal, res: &Response) -> AnyElement {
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

/// Console tab: the request timeline, one line per event, coloured by kind.
pub(super) fn timeline_view(p: Pal, res: &Response) -> AnyElement {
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
