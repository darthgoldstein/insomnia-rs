//! Plugins, gRPC, git, file picking and cookies.
use super::*;

impl Rustomnia {
    pub(super) fn tool_action(
        &mut self,
        a: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<MenuAction> {
        match a {
            MenuAction::PickFile(i) => self.pick_file(i, window, cx),
            MenuAction::PluginsOpen => {
                let d = self.plugin_dir.clone();
                let _ = std::fs::create_dir_all(&d);
                let _ = self.host.open(&d);
            }
            MenuAction::PluginsExample => {
                let d = self.plugin_dir.clone();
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
                    multiple: true,
                    prompt: None,
                });
                cx.spawn_in(window, async move |this, cx| {
                    if let Ok(Ok(Some(paths))) = rx.await
                        && !paths.is_empty()
                    {
                        let v = paths
                            .iter()
                            .map(|p| p.display().to_string())
                            .collect::<Vec<_>>()
                            .join("; ");
                        let _ = this.update_in(cx, |this, w, cx| {
                            this.grpc_input.update(cx, |s, cx| s.set_value(v, w, cx));
                            this.grpc_load(w, cx);
                        });
                    }
                })
                .detach();
            }
            MenuAction::GitRun(op) => self.git_run(op, window, cx),
            MenuAction::GitSwitch(name) => self.git_do(crate::gitsync::Op::Switch(name), window, cx),
            MenuAction::GitKeychain => {
                self.data.settings.git_keychain = !self.data.settings.git_keychain;
                self.data.save();
            }
            MenuAction::ClearCookies => {
                self.with_ws(|w| w.cookies.clear());
                self.cookie_edit = None;
                self.data.save();
            }
            MenuAction::DeleteCookie(i) => {
                self.with_ws(|w| {
                    if i < w.cookies.len() {
                        w.cookies.remove(i);
                    }
                });
                self.cookie_edit = None;
                self.data.save();
            }
            other => return Some(other),
        }
        None
    }
}
