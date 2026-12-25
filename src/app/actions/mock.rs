//! Mock server and client certificate actions.
use super::*;

impl Rustomnia {
    pub(super) fn mock_action(
        &mut self,
        a: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<MenuAction> {
        match a {
            MenuAction::MockToggle => {
                if self.mock.is_some() && (self.mock_ws.is_none() || self.mock_ws == self.cur_ws) {
                    self.mock = None;
                    self.mock_ws = None;
                    self.toast("Mock server stopped", cx);
                } else {
                    // Starting here stops it for any other workspace first, so the port is free.
                    self.mock = None;
                    let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
                    match crate::mock::MockServer::start(self.data.settings.mock_port, routes) {
                        Ok(m) => {
                            let port = m.port;
                            self.mock = Some(m);
                            self.mock_ws = self.cur_ws.clone();
                            self.toast(format!("Mock server listening on http://127.0.0.1:{port}"), cx);
                        }
                        Err(e) => self.toast(e, cx),
                    }
                }
            }
            MenuAction::MockPort(d) => {
                if self.mock.is_none() {
                    let p = (self.data.settings.mock_port as i32 + d).clamp(1024, 65535);
                    self.data.settings.mock_port = p as u16;
                    self.data.save();
                }
            }
            MenuAction::AddMockRoute => {
                let method = self.mock_inputs[0].read(cx).value().trim().to_uppercase();
                let path = self.mock_inputs[1].read(cx).value().trim().to_string();
                let status = self.mock_inputs[2]
                    .read(cx)
                    .value()
                    .trim()
                    .parse::<u16>()
                    .unwrap_or(200);
                let body = self.modal_editor.read(cx).value().to_string();
                if path.is_empty() {
                    self.toast("Enter a path, e.g. /users/:id", cx);
                } else {
                    let content_type = if body.trim_start().starts_with(['{', '[']) {
                        "application/json"
                    } else {
                        "text/plain"
                    }
                    .to_string();
                    let route = MockRoute {
                        id: new_id("mock"),
                        method: if method.is_empty() { "GET".into() } else { method },
                        path: if path.starts_with('/') {
                            path
                        } else {
                            format!("/{path}")
                        },
                        status,
                        body,
                        content_type,
                        enabled: true,
                    };
                    self.with_ws(|w| {
                        w.mock_routes.push(route);
                    });
                    self.data.save();
                    self.sync_mock();
                    self.mock_inputs[1].update(cx, |s, cx| s.set_value(String::new(), window, cx));
                }
            }
            MenuAction::DeleteMockRoute(id) => {
                self.with_ws(|w| {
                    w.mock_routes.retain(|r| r.id != id);
                });
                self.data.save();
                self.sync_mock();
            }
            MenuAction::ToggleMockRoute(id) => {
                if let Some(r) = self
                    .ws_mut()
                    .and_then(|w| w.mock_routes.iter_mut().find(|r| r.id == id))
                {
                    r.enabled = !r.enabled;
                }
                self.data.save();
                self.sync_mock();
            }
            MenuAction::AddCert => {
                let host = self.cert_inputs[1].read(cx).value().trim().to_string();
                let cert = self.cert_inputs[2].read(cx).value().trim().to_string();
                let key = self.cert_inputs[3].read(cx).value().trim().to_string();
                let passphrase = self.cert_inputs[4].read(cx).value().to_string();
                let bundle = crate::tls::is_bundle_path(&cert);
                if cert.is_empty() {
                    self.toast("Choose a certificate file", cx);
                } else if key.is_empty() && !bundle {
                    self.toast("Choose a key file, or a .p12 or .pfx bundle as the certificate", cx);
                } else {
                    self.with_ws(|w| {
                        w.client_certs.push(ClientCert {
                            id: new_id("cert"),
                            host,
                            cert,
                            key,
                            passphrase,
                            enabled: true,
                        });
                    });
                    self.data.save();
                    for input in &self.cert_inputs[1..5] {
                        input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }
                }
            }
            MenuAction::DeleteCert(id) => {
                self.with_ws(|w| {
                    w.client_certs.retain(|c| c.id != id);
                });
                self.data.save();
            }
            MenuAction::ToggleCert(id) => {
                if let Some(c) = self
                    .ws_mut()
                    .and_then(|w| w.client_certs.iter_mut().find(|c| c.id == id))
                {
                    c.enabled = !c.enabled;
                }
                self.data.save();
            }
            other => return Some(other),
        }
        None
    }
}
