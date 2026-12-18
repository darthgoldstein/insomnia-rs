//! Sending requests: scripts, plugins, auth, responses, repeats and the runner.
use super::*;

impl Insomnia {
    pub fn send(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.commit(cx);
        let Some(id) = self.active_id() else { return };
        match self.active_req().map(|r| r.proto) {
            Some(ReqProto::Ws) => {
                // like Insomnia: connect first, then send the message while connected
                if self.ws_open(&id) {
                    self.ws_send(cx);
                } else if !self.ws_live(&id) {
                    self.ws_toggle(window, cx);
                }
                return;
            }
            Some(ReqProto::Grpc) => {
                self.grpc_send(window, cx);
                return;
            }
            _ => {}
        }
        if self.sending.contains(&id) {
            return;
        }
        let Some(mut r) = self.active_req().cloned() else {
            return;
        };
        let plugin_list = plugins::load();
        self.resolve_tags(&mut r, &plugin_list, &self.env_value());
        if r.url.trim().is_empty() {
            self.toast("Enter a URL first", cx);
            return;
        }
        let env = self.env_value();
        let mut prepared = http::prepare(&r, &env);
        let mut pre_log: Vec<(char, String)> = vec![];
        if !plugin_list.is_empty() {
            let out = plugins::request_hooks(
                &plugin_list,
                script::request_json(
                    &prepared.url,
                    &prepared.method,
                    &prepared.headers,
                    &http::body_text(&prepared.body),
                ),
                env.clone(),
            );
            for l in &out.logs {
                pre_log.push(('*', format!("[plugin] {l}")));
            }
            if let Some(e) = &out.error {
                pre_log.push(('!', format!("[plugin] {e}")));
            } else {
                apply_request_json(&mut prepared, &out.request);
                self.apply_env_diff(&env, &out.env);
            }
        }
        if !r.pre_script.trim().is_empty() {
            let input = serde_json::json!({ "request": script::request_json(&prepared.url, &prepared.method, &prepared.headers, &http::body_text(&prepared.body)), "environment": env });
            let out = script::run(&r.pre_script, &input);
            self.apply_env_diff(&env, &out.env);
            script_timeline("pre-request", &out, &mut pre_log);
            if let Some(e) = out.error {
                let res = Response {
                    error: Some(format!("Pre-request script error: {e}")),
                    url: prepared.url.clone(),
                    at: now_secs(),
                    timeline: pre_log,
                    ..Default::default()
                };
                self.on_response(id, res, window, cx);
                return;
            }
            apply_request_json(&mut prepared, &out.request);
        }
        let env_after_pre = self.env_value();
        let post_code = r.post_script.clone();
        let req_snapshot = request_snapshot(&prepared);
        let settings = self.data.settings.clone();
        let jar = self.data.cookies.clone();
        let follow = r.follow_redirects;
        let tls = tls_for(self.ws(), &prepared.url);
        self.sending.insert(id.clone());
        let generation = self.send_gen.entry(id.clone()).or_insert(0);
        *generation += 1;
        let generation = *generation;
        self.resp_tab = RespTab::Preview;
        cx.notify();
        let host = self.host.clone();
        cx.spawn_in(window, async move |this, cx| {
            let (mut res, post) = cx
                .background_executor()
                .spawn(async move {
                    let res = http::send(prepared, &settings, jar, follow, tls, host.as_ref());
                    let mut res = res;
                    if !plugin_list.is_empty() && res.error.is_none() {
                        let o = plugins::response_hooks(
                            &plugin_list,
                            req_snapshot.clone(),
                            response_snapshot(&res),
                            env_after_pre.clone(),
                        );
                        for l in o.logs {
                            res.timeline.push(('*', format!("[plugin] {l}")));
                        }
                        if let Some(e) = o.error {
                            res.timeline.push(('!', format!("[plugin] {e}")));
                        }
                    }
                    let post = if post_code.trim().is_empty() || res.error.is_some() {
                        None
                    } else {
                        let input = serde_json::json!({
                            "request": req_snapshot,
                            "environment": env_after_pre,
                            "response": response_snapshot(&res),
                        });
                        Some((script::run(&post_code, &input), env_after_pre))
                    };
                    (res, post)
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // A cancelled (or superseded) request must not overwrite state.
                if this.send_gen.get(&id) == Some(&generation) {
                    let mut tl = pre_log;
                    tl.append(&mut res.timeline);
                    res.timeline = tl;
                    if let Some((out, before)) = post {
                        this.apply_env_diff(&before, &out.env);
                        script_timeline("after-response", &out, &mut res.timeline);
                        let failed = out.tests.iter().filter(|t| !t.1).count();
                        if !out.tests.is_empty() {
                            this.toast(
                                format!("Tests: {} passed, {} failed", out.tests.len() - failed, failed),
                                cx,
                            );
                        }
                        if let Some(e) = out.error {
                            this.toast(format!("After-response script error: {e}"), cx);
                        }
                    }
                    this.on_response(id, res, window, cx)
                }
            });
        })
        .detach();
    }

