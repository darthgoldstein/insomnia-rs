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
                        };
                        let id = env.id.clone();
                        if let Some(w) = self.ws_mut() {
                            w.environments.push(env);
                        }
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
            if let Some(w) = self.ws_mut() {
                match sel {
                    None => w.base_env = text,
                    Some(id) => {
                        if let Some(e) = w.environments.iter_mut().find(|e| e.id == id) {
                            e.data = text;
                        }
                    }
                }
            }
            self.data.save();
        }
        cx.notify();
    }
}
