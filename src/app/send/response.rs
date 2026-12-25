//! Response bookkeeping: storing results, showing them and the runner.

use super::*;

impl Rustomnia {
    pub(crate) fn on_response(&mut self, id: String, mut res: Response, window: &mut Window, cx: &mut Context<Self>) {
        self.sending.remove(&id);
        // The console keeps what was sent and said, but never the values of secret-looking variables.
        let secrets = secret_values(&self.env_value_for(Some(&id)));
        if !secrets.is_empty() {
            for (_, line) in &mut res.timeline {
                *line = mask_secrets(line, &secrets);
            }
            let sent = String::from_utf8_lossy(&res.sent_body).into_owned();
            res.sent_body = mask_secrets(&sent, &secrets).into_bytes();
        }
        let request_stores = self
            .ws()
            .and_then(|w| w.item(&id))
            .and_then(|i| i.req())
            .is_none_or(|r| r.store_cookies);
        if self.data.settings.store_cookies && request_stores {
            // The jar of the collection the request belongs to, even if another collection is open by now.
            if let Some(w) = self.data.workspaces.iter_mut().find(|w| w.item(&id).is_some()) {
                for c in &res.cookies {
                    match w
                        .cookies
                        .iter_mut()
                        .find(|e| e.domain == c.domain && e.path == c.path && e.name == c.name)
                    {
                        Some(e) => e.value = c.value.clone(),
                        None => w.cookies.push(c.clone()),
                    }
                }
            }
            self.data.save();
        }
        let h = self.history.entry(id.clone()).or_default();
        h.insert(0, res.clone());
        let dropped = if h.len() > 20 { h.split_off(20) } else { Vec::new() };
        self.release_spilled(dropped);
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

    /// The runner's settings as typed: iterations (1 to 1000), delay between requests in ms (up to a minute)
    /// and the rows of its data file, if one is named.
    fn runner_settings(&self, cx: &App) -> Result<(usize, u64, Vec<io::Row>), String> {
        let field = |i: usize| self.runner_inputs[i].read(cx).value().trim().to_string();
        let iterations = match field(0).as_str() {
            "" => 1,
            n => n
                .parse::<usize>()
                .ok()
                .filter(|n| (1..=1000).contains(n))
                .ok_or("Iterations must be a whole number from 1 to 1000.")?,
        };
        let delay = match field(1).as_str() {
            "" => 0,
            n => n
                .parse::<u64>()
                .ok()
                .filter(|n| *n <= 60_000)
                .ok_or("The delay must be a number of milliseconds from 0 to 60000.")?,
        };
        let path = field(2);
        let rows = if path.is_empty() {
            vec![]
        } else {
            let text =
                std::fs::read_to_string(&path).map_err(|e| format!("Could not read the data file {path}: {e}"))?;
            let rows = io::iteration_rows(&text, &path)?;
            if rows.is_empty() {
                return Err(format!("The data file {path} has no rows."));
            }
            rows
        };
        Ok((iterations, delay, rows))
    }

    /// Fill the iteration count from a data file's rows, so each row runs once.
    pub fn runner_use_data_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        let rows = std::fs::read_to_string(&path)
            .map_err(|e| e.to_string())
            .and_then(|t| io::iteration_rows(&t, &path));
        self.runner_inputs[2].update(cx, |s, cx| s.set_value(path, window, cx));
        match rows {
            Ok(rows) if !rows.is_empty() => {
                let n = rows.len().min(1000).to_string();
                self.runner_inputs[0].update(cx, |s, cx| s.set_value(n, window, cx));
            }
            Ok(_) => self.toast("The data file has no rows", cx),
            Err(e) => self.toast(e, cx),
        }
        cx.notify();
    }

    /// Stop a run between requests.
    pub fn runner_stop(&mut self, cx: &mut Context<Self>) {
        self.runner_gen += 1;
        self.runner_running = false;
        self.runner_data = None;
        cx.notify();
    }

    /// Run every HTTP request in the collection in order, as many times as the runner's iteration count, with
    /// a data file row's variables over the environment for each iteration, collecting status and test results.
    pub fn run_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.runner_running {
            return;
        }
        self.commit(cx);
        let (iterations, delay, rows) = match self.runner_settings(cx) {
            Ok(s) => s,
            Err(e) => {
                self.toast(e, cx);
                return;
            }
        };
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
        self.runner_open = None;
        self.runner_iterations = iterations;
        self.runner_running = true;
        self.runner_gen += 1;
        let g = self.runner_gen;
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let mut first = true;
            'run: for iteration in 0..iterations {
                let data = (!rows.is_empty()).then(|| rows[iteration % rows.len()].clone());
                for (id, name, method) in &jobs {
                    if !first && delay > 0 {
                        cx.background_executor().timer(Duration::from_millis(delay)).await;
                    }
                    first = false;
                    let data = data.clone();
                    let started = this.update_in(cx, |this, w, cx| {
                        if this.runner_gen != g {
                            return None;
                        }
                        this.runner_data = data;
                        this.select_request_force(id, w, cx);
                        this.send(w, cx);
                        let sent = this.sending.contains(id);
                        if !sent {
                            this.runner.push(RunRow {
                                error: Some("skipped (no URL)".into()),
                                iteration,
                                ..runner_row(name, method, None)
                            });
                        }
                        cx.notify();
                        Some(sent)
                    });
                    match started {
                        Ok(Some(true)) => {}
                        Ok(Some(false)) => continue,
                        _ => break 'run,
                    }
                    for _ in 0..1200 {
                        cx.background_executor().timer(Duration::from_millis(100)).await;
                        if matches!(this.update(cx, |this, _| !this.sending.contains(id)), Ok(true)) {
                            break;
                        }
                    }
                    let _ = this.update(cx, |this, cx| {
                        if this.runner_gen == g {
                            let row = runner_row(name, method, this.responses.get(id));
                            this.runner.push(RunRow { iteration, ..row });
                            cx.notify();
                        }
                    });
                }
            }
            let _ = this.update(cx, |this, cx| {
                if this.runner_gen == g {
                    this.runner_running = false;
                    this.runner_data = None;
                }
                cx.notify();
            });
        })
        .detach();
    }
}

