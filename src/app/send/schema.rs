//! Fetching a GraphQL schema by sending the introspection query to the request's own URL.

use super::*;

impl Rustomnia {
    /// Send the introspection query with the request's URL, headers, auth and certificates, and keep the schema
    /// it returns for the request. The body editor then suggests its fields.
    pub fn fetch_graphql_schema(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        if self.gql_fetching.is_some() {
            return;
        }
        let Some(mut r) = self.ws().and_then(|w| w.effective_request(&id)) else {
            return;
        };
        if r.url.trim().is_empty() {
            self.toast("Enter a URL first", cx);
            return;
        }
        r.method = "POST".into();
        r.body_kind = BodyKind::Graphql;
        r.body_text = http::INTROSPECTION_QUERY.into();
        r.body_vars = String::new();
        let env = self.env_value_for(Some(&id));
        let prepared = http::prepare(&r, &env);
        let mut settings = r.with_proxy(&self.data.settings);
        settings.send_cookies &= r.send_cookies;
        settings.store_cookies = false;
        let jar = self.ws().map(|w| w.cookies.clone()).unwrap_or_default();
        let mut tls = tls_for(self.ws(), &prepared.url);
        tls.skip_verify = !r.verify_tls;
        let host = self.host.clone();
        let follow = r.follow_redirects;
        self.gql_fetching = Some(id.clone());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let schema = cx
                .background_executor()
                .spawn(async move {
                    let res = http::send(prepared, &settings, jar, follow, tls, host.as_ref());
                    if let Some(e) = res.error {
                        return Err(format!("Could not fetch the schema: {e}"));
                    }
                    let body: serde_json::Value = serde_json::from_slice(&res.body_bytes())
                        .map_err(|_| format!("The server answered {} without JSON", res.status))?;
                    http::GqlSchema::from_introspection(&body)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.gql_fetching = None;
                match schema {
                    Ok(s) => {
                        let types = s.types.len();
                        this.gql_schemas.insert(id, std::rc::Rc::new(s));
                        this.toast(format!("Schema fetched: {types} types"), cx);
                    }
                    Err(e) => this.toast(e, cx),
                }
                cx.notify();
            });
        })
        .detach();
    }
}
