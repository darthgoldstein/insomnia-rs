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
        let env = self.env_value_for(Some(&id));
        let url = interpolate(r.url.trim(), &env);
        let headers: Vec<(String, String)> = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.name.is_empty())
            .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
            .collect();
        let tls = crate::ws::TlsOptions {
            ca: self.ws().map(|w| w.ca_cert.clone()).unwrap_or_default(),
            verify: r.ws_verify_tls,
        };
        self.ws_conns
            .insert(id.clone(), crate::ws::WsConn::connect(url, headers, tls));
        // The view reads the connection log every 100 ms while it is live, then stops polling once it ends.
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let alive = this.update_in(cx, |this, _w, cx| {
                    cx.notify();
                    this.ws_live(&id)
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
        cx.notify();
    }

    /// Send the message editor's text over the active WebSocket: as text, or as the bytes of hex text when
    /// the request is in binary mode.
    pub fn ws_send(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        let Some(raw) = self.active_req().map(|r| r.body_text.clone()) else {
            return;
        };
        if raw.is_empty() {
            self.toast("Type a message first", cx);
            return;
        }
        let text = interpolate(&raw, &self.env_value_for(Some(&id)));
        let binary = self.ws_binary.contains(&id);
        let bytes = if binary {
            match crate::ws::parse_hex(&text) {
                Some(b) => Some(b),
                None => {
                    self.toast("Binary messages are hex bytes, such as 01 ff 7a", cx);
                    return;
                }
            }
        } else {
            None
        };
        let live = self
            .ws_conns
            .get(&id)
            .filter(|c| c.open.load(std::sync::atomic::Ordering::SeqCst));
        let Some(c) = live else {
            self.toast("Not connected", cx);
            return;
        };
        match bytes {
            Some(b) => c.send_binary(b),
            None => c.send(text),
        }
        self.ws_remember(&id, raw);
        cx.notify();
    }

    /// Ping the active WebSocket; the pong is logged when it arrives.
    pub fn ws_ping(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else { return };
        match self
            .ws_conns
            .get(&id)
            .filter(|c| c.open.load(std::sync::atomic::Ordering::SeqCst))
        {
            Some(c) => {
                c.ping();
                cx.notify();
            }
            None => self.toast("Not connected", cx),
        }
    }

    /// Set whether the active WebSocket request sends text (`false`) or binary hex (`true`) messages.
    pub fn ws_set_binary(&mut self, on: bool, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else { return };
        if on {
            self.ws_binary.insert(id);
        } else {
            self.ws_binary.remove(&id);
        }
        cx.notify();
    }

    /// Note a sent message for the "recent" row. A repeat of the newest entry is not added again.
    fn ws_remember(&mut self, id: &str, text: String) {
        const KEEP: usize = 20;
        let list = self.ws_history.entry(id.to_string()).or_default();
        if list.last() != Some(&text) {
            list.push(text);
        }
        let extra = list.len().saturating_sub(KEEP);
        list.drain(..extra);
    }

    /// Put a recent message back in the editor.
    pub fn ws_recall(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else { return };
        let Some(text) = self
            .ws_history
            .get(&id)
            .and_then(|l| l.iter().rev().nth(index))
            .cloned()
        else {
            return;
        };
        self.body.update(cx, |s, cx| s.set_value(text, window, cx));
        self.on_edit(cx);
    }

    /// Whether the call for a request is open: connected and not yet finished.
    pub fn grpc_stream_live(&self, id: &str) -> bool {
        self.grpc_streams
            .get(id)
            .is_some_and(|s| !s.done.load(std::sync::atomic::Ordering::SeqCst))
    }

    /// Whether the active request's method is client-streaming (bidirectional included).
    pub fn grpc_active_streams(&self) -> bool {
        let Some(r) = self.active_req() else { return false };
        self.grpc_methods()
            .iter()
            .any(|m| m.path == r.grpc_method && m.client_streaming)
    }

    /// Close the sending side of the active request's call; the server then sends its reply and the call ends.
    pub fn grpc_stream_end(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else { return };
        if let Some(s) = self.grpc_streams.get_mut(&id) {
            s.end();
        }
        cx.notify();
    }

    /// Repaint the stream log every 100 ms until the call ends.
    fn grpc_stream_tick(&self, id: String, window: &mut Window, cx: &mut Context<Self>) {
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(100))
                    .await;
                let alive = this.update_in(cx, |this, _w, cx| {
                    cx.notify();
                    this.grpc_stream_live(&id)
                });
                if !matches!(alive, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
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
        let env = self.env_value_for(Some(&id));
        let json = interpolate(&r.body_text, &env);
        let addr = interpolate(r.url.trim(), &env);
        let meta: Vec<(String, String)> = r
            .headers
            .iter()
            .filter(|h| h.enabled && !h.name.is_empty())
            .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
            .collect();
        if m.client_streaming {
            // Client-streaming and bidirectional calls stay open: Send queues a message into the live call,
            // opening the call first when it is not live.
            let stream = match self.grpc_streams.remove(&id) {
                Some(s) if self.grpc_stream_live(&id) && s.accepting() => s,
                _ => {
                    self.grpc_stream_tick(id.clone(), window, cx);
                    crate::grpc::GrpcStream::open(pool, m.path.clone(), addr, meta)
                }
            };
            stream.send(json);
            self.grpc_streams.insert(id, stream);
            cx.notify();
            return;
        }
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
