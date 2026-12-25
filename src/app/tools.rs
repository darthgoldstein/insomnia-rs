//! Tools panes: git, mock server, client certificates, settings, code generation and imports.
use super::*;

impl Rustomnia {
    /// The Send shortcut as this platform writes it, honouring a saved override.
    pub fn send_key_label(&self) -> String {
        crate::bootstrap::key_label(&crate::bootstrap::key_in_effect(
            "SendRequest",
            &self.data.settings.shortcuts,
        ))
    }

    /// Run a Git sync action by name, reading what it needs from the dialog's fields.
    pub fn git_run(&mut self, op: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        use crate::gitsync::Op;
        let field = |this: &Self, i: usize, cx: &Context<Self>| this.git_inputs[i].read(cx).value().to_string();
        let op = match op {
            "commit" => Op::Commit(field(self, 1, cx)),
            "pull" => Op::Pull,
            "push" => Op::Push,
            "keep-mine" => Op::KeepMine,
            "take-theirs" => Op::TakeTheirs,
            "branches" => Op::Branches,
            "new-branch" => Op::NewBranch(field(self, 2, cx)),
            "diff" => Op::Diff,
            "save-login" => Op::SaveLogin {
                user: field(self, 3, cx),
                token: field(self, 4, cx),
            },
            _ => Op::Status,
        };
        self.git_do(op, window, cx);
    }

