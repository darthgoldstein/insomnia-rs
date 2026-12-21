//! Tools panes: git, mock server, client certificates, settings, code generation and imports.
use super::*;

impl Insomnia {
    /// `git` helpers for collection sync. Files are written as `<repo>/<collection>.insomnia.json`.
    pub fn git_run(&mut self, op: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        let dir = self.git_inputs[0].read(cx).value().trim().to_string();
        let msg = self.git_inputs[1].read(cx).value().trim().to_string();
        let Some(w) = self.ws().cloned() else { return };
        if dir.is_empty() {
            self.git_log = "Enter the path of a local git repository first.".into();
            cx.notify();
            return;
        }
        self.data.settings.git_dir = dir.clone();
        self.data.save();
        let file = format!("{}.insomnia.json", w.name.replace(['/', '\\'], "_"));
        let exported = io::export_workspace(&w.shared_copy());
        self.git_log = format!("Running {op}…");
        cx.notify();
        let host = self.host.clone();
        cx.spawn_in(window, async move |this, cx| {
            let out = cx
                .background_executor()
                .spawn(async move {
                    let git = |args: &[&str]| -> String {
                        match host.run("git", args, std::path::Path::new(&dir)) {
                            Ok(o) => format!("$ git {}\n{}{}", args.join(" "), o.stdout, o.stderr),
                            Err(e) => format!("$ git {}\n{e}\n", args.join(" ")),
                        }
                    };
                    let mut log = String::new();
                    let path = std::path::Path::new(&dir).join(&file);
                    match op {
                        "commit" => {
                            if let Err(e) = std::fs::write(&path, &exported) {
                                return (format!("Could not write {}: {e}", path.display()), None);
                            }
                            log += &git(&["add", &file]);
                            let m = if msg.is_empty() {
                                "Update collection"
                            } else {
                                msg.as_str()
                            };
                            log += &git(&["commit", "-m", m]);
                            (log, None)
                        }
                        "pull" => {
                            let pulled = host.run("git", &["pull", "--no-rebase", "--no-edit"], std::path::Path::new(&dir));
                            let applied = matches!(&pulled, Ok(o) if o.success);
                            match &pulled {
                                Ok(o) => log += &format!("$ git pull --no-rebase\n{}{}", o.stdout, o.stderr),
                                Err(e) => log += &format!("$ git pull --no-rebase\n{e}\n"),
                            }
                            if !applied {
                                // Nothing is imported. Name the conflicted files so the user can choose a side.
                                let conflicts = unmerged(host.as_ref(), &dir);
                                let note = if conflicts.is_empty() {
                                    "The pull did not apply. Your collection was not changed.".to_string()
                                } else {
                                    format!(
                                        "Merge conflicts in: {}. Your collection was not changed. Choose Keep mine or Take theirs to resolve them.",
                                        conflicts.join(", ")
                                    )
                                };
                                return (format!("{log}\n{note}"), None);
                            }
                            match std::fs::read_to_string(&path) {
                                Ok(t) => (log, Some(t)),
                                Err(e) => (format!("{log}\nNo {file} in the repository: {e}"), None),
                            }
                        }
                        "keep-mine" | "take-theirs" => {
                            // Resolve every conflicted file to one side, then conclude the merge.
                            let side = if op == "keep-mine" { "--ours" } else { "--theirs" };
                            let conflicts = unmerged(host.as_ref(), &dir);
                            if conflicts.is_empty() {
                                return (format!("{log}No merge conflicts to resolve."), None);
                            }
                            let names: Vec<&str> = conflicts.iter().map(String::as_str).collect();
                            let mut checkout = vec!["checkout", side, "--"];
                            checkout.extend(names.iter().copied());
                            log += &git(&checkout);
                            let mut add = vec!["add", "--"];
                            add.extend(names.iter().copied());
                            log += &git(&add);
                            log += &git(&["commit", "--no-edit"]);
                            match std::fs::read_to_string(&path) {
                                Ok(t) => (log, Some(t)),
                                Err(e) => (format!("{log}\nNo {file} in the repository: {e}"), None),
                            }
                        }
                        "push" => (git(&["push"]), None),
                        _ => (git(&["status", "--short", "--branch"]), None),
                    }
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.git_log = out.0;
                if let Some(text) = out.1 {
                    // replace the open collection with the pulled version (same id so tabs stay valid)
                    match io::import_any(&text) {
                        Ok(mut ws) if !ws.is_empty() => {
                            let mut nw = ws.remove(0);
                            if let Some(cur) = this.cur_ws.clone() {
                                nw.id = cur.clone();
                                if let Some(slot) = this.data.workspaces.iter_mut().find(|w| w.id == cur) {
                                    *slot = nw;
                                }
                            }
                            this.loaded_req = None;
                            this.data.save();
                            this.git_log += "\nCollection updated from the repository.";
                            this.load_request(window, cx);
                        }
                        _ => this.git_log += "\nThe pulled file is not a valid collection.",
                    }
                }
                cx.notify();
            });
        })
        .detach();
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
        let routes = self.ws().map(|w| w.mock_routes.clone()).unwrap_or_default();
        if let Some(m) = &self.mock {
            *m.routes.lock().unwrap_or_else(std::sync::PoisonError::into_inner) = routes;
        }
    }

    pub fn open_certs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let ca = self.ws().map(|w| w.ca_cert.clone()).unwrap_or_default();
        self.cert_inputs[0].update(cx, |s, cx| s.set_value(ca, window, cx));
        for input in &self.cert_inputs[1..4] {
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

/// The unmerged files in the repository at `dir`, as git reports them.
fn unmerged(host: &dyn crate::platform::Host, dir: &str) -> Vec<String> {
    match host.run("git", &["status", "--porcelain"], std::path::Path::new(dir)) {
        Ok(o) => conflicted_files(&o.stdout),
        Err(_) => vec![],
    }
}

/// The files git reports as unmerged in `git status --porcelain` output. Unmerged pairs are `UU`, `AA`, `DD`,
/// `AU`, `UA`, `DU` and `UD`.
pub(crate) fn conflicted_files(porcelain: &str) -> Vec<String> {
    porcelain
        .lines()
        .filter(|line| line.len() > 3 && matches!(line.get(..2), Some("UU" | "AA" | "DD" | "AU" | "UA" | "DU" | "UD")))
        .map(|line| line[3..].trim().trim_matches('"').to_string())
        .collect()
}

#[cfg(test)]
mod conflict_tests {
    use super::conflicted_files;

    #[test]
    fn only_unmerged_entries_are_reported_as_conflicts() {
        let porcelain =
            " M local.txt\nUU shared.insomnia.json\nAA both added.json\n?? new.txt\nDU \"quoted name.json\"\n";
        assert_eq!(
            conflicted_files(porcelain),
            vec!["shared.insomnia.json", "both added.json", "quoted name.json"]
        );
        assert!(conflicted_files(" M a.json\n?? b\n").is_empty());
    }
}
