//! Dialogs: name prompts, confirmations, text viewers and the environment editor.
use super::*;

/// Pasted text larger than this (in bytes) is imported straight away instead of being shown in the import dialog.
const IMPORT_PREVIEW_LIMIT: usize = 512 * 1024;

impl Rustomnia {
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
                    NameKind::NewMock => self.create_mock(&name, window, cx),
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
                            color: ENV_COLORS[0],
                            private: false,
                            parent: None,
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
                // Once the import has closed the dialog, empty the editor: it kept the pasted document (megabytes
                // for a large collection), with its highlighting and memory. A failed import leaves it for fixing.
                if self.modal.is_none() {
                    self.modal_editor.update(cx, |s, cx| s.set_value("", window, cx));
                }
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

impl Rustomnia {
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
        self.folder_env
            .update(cx, |e, cx| e.set_value(s.environment.clone(), window, cx));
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
        let environment = self.folder_env.read(cx).value().trim().to_string();
        if !environment.is_empty()
            && !matches!(
                serde_json::from_str::<serde_json::Value>(&environment),
                Ok(serde_json::Value::Object(_))
            )
        {
            self.toast("The folder environment must be a JSON object", cx);
            return;
        }
        self.with_ws(|w| {
            let settings = FolderSettings {
                headers,
                auth,
                pre_script,
                post_script,
                environment,
            };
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

    /// Put pasted text in the import dialog's editor, or import it at once when it is too large to show there:
    /// laying out and highlighting megabytes of text took seconds and hundreds of megabytes of memory.
    pub(crate) fn paste_for_import(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        if text.len() > IMPORT_PREVIEW_LIMIT {
            self.import_text(&text, window, cx);
        } else {
            self.modal_editor.update(cx, |s, cx| s.set_value(text, window, cx));
        }
    }

    /// Open Quick Open (⌘P) with an empty search.
    pub(crate) fn open_quick_open(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.ws().is_none() {
            return;
        }
        self.quick_input.update(cx, |s, cx| {
            s.set_value("", window, cx);
            s.focus(window, cx);
        });
        self.modal = Some(Modal::QuickOpen);
        cx.notify();
    }

    /// Requests whose name or URL contains the Quick Open text, as (id, name, badge), in sidebar order.
    pub(crate) fn quick_open_matches(&self, cx: &App) -> Vec<(String, String, String)> {
        let q = self.quick_input.read(cx).value().trim().to_lowercase();
        let Some(w) = self.ws() else { return vec![] };
        w.items
            .iter()
            .filter_map(|i| i.req().map(|r| (i, r)))
            .filter(|(i, r)| q.is_empty() || i.name.to_lowercase().contains(&q) || r.url.to_lowercase().contains(&q))
            .take(30)
            .map(|(i, r)| (i.id.clone(), i.name.clone(), r.badge()))
            .collect()
    }

    /// Open a request picked in Quick Open.
    pub(crate) fn quick_open_pick(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        self.select_request(id, window, cx);
        cx.notify();
    }

    /// "Move to <collection>" entries for an item's menu: one per other collection.
    pub(crate) fn move_menu_items(&self, id: &str) -> Vec<MenuItemDef> {
        let current = self.cur_ws.clone();
        self.data
            .workspaces
            .iter()
            .filter(|w| Some(&w.id) != current.as_ref())
            .map(|w| {
                MenuItemDef::new(
                    format!("Move to {}", w.name),
                    MenuAction::MoveToWorkspace(id.into(), w.id.clone()),
                )
            })
            .collect()
    }

    /// Move an item and everything under it into another collection, at its top level.
    pub(crate) fn move_item_to_workspace(
        &mut self,
        id: &str,
        target: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(src) = self.cur_ws.clone() else { return };
        if src == target {
            return;
        }
        // Check the target first: items are taken out of this collection before they are put in the other.
        if !self.data.workspaces.iter().any(|w| w.id == target) {
            self.toast("That collection no longer exists", cx);
            return;
        }
        let Some((mut items, folders)) = self
            .data
            .workspaces
            .iter_mut()
            .find(|w| w.id == src)
            .map(|w| w.take_subtree(id))
        else {
            return;
        };
        if items.is_empty() {
            return;
        }
        let moved: Vec<String> = items.iter().map(|i| i.id.clone()).collect();
        for it in &mut items {
            if it.id == id {
                it.parent = None;
            }
        }
        if let Some(dst) = self.data.workspaces.iter_mut().find(|w| w.id == target) {
            dst.items.extend(items);
            dst.folders.extend(folders);
        }
        self.tabs.retain(|t| !moved.contains(t));
        if self.active_id().is_some_and(|a| moved.contains(&a)) {
            self.with_ws(|w| w.active_request = None);
            self.loaded_req = None;
            self.clear_editors(window, cx);
        }
        self.persist_tabs();
        self.data.save();
        cx.notify();
    }
}
