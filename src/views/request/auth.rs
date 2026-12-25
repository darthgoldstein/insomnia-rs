//! Auth tab: the auth kind selector and its fields.

use super::*;

/// A labelled input for one auth field.
fn auth_field(p: Pal, label: &str, input: &Entity<gpui_component::input::InputState>) -> impl IntoElement + use<> {
    v_flex()
        .gap(sp(1.))
        .child(div().text_size(fs_xs()).text_color(p.muted).child(label.to_string()))
        .child(Input::new(input))
}

/// A small dropdown button that shows the current choice and opens `items`.
fn choice_button(
    id: &'static str,
    label: &str,
    width: f32,
    menu_width: f32,
    p: Pal,
    menu: fn(&Rustomnia) -> Vec<MenuItemDef>,
    cx: &mut Context<Rustomnia>,
) -> impl IntoElement + use<> {
    header_button(id, label.to_string(), &p)
        .debug_selector(move || id.to_string())
        .child(icon(Ic::CaretDown, fs_xs()))
        .border_1()
        .border_color(p.hl_md)
        .w(rem(width))
        .on_click(cx.listener(move |this, ev: &ClickEvent, _w, cx| {
            let items = menu(this);
            this.open_menu(
                point(ev.position().x - px(20.), ev.position().y + px(14.)),
                items,
                menu_width,
                cx,
            );
        }))
}

impl Rustomnia {
    pub(super) fn render_auth_tab(&mut self, req: &RequestData, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.pal;
        let kind = req.auth.kind;
        v_flex()
            .size_full()
            .child(self.auth_toolbar(p, kind, req.auth.disabled, cx))
            .child(
                v_flex()
                    .id("auth-body")
                    .flex_1()
                    .overflow_y_scroll()
                    .p(pad_md())
                    .gap(pad_md())
                    .max_w(rem(50.))
                    .map(|d| self.auth_fields(p, kind, req, d, cx)),
            )
    }

    /// The auth kind dropdown and, when auth is on, the Enabled checkbox.
    fn auth_toolbar(
        &mut self,
        p: Pal,
        kind: AuthKind,
        disabled: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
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
                    .debug_selector(|| "auth-kind".into())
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
                        .child(checkbox("auth-cb", !disabled, &p).aria_label("Enabled"))
                        .child(div().text_size(fs_sm()).child("Enabled"))
                        .pressable("Enabled", &p)
                        .on_click(
                            cx.listener(|this, _, _w, cx| this.mutate_req(cx, |r| r.auth.disabled = !r.auth.disabled)),
                        ),
                )
            })
    }

    /// The fields for the selected auth kind.
    fn auth_fields(
        &mut self,
        p: Pal,
        kind: AuthKind,
        req: &RequestData,
        d: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        match kind {
            AuthKind::None => d.child(
                div()
                    .text_color(p.muted)
                    .child("No authentication will be sent with this request."),
            ),
            AuthKind::Inherit => d.child(
                div()
                    .text_color(p.muted)
                    .child("The auth of the nearest folder that sets one is used."),
            ),
            AuthKind::Basic | AuthKind::Digest => {
                d.child(auth_field(p, "Username", &self.auth_a))
                    .child(auth_field(p, "Password", &self.auth_b))
            }
            AuthKind::OAuth2 => self.oauth2_fields(p, req, d, cx),
            AuthKind::Bearer => {
                d.child(auth_field(p, "Token", &self.auth_b))
                    .child(auth_field(p, "Prefix", &self.auth_c))
            }
            AuthKind::ApiKey => self.apikey_fields(p, req, d, cx),
        }
    }

    /// OAuth 2 fields: grant type, token URL, client credentials, and the grant-specific extras.
    fn oauth2_fields(&mut self, p: Pal, req: &RequestData, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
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
                .child(choice_button("oauth-grant", label, 24., 260., p, grant_menu, cx)),
        );
        let d = d
            .child(auth_field(p, "Access Token URL", &self.auth_a))
            .child(auth_field(p, "Client ID", &self.auth_b))
            .child(auth_field(p, "Client Secret", &self.auth_c));
        let d = match grant.as_str() {
            "password" => {
                d.child(auth_field(p, "Username", &self.auth_e))
                    .child(auth_field(p, "Password", &self.auth_f))
            }
            "authorization_code" => d
                .child(auth_field(p, "Authorization URL", &self.auth_e))
                .child(auth_field(
                    p,
                    "Redirect URL (loopback, e.g. http://127.0.0.1:8085/callback)",
                    &self.auth_f,
                )),
            _ => d,
        };
        d.child(auth_field(p, "Scope", &self.auth_d))
    }

    /// API key fields: the key name and value, and where the key is sent.
    fn apikey_fields(&mut self, p: Pal, req: &RequestData, d: Stateful<Div>, cx: &mut Context<Self>) -> Stateful<Div> {
        let placement = if req.auth.c == "query" {
            "Query Params"
        } else {
            "Header"
        };
        d.child(auth_field(p, "Key", &self.auth_a))
            .child(auth_field(p, "Value", &self.auth_b))
            .child(
                v_flex()
                    .gap(sp(1.))
                    .child(div().text_size(fs_xs()).text_color(p.muted).child("Add to"))
                    .child(choice_button("apikey-in", placement, 14., 150., p, placement_menu, cx)),
            )
    }
}

/// Grant types offered for OAuth 2, with the current one ticked.
fn grant_menu(this: &Rustomnia) -> Vec<MenuItemDef> {
    let cur = this.active_req().map(|r| r.auth.g.clone()).unwrap_or_default();
    vec![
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
    ]
}

/// Where an API key is sent: as a header or in the query string.
fn placement_menu(_this: &Rustomnia) -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("Header", MenuAction::SetApiKeyIn("header".into())),
        MenuItemDef::new("Query Params", MenuAction::SetApiKeyIn("query".into())),
    ]
}