    /// Run a Git sync operation in the background, then show its log and load any new copy of the collection.
    pub fn git_do(&mut self, op: crate::gitsync::Op, window: &mut Window, cx: &mut Context<Self>) {
        use crate::gitsync::{Op, Repo, file_name};
        let dir = self.git_inputs[0].read(cx).value().trim().to_string();
        let Some(w) = self.ws().cloned() else { return };
        if dir.is_empty() {
            self.git_log = "Enter the path of a local git repository first.".into();
            cx.notify();
            return;
        }
        self.commit(cx);
        self.data.settings.git_dir = dir.clone();
        self.data.save();
        let exported = io::export_workspace(&w.shared_copy());
        let keychain = self
            .data
            .settings
            .git_keychain
            .then(crate::gitsync::keychain_helper)
            .flatten()
            .map(String::from);
        let saving_login = matches!(op, Op::SaveLogin { .. });
        let shown = match &op {
            Op::SaveLogin { .. } => "save the login".to_string(),
            Op::Switch(b) => format!("switch to {b}"),
            other => format!("{other:?}")
                .split('(')
                .next()
                .unwrap_or_default()
                .to_lowercase(),
        };
        self.git_log = format!("Running {shown}…");
        cx.notify();
        let host = self.host.clone();
        cx.spawn_in(window, async move |this, cx| {
            let out = cx
                .background_executor()
                .spawn(async move {
                    let dir = std::path::PathBuf::from(&dir);
                    Repo {
                        host: host.as_ref(),
                        file: file_name(&dir, &w),
                        dir,
                        keychain,
                    }
                    .run(&op, &exported)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.git_log = out.log;
                if saving_login {
                    // The token goes to git's helper only; it is not kept in the dialog.
                    this.git_inputs[4].update(cx, |s, cx| s.set_value(String::new(), window, cx));
                }
                if out.branches.is_some() {
                    this.git_branches = out.branches;
                }
                this.git_diff = out.diff;
                if let Some(text) = out.collection {
                    this.git_load_collection(&text, window, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Replace the open collection with a copy from the repository, keeping its id and its requests' ids so
    /// open tabs stay valid.
    fn git_load_collection(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        match io::import_exact(text) {
            Ok(mut ws) if !ws.is_empty() => {
                let mut nw = ws.remove(0);
                if let Some(cur) = self.cur_ws.clone() {
                    nw.id = cur.clone();
                    if let Some(slot) = self.data.workspaces.iter_mut().find(|w| w.id == cur) {
                        // Machine-local settings are not in the file: keep them.
                        nw.client_certs = std::mem::take(&mut slot.client_certs);
                        nw.ca_cert = std::mem::take(&mut slot.ca_cert);
                        nw.cookies = std::mem::take(&mut slot.cookies);
                        *slot = nw;
                    }
                }
                self.loaded_req = None;
                self.data.save();
                self.git_log += "\nCollection updated from the repository.";
                self.load_request(window, cx);
            }
            _ => self.git_log += "\nThe file in the repository is not a valid collection.",
        }
    }

    pub fn open_git(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let d = self.data.settings.git_dir.clone();
        self.git_inputs[0].update(cx, |s, cx| s.set_value(d, window, cx));
        self.modal = Some(Modal::Git);
        cx.notify();
    }

    pub fn open_mock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.mock_inputs[0].update(cx, |s, cx| s.set_value("GET".to_string(), window, cx));
        self.mock_inputs[1].update(cx, |s, cx| s.set_value(String::new(), window, cx));
        self.mock_inputs[2].update(cx, |s, cx| s.set_value("200".to_string(), window, cx));
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter("json", cx);
            s.set_value("{\n  \"hello\": \"world\"\n}".to_string(), window, cx)
        });
        self.modal = Some(Modal::Mock);
        cx.notify();
    }

    /// Push the current collection's routes into the running mock server.
    pub(super) fn sync_mock(&mut self) {
        let id = self.mock_ws.clone().or_else(|| self.cur_ws.clone());
        let routes = self
            .data
            .workspaces
            .iter()
            .find(|w| Some(&w.id) == id.as_ref())
            .map(|w| w.mock_routes.clone())
            .unwrap_or_default();
        if let Some(m) = &self.mock {
            *m.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = routes;
        }
    }

    pub fn open_certs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ca = self.ws().map(|w| w.ca_cert.clone()).unwrap_or_default();
        self.cert_inputs[0].update(cx, |s, cx| s.set_value(ca, window, cx));
        for input in &self.cert_inputs[1..5] {
            input.update(cx, |s, cx| s.set_value(String::new(), window, cx));
        }
        self.modal = Some(Modal::Certs);
        cx.notify();
    }

    pub fn pick_file(&mut self, which: usize, window: &mut Window, cx: &mut Context<Self>) {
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
                    this.cert_inputs[which].update(cx, |s, cx| s.set_value(v, w, cx));
                    if which == 0 {
                        this.save_ca(cx);
                    }
                });
            }
        })
        .detach();
    }

    pub fn save_ca(&mut self, cx: &mut Context<Self>) {
        let v = self.cert_inputs[0].read(cx).value().trim().to_string();
        self.with_ws(|w| {
            w.ca_cert = v;
        });
        self.data.save();
    }

    pub fn open_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (px_, np) = (self.data.settings.proxy.clone(), self.data.settings.no_proxy.clone());
        self.proxy_input.update(cx, |s, cx| s.set_value(px_, window, cx));
        self.noproxy_input.update(cx, |s, cx| s.set_value(np, window, cx));
        self.modal = Some(Modal::Settings);
        cx.notify();
    }

    pub fn generate_code(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        self.modal = Some(Modal::Code(id.to_string()));
        self.render_code(window, cx);
    }

    pub fn render_code(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Modal::Code(id)) = self.modal.clone() else {
            return;
        };
        let env = self.env_value();
        let Some(r) = self.ws().and_then(|w| w.effective_request(&id)) else {
            return;
        };
        let out = crate::codegen::generate(self.code_lang, &http::prepare(&r, &env));
        let hl = match self.code_lang {
            1 => "python",
            2 | 3 => "javascript",
            4 => "go",
            5 => "php",
            6 => "ruby",
            _ => "shell",
        };
        self.modal_editor.update(cx, |s, cx| {
            s.set_highlighter(hl, cx);
            s.set_value(out, window, cx)
        });
        cx.notify();
    }

    pub fn copy_curl(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit(cx);
        let env = self.env_value();
        let Some(r) = self.ws().and_then(|w| w.effective_request(id)) else {
            return;
        };
        let curl = http::to_curl(&http::prepare(&r, &env));
        cx.write_to_clipboard(ClipboardItem::new_string(curl));
        self.toast("Copied as cURL", cx);
    }
}
