//! Screenshot scenes used by the debug capture hook.
use super::*;

/// Scenes that open a workspace before acting on it.
#[cfg(feature = "screenshots")]
const FLOW_SCENES: &[&str] = &[
    "dashboard",
    "get",
    "post",
    "plugin-demo",
    "plugin-reset",
    "image",
    "script-demo",
    "script-clear",
];

/// Scenes that act on the gRPC or WebSocket panes.
#[cfg(feature = "screenshots")]
const PROTOCOL_SCENES: &[&str] = &[
    "tab-proto",
    "tab-message",
    "grpc-send",
    "ws-connect",
    "ws-send",
    "ws-close",
];

impl Insomnia {
    /// Debug helper for offscreen screenshots: apply a named scene.
    #[cfg(feature = "screenshots")]
    pub fn debug_scene(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        if matches!(
            name,
            "plugin-demo" | "plugin-reset" | "script-demo" | "script-clear" | "image"
        ) && self.ws().is_none()
            && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
        {
            self.open_workspace(&wid, window, cx);
        }
        let reqs: Vec<String> = self
            .ws()
            .map(|w| {
                w.items
                    .iter()
                    .filter(|i| i.req().is_some())
                    .map(|i| i.id.clone())
                    .collect()
            })
            .unwrap_or_default();
        if FLOW_SCENES.contains(&name) {
            self.scene_flow(name, &reqs, window, cx);
        } else if PROTOCOL_SCENES.contains(&name) {
            self.scene_protocol(name, window, cx);
        } else {
            self.scene_panels(name, &reqs, window, cx);
        }
        cx.notify();
    }

