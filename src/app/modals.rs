//! Dialogs: name prompts, confirmations, text viewers and the environment editor.
use super::*;

impl Insomnia {
    pub fn open_name_modal(&mut self, kind: NameKind, initial: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.modal_input.update(cx, |s, cx| {
            s.set_value(initial.to_string(), window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(Modal::Name(kind));
        cx.notify();
    }

    pub fn show_text(&mut self, title: &str, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter("json", cx);
            s.set_value(text.to_string(), window, cx)
        });
        self.modal = Some(Modal::Text(title.to_string()));
        cx.notify();
    }

    pub fn confirm_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(m) = self.modal.clone() else { return };
        let name = self.modal_input.read(cx).value().trim().to_string();
        match m {
            Modal::Name(k) => {
                if name.is_empty() {
                    return;
                }
                self.modal = None;
                let is_delay = matches!(k, NameKind::SendDelay);
                match k {
                    NameKind::SendDelay | NameKind::SendRepeat => match name.parse::<u64>() {
                        Ok(n) if n > 0 => {
                            if is_delay {
                                self.send_after(n, window, cx)
                            } else {
                                self.start_repeat(n, window, cx)
                            }
                        }
                        _ => self.toast("Enter a whole number of seconds", cx),
                    },
                    NameKind::NewWorkspace => self.create_workspace(&name, window, cx),
                    NameKind::RenameWorkspace(id) => {
                        if let Some(w) = self.data.workspaces.iter_mut().find(|w| w.id == id) {
                            w.name = name;
                        }
                        self.data.save();
                    }
                    NameKind::NewRequest(p, proto) => self.create_request(&name, p, proto, window, cx),
                    NameKind::NewFolder(p) => self.create_folder(&name, p, cx),
                    NameKind::RenameItem(id) => {
                        if let Some(i) = self.ws_mut().and_then(|w| w.item_mut(&id)) {
                            i.name = name;
                        }
                        self.data.save();
                    }
                    NameKind::NewEnv => {
                        let env = Environment {
                            id: new_id("env"),
                            name,
                            data: "{\n  \n}".into(),
                            color: 0x7d69cb,
                            private: false,
                        };
                        let id = env.id.clone();
                        self.with_ws(|w| {
                            w.environments.push(env);
                        });
                        self.env_sel = Some(id);
                        self.data.save();
                        self.modal = Some(Modal::Env);
                        self.sync_env_editor(window, cx);
                    }
                    NameKind::RenameEnv(id) => {
                        if let Some(e) = self
                            .ws_mut()
                            .and_then(|w| w.environments.iter_mut().find(|e| e.id == id))
                        {
                            e.name = name;
                        }
                        self.data.save();
                        self.modal = Some(Modal::Env);
                    }
                }
            }
            Modal::Import => {
                let t = self.modal_editor.read(cx).value().to_string();
                self.import_text(&t, window, cx);
            }
            Modal::Confirm(_, a) => self.confirm_action(a, window, cx),
            _ => self.modal = None,
        }
        cx.notify();
    }

    pub fn close_modal(&mut self, cx: &mut Context<Self>) {
        // closing a name dialog opened from the env manager should return to it
        if let Some(Modal::Name(NameKind::NewEnv | NameKind::RenameEnv(_))) = &self.modal {
            self.modal = Some(Modal::Env);
        } else {
            self.modal = None;
        }
        cx.notify();
    }

    pub fn open_env_modal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.env_sel = self.ws().and_then(|w| w.active_env.clone());
        if let (Some(sel), Some(w)) = (&self.env_sel, self.ws())
            && !w.environments.iter().any(|e| &e.id == sel)
        {
            self.env_sel = None;
        }
        self.sync_env_editor(window, cx);
        self.modal = Some(Modal::Env);
        cx.notify();
    }

    /// Load the selected environment's JSON into the modal editor.
    pub fn sync_env_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = match (&self.env_sel, self.ws()) {
            (None, Some(w)) => w.base_env.clone(),
            (Some(id), Some(w)) => w
                .environments
                .iter()
                .find(|e| &e.id == id)
                .map(|e| e.data.clone())
                .unwrap_or_default(),
            _ => String::new(),
        };
        self.env_error = serde_json::from_str::<serde_json::Value>(&text)
            .err()
            .map(|e| e.to_string());
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter("json", cx);
            s.set_value(text, window, cx);
        });
    }

    pub(super) fn on_modal_editor_change(&mut self, cx: &mut Context<Self>) {
        if !matches!(self.modal, Some(Modal::Env)) {
            return;
        }
        let text = self.modal_editor.read(cx).value().to_string();
        self.env_error = serde_json::from_str::<serde_json::Value>(&text)
            .err()
            .map(|e| e.to_string());
        let sel = self.env_sel.clone();
        if self.env_error.is_none() {
            self.with_ws(|w| match sel {
                None => w.base_env = text,
                Some(id) => {
                    if let Some(e) = w.environments.iter_mut().find(|e| e.id == id) {
                        e.data = text;
                    }
                }
            });
            self.data.save();
        }
        cx.notify();
    }
}

