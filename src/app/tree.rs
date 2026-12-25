//! The request tree: creating, duplicating, moving and deleting requests, folders and workspaces.
use super::*;

impl Rustomnia {
    pub fn create_request(
        &mut self,
        name: &str,
        parent: Option<String>,
        proto: ReqProto,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let id = new_id("req");
        let rd = RequestData {
            proto,
            method: match proto {
                ReqProto::Http => "GET",
                ReqProto::Ws => "WS",
                ReqProto::Grpc => "GRPC",
            }
            .into(),
            ..Default::default()
        };
        let item = Item {
            id: id.clone(),
            parent: parent.clone(),
            name: name.into(),
            expanded: true,
            kind: ItemKind::Request(Box::new(rd)),
        };
        self.with_ws(|w| {
            w.items.push(item);
            if let Some(p) = parent
                && let Some(pi) = w.item_mut(&p)
            {
                pi.expanded = true;
            }
        });
        self.loaded_req = None;
        self.commit_noop();
        self.select_request_force(&id, window, cx);
    }

    pub fn select_request_force(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.with_ws(|w| {
            w.active_request = Some(id.to_string());
        });
        if !self.tabs.iter().any(|t| t == id) {
            self.tabs.push(id.to_string());
        }
        self.persist_tabs();
        self.load_request(window, cx);
        self.data.save();
        cx.notify();
    }

    pub fn create_folder(&mut self, name: &str, parent: Option<String>, cx: &mut Context<Self>) {
        self.with_ws(|w| {
            w.items.push(Item {
                id: new_id("fld"),
                parent,
                name: name.into(),
                expanded: true,
                kind: ItemKind::Folder,
            });
        });
        self.data.save();
        cx.notify();
    }

    pub fn delete_item(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let was_active = self.active_id();
        let removed_active = was_active
            .as_ref()
            .map(|a| self.ws().map(|w| w.is_descendant(a, id)).unwrap_or(false))
            .unwrap_or(false);
        self.with_ws(|w| {
            w.remove_item(id);
        });
        let alive: Vec<String> = self
            .ws()
            .map(|w| w.items.iter().map(|i| i.id.clone()).collect())
            .unwrap_or_default();
        self.tabs.retain(|t| alive.contains(t));
        self.ws_conns.retain(|k, _| alive.contains(k));
        self.grpc_results.retain(|k, _| alive.contains(k));
        if removed_active {
            self.with_ws(|w| {
                w.active_request = None;
            });
            self.clear_editors(window, cx);
        }
        self.data.save();
        cx.notify();
    }

    pub fn duplicate_item(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let new = self.ws_mut().and_then(|w| w.duplicate_item(id, None));
        if let Some(n) = new {
            let is_req = self
                .ws()
                .and_then(|w| w.item(&n))
                .map(|i| !i.is_folder())
                .unwrap_or(false);
            if is_req {
                self.loaded_req = None;
                self.select_request_force(&n, window, cx);
            }
        }
        self.data.save();
        cx.notify();
    }

    pub fn move_item(&mut self, id: &str, target: &str, window: &mut Window, cx: &mut Context<Self>) {
        if id == target {
            return;
        }
        self.commit(cx);
        let Some(w) = self.ws_mut() else { return };
        let Some(t) = w.item(target).cloned() else { return };
        if t.is_folder() {
            w.move_item(id, Some(t.id.clone()), None);
            if let Some(f) = w.item_mut(&t.id) {
                f.expanded = true;
            }
        } else {
            w.move_item(id, t.parent.clone(), Some(target));
        }
        let _ = window;
        self.data.save();
        cx.notify();
    }

    pub fn move_item_to_root(&mut self, id: &str, cx: &mut Context<Self>) {
        self.commit(cx);
        self.with_ws(|w| {
            w.move_item(id, None, None);
        });
        self.data.save();
        cx.notify();
    }

    pub fn create_workspace(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let w = Workspace::new(name);
        let id = w.id.clone();
        self.data.workspaces.insert(0, w);
        self.data.save();
        self.open_workspace(&id, window, cx);
    }

    /// A new mock server workspace, opened on its routes.
    pub fn create_mock(&mut self, name: &str, window: &mut Window, cx: &mut Context<Self>) {
        let w = Workspace::new_mock(name);
        let id = w.id.clone();
        self.data.workspaces.insert(0, w);
        self.data.save();
        self.open_workspace(&id, window, cx);
        self.mock_inputs[0].update(cx, |s, cx| s.set_value("GET".to_string(), window, cx));
        self.mock_inputs[2].update(cx, |s, cx| s.set_value("200".to_string(), window, cx));
    }

    pub fn import_text(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        // An environment file belongs in the open collection; with none open it becomes a collection of its own.
        if let Some(env) = io::postman_environment(text)
            && let Some(w) = self
                .cur_ws
                .clone()
                .and_then(|id| self.data.workspaces.iter_mut().find(|w| w.id == id))
        {
            let msg = format!("Added environment {} to {}", env.name, w.name);
            w.environments.push(env);
            self.data.save();
            self.modal = None;
            self.toast(msg, cx);
            cx.notify();
            return;
        }
        match io::import_any(text) {
            Ok(ws) => {
                let n = ws.len();
                let first = ws.first().map(|w| w.id.clone());
                for w in ws.into_iter().rev() {
                    self.data.workspaces.insert(0, w);
                }
                self.data.save();
                self.modal = None;
                self.toast(format!("Imported {n} collection{}", if n == 1 { "" } else { "s" }), cx);
                if n == 1
                    && let Some(f) = first
                {
                    self.open_workspace(&f, window, cx);
                }
            }
            Err(e) => self.toast(format!("Import failed: {e}"), cx),
        }
        cx.notify();
    }
}
