//! Key/value rows (headers, params, form fields), bulk editing, and URL autocomplete.
use super::*;

impl Insomnia {
    pub fn make_rows(&mut self, pairs: &[Pair], window: &mut Window, cx: &mut Context<Self>) -> Vec<KvRow> {
        pairs.iter().map(|p| self.make_row(p, window, cx)).collect()
    }

    pub(super) fn make_row(&mut self, p: &Pair, window: &mut Window, cx: &mut Context<Self>) -> KvRow {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Name")
                .default_value(p.name.clone())
        });
        let value = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Value")
                .default_value(p.value.clone())
        });
        let desc = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Description")
                .default_value(p.description.clone())
        });
        KvRow {
            id: p.id.clone(),
            name,
            value,
            desc,
            enabled: p.enabled,
        }
    }

    pub fn rebuild_row_subs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.row_subs.clear();
        let mut ents = vec![];
        for r in self.params.iter().chain(self.headers.iter()).chain(self.form.iter()) {
            ents.push(r.name.clone());
            ents.push(r.value.clone());
            ents.push(r.desc.clone());
        }
        for e in ents {
            let s = cx.subscribe_in(&e, window, |this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.on_edit(cx);
                }
            });
            self.row_subs.push(s);
        }
    }

    /// Keep one value input per `:name` path segment in the URL.
    pub fn sync_path_rows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().to_string();
        let names = path_param_names(&url);
        let saved: Vec<Pair> = self.active_req().map(|r| r.path_params.clone()).unwrap_or_default();
        let mut rows: Vec<(String, Entity<InputState>)> = vec![];
        for n in &names {
            if let Some(existing) = self.path_rows.iter().find(|(x, _)| x == n) {
                rows.push(existing.clone());
            } else {
                let v = saved
                    .iter()
                    .find(|p| &p.name == n)
                    .map(|p| p.value.clone())
                    .unwrap_or_default();
                let e = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("Parameter value")
                        .default_value(v)
                });
                rows.push((n.clone(), e));
            }
        }
        let changed = rows.len() != self.path_rows.len()
            || rows
                .iter()
                .zip(self.path_rows.iter())
                .any(|(a, b)| a.1.entity_id() != b.1.entity_id());
        self.path_rows = rows;
        if changed {
            self.path_subs.clear();
            let ents: Vec<_> = self.path_rows.iter().map(|(_, e)| e.clone()).collect();
            for e in ents {
                let s = cx.subscribe_in(&e, window, |this, _, ev: &InputEvent, _w, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.on_edit(cx);
                    }
                });
                self.path_subs.push(s);
            }
            cx.notify();
        }
    }

    /// Typing into the trailing blank row turns it into a real row.
    pub fn promote_blank(&mut self, kind: KvKind, which: usize, window: &mut Window, cx: &mut Context<Self>) {
        let idx = match kind {
            KvKind::Params => 0,
            KvKind::Headers => 1,
            KvKind::Form => 2,
        };
        let (bn, bv) = (self.blanks[idx].name.clone(), self.blanks[idx].value.clone());
        let name = bn.read(cx).value().to_string();
        let value = bv.read(cx).value().to_string();
        if name.is_empty() && value.is_empty() {
            return;
        }
        let row = self.make_row(&Pair::new(&name, &value), window, cx);
        let focus = if which == 0 {
            row.name.clone()
        } else {
            row.value.clone()
        };
        self.rows_mut(kind).push(row);
        bn.update(cx, |s, cx| s.set_value("", window, cx));
        bv.update(cx, |s, cx| s.set_value("", window, cx));
        self.rebuild_row_subs(window, cx);
        focus.update(cx, |s, cx| s.focus(window, cx));
        self.on_edit(cx);
        cx.notify();
    }

    pub fn delete_all_rows(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        self.rows_mut(kind).clear();
        self.rebuild_row_subs(window, cx);
        self.on_edit(cx);
    }

    /// Switch between the table and the `name: value` bulk editor.
    pub fn toggle_bulk(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        if !self.bulk {
            self.commit(cx);
            let text = self
                .read_rows(kind, cx)
                .iter()
                .map(|p| format!("{}{}: {}", if p.enabled { "" } else { "//" }, p.name, p.value))
                .collect::<Vec<_>>()
                .join("\n");
            self.bulk_editor.update(cx, |s, cx| s.set_value(text, window, cx));
            self.bulk = true;
        } else {
            self.bulk = false;
            if let Some(r) = self.active_req().cloned() {
                let pairs = if kind == KvKind::Params { r.params } else { r.headers };
                let rows = self.make_rows(&pairs, window, cx);
                *self.rows_mut(kind) = rows;
                self.rebuild_row_subs(window, cx);
            }
        }
        cx.notify();
    }

    pub(crate) fn on_bulk_change(&mut self, cx: &mut Context<Self>) {
        if !self.bulk {
            return;
        }
        let kind = if self.req_tab == ReqTab::Headers {
            KvKind::Headers
        } else {
            KvKind::Params
        };
        let text = self.bulk_editor.read(cx).value().to_string();
        let old: Vec<Pair> = self
            .active_req()
            .map(|r| {
                if kind == KvKind::Params {
                    r.params.clone()
                } else {
                    r.headers.clone()
                }
            })
            .unwrap_or_default();
        let mut pairs = vec![];
        for (i, line) in text.lines().filter(|l| !l.trim().is_empty()).enumerate() {
            let (enabled, line) = match line.strip_prefix("//") {
                Some(l) => (false, l),
                None => (true, line),
            };
            let (n, v) = line.split_once(':').unwrap_or((line, ""));
            let mut p = Pair::new(n.trim(), v.trim());
            p.enabled = enabled;
            if let Some(o) = old.get(i) {
                p.id = o.id.clone();
                p.description = o.description.clone();
            }
            pairs.push(p);
        }
        if let Some(id) = self.active_id()
            && let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| i.req_mut())
        {
            if kind == KvKind::Params {
                r.params = pairs;
            } else {
                r.headers = pairs;
            }
        }
        self.data.save();
        cx.notify();
    }

    /// "Import from URL": move the URL's query string into the params table.
    pub fn import_query_from_url(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let url = self.url.read(cx).value().to_string();
        let Some((base, q)) = url.split_once('?') else {
            self.toast("The URL has no query string", cx);
            return;
        };
        let (base, q) = (base.to_string(), q.split('#').next().unwrap_or("").to_string());
        for kv in q.split('&').filter(|s| !s.is_empty()) {
            let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
            let row = self.make_row(&Pair::new(k, v), window, cx);
            self.params.push(row);
        }
        self.url.update(cx, |s, cx| s.set_value(base, window, cx));
        self.rebuild_row_subs(window, cx);
        self.on_edit(cx);
    }

    pub fn rows_mut(&mut self, kind: KvKind) -> &mut Vec<KvRow> {
        match kind {
            KvKind::Params => &mut self.params,
            KvKind::Headers => &mut self.headers,
            KvKind::Form => &mut self.form,
        }
    }

    pub fn rows(&self, kind: KvKind) -> &Vec<KvRow> {
        match kind {
            KvKind::Params => &self.params,
            KvKind::Headers => &self.headers,
            KvKind::Form => &self.form,
        }
    }

    pub fn add_row(&mut self, kind: KvKind, window: &mut Window, cx: &mut Context<Self>) {
        let row = self.make_row(&Pair::new("", ""), window, cx);
        let focus = row.name.clone();
        self.rows_mut(kind).push(row);
        self.rebuild_row_subs(window, cx);
        focus.update(cx, |s, cx| s.focus(window, cx));
        self.on_edit(cx);
        cx.notify();
    }

    pub fn remove_row(&mut self, kind: KvKind, idx: usize, window: &mut Window, cx: &mut Context<Self>) {
        let rows = self.rows_mut(kind);
        if idx < rows.len() {
            rows.remove(idx);
        }
        self.rebuild_row_subs(window, cx);
        self.on_edit(cx);
        cx.notify();
    }

    pub fn toggle_row(&mut self, kind: KvKind, idx: usize, cx: &mut Context<Self>) {
        if let Some(r) = self.rows_mut(kind).get_mut(idx) {
            r.enabled = !r.enabled;
        }
        self.on_edit(cx);
        cx.notify();
    }

    pub(super) fn read_rows(&self, kind: KvKind, cx: &App) -> Vec<Pair> {
        self.rows(kind)
            .iter()
            .map(|r| Pair {
                id: r.id.clone(),
                name: r.name.read(cx).value().to_string(),
                value: r.value.read(cx).value().to_string(),
                enabled: r.enabled,
                description: r.desc.read(cx).value().to_string(),
            })
            .collect()
    }

    /// Called whenever an editor changes.
    /// Re-derive the variable pills of the URL field from its text.
    pub fn refresh_url_pills(&mut self, cx: &mut Context<Self>) {
        let text = self.url.read(cx).value().to_string();
        let content = pillify(&text, &self.env_value());
        self.url.update(cx, |s, cx| {
            let _ = s.set_tokens(content, cx);
        });
    }

    /// Offer environment variables while the cursor sits inside an unfinished `{{`.
    pub fn update_autocomplete(&mut self, cx: &mut Context<Self>) {
        let text = self.url.read(cx).value().to_string();
        let cursor = self.url.read(cx).cursor().min(text.len());
        let before = &text[..cursor];
        let ac = (|| {
            // The nearer of an unfinished `{{` and `{%` is the one being completed.
            let (start, tag) = match (before.rfind("{{"), before.rfind("{%")) {
                (Some(v), Some(t)) if t > v => (t, true),
                (Some(v), _) => (v, false),
                (None, Some(t)) => (t, true),
                (None, None) => return None,
            };
            let close = if tag { "%}" } else { "}}" };
            if before[start..].contains(close) {
                return None;
            }
            let query = before[start + 2..].trim().trim_start_matches("_.").to_lowercase();
            let items: Vec<String> = if tag {
                crate::model::BUILT_IN_TAGS
                    .iter()
                    .filter(|t| t.contains(&query))
                    .map(|t| t.to_string())
                    .collect()
            } else {
                let mut all = vec![];
                env_paths(&self.env_value(), "", 0, &mut all);
                all.sort();
                all.into_iter()
                    .filter(|p| p.trim_start_matches("_.").to_lowercase().contains(&query))
                    .take(8)
                    .collect()
            };
            (!items.is_empty()).then_some(Autocomplete {
                items,
                sel: 0,
                start,
                tag,
            })
        })();
        self.ac = ac;
        cx.notify();
    }

    /// Insert the chosen variable in place of the unfinished `{{ …`.
    pub fn accept_autocomplete(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ac) = self.ac.take() else { return };
        let Some(name) = ac.items.get(i).cloned() else { return };
        let text = self.url.read(cx).value().to_string();
        let cursor = self.url.read(cx).cursor().min(text.len());
        if ac.start > cursor {
            return;
        }
        let (open, close) = if ac.tag { ("{%", "%}") } else { ("{{", "}}") };
        let ins = format!("{open} {name} {close}");
        let after = text[cursor..].strip_prefix(close).unwrap_or(&text[cursor..]);
        let new_text = format!("{}{}{}", &text[..ac.start], ins, after);
        let caret = ac.start + ins.len();
        let units = new_text[..caret].encode_utf16().count() as u32;
        let content = pillify(&new_text, &self.env_value());
        self.url.update(cx, |s, cx| {
            s.set_value(content, window, cx);
            s.set_cursor_position(
                gpui_component::input::Position {
                    line: 0,
                    character: units,
                },
                window,
                cx,
            );
        });
        self.on_edit(cx);
        self.sync_path_rows(window, cx);
        cx.notify();
    }
}