    /// Persist `environment.set/unset` calls from a script into the active (or base) environment.
    pub(super) fn apply_env_diff(&mut self, before: &serde_json::Value, after: &serde_json::Value) {
        let Some((changed, removed)) = env_changes(before, after) else {
            return;
        };
        let Some(w) = self.ws_mut() else { return };
        let sub = w
            .active_env
            .clone()
            .and_then(|id| w.environments.iter().position(|e| e.id == id));
        match sub {
            Some(i) => {
                let text = std::mem::take(&mut w.environments[i].data);
                w.environments[i].data = merge_env_text(&text, changed, removed);
            }
            None => {
                let text = std::mem::take(&mut w.base_env);
                w.base_env = merge_env_text(&text, changed, removed);
            }
        }
        self.data.save();
    }

    /// Expand `{% response ... %}` chaining tags using the latest stored responses.
    pub(super) fn resolve_tags(&self, r: &mut RequestData, plugins: &[(String, String)], env: &serde_json::Value) {
        let look = |id: &str| {
            self.responses
                .get(id)
                .cloned()
                .or_else(|| self.history.get(id).and_then(|h| h.first().cloned()))
        };
        let f = |s: &mut String| {
            if s.contains("{%") {
                *s = http::resolve_response_tags(s, &look);
                if !plugins.is_empty() {
                    *s = plugins::expand_tags(s, plugins, env);
                }
            }
        };
        f(&mut r.url);
        f(&mut r.body_text);
        f(&mut r.body_vars);
        for p in r
            .params
            .iter_mut()
            .chain(r.headers.iter_mut())
            .chain(r.body_form.iter_mut())
            .chain(r.path_params.iter_mut())
        {
            f(&mut p.name);
            f(&mut p.value);
        }
        for a in [
            &mut r.auth.a,
            &mut r.auth.b,
            &mut r.auth.c,
            &mut r.auth.d,
            &mut r.auth.e,
            &mut r.auth.f,
        ] {
            f(a);
        }
    }

    pub fn cancel_send(&mut self, cx: &mut Context<Self>) {
        if let Some(id) = self.active_id()
            && self.sending.remove(&id)
        {
            *self.send_gen.entry(id).or_insert(0) += 1;
            self.toast("Request cancelled", cx);
        }
        cx.notify();
    }

