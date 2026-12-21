//! Request editing, sending, code generation, import and response actions.
use super::*;

impl Insomnia {
    pub(super) fn request_action(
        &mut self,
        a: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<MenuAction> {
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
                    // Serialising a parsed `Value` cannot fail; keep the text if it somehow did.
                    let p = serde_json::to_string_pretty(&v).unwrap_or(t);
                    self.body.update(cx, |s, cx| s.set_value(p, window, cx));
                    self.on_edit(cx);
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
                    let dir = crate::model::downloads_dir();
                    let path = dir.join(format!("response-{}.{}", r.at, response_ext(r)));
                    match std::fs::write(&path, r.body_bytes()) {
                        Ok(_) => self.toast(format!("Saved to {}", path.display()), cx),
                        Err(e) => self.toast(format!("Save failed: {e}"), cx),
                    }
                }
            }
            MenuAction::SaveResponseAs => {
                let r = self.active_id().and_then(|id| self.responses.get(&id)).cloned()?;
                let name = format!("response-{}.{}", r.at, response_ext(&r));
                let rx = cx.prompt_for_new_path(&crate::model::downloads_dir(), Some(&name));
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(path))) = rx.await {
                        let _ = this.update_in(cx, |this, _w, cx| this.write_response_to(&path, &r.body_bytes(), cx));
                    }
                })
                .detach();
            }
            MenuAction::CopyResponseHeaders => {
                if let Some(r) = self.active_id().and_then(|id| self.responses.get(&id)) {
                    let text: String = r.headers.iter().map(|(k, v)| format!("{k}: {v}\n")).collect();
                    cx.write_to_clipboard(ClipboardItem::new_string(text));
                    self.toast("Headers copied", cx);
                }
            }
            MenuAction::CopyCurl => {
                if let Some(id) = self.active_id() {
                    self.copy_curl(&id, cx);
                }
            }
            other => return Some(other),
        }
        None
    }
}

impl Insomnia {
    /// Write a response body to the path the user chose, and say where it went or why it failed.
    pub(crate) fn write_response_to(&mut self, path: &std::path::Path, body: &[u8], cx: &mut Context<Self>) {
        let msg = match std::fs::write(path, body) {
            Ok(_) => format!("Saved to {}", path.display()),
            Err(e) => format!("Save failed: {e}"),
        };
        self.toast(msg, cx);
    }
}

/// File extension for a saved response, from the first bytes: JSON, HTML/XML or plain text.
pub(crate) fn response_ext(r: &crate::http::Response) -> &'static str {
    let bytes = r.body_bytes();
    let head = String::from_utf8_lossy(&bytes[..bytes.len().min(64)]);
    let head = head.trim_start();
    if head.starts_with(['{', '[']) {
        "json"
    } else if head.starts_with('<') {
        "html"
    } else {
        "txt"
    }
}
