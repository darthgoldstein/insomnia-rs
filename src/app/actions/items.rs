//! Items, environments, workspaces and tree navigation.
use super::*;

impl Rustomnia {
    pub(super) fn item_action(
        &mut self,
        a: MenuAction,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<MenuAction> {
        match a {
            MenuAction::SelectEnv(id) => {
                self.with_ws(|w| {
                    w.active_env = id;
                });
                self.data.save();
            }
            MenuAction::EditEnvs => self.open_env_modal(window, cx),
            MenuAction::Command(name) => {
                if let Some(action) = crate::bootstrap::menu_action(name) {
                    // The app's actions are bound in the root's key context, so run them from there.
                    window.focus(&self.focus, cx);
                    window.dispatch_action(action, cx);
                }
            }
            MenuAction::OpenRunner => {
                // The runner opens on its settings; Run starts it.
                self.modal = Some(Modal::Runner);
            }
            MenuAction::RunnerPickData => {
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
                        let _ = this.update_in(cx, |this, w, cx| this.runner_use_data_file(v, w, cx));
                    }
                })
                .detach();
            }
            MenuAction::RunnerToggle(i) => {
                self.runner_open = if self.runner_open == Some(i) { None } else { Some(i) };
            }
            MenuAction::RunnerStop => self.runner_stop(cx),
            MenuAction::OpenMock => self.open_mock(window, cx),
            MenuAction::OpenCerts => self.open_certs(window, cx),
            MenuAction::ItemSettings(id) => {
                let proxy = self
                    .ws()
                    .and_then(|w| w.item(&id))
                    .and_then(|i| i.req())
                    .and_then(|r| r.proxy.clone())
                    .unwrap_or_default();
                self.req_proxy_custom = !proxy.trim().is_empty();
                self.req_proxy_input.update(cx, |s, cx| s.set_value(proxy, window, cx));
                self.modal = Some(Modal::RequestSettings(id));
            }
            MenuAction::FolderSettings(id) => self.open_folder_settings(&id, window, cx),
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
            MenuAction::NewMock => self.open_name_modal(NameKind::NewMock, "My Mock Server", window, cx),
            MenuAction::MoveToWorkspace(id, target) => self.move_item_to_workspace(&id, &target, window, cx),
            MenuAction::SetEnvParent(id, parent) => {
                self.with_ws(|w| {
                    // Refuse a parent that is the environment itself or one nested inside it.
                    let invalid = parent
                        .as_ref()
                        .is_some_and(|p| p == &id || w.env_ancestors(p).contains(&id));
                    if !invalid && let Some(e) = w.environments.iter_mut().find(|e| e.id == id) {
                        e.parent = parent;
                    }
                });
                self.data.save();
                cx.notify();
            }
            MenuAction::DeleteEnv(id) => {
                self.with_ws(|w| {
                    w.environments.retain(|e| e.id != id);
                    for e in &mut w.environments {
                        if e.parent.as_deref() == Some(id.as_str()) {
                            e.parent = None;
                        }
                    }
                    if w.active_env.as_deref() == Some(id.as_str()) {
                        w.active_env = None;
                    }
                });
                self.env_sel = None;
                self.sync_env_editor(window, cx);
                self.data.save();
            }
            MenuAction::CollapseAll | MenuAction::ExpandAll => {
                let open = matches!(a, MenuAction::ExpandAll);
                self.with_ws(|w| {
                    for i in w.items.iter_mut().filter(|i| i.is_folder()) {
                        i.expanded = open;
                    }
                });
                self.data.save();
            }
            other => return Some(other),
        }
        None
    }
}
