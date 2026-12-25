//! Client certificate and CA settings.

use crate::app::*;
use crate::icons::*;
use crate::ui::*;
use gpui::prelude::*;
use gpui::*;
use gpui_component::input::Input;
use gpui_component::{h_flex, v_flex};

impl Rustomnia {
    pub(in crate::overlays) fn modal_certs(
        &mut self,
        p: Pal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let ws = self.ws().cloned();
        let certs = ws.as_ref().map(|w| w.client_certs.clone()).unwrap_or_default();
        let field = |label: &str, ix: usize, pick: bool, cx: &mut Context<Self>| {
            h_flex()
                .gap_2()
                .items_center()
                .child(div().w(px(90.)).text_sm().text_color(p.muted).child(label.to_string()))
                .child(div().flex_1().child(Input::new(&self.cert_inputs[ix])))
                .when(pick, |d| {
                    d.child(
                        outline_button(("pick", ix), "Choose…", &p)
                            .debug_selector(move || format!("pick-{ix}"))
                            .on_click(
                                cx.listener(move |this, _, w, cx| this.run_action(MenuAction::PickFile(ix), w, cx)),
                            ),
                    )
                })
        };
        let mut list = v_flex();
        for c in certs {
            let (id1, id2) = (c.id.clone(), c.id.clone());
            list = list.child(
                h_flex()
                    .gap_3()
                    .px_3()
                    .py_2()
                    .items_center()
                    .border_b_1()
                    .border_color(p.border.opacity(0.5))
                    .child(
                        switch(SharedString::from(format!("ct-{}", c.id)), c.enabled, &p, window, cx)
                            .aria_label("Certificate enabled")
                            .debug_selector({
                                let id = c.id.clone();
                                move || format!("ct-{id}")
                            })
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run_action(MenuAction::ToggleCert(id1.clone()), w, cx)
                            })),
                    )
                    .child(
                        v_flex()
                            .flex_1()
                            .min_w_0()
                            .child(div().text_sm().child(if c.host.is_empty() {
                                "All hosts".to_string()
                            } else {
                                c.host.clone()
                            }))
                            .child(div().text_xs().text_color(p.muted).child(c.cert.clone())),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!("ctd-{}", c.id)))
                            .debug_selector({
                                let id = c.id.clone();
                                move || format!("ctd-{id}")
                            })
                            .px_2()
                            .cursor_pointer()
                            .text_color(p.muted)
                            .hover(move |s| s.text_color(p.danger))
                            .child(icon(Ic::Trash, fs_xs()))
                            .pressable("Delete certificate", &p)
                            .on_click(cx.listener(move |this, _, w, cx| {
                                this.run_action(MenuAction::DeleteCert(id2.clone()), w, cx)
                            })),
                    ),
            );
        }
        let body = v_flex()
            .id("certs-body")
            .h(px(460.))
            .overflow_y_scroll()
            .child(
                div()
                    .px_4()
                    .pt_3()
                    .pb_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child("CA CERTIFICATE"),
            )
            .child(div().px_4().pb_3().child(field("CA file", 0, true, cx)))
            .child(
                div()
                    .px_4()
                    .pt_2()
                    .pb_1()
                    .text_xs()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(p.muted)
                    .child("CLIENT CERTIFICATES"),
            )
            .child(list)
            .child(
                v_flex()
                    .gap_2()
                    .p_4()
                    .child(field("Host", 1, false, cx))
                    .child(field("Certificate", 2, true, cx))
                    .child(field("Key", 3, true, cx))
                    .child(field("Passphrase", 4, false, cx))
                    .child(
                        h_flex().justify_end().child(
                            primary_button("cert-add", "Add Certificate", &p)
                                .debug_selector(|| "cert-add".into())
                                .on_click(cx.listener(|this, _, w, cx| this.run_action(MenuAction::AddCert, w, cx))),
                        ),
                    )
                    .child(div().text_xs().text_color(p.muted).child(
                        "PEM certificate and key, or one .p12 or .pfx bundle. The passphrase unlocks an \
                                 encrypted PKCS#8 key or a bundle.",
                    )),
            );
        let footer = primary_button("m-done", "Done", &p)
            .on_click(cx.listener(|this, _, _w, cx| this.close_modal(cx)))
            .into_any_element();
        self.modal_shell("Client Certificates", 640.0, body, Some(footer), cx)
    }
}
