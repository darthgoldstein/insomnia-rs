//! WebSocket and gRPC panes: connections, messages and method selection.
use super::*;

impl Insomnia {
    pub fn ws_live(&self, id: &str) -> bool {
        self.ws_conns
            .get(id)
            .map(|c| !c.done.load(std::sync::atomic::Ordering::SeqCst))
            .unwrap_or(false)
    }

    pub fn ws_open(&self, id: &str) -> bool {
        self.ws_conns
            .get(id)
            .map(|c| c.open.load(std::sync::atomic::Ordering::SeqCst))
            .unwrap_or(false)
    }

    /// Connect the active WebSocket request, or disconnect it when already live.
    pub fn ws_toggle(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        if self.ws_live(&id) {
            self.ws_conns.remove(&id);
            cx.notify();
            return;
        }
        self.ws_conns.remove(&id);
        let Some(r) = self.active_req().cloned() else { return };
        if r.url.trim().is_empty() {
            self.toast("Enter a ws:// or wss:// URL", cx);
            return;
        }
        let env = self.env_value();
        let url = interpolate(r.url.trim(), &env);
        let headers: Vec<(String, String)> = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.name.is_empty())
            .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
            .collect();
        // The connection thread signals `wake_rx` on every log entry, so the view repaints only when something changed.
        // The channel closes when the thread ends, which also ends this task.
        let (wake_tx, mut wake_rx) = futures::channel::mpsc::unbounded::<()>();
        self.ws_conns
            .insert(id.clone(), crate::ws::WsConn::connect(url, headers, wake_tx));
        cx.spawn_in(window, async move |this, cx| {
            use futures::StreamExt;
            while wake_rx.next().await.is_some() {
                let alive = this.update_in(cx, |this, _w, cx| {
                    cx.notify();
                    this.ws_live(&id)
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
            let _ = this.update_in(cx, |_, _, cx| cx.notify());
        })
        .detach();
        cx.notify();
    }

    /// Send the message editor's text over the active WebSocket.
    pub fn ws_send(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        let Some(m) = self.active_req().map(|r| r.body_text.clone()) else {
            return;
        };
        if m.is_empty() {
            self.toast("Type a message first", cx);
            return;
        }
        if self.ws_open(&id) {
            let m = interpolate(&m, &self.env_value());
            if let Some(c) = self.ws_conns.get(&id) {
                c.send(m);
            }
            cx.notify();
        } else {
            self.toast("Not connected", cx);
        }
    }

    /// Compile (and cache) a `.proto` file.
    pub fn grpc_ensure(&mut self, path: &str) {
        if path.is_empty() || self.grpc_cache.contains_key(path) {
            return;
        }
        self.grpc_cache.insert(path.to_string(), crate::grpc::load_proto(path));
    }

    /// Methods of the active request's proto file.
    pub fn grpc_methods(&self) -> Vec<crate::grpc::MethodInfo> {
        let path = self.active_req().map(|r| r.grpc_proto.clone()).unwrap_or_default();
        match self.grpc_cache.get(&path) {
            Some(Ok((_, m))) => m.clone(),
            _ => vec![],
        }
    }

    pub fn grpc_note(&self) -> Option<(String, bool)> {
        let path = self.active_req().map(|r| r.grpc_proto.clone()).unwrap_or_default();
        match self.grpc_cache.get(&path) {
            Some(Err(e)) => Some((format!("Could not load proto: {e}"), true)),
            Some(Ok((_, m))) => Some((format!("Loaded {} methods", m.len()), false)),
            None => None,
        }
    }

    /// (Re)compile the proto file typed into the Proto tab and pick its first method when none is selected.
    pub fn grpc_load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let path = self.grpc_input.read(cx).value().trim().to_string();
        self.grpc_cache.remove(&path);
        self.commit(cx);
        self.grpc_ensure(&path);
        let methods = self.grpc_methods();
        let current = self.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default();
        if !methods.is_empty() && !methods.iter().any(|m| m.path == current) {
            self.grpc_select(0, window, cx);
        }
        self.data.save();
        cx.notify();
    }

    pub fn grpc_select(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let methods = self.grpc_methods();
        let Some(m) = methods.get(i).cloned() else { return };
        self.commit(cx);
        let Some(r) = self.active_req().cloned() else { return };
        let Some(Ok((pool, _))) = self.grpc_cache.get(&r.grpc_proto) else {
            return;
        };
        let old_tpl = if r.grpc_method.is_empty() {
            String::new()
        } else {
            crate::grpc::request_template(pool, &r.grpc_method)
        };
        let tpl = crate::grpc::request_template(pool, &m.path);
        let replace = r.body_text.trim().is_empty() || r.body_text == old_tpl;
        self.mutate_req(cx, |r| {
            r.grpc_method = m.path.clone();
            if replace {
                r.body_text = tpl.clone();
            }
        });
        if replace {
            self.body.update(cx, |s, cx| s.set_value(tpl, window, cx));
        }
        cx.notify();
    }

    pub fn grpc_send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        let Some(r) = self.active_req().cloned() else { return };
        if self.grpc_busy.contains(&id) {
            return;
        }
        self.grpc_ensure(&r.grpc_proto);
        let (pool, methods) = match self.grpc_cache.get(&r.grpc_proto) {
            Some(Ok((p, m))) => (p.clone(), m.clone()),
            _ => {
                self.grpc_results.insert(
                    id,
                    ("Load a .proto file first (Proto tab).".into(), String::new(), true),
                );
                self.show_response(window, cx);
                cx.notify();
                return;
            }
        };
        let Some(m) = methods.iter().find(|m| m.path == r.grpc_method).cloned() else {
            self.grpc_results
                .insert(id, ("Pick a method first (Proto tab).".into(), String::new(), true));
            self.show_response(window, cx);
            cx.notify();
            return;
        };
        if r.url.trim().is_empty() {
            self.toast("Enter the server address first", cx);
            return;
        }
        let env = self.env_value();
        let json = interpolate(&r.body_text, &env);
        let addr = interpolate(r.url.trim(), &env);
        let meta: Vec<(String, String)> = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.name.is_empty())
            .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
            .collect();
        self.grpc_busy.insert(id.clone());
        self.grpc_results
            .insert(id.clone(), (format!("Calling {}…", m.label), String::new(), false));
        self.show_response(window, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::grpc::call(pool, m.path, addr, json, meta) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.grpc_busy.remove(&id);
                let out = match res {
                    Ok(r) => (
                        format!(
                            "{}{} · {} ms",
                            r.status,
                            if r.detail.is_empty() {
                                String::new()
                            } else {
                                format!(" — {}", r.detail)
                            },
                            r.elapsed_ms
                        ),
                        r.messages.join("\n\n"),
                        r.status != "Ok",
                    ),
                    Err(e) => ("Error".to_string(), e, true),
                };
                this.grpc_results.insert(id, out);
                this.show_response(window, cx);
                cx.notify();
            });
        })
        .detach();
    }
}
