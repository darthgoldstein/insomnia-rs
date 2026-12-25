//! Response body tabs: the preview editor and the header, cookie and console lists.
use super::*;

impl Rustomnia {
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
                                    MenuItemDef::new("Copy Response Headers", MenuAction::CopyResponseHeaders),
                                    MenuItemDef::new("Save Response to Downloads", MenuAction::SaveResponse),
                                    MenuItemDef::new("Save Response As…", MenuAction::SaveResponseAs),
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
            .child(match (self.resp_raw, res.image_kind().map(gpui_image_format)) {
                (false, None) if res.is_pdf() => self.pdf_view(p, res, cx),
                (false, Some(fmt)) => div()
                    .id("resp-image")
                    .debug_selector(|| "resp-image".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_scroll()
                    .p(pad_md())
                    .child(img(std::sync::Arc::new(Image::from_bytes(fmt, res.body_bytes().to_vec()))).max_w_full())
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

impl Rustomnia {
    /// The PDF preview: the pages once they are drawn, with the save button kept for a file the app cannot draw.
    fn pdf_view(&mut self, p: Pal, res: &Response, cx: &mut Context<Self>) -> AnyElement {
        let key = (res.at, res.size, res.url.clone());
        if self.pdf_preview.as_ref().is_none_or(|pv| pv.key != key) {
            self.pdf_preview = Some(PdfPreview {
                key: key.clone(),
                state: PdfState::Drawing,
            });
            let bytes = res.body_bytes().into_owned();
            cx.spawn(async move |this, cx| {
                let drawn = cx
                    .background_executor()
                    .spawn(async move { crate::http::render_pdf(&bytes, 2.0) })
                    .await;
                let _ = this.update(cx, |this, cx| {
                    if let Some(pv) = this.pdf_preview.as_mut().filter(|pv| pv.key == key) {
                        pv.state = match drawn {
                            Ok(doc) => PdfState::Ready {
                                pages: doc
                                    .pages
                                    .into_iter()
                                    .map(|png| std::sync::Arc::new(Image::from_bytes(ImageFormat::Png, png)))
                                    .collect(),
                                total: doc.total,
                            },
                            Err(e) => PdfState::Failed(e),
                        };
                        cx.notify();
                    }
                });
            })
            .detach();
        }
        let save = header_button("resp-pdf-save", "Save Response As…", &p)
            .debug_selector(|| "resp-pdf-save".into())
            .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::SaveResponseAs, w, cx)));
        let notice = |text: String| {
            v_flex()
                .flex_1()
                .min_h_0()
                .items_center()
                .justify_center()
                .gap(pad_md())
                .text_color(p.muted)
                .child(text)
        };
        match self.pdf_preview.as_ref().map(|pv| pv.state.clone()) {
            Some(PdfState::Ready { pages, total }) => {
                let shown = pages.len();
                div()
                    .id("resp-pdf")
                    .debug_selector(|| "resp-pdf".into())
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .p(pad_md())
                    .child(
                        v_flex()
                            .items_center()
                            .gap(pad_md())
                            .children(
                                pages
                                    .into_iter()
                                    .map(|page| img(page).max_w_full().border_1().border_color(p.hl_md)),
                            )
                            .when(total > shown, |list| {
                                list.child(
                                    div()
                                        .text_color(p.muted)
                                        .child(format!("Showing the first {shown} of {total} pages."))
                                        .child(save),
                                )
                            }),
                    )
                    .into_any_element()
            }
            Some(PdfState::Failed(e)) => notice(format!("This PDF could not be shown: {e}"))
                .debug_selector(|| "resp-pdf-failed".into())
                .child(save)
                .into_any_element(),
            _ => notice("Drawing the PDF…".into())
                .debug_selector(|| "resp-pdf-drawing".into())
                .into_any_element(),
        }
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

/// Longest run of bytes shown for one body in the console's full view; the rest is in the saved file.
const CONSOLE_BODY_SHOWN: usize = 64 * 1024;
/// Lines shown for one body in the console's full view.
const CONSOLE_BODY_LINES: usize = 200;

/// One body in the console's full view: its size, then its first lines.
fn console_body(p: Pal, title: &str, bytes: &[u8]) -> AnyElement {
    let shown = &bytes[..bytes.len().min(CONSOLE_BODY_SHOWN)];
    let text = String::from_utf8_lossy(shown).into_owned();
    let mut lines: Vec<String> = text.lines().take(CONSOLE_BODY_LINES).map(str::to_string).collect();
    if bytes.is_empty() {
        lines.push("(empty)".into());
    } else if bytes.len() > CONSOLE_BODY_SHOWN || text.lines().count() > CONSOLE_BODY_LINES {
        lines.push(format!(
            "… {} bytes in all; save the response to see the rest",
            bytes.len()
        ));
    }
    v_flex()
        .px(pad_md())
        .py(sp(2.))
        .gap(sp(1.))
        .border_t_1()
        .border_color(p.hl_sm)
        .child(
            div()
                .text_size(fs_xs())
                .text_color(p.muted)
                .child(format!("{title} · {} bytes", bytes.len())),
        )
        .children(lines.into_iter().map(|l| {
            div()
                .font_family(MONO)
                .text_size(fs_sm())
                .child(if l.is_empty() { " ".to_string() } else { l })
        }))
        .into_any_element()
}

/// Console tab: the request timeline, one line per event, coloured by kind. With `full`, the request body as
/// sent and the response body follow it.
pub(super) fn timeline_view(p: Pal, res: &Response, full: bool) -> AnyElement {
    let rows: Vec<AnyElement> = res
        .timeline
        .iter()
        .enumerate()
        .map(|(i, (kind, line))| {
            let col = match kind {
                '>' | '+' => p.success,
                '!' => p.danger,
                '<' => p.accent,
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
        .when(full, |d| {
            d.child(console_body(p, "Request body", &res.sent_body))
                .child(console_body(p, "Response body", &res.body_bytes()))
        })
        .into_any_element()
}

impl Rustomnia {
    /// Console tab: the full-bytes switch above the timeline.
    pub(super) fn console_view(&mut self, p: Pal, res: &Response, cx: &mut Context<Self>) -> AnyElement {
        let full = self.console_full;
        v_flex()
            .size_full()
            .child(
                h_flex()
                    .h(lh_sm())
                    .flex_none()
                    .items_center()
                    .px(pad_sm())
                    .border_b_1()
                    .border_color(p.hl_md)
                    .child(
                        div()
                            .id("console-full")
                            .debug_selector(|| "console-full".into())
                            .flex()
                            .items_center()
                            .h(lh_xs())
                            .px(sp(3.))
                            .text_size(fs_xs())
                            .cursor_pointer()
                            .bg(if full { p.accent } else { p.hl_sm })
                            .text_color(if full { p.accent_text } else { p.text })
                            .child("Full bytes")
                            .pressable("Full bytes", &p)
                            .on_click(cx.listener(|this, _, _w, cx| {
                                this.console_full = !this.console_full;
                                cx.notify();
                            })),
                    ),
            )
            .child(div().flex_1().min_h_0().child(timeline_view(p, res, full)))
            .into_any_element()
    }
}

/// gpui's image format for a response image kind.
fn gpui_image_format(kind: ImageKind) -> ImageFormat {
    match kind {
        ImageKind::Png => ImageFormat::Png,
        ImageKind::Jpeg => ImageFormat::Jpeg,
        ImageKind::Gif => ImageFormat::Gif,
        ImageKind::Webp => ImageFormat::Webp,
        ImageKind::Svg => ImageFormat::Svg,
        ImageKind::Bmp => ImageFormat::Bmp,
    }
}

#[cfg(test)]
mod image_format_tests {
    use super::{ImageFormat, ImageKind, gpui_image_format};

    #[test]
    fn every_image_kind_maps_to_its_gpui_format() {
        let pairs = [
            (ImageKind::Png, ImageFormat::Png),
            (ImageKind::Jpeg, ImageFormat::Jpeg),
            (ImageKind::Gif, ImageFormat::Gif),
            (ImageKind::Webp, ImageFormat::Webp),
            (ImageKind::Svg, ImageFormat::Svg),
            (ImageKind::Bmp, ImageFormat::Bmp),
        ];
        for (kind, format) in pairs {
            assert_eq!(gpui_image_format(kind), format);
        }
    }
}
