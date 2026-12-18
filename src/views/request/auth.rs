//! Auth tab: the auth kind selector and its fields.

use super::*;

impl Insomnia {
    pub(super) fn render_auth_tab(&mut self, req: &RequestData, cx: &mut Context<Self>) -> impl IntoElement + use<> {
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
}
