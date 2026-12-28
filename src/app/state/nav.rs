//! Navigation: workspace and request selection, tabs, and the save path.

use super::*;

impl Rustomnia {
    pub(crate) fn ws(&self) -> Option<&Workspace> {
        let id = self.cur_ws.as_ref()?;
        self.data.workspaces.iter().find(|w| &w.id == id)
    }

    pub(crate) fn ws_mut(&mut self) -> Option<&mut Workspace> {
        let id = self.cur_ws.clone()?;
        self.data.workspaces.iter_mut().find(|w| w.id == id)
    }

    /// Run `f` on the open workspace, if there is one. The result is `None` when no workspace is open.
    pub(crate) fn with_ws<R>(&mut self, f: impl FnOnce(&mut Workspace) -> R) -> Option<R> {
        self.ws_mut().map(f)
    }

    pub(crate) fn active_id(&self) -> Option<String> {
        self.ws().and_then(|w| w.active_request.clone())
    }

    pub(crate) fn active_req(&self) -> Option<&RequestData> {
        let w = self.ws()?;
        w.item(w.active_request.as_ref()?)?.req()
    }

    pub(crate) fn save(&mut self) {
        self.persist_tabs();
        self.with_ws(|w| {
            w.updated = now_secs();
        });
        self.data.save();
    }

    /// The variables for the workspace as a whole: the base environment and the active environment chain.
    pub(crate) fn env_value(&self) -> serde_json::Value {
        self.env_value_for(None)
    }

    /// The variables a request sees: the base environment, its folders' environments, then the active chain.
    pub(crate) fn env_value_for(&self, request: Option<&str>) -> serde_json::Value {
        let mut env = match self.ws() {
            Some(w) => merged_layers(w.env_layers(request)),
            None => serde_json::json!({}),
        };
        // A runner iteration's data file row comes last, so its variables win.
        if let (Some(row), Some(obj)) = (&self.runner_data, env.as_object_mut()) {
            obj.extend(row.iter().map(|(k, v)| (k.clone(), v.clone())));
        }
        env
    }

    pub(crate) fn toast(&mut self, msg: impl Into<String>, cx: &mut Context<Self>) {
        self.toast = Some(msg.into());
        self.toast_gen += 1;
        let gen_ = self.toast_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(2600)).await;
            let _ = this.update(cx, |t, cx| {
                if t.toast_gen == gen_ {
                    t.toast = None;
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }

    /// Look for a newer release at `url` away from the window's thread, and keep what is found for the status
    /// bar. Nothing is asked when the setting is off.
    pub fn check_for_updates(&mut self, url: &str, cx: &mut Context<Self>) {
        if !self.data.settings.check_updates {
            return;
        }
        let (url, settings) = (url.to_string(), self.data.settings.clone());
        cx.spawn(async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { crate::updates::check(&url, &settings) })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.newer_version = found;
                cx.notify();
            });
        })
        .detach();
    }

    pub(crate) fn open_workspace(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        // Keep this collection's tabs before the switch, so they come back when it is opened again.
        self.persist_tabs();
        self.cur_ws = Some(id.to_string());
        // The tabs that were open in this collection, minus any request that no longer exists.
        self.tabs = self
            .ws()
            .map(|w| {
                w.open_tabs
                    .iter()
                    .filter(|t| w.item(t).is_some_and(|i| !i.is_folder()))
                    .cloned()
                    .collect()
            })
            .unwrap_or_default();
        self.loaded_req = None;
        self.menu = None;
        self.modal = None;
        let active = self.active_id();
        match active {
            Some(a) if self.ws().and_then(|w| w.item(&a)).is_some() => self.select_request(&a, window, cx),
            _ => {
                self.with_ws(|w| {
                    w.active_request = None;
                });
                self.clear_editors(window, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn go_dashboard(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        self.save();
        self.cur_ws = None;
        self.menu = None;
        self.modal = None;
        cx.notify();
    }

    pub(crate) fn clear_editors(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.loaded_req = None;
        self.url.update(cx, |s, cx| s.set_value("", window, cx));
        self.body.update(cx, |s, cx| s.set_value("", window, cx));
        self.params.clear();
        self.headers.clear();
        self.form.clear();
        self.row_subs.clear();
        self.show_response(window, cx);
    }

    pub(crate) fn select_request(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.loaded_req.as_deref() == Some(id) {
            return;
        }
        self.commit(cx);
        let Some(w) = self.ws_mut() else { return };
        let Some(item) = w.item(id) else { return };
        if item.is_folder() {
            return;
        }
        w.active_request = Some(id.to_string());
        if !self.tabs.iter().any(|t| t == id) {
            self.tabs.push(id.to_string());
        }
        self.persist_tabs();
        self.load_request(window, cx);
        self.data.save();
        cx.notify();
    }

    /// Store the open tabs in the collection, so they come back with it.
    pub(crate) fn persist_tabs(&mut self) {
        let tabs = self.tabs.clone();
        self.with_ws(|w| w.open_tabs = tabs);
    }

    pub(crate) fn close_tab(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        let pos = self.tabs.iter().position(|t| t == id);
        self.tabs.retain(|t| t != id);
        if self.active_id().as_deref() == Some(id) {
            let next = pos.and_then(|p| {
                self.tabs
                    .get(p.saturating_sub(if p >= self.tabs.len() { 1 } else { 0 }))
                    .cloned()
            });
            self.commit(cx);
            self.with_ws(|w| {
                w.active_request = next.clone();
            });
            self.loaded_req = None;
            if next.is_some() {
                self.load_request(window, cx);
            } else {
                self.clear_editors(window, cx);
            }
        }
        self.data.save();
        cx.notify();
    }
}