    /// Scenes that open a workspace, select a request and send it, or change a request in place.
    #[cfg(feature = "screenshots")]
    fn scene_flow(&mut self, name: &str, reqs: &[String], window: &mut Window, cx: &mut Context<Self>) {
        match name {
            "dashboard" => self.go_dashboard(cx),
            "get" | "post" => {
                if self.ws().is_none() {
                    let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone()) else {
                        return;
                    };
                    self.open_workspace(&wid, window, cx);
                }
                self.modal = None;
                self.menu = None;
                let ix = if name == "post" { 1 } else { 0 };
                if let Some(rid) = reqs.get(ix).cloned() {
                    self.select_request(&rid, window, cx);
                    self.send(window, cx);
                }
            }
            "plugin-demo" => {
                if let Some(id) = reqs.first().cloned() {
                    if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| {
                        if let ItemKind::Request(r) = &mut i.kind {
                            Some(r)
                        } else {
                            None
                        }
                    }) {
                        r.url = "{{ _.base_url }}/get?x={% shout 'hi' %}".into();
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                    self.resp_tab = RespTab::Timeline;
                    self.send(window, cx);
                }
            }
            "plugin-reset" => {
                if let Some(id) = reqs.first().cloned() {
                    if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| {
                        if let ItemKind::Request(r) = &mut i.kind {
                            Some(r)
                        } else {
                            None
                        }
                    }) {
                        r.url = "{{ _.base_url }}/get".into();
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                }
            }
            "image" => {
                if let Some(id) = reqs.first().cloned() {
                    if let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| {
                        if let ItemKind::Request(r) = &mut i.kind {
                            Some(r)
                        } else {
                            None
                        }
                    }) {
                        r.url = "https://httpbin.org/image/png".into();
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                    self.send(window, cx);
                }
            }
            "script-demo" | "script-clear" => {
                if let Some(id) = reqs.first().cloned() {
                    let demo = name == "script-demo";
                    if let Some(ItemKind::Request(r)) = self.ws_mut().and_then(|w| w.item_mut(&id)).map(|i| &mut i.kind)
                    {
                        r.pre_script = if demo {
                            "insomnia.request.headers.add({key: 'X-From-Script', value: 'yes'});\ninsomnia.environment.set('seen', 1);\nconsole.log('about to send', insomnia.request.url);".into()
                        } else {
                            String::new()
                        };
                        r.post_script = if demo {
                            "insomnia.test('status is 200', () => insomnia.expect(insomnia.response.code).to.equal(200));\ninsomnia.test('script header echoed', () => insomnia.expect(insomnia.response.json().headers['X-From-Script']).to.equal('yes'));\ninsomnia.test('deliberate failure', () => insomnia.expect(1).to.equal(2));".into()
                        } else {
                            String::new()
                        };
                    }
                    self.loaded_req = None;
                    self.select_request_force(&id, window, cx);
                    if demo {
                        self.req_tab = ReqTab::Scripts;
                        self.resp_tab = RespTab::Timeline;
                        self.send(window, cx);
                    }
                }
            }
            _ => {}
        }
    }

    /// gRPC and WebSocket scenes.
    #[cfg(feature = "screenshots")]
    fn scene_protocol(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        match name {
            "tab-proto" => self.req_tab = ReqTab::Proto,
            "tab-message" => self.req_tab = ReqTab::Body,
            "grpc-send" => self.grpc_send(window, cx),
            "ws-connect" => self.ws_toggle(window, cx),
            "ws-send" => self.ws_send(cx),
            "ws-close" => {
                if let Some(id) = self.active_id()
                    && self.ws_live(&id)
                {
                    self.ws_toggle(window, cx);
                }
            }
            n if n.starts_with("git-commit:") => {
                self.open_git(window, cx);
                let dir = n["git-commit:".len()..].to_string();
                self.git_inputs[0].update(cx, |s, cx| s.set_value(dir, window, cx));
                self.git_inputs[1].update(cx, |s, cx| {
                    s.set_value("Snapshot from insomnia-rs".to_string(), window, cx)
                });
                self.git_run("commit", window, cx);
            }
            _ => {}
        }
    }

    /// Tab, dialog, menu and theme scenes.
    #[cfg(feature = "screenshots")]
    fn scene_panels(&mut self, name: &str, reqs: &[String], window: &mut Window, cx: &mut Context<Self>) {
        match name {
            "params" => self.req_tab = ReqTab::Query,
            "headers" => self.req_tab = ReqTab::Headers,
            "auth" => self.req_tab = ReqTab::Auth,
            "body" => self.req_tab = ReqTab::Body,
            "scripts" => self.req_tab = ReqTab::Scripts,
            "docs" => self.req_tab = ReqTab::Docs,
            "r-headers" => self.resp_tab = RespTab::Headers,
            "r-cookies" => self.resp_tab = RespTab::Cookies,
            "r-console" => self.resp_tab = RespTab::Timeline,
            "r-preview" => self.resp_tab = RespTab::Preview,
            "prefs" => self.open_settings(window, cx),
            "env" => self.open_env_modal(window, cx),
            "cookies" => self.modal = Some(Modal::Cookies),
            "certs" => self.open_certs(window, cx),
            "mock" => self.open_mock(window, cx),
            "runner" => {
                self.modal = Some(Modal::Runner);
                self.run_all(window, cx);
            }
            "git" => self.open_git(window, cx),
            n if n.starts_with("new-ws:") => {
                if self.ws().is_none()
                    && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
                {
                    self.open_workspace(&wid, window, cx);
                }
                self.create_request("Demo WebSocket", None, ReqProto::Ws, window, cx);
                let url = n["new-ws:".len()..].to_string();
                self.url.update(cx, |s, cx| s.set_value(url, window, cx));
                self.body.update(cx, |s, cx| {
                    s.set_value("hello from insomnia-rs".to_string(), window, cx)
                });
                self.commit(cx);
            }
            n if n.starts_with("new-grpc:") => {
                if self.ws().is_none()
                    && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
                {
                    self.open_workspace(&wid, window, cx);
                }
                self.create_request("Demo gRPC", None, ReqProto::Grpc, window, cx);
                let spec = n["new-grpc:".len()..].to_string();
                let (addr, proto) = spec.split_once('|').unwrap_or((spec.as_str(), ""));
                self.url.update(cx, |s, cx| s.set_value(addr.to_string(), window, cx));
                self.grpc_input
                    .update(cx, |s, cx| s.set_value(proto.to_string(), window, cx));
                self.grpc_load(window, cx);
            }
            n if n.starts_with("url:") => {
                // type into the URL field of the first request (screenshot demo); `|` marks the caret
                if self.ws().is_none()
                    && let Some(wid) = self.data.workspaces.first().map(|w| w.id.clone())
                {
                    self.open_workspace(&wid, window, cx);
                }
                if let Some(id) = reqs.first().cloned() {
                    self.select_request_force(&id, window, cx);
                }
                let spec = n["url:".len()..].to_string();
                let caret = spec.find('|');
                let text = spec.replace('|', "");
                let units = text[..caret.unwrap_or(text.len())].encode_utf16().count() as u32;
                let content = pillify(&text, &self.env_value());
                self.url.update(cx, |s, cx| {
                    s.set_value(content, window, cx);
                    s.set_cursor_position(
                        gpui_component::input::Position {
                            line: 0,
                            character: units,
                        },
                        window,
                        cx,
                    );
                });
                self.update_autocomplete(cx);
            }
            "import" => self.modal = Some(Modal::Import),
            "about" => self.modal = Some(Modal::About),
            "code" => {
                if let Some(id) = self.active_id() {
                    self.generate_code(&id, window, cx);
                }
            }
            "menu-send" => {
                let items = vec![
                    MenuItemDef::new("Send Now", MenuAction::SendNow),
                    MenuItemDef::new("Generate Client Code", MenuAction::GenerateCode).sep(),
                    MenuItemDef::new("Copy as cURL", MenuAction::CopyCurl),
                ];
                self.open_menu(point(px(540.), px(110.)), items, 200.0, cx);
            }
            "menu-item" => {
                if let Some(id) = self.active_id() {
                    let items = crate::views::item_menu(&id, false, true);
                    self.open_menu(point(px(120.), px(180.)), items, 220.0, cx);
                }
            }
            n if n.starts_with("theme:") => self.set_theme(&n[6..], window, cx),
            "light" => self.set_dark(false, window, cx),
            "dark" => self.set_dark(true, window, cx),
            "close" => {
                self.modal = None;
                self.menu = None;
            }
            _ => {}
        }
    }
}