    pub fn send_after(&mut self, secs: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.toast(format!("Sending in {secs}s…"), cx);
        cx.spawn_in(window, async move |this, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(secs))
                .await;
            let _ = this.update_in(cx, |this, w, cx| this.send(w, cx));
        })
        .detach();
    }

    pub fn start_repeat(&mut self, secs: u64, window: &mut Window, cx: &mut Context<Self>) {
        self.repeat_gen += 1;
        let g = self.repeat_gen;
        self.repeat_secs = Some(secs);
        self.toast(format!("Repeating every {secs}s — stop it from the Send menu"), cx);
        self.send(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_secs(secs))
                    .await;
                let go = this.update_in(cx, |this, w, cx| {
                    if this.repeat_gen != g {
                        return false;
                    }
                    this.send(w, cx);
                    true
                });
                if !matches!(go, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    pub(super) fn on_response(&mut self, id: String, res: Response, window: &mut Window, cx: &mut Context<Self>) {
        self.sending.remove(&id);
        if self.data.settings.store_cookies {
            for c in &res.cookies {
                if let Some(e) = self
                    .data
                    .cookies
                    .iter_mut()
                    .find(|e| e.domain == c.domain && e.path == c.path && e.name == c.name)
                {
                    e.value = c.value.clone();
                } else {
                    self.data.cookies.push(c.clone());
                }
            }
            self.data.save();
        }
        let h = self.history.entry(id.clone()).or_default();
        h.insert(0, res.clone());
        h.truncate(20);
        self.responses.insert(id.clone(), res);
        if self.active_id().as_deref() == Some(id.as_str()) {
            self.show_response(window, cx);
        }
        cx.notify();
    }

    /// Fill the response viewer for the active request.
    pub fn show_response(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_req().map(|r| r.proto) == Some(ReqProto::Grpc) {
            let text = self
                .active_id()
                .and_then(|id| self.grpc_results.get(&id).map(|r| r.1.clone()))
                .unwrap_or_default();
            self.resp_view.update(cx, |s, cx| {
                s.set_highlighter("json", cx);
                s.set_value(text, window, cx);
            });
            return;
        }
        let (text, lang) = match self.active_id().and_then(|id| self.responses.get(&id)) {
            Some(r) => {
                let filter = self.resp_filter.read(cx).value().to_string();
                let t = if let Some(e) = &r.error {
                    format!("Error: {e}")
                } else if self.resp_raw {
                    r.text()
                } else if !filter.trim().is_empty() {
                    http::json_filter(&r.text(), &filter).unwrap_or_else(|e| e)
                } else {
                    r.pretty()
                };
                let t = if t.len() > 3_000_000 {
                    format!(
                        "{}\n\n… truncated ({} total)",
                        &t[..t
                            .char_indices()
                            .take_while(|(i, _)| *i < 3_000_000)
                            .last()
                            .map(|(i, _)| i)
                            .unwrap_or(0)],
                        crate::ui::format_size(r.size)
                    )
                } else {
                    t
                };
                (t, if self.resp_raw { "plaintext" } else { r.language() })
            }
            None => (String::new(), "plaintext"),
        };
        self.resp_view.update(cx, |s, cx| {
            s.set_highlighter(lang, cx);
            s.set_value(text, window, cx);
        });
    }

    /// Run every request in the collection in order, collecting status and script test results.
    pub fn run_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.runner_running {
            return;
        }
        self.commit(cx);
        let Some(w) = self.ws() else { return };
        let jobs: Vec<(String, String, String)> = w
            .items
            .iter()
            .filter_map(|i| {
                i.req()
                    .filter(|r| r.proto == ReqProto::Http)
                    .map(|r| (i.id.clone(), i.name.clone(), r.method.clone()))
            })
            .collect();
        self.runner.clear();
        self.runner_running = true;
        self.runner_gen += 1;
        let g = self.runner_gen;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            for (id, name, method) in jobs {
                let started = this.update_in(cx, |this, w, cx| {
                    if this.runner_gen != g {
                        return false;
                    }
                    this.select_request_force(&id, w, cx);
                    this.send(w, cx);
                    if !this.sending.contains(&id) {
                        this.runner.push(RunRow {
                            name: name.clone(),
                            method: method.clone(),
                            status: 0,
                            ms: 0,
                            pass: 0,
                            fail: 0,
                            error: Some("skipped (no URL)".into()),
                        });
                    }
                    cx.notify();
                    true
                });
                if !matches!(started, Ok(true)) {
                    break;
                }
                for _ in 0..1200 {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    if matches!(this.update(cx, |this, _| !this.sending.contains(&id)), Ok(true)) {
                        break;
                    }
                }
                let _ = this.update(cx, |this, cx| {
                    if this
                        .runner
                        .last()
                        .map(|r| r.name == name && r.error.as_deref() == Some("skipped (no URL)"))
                        .unwrap_or(false)
                    {
                        return;
                    }
                    let row = match this.responses.get(&id) {
                        Some(r) => RunRow {
                            name: name.clone(),
                            method: method.clone(),
                            status: r.status,
                            ms: r.elapsed_ms,
                            pass: r
                                .timeline
                                .iter()
                                .filter(|(c, l)| *c == '+' && l.starts_with('✓'))
                                .count(),
                            fail: r
                                .timeline
                                .iter()
                                .filter(|(c, l)| *c == '!' && l.starts_with('✗'))
                                .count(),
                            error: r.error.clone(),
                        },
                        None => RunRow {
                            name: name.clone(),
                            method: method.clone(),
                            status: 0,
                            ms: 0,
                            pass: 0,
                            fail: 0,
                            error: Some("no response".into()),
                        },
                    };
                    this.runner.push(row);
                    cx.notify();
                });
            }
            let _ = this.update(cx, |this, cx| {
                this.runner_running = false;
                cx.notify();
            });
        })
        .detach();
    }
}
