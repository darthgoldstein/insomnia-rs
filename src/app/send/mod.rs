//! Sending requests: scripts, plugins, auth, responses, repeats and the runner.

mod env;
mod response;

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
}