/// One runner line for a finished request: its status and each script test's result, or "no response" when
/// nothing came back.
pub(crate) fn runner_row(name: &str, method: &str, res: Option<&Response>) -> RunRow {
    let empty = RunRow {
        name: name.to_string(),
        method: method.to_string(),
        status: 0,
        ms: 0,
        pass: 0,
        fail: 0,
        error: Some("no response".into()),
        iteration: 0,
        tests: vec![],
    };
    let Some(r) = res else { return empty };
    let tests: Vec<(bool, String)> = r
        .timeline
        .iter()
        .filter_map(|(c, l)| match (c, l.strip_prefix('✓'), l.strip_prefix('✗')) {
            ('+', Some(t), _) => Some((true, t.trim().to_string())),
            ('!', _, Some(t)) => Some((false, t.trim().to_string())),
            _ => None,
        })
        .collect();
    RunRow {
        status: r.status,
        ms: r.elapsed_ms,
        pass: tests.iter().filter(|t| t.0).count(),
        fail: tests.iter().filter(|t| !t.0).count(),
        error: r.error.clone(),
        tests,
        ..empty
    }
}

#[cfg(test)]
mod runner_row_tests {
    use super::*;

    #[core::prelude::v1::test]
    fn a_missing_response_is_reported_as_such() {
        let row = runner_row("Ping", "GET", None);
        assert_eq!(row.error.as_deref(), Some("no response"));
        assert_eq!((row.status, row.pass, row.fail), (0, 0, 0));
    }

    #[core::prelude::v1::test]
    fn a_response_is_counted_by_its_test_lines() {
        let res = Response {
            status: 201,
            elapsed_ms: 7,
            timeline: vec![
                ('+', "✓ one".into()),
                ('+', "✓ two".into()),
                ('!', "✗ three".into()),
                ('<', "✓ not a test line".into()),
            ],
            error: Some("boom".into()),
            ..Response::default()
        };
        let row = runner_row("Ping", "POST", Some(&res));
        assert_eq!((row.status, row.ms, row.pass, row.fail), (201, 7, 2, 1));
        assert_eq!(row.error.as_deref(), Some("boom"));
        assert_eq!(row.method, "POST");
    }
}

impl Rustomnia {
    /// Delete the spilled body files of responses that have left the history. A file is kept while any history
    /// entry or shown response still uses it, so a response that was shown again is not lost.
    pub(crate) fn release_spilled(&self, gone: Vec<Response>) {
        for r in gone {
            let Some(path) = r.body_file else { continue };
            let still_used = self
                .history
                .values()
                .flatten()
                .chain(self.responses.values())
                .any(|x| x.body_file.as_ref() == Some(&path));
            if !still_used {
                let _ = std::fs::remove_file(path);
            }
        }
    }
}

#[cfg(test)]
mod release_tests {
    use crate::http::Response;
    use crate::view_tests::{act, open_app};
    use gpui::TestAppContext;

    fn spilled(path: &std::path::Path) -> Response {
        Response {
            body_file: Some(path.to_path_buf()),
            ..Response::default()
        }
    }

    #[gpui::test]
    fn a_dropped_spill_file_is_deleted_unless_something_still_uses_it(cx: &mut TestAppContext) {
        let (window, mut vcx) = open_app(cx);
        let dir = crate::model::app_dir().join("responses");
        std::fs::create_dir_all(&dir).expect("folder");
        let kept = dir.join("release-kept.bin");
        let gone = dir.join("release-gone.bin");
        std::fs::write(&kept, b"kept").expect("write");
        std::fs::write(&gone, b"gone").expect("write");
        let r_kept = spilled(&kept);
        let r_gone = spilled(&gone);
        act(window, &mut vcx, |app, _, _| {
            app.history.insert("req".into(), vec![r_kept.clone()]);
            app.release_spilled(vec![r_gone.clone(), r_kept.clone()]);
        });
        assert!(!gone.exists(), "a file no history entry uses is deleted");
        assert!(kept.exists(), "a file a history entry still uses is kept");
        let _ = std::fs::remove_file(kept);
    }
}
