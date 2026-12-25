//! Context menus and their placement.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;

impl Rustomnia {
    pub fn render_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let p = self.pal;
        let m = self.menu.as_ref()?;
        let vp = window.viewport_size();
        let height = m.items.len() as f32 * 27.0 + 24.0;
        let x = f32::from(m.pos.x).min(f32::from(vp.width) - m.min_width - 8.0).max(4.0);
        let y = f32::from(m.pos.y).min(f32::from(vp.height) - height - 8.0).max(4.0);

        let mut items: Vec<AnyElement> = vec![];
        for (i, it) in m.items.iter().enumerate() {
            if it.separator_before && i > 0 {
                items.push(div().h(px(1.)).my(sp(1.)).bg(p.hl_md).into_any_element());
            }
            let action = it.action.clone();
            let col = if it.danger { p.danger } else { p.text };
            let danger = it.danger;
            items.push(
                div()
                    .id(("menu-item", i))
                    .debug_selector(move || format!("menu-item-{i}"))
                    .flex()
                    .items_center()
                    .gap_2()
                    .h(lh_xs())
                    .w_full()
                    .px(pad_md())
                    .whitespace_nowrap()
                    .text_size(fs_sm())
                    .text_color(col)
                    .cursor_pointer()
                    .hover(move |s| s.bg(p.hl_sm))
                    .child(
                        div()
                            .w(px(14.))
                            .text_color(if danger { p.danger } else { p.text })
                            .children(it.checked.then(|| icon(Ic::Check, fs_xs()))),
                    )
                    .child(div().flex_1().child(it.label.clone()))
                    .pressable(it.label.clone(), &p)
                    .on_click(cx.listener(move |this, _, w, cx| this.run_action(action.clone(), w, cx)))
                    .into_any_element(),
            );
        }

        Some(
            div()
                .id("menu-backdrop")
                .absolute()
                .inset_0()
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                )
                .on_mouse_down(
                    MouseButton::Right,
                    cx.listener(|this, _: &MouseDownEvent, _w, cx| {
                        this.menu = None;
                        cx.notify();
                    }),
                )
                .child(
                    div()
                        .absolute()
                        .left(px(x))
                        .top(px(y))
                        .min_w(px(m.min_width))
                        .py(sp(2.))
                        .rounded(rem(0.375))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.hl_sm)
                        .shadow_lg()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .children(items),
                )
                .into_any_element(),
        )
    }
}