/// One line of the folder headers editor: `Name: value`. A line without a colon is a name with an empty value.
fn header_from_line(line: &str) -> Option<Pair> {
    let line = line.trim();
    if line.is_empty() {
        return None;
    }
    Some(match line.split_once(':') {
        Some((name, value)) => Pair::new(name.trim(), value.trim()),
        None => Pair::new(line, ""),
    })
}

impl Insomnia {
    /// Set the colour of a sub environment.
    pub(crate) fn set_env_color(&mut self, id: &str, color: u32, cx: &mut Context<Self>) {
        self.with_ws(|w| {
            if let Some(e) = w.environments.iter_mut().find(|e| e.id == id) {
                e.color = color;
            }
        });
        self.data.save();
        cx.notify();
    }

    /// Flip whether a sub environment is private (kept out of git sync).
    pub(crate) fn toggle_env_private(&mut self, id: &str, cx: &mut Context<Self>) {
        self.with_ws(|w| {
            if let Some(e) = w.environments.iter_mut().find(|e| e.id == id) {
                e.private = !e.private;
            }
        });
        self.data.save();
        cx.notify();
    }

    /// Load a folder's settings into the folder dialog and open it.
    pub(crate) fn open_folder_settings(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let s = self.ws().map(|w| w.folder_settings(id)).unwrap_or_default();
        let headers = s
            .headers
            .iter()
            .filter(|h| !h.name.is_empty())
            .map(|h| {
                if h.value.is_empty() {
                    h.name.clone()
                } else {
                    format!("{}: {}", h.name, h.value)
                }
            })
            .collect::<Vec<_>>()
            .join("\n");
        self.folder_headers.update(cx, |e, cx| e.set_value(headers, window, cx));
        self.folder_pre
            .update(cx, |e, cx| e.set_value(s.pre_script.clone(), window, cx));
        self.folder_post
            .update(cx, |e, cx| e.set_value(s.post_script.clone(), window, cx));
        self.folder_auth_kind = match s.auth.kind {
            AuthKind::Basic | AuthKind::Bearer => s.auth.kind,
            _ => AuthKind::None,
        };
        self.folder_auth_a
            .update(cx, |e, cx| e.set_value(s.auth.a.clone(), window, cx));
        self.folder_auth_b
            .update(cx, |e, cx| e.set_value(s.auth.b.clone(), window, cx));
        self.modal = Some(Modal::FolderSettings(id.to_string()));
        cx.notify();
    }

    /// Save the folder dialog into the folder. A folder with nothing set is left without settings.
    pub(crate) fn save_folder_settings(&mut self, cx: &mut Context<Self>) {
        let Some(Modal::FolderSettings(id)) = self.modal.clone() else {
            return;
        };
        let headers = self
            .folder_headers
            .read(cx)
            .value()
            .lines()
            .filter_map(header_from_line)
            .collect();
        let pre_script = self.folder_pre.read(cx).value().to_string();
        let post_script = self.folder_post.read(cx).value().to_string();
        let (a, b) = (
            self.folder_auth_a.read(cx).value().to_string(),
            self.folder_auth_b.read(cx).value().to_string(),
        );
        let auth = match self.folder_auth_kind {
            AuthKind::Basic => Auth {
                kind: AuthKind::Basic,
                a,
                b,
                c: "Bearer".into(),
                ..Default::default()
            },
            AuthKind::Bearer => Auth {
                kind: AuthKind::Bearer,
                b,
                c: "Bearer".into(),
                ..Default::default()
            },
            _ => Auth::default(),
        };
        let settings = FolderSettings {
            headers,
            auth,
            pre_script,
            post_script,
        };
        self.with_ws(|w| {
            if settings.is_empty() {
                w.folders.remove(&id);
            } else {
                w.folders.insert(id, settings);
            }
        });
        self.modal = None;
        self.data.save();
        cx.notify();
    }
}
