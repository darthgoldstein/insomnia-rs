//! WebSocket and gRPC panes: connections, messages and method selection.
use super::*;

impl Rustomnia {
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
        let found = tls_for(self.ws(), &url);
        let tls = crate::ws::TlsOptions {
            ca: found.ca,
            client: found.client,
            verify: r.verify_tls,
        };
        self.ws_conns
            .insert(id.clone(), crate::ws::WsConn::connect(url, headers, tls));
        // The view reads the connection log every 100 ms while it is live, then stops polling once it ends.
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_millis(100)).await;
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
    pub(crate) fn ws_remember(&mut self, id: &str, text: String) {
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
                cx.background_executor().timer(Duration::from_millis(100)).await;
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

    /// Compile (and cache) a request's proto files. Reflection is fetched by `grpc_reflect_load`, not here.
    pub fn grpc_ensure(&mut self, r: &RequestData) {
        let key = r.grpc_source_key();
        if r.grpc_reflect || r.grpc_proto.trim().is_empty() || self.grpc_cache.contains_key(&key) {
            return;
        }
        let files = crate::grpc::split_paths(&r.grpc_proto);
        let includes = crate::grpc::split_paths(&r.grpc_includes);
        self.grpc_cache.insert(key, crate::grpc::load_protos(&files, &includes));
    }

    /// Methods of the active request's proto files or server.
    pub fn grpc_methods(&self) -> Vec<crate::grpc::MethodInfo> {
        let key = self.active_req().map(RequestData::grpc_source_key).unwrap_or_default();
        match self.grpc_cache.get(&key) {
            Some(Ok((_, m))) => m.clone(),
            _ => vec![],
        }
    }

    pub fn grpc_note(&self) -> Option<(String, bool)> {
        let r = self.active_req()?;
        if r.grpc_reflect && self.grpc_reflecting.is_some() {
            return Some(("Asking the server for its services…".into(), false));
        }
        let from = if r.grpc_reflect { "the server" } else { "proto" };
        match self.grpc_cache.get(&r.grpc_source_key()) {
            Some(Err(e)) => Some((format!("Could not load {from}: {e}"), true)),
            Some(Ok((_, m))) => Some((format!("Loaded {} methods", m.len()), false)),
            None => None,
        }
    }

    /// (Re)compile the proto files typed into the Proto tab, or ask the server again when the request uses
    /// reflection, and pick the first method when none is selected.
    pub fn grpc_load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(r) = self.active_req().cloned() else { return };
        self.grpc_cache.remove(&r.grpc_source_key());
        if r.grpc_reflect {
            self.grpc_reflect_load(window, cx);
            return;
        }
        self.grpc_ensure(&r);
        self.grpc_pick_first(window, cx);
        self.data.save();
        cx.notify();
    }

    /// Select the first method when the selected one is not among the loaded ones.
    fn grpc_pick_first(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let methods = self.grpc_methods();
        let current = self.active_req().map(|r| r.grpc_method.clone()).unwrap_or_default();
        if !methods.is_empty() && !methods.iter().any(|m| m.path == current) {
            self.grpc_select(0, window, cx);
        }
    }

    /// Choose where the active request's services come from: proto files (`false`) or server reflection (`true`).
    pub fn grpc_set_reflect(&mut self, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        self.mutate_req(cx, |r| r.grpc_reflect = on);
        let loaded = self
            .active_req()
            .is_some_and(|r| self.grpc_cache.contains_key(&r.grpc_source_key()));
        if on && !loaded {
            self.grpc_reflect_load(window, cx);
        }
        cx.notify();
    }

    /// Ask the active request's server for its services through reflection, with the request's metadata and TLS
    /// settings, and keep them for the request.
    pub fn grpc_reflect_load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else { return };
        let Some(r) = self.active_req().cloned() else { return };
        if r.url.trim().is_empty() {
            self.toast("Enter the server address first", cx);
            return;
        }
        let key = r.grpc_source_key();
        let opts = self.grpc_options(&id, &r);
        let addr = interpolate(r.url.trim(), &self.env_value_for(Some(&id)));
        self.grpc_reflecting = Some(key.clone());
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let found = cx
                .background_executor()
                .spawn(async move { crate::grpc::reflect(addr, opts) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.grpc_reflecting = None;
                this.grpc_cache.insert(key, found);
                this.grpc_pick_first(window, cx);
                this.data.save();
                cx.notify();
            });
        })
        .detach();
    }

    /// The metadata and TLS settings a request's calls use: its enabled header rows, the collection's CA and
    /// client certificate, and the request's own certificate switch.
    fn grpc_options(&self, id: &str, r: &RequestData) -> crate::grpc::CallOptions {
        let env = self.env_value_for(Some(id));
        let addr = interpolate(r.url.trim(), &env);
        let tls = tls_for(self.ws(), &addr);
        crate::grpc::CallOptions {
            metadata: r
                .headers
                .iter()
                .filter(|h| h.enabled && !h.name.is_empty())
                .map(|h| (interpolate(&h.name, &env), interpolate(&h.value, &env)))
                .collect(),
            tls: crate::tls::TlsSettings {
                ca: tls.ca,
                client: tls.client,
                verify: r.verify_tls,
            },
        }
    }

    pub fn grpc_select(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let methods = self.grpc_methods();
        let Some(m) = methods.get(i).cloned() else { return };
        self.commit(cx);
        let Some(r) = self.active_req().cloned() else { return };
        let Some(Ok((pool, _))) = self.grpc_cache.get(&r.grpc_source_key()) else {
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
        self.grpc_ensure(&r);
        let (pool, methods) = match self.grpc_cache.get(&r.grpc_source_key()) {
            Some(Ok((p, m))) => (p.clone(), m.clone()),
            _ => {
                let what = if r.grpc_reflect {
                    "Load the server's services first (Proto tab)."
                } else {
                    "Load a .proto file first (Proto tab)."
                };
                self.grpc_results.insert(id, (what.into(), String::new(), true));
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
        self.ws_remember(&id, r.body_text.clone());
        let opts = self.grpc_options(&id, &r);
        if m.client_streaming {
            // Client-streaming and bidirectional calls stay open: Send queues a message into the live call,
            // opening the call first when it is not live.
            // Checked before the call is taken out of the map: once it is out, it no longer counts as live.
            let live = self.grpc_stream_live(&id);
            let stream = match self.grpc_streams.remove(&id) {
                Some(s) if live && s.accepting() => s,
                _ => {
                    self.grpc_stream_tick(id.clone(), window, cx);
                    crate::grpc::GrpcStream::open_with(pool, m.path.clone(), addr, opts)
                }
            };
            stream.send(json);
            self.grpc_streams.insert(id, stream);
            cx.notify();
            return;
        }
        self.grpc_busy.insert(id.clone());
        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        self.grpc_cancel.insert(id.clone(), cancel.clone());
        self.grpc_results
            .insert(id.clone(), (format!("Calling {}…", m.label), String::new(), false));
        self.show_response(window, cx);
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let res = cx
                .background_executor()
                .spawn(async move { crate::grpc::call_with(pool, m.path, addr, json, opts, cancel) })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                this.grpc_busy.remove(&id);
                this.grpc_cancel.remove(&id);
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

    /// Stop the active request's running call: a unary or server-streaming call ends as cancelled, and an open
    /// stream is closed.
    pub fn grpc_cancel(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else { return };
        if let Some(flag) = self.grpc_cancel.get(&id) {
            flag.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        if let Some(s) = self.grpc_streams.get(&id).filter(|_| self.grpc_stream_live(&id)) {
            s.cancel();
        }
        cx.notify();
    }

    /// Put a message from the call's log in the editor, to change it or send it again.
    pub fn grpc_edit_message(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.body.update(cx, |s, cx| s.set_value(text, window, cx));
        self.on_edit(cx);
        cx.notify();
    }

    /// Send a message from the call's log again: into the open call, or as a new call when it has ended.
    pub fn grpc_resend(&mut self, text: String, window: &mut Window, cx: &mut Context<Self>) {
        self.grpc_edit_message(text, window, cx);
        self.grpc_send(window, cx);
    }
}
