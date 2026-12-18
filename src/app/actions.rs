//! Menu and keyboard action dispatch.
use super::*;

impl Insomnia {
    pub fn open_menu(&mut self, pos: Point<Pixels>, items: Vec<MenuItemDef>, min_width: f32, cx: &mut Context<Self>) {
        self.menu = Some(MenuState { pos, items, min_width });
        cx.notify();
    }

    pub fn run_action(&mut self, a: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        match a {
            MenuAction::SetMethod(m) => self.mutate_req(cx, |r| r.method = m),
            MenuAction::SetBody(k) => {
                self.mutate_req(cx, |r| r.body_kind = k);
                self.body.update(cx, |s, cx| s.set_highlighter(k.language(), cx));
                self.req_tab = ReqTab::Body;
            }
            MenuAction::SetAuth(k) => {
                self.mutate_req(cx, |r| {
                    r.auth.kind = k;
                    if k == AuthKind::ApiKey && r.auth.c != "query" {
                        r.auth.c = "header".into();
                    }
                    if k == AuthKind::Bearer && (r.auth.c.is_empty() || r.auth.c == "header" || r.auth.c == "query") {
                        r.auth.c = "Bearer".into();
                    }
                });
                if let Some(a) = self.active_req().map(|r| r.auth.clone()) {
                    self.load_auth(&a, window, cx);
                }
                self.req_tab = ReqTab::Auth;
            }
            MenuAction::SetApiKeyIn(v) => self.mutate_req(cx, |r| r.auth.c = v),
            MenuAction::SetOAuthGrant(v) => self.mutate_req(cx, |r| r.auth.g = v),
            MenuAction::SelectEnv(id) => {
                if let Some(w) = self.ws_mut() {
                    w.active_env = id;
                }
                self.data.save();
            }
            MenuAction::EditEnvs => self.open_env_modal(window, cx),
            MenuAction::ItemRename(id) => {
                let name = self
                    .ws()
                    .and_then(|w| w.item(&id))
                    .map(|i| i.name.clone())
                    .unwrap_or_default();
                self.open_name_modal(NameKind::RenameItem(id), &name, window, cx);
            }
            MenuAction::ItemDuplicate(id) => self.duplicate_item(&id, window, cx),
            MenuAction::ItemDelete(id) => {
                let name = self
                    .ws()
                    .and_then(|w| w.item(&id))
                    .map(|i| i.name.clone())
                    .unwrap_or_default();
                self.modal = Some(Modal::Confirm(
                    format!("Delete \"{name}\"? This cannot be undone."),
                    MenuAction::ItemDelete(id),
                ));
            }
            MenuAction::ItemCopyCurl(id) => self.copy_curl(&id, cx),
            MenuAction::ItemGenerateCode(id) => self.generate_code(&id, window, cx),
            MenuAction::GenerateCode => {
                if let Some(id) = self.active_id() {
                    self.generate_code(&id, window, cx);
                }
            }
            MenuAction::SendNow => self.send(window, cx),
            MenuAction::SetPreview(raw) => {
                self.resp_raw = raw;
                self.show_response(window, cx);
            }
            MenuAction::ItemToggle(id) => {
                if let Some(i) = self.ws_mut().and_then(|w| w.item_mut(&id)) {
                    i.expanded = !i.expanded;
                }
                self.data.save();
            }
            MenuAction::NewRequestIn(p, proto) => {
                let default = match proto {
                    ReqProto::Http => "New Request",
                    ReqProto::Ws => "New WebSocket Request",
                    ReqProto::Grpc => "New gRPC Request",
                };
                self.open_name_modal(NameKind::NewRequest(p, proto), default, window, cx)
            }
            MenuAction::NewFolderIn(p) => self.open_name_modal(NameKind::NewFolder(p), "New Folder", window, cx),
            MenuAction::WsRename(id) => {
                let name = self
                    .data
                    .workspaces
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.name.clone())
                    .unwrap_or_default();
                self.open_name_modal(NameKind::RenameWorkspace(id), &name, window, cx);
            }
            MenuAction::WsDuplicate(id) => {
                if let Some(src) = self.data.workspaces.iter().find(|w| w.id == id).cloned() {
                    let text = io::export_workspace(&src);
                    if let Ok(mut ws) = io::import(&text)
                        && let Some(mut w) = ws.pop()
                    {
                        w.name = format!("{} (Copy)", src.name);
                        w.environments = src.environments.clone();
                        w.base_env = src.base_env.clone();
                        self.data.workspaces.insert(0, w);
                        self.data.save();
                    }
                }
            }
            MenuAction::WsExport(id) => {
                if let Some(w) = self.data.workspaces.iter().find(|w| w.id == id) {
                    let text = io::export_workspace(w);
                    self.show_text("Export (Insomnia v4 JSON)", &text, window, cx);
                }
            }
            MenuAction::WsDelete(id) => {
                let name = self
                    .data
                    .workspaces
                    .iter()
                    .find(|w| w.id == id)
                    .map(|w| w.name.clone())
                    .unwrap_or_default();
                self.modal = Some(Modal::Confirm(
                    format!("Delete collection \"{name}\" and all of its requests?"),
                    MenuAction::WsDelete(id),
                ));
            }
            MenuAction::NewWorkspace => self.open_name_modal(NameKind::NewWorkspace, "My Collection", window, cx),
            MenuAction::ImportDialog => {
                self.modal_editor.update(cx, |s, cx| s.set_value("", window, cx));
                self.modal = Some(Modal::Import);
            }
            MenuAction::ImportClipboard => {
                if let Some(t) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    self.import_text(&t, window, cx);
                } else {
                    self.toast("Clipboard is empty", cx);
                }
            }
            MenuAction::PrettifyBody => {
                let t = self.body.read(cx).value().to_string();
                if let Ok(v) = serde_json::from_str::<serde_json::Value>(&t) {
                    if let Ok(p) = serde_json::to_string_pretty(&v) {
                        self.body.update(cx, |s, cx| s.set_value(p, window, cx));
                        self.on_edit(cx);
                    }
                } else {
                    self.toast("Body is not valid JSON", cx);
                }
            }
            MenuAction::CopyResponse => {
                if let Some(r) = self.active_id().and_then(|id| self.responses.get(&id)) {
                    let t = r.text();
                    cx.write_to_clipboard(ClipboardItem::new_string(t));
                    self.toast("Response copied", cx);
                }
            }
            MenuAction::PickFile(i) => self.pick_file(i, window, cx),
            MenuAction::PluginsOpen => {
                let d = plugins::dir();
                let _ = std::fs::create_dir_all(&d);
                #[cfg(target_os = "macos")]
                let opener = "open";
                #[cfg(not(target_os = "macos"))]
                let opener = "xdg-open";
                let _ = std::process::Command::new(opener).arg(&d).spawn();
            }
            MenuAction::PluginsExample => {
                let d = plugins::dir();
                let f = d.join(plugins::EXAMPLE_NAME);
                if f.exists() {
                    self.toast("The example plugin already exists", cx);
                } else if std::fs::create_dir_all(&d)
                    .and_then(|_| std::fs::write(&f, plugins::EXAMPLE))
                    .is_ok()
                {
                    self.toast(format!("Created {}", f.display()), cx);
                } else {
                    self.toast("Could not create the example plugin", cx);
                }
            }
            MenuAction::GrpcLoad => self.grpc_load(window, cx),
            MenuAction::GrpcSelect(i) => self.grpc_select(i, window, cx),
            MenuAction::GrpcPick => {
                let rx = cx.prompt_for_paths(PathPromptOptions {
                    files: true,
                    directories: false,
                    multiple: false,
                    prompt: None,
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = rx.await
                        && let Some(p) = paths.first()
                    {
                        let v = p.display().to_string();
                        let _ = this.update_in(cx, |this, w, cx| {
                            this.grpc_input.update(cx, |s, cx| s.set_value(v, w, cx));
                            this.grpc_load(w, cx);
                        });
                    }
                })
                .detach();
            }
            MenuAction::GitRun(op) => self.git_run(op, window, cx),
            MenuAction::MockToggle => {
                if self.mock.is_some() {
                    self.mock = None;
                    self.toast("Mock server stopped", cx);
                } else {
                    let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
                    match crate::mock::MockServer::start(self.data.settings.mock_port, routes) {
                        Ok(m) => {
                            let port = m.port;
                            self.mock = Some(m);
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
                    if let Some(w) = self.ws_mut() {
                        w.mock_routes.push(route);
                    }
                    self.data.save();
                    self.sync_mock();
                    self.mock_inputs[1].update(cx, |s, cx| s.set_value(String::new(), window, cx));
                }
            }
            MenuAction::DeleteMockRoute(id) => {
                if let Some(w) = self.ws_mut() {
                    w.mock_routes.retain(|r| r.id != id);
                }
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
                if cert.is_empty() || key.is_empty() {
                    self.toast("Choose both a certificate and a key file", cx);
                } else {
                    if let Some(w) = self.ws_mut() {
                        w.client_certs.push(ClientCert {
                            id: new_id("cert"),
                            host,
                            cert,
                            key,
                            enabled: true,
                        });
                    }
                    self.data.save();
                    for input in &self.cert_inputs[1..4] {
                        input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
                    }
                }
            }
            MenuAction::DeleteCert(id) => {
                if let Some(w) = self.ws_mut() {
                    w.client_certs.retain(|c| c.id != id);
                }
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
            MenuAction::ShowHistory(i) => {
                if let Some(id) = self.active_id()
                    && let Some(r) = self.history.get(&id).and_then(|h| h.get(i)).cloned()
                {
                    self.responses.insert(id, r);
                    self.show_response(window, cx);
                }
            }
            MenuAction::SendDelay => self.open_name_modal(NameKind::SendDelay, "5", window, cx),
            MenuAction::SendRepeat => self.open_name_modal(NameKind::SendRepeat, "10", window, cx),
            MenuAction::StopRepeat => {
                self.repeat_gen += 1;
                self.repeat_secs = None;
                self.toast("Stopped repeating", cx);
            }
            MenuAction::SaveResponse => {
                if let Some(r) = self.active_id().and_then(|id| self.responses.get(&id)) {
                    let head = String::from_utf8_lossy(&r.body[..r.body.len().min(64)])
                        .trim_start()
                        .to_string();
                    let ext = if head.starts_with(['{', '[']) {
                        "json"
                    } else if head.starts_with('<') {
                        "html"
                    } else {
                        "txt"
                    };
                    let dir = dirs::download_dir().or_else(dirs::home_dir).unwrap_or_default();
                    let path = dir.join(format!("response-{}.{ext}", r.at));
                    match std::fs::write(&path, &r.body) {
                        Ok(_) => self.toast(format!("Saved to {}", path.display()), cx),
                        Err(e) => self.toast(format!("Save failed: {e}"), cx),
                    }
                }
            }
            MenuAction::CopyCurl => {
                if let Some(id) = self.active_id() {
                    self.copy_curl(&id, cx);
                }
            }
            MenuAction::ClearCookies => {
                self.data.cookies.clear();
                self.data.save();
            }
            MenuAction::DeleteCookie(i) => {
                if i < self.data.cookies.len() {
                    self.data.cookies.remove(i);
                    self.data.save();
                }
            }
            MenuAction::DeleteEnv(id) => {
                if let Some(w) = self.ws_mut() {
                    w.environments.retain(|e| e.id != id);
                    if w.active_env.as_deref() == Some(id.as_str()) {
                        w.active_env = None;
                    }
                }
                self.env_sel = None;
                self.sync_env_editor(window, cx);
                self.data.save();
            }
            MenuAction::CollapseAll | MenuAction::ExpandAll => {
                let open = matches!(a, MenuAction::ExpandAll);
                if let Some(w) = self.ws_mut() {
                    for i in w.items.iter_mut().filter(|i| i.is_folder()) {
                        i.expanded = open;
                    }
                }
                self.data.save();
            }
        }
        cx.notify();
    }

    /// Execute the action stored in a Confirm modal.
    pub fn confirm_action(&mut self, a: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        match a {
            MenuAction::ItemDelete(id) => self.delete_item(&id, window, cx),
            MenuAction::WsDelete(id) => {
                self.data.workspaces.retain(|w| w.id != id);
                if self.cur_ws.as_deref() == Some(id.as_str()) {
                    self.cur_ws = None;
                }
                self.data.save();
            }
            other => self.run_action(other, window, cx),
        }
        cx.notify();
    }
}
