//! Editor sync: loads a request into the editors and commits edits back to data.

use super::*;

/// How long typing must pause before it is written to disk.
const SAVE_AFTER_TYPING: Duration = Duration::from_millis(400);

impl Rustomnia {
    /// Populate editors from the active request.
    pub(crate) fn load_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.active_id() else {
            self.clear_editors(window, cx);
            return;
        };
        let Some(r) = self.active_req().cloned() else {
            self.clear_editors(window, cx);
            return;
        };
        self.loaded_req = Some(id);
        self.url.update(cx, |s, cx| s.set_value(r.url.clone(), window, cx));
        self.ac = None;
        self.refresh_url_pills(cx);
        let lang = match r.proto {
            ReqProto::Http => r.body_kind.language(),
            ReqProto::Grpc => "json",
            ReqProto::Ws => "plaintext",
        };
        self.body.update(cx, |s, cx| {
            s.set_value(r.body_text.clone(), window, cx);
            s.set_highlighter(lang, cx);
        });
        self.grpc_input
            .update(cx, |s, cx| s.set_value(r.grpc_proto.clone(), window, cx));
        self.grpc_include_input
            .update(cx, |s, cx| s.set_value(r.grpc_includes.clone(), window, cx));
        if r.proto == ReqProto::Grpc {
            self.grpc_ensure(&r);
        }
        // keep the selected tab valid for this request type
        if !tab_shown_for(r.proto, self.req_tab) {
            self.req_tab = if r.proto == ReqProto::Grpc && r.grpc_method.is_empty() {
                ReqTab::Proto
            } else {
                ReqTab::Body
            };
        }
        self.gql_vars
            .update(cx, |s, cx| s.set_value(r.body_vars.clone(), window, cx));
        self.docs
            .update(cx, |s, cx| s.set_value(r.description.clone(), window, cx));
        self.pre_script
            .update(cx, |s, cx| s.set_value(r.pre_script.clone(), window, cx));
        self.post_script
            .update(cx, |s, cx| s.set_value(r.post_script.clone(), window, cx));
        self.load_auth(&r.auth, window, cx);
        self.params = self.make_rows(&r.params, window, cx);
        self.headers = self.make_rows(&r.headers, window, cx);
        self.form = self.make_rows(&r.body_form, window, cx);
        self.rebuild_row_subs(window, cx);
        self.bulk = false;
        self.path_rows.clear();
        self.sync_path_rows(window, cx);
        self.show_response(window, cx);
    }

    pub(crate) fn load_auth(&mut self, a: &Auth, window: &mut Window, cx: &mut Context<Self>) {
        self.auth_a.update(cx, |s, cx| s.set_value(a.a.clone(), window, cx));
        self.auth_b.update(cx, |s, cx| s.set_value(a.b.clone(), window, cx));
        self.auth_c.update(cx, |s, cx| s.set_value(a.c.clone(), window, cx));
        self.auth_d.update(cx, |s, cx| s.set_value(a.d.clone(), window, cx));
        self.auth_e.update(cx, |s, cx| s.set_value(a.e.clone(), window, cx));
        self.auth_f.update(cx, |s, cx| s.set_value(a.f.clone(), window, cx));
    }

    pub(crate) fn mutate_req(&mut self, cx: &mut Context<Self>, f: impl FnOnce(&mut RequestData)) {
        self.commit(cx);
        if let Some(id) = self.active_id()
            && let Some(r) = self.ws_mut().and_then(|w| w.item_mut(&id)).and_then(|i| i.req_mut())
        {
            f(r);
        }
        self.data.save();
        cx.notify();
    }

    pub(crate) fn on_edit(&mut self, cx: &mut Context<Self>) {
        self.commit(cx);
        self.save_soon(cx);
        cx.notify();
    }

    /// Save once typing pauses rather than on every key: a save writes the whole data file, which for a
    /// collection of thousands of requests took most of the time each typed character needed to appear.
    pub(crate) fn save_soon(&mut self, cx: &mut Context<Self>) {
        self.save_pending = true;
        self.save_gen += 1;
        let generation = self.save_gen;
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(SAVE_AFTER_TYPING).await;
            this.update(cx, |this, _| {
                if this.save_gen == generation {
                    this.flush_save();
                }
            })
            .ok();
        })
        .detach();
    }

    /// Write any typing still waiting to be saved.
    pub(crate) fn flush_save(&mut self) {
        if std::mem::take(&mut self.save_pending) {
            self.data.save();
        }
    }

    /// Write editor contents back into the model.
    pub(crate) fn commit(&mut self, cx: &mut Context<Self>) {
        let Some(loaded) = self.loaded_req.clone() else { return };
        if self.active_id().as_deref() != Some(loaded.as_str()) {
            return;
        }
        let url = self.url.read(cx).value().to_string();
        let body = self.body.read(cx).value().to_string();
        let vars = self.gql_vars.read(cx).value().to_string();
        let docs = self.docs.read(cx).value().to_string();
        let pre = self.pre_script.read(cx).value().to_string();
        let post = self.post_script.read(cx).value().to_string();
        let (a, b, c) = (
            self.auth_a.read(cx).value().to_string(),
            self.auth_b.read(cx).value().to_string(),
            self.auth_c.read(cx).value().to_string(),
        );
        let (d, e, f) = (
            self.auth_d.read(cx).value().to_string(),
            self.auth_e.read(cx).value().to_string(),
            self.auth_f.read(cx).value().to_string(),
        );
        let params = self.read_rows(KvKind::Params, cx);
        let headers = self.read_rows(KvKind::Headers, cx);
        let form = self.read_rows(KvKind::Form, cx);
        let path_params: Vec<Pair> = self
            .path_rows
            .iter()
            .map(|(n, e)| Pair::new(n, e.read(cx).value().as_ref()))
            .collect();
        let bulk = self.bulk;
        let proto_path = self.grpc_input.read(cx).value().trim().to_string();
        let includes = self.grpc_include_input.read(cx).value().trim().to_string();
        let Some(ws) = self.ws_mut() else { return };
        let Some(item) = ws.item_mut(&loaded) else { return };
        let Some(r) = item.req_mut() else { return };
        if r.proto == ReqProto::Grpc {
            r.grpc_proto = proto_path;
            r.grpc_includes = includes;
        }
        r.url = url;
        r.body_text = body;
        r.body_vars = vars;
        r.description = docs;
        r.pre_script = pre;
        r.post_script = post;
        r.path_params = path_params;
        if !bulk {
            // in bulk mode the model is written by the bulk editor handler instead
            r.params = params;
            r.headers = headers;
        }
        r.body_form = form;
        match r.auth.kind {
            AuthKind::None | AuthKind::Inherit => {}
            AuthKind::Basic | AuthKind::Digest => {
                r.auth.a = a;
                r.auth.b = b;
            }
            AuthKind::Bearer => {
                r.auth.b = b;
                r.auth.c = c;
            }
            AuthKind::ApiKey => {
                r.auth.a = a;
                r.auth.b = b;
            }
            AuthKind::OAuth2 => {
                r.auth.a = a;
                r.auth.b = b;
                r.auth.c = c;
                r.auth.d = d;
                r.auth.e = e;
                r.auth.f = f;
            }
        }
    }

    pub(crate) fn commit_noop(&mut self) {}
    /// Every code editor, so the editor settings reach all of them.
    fn code_editors(&self) -> [&Entity<EditorState>; 12] {
        [
            &self.body,
            &self.gql_vars,
            &self.docs,
            &self.pre_script,
            &self.post_script,
            &self.resp_view,
            &self.modal_editor,
            &self.bulk_editor,
            &self.folder_headers,
            &self.folder_pre,
            &self.folder_post,
            &self.folder_env,
        ]
    }

    /// Bring the code editors in line with the editor settings: text size, tab size, wrapping and line numbers.
    /// Called on each frame; it changes nothing when the settings have not moved.
    pub(crate) fn apply_editor_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // gpui and its components draw animations in their final state while this is set.
        if cx.reduce_motion() != self.data.settings.reduce_motion {
            cx.set_reduce_motion(self.data.settings.reduce_motion);
        }
        let s = &self.data.settings;
        let size = px(s.editor_font_px());
        if gpui_component::Theme::global(cx).mono_font_size != size {
            gpui_component::Theme::global_mut(cx).mono_font_size = size;
        }
        let want = (s.editor_tab_size.clamp(1, 8), s.editor_wrap, s.editor_line_numbers);
        if self.editor_options == Some(want) {
            return;
        }
        self.editor_options = Some(want);
        let (tab_size, wrap, numbers) = want;
        let editors: Vec<Entity<EditorState>> = self.code_editors().into_iter().cloned().collect();
        for e in editors {
            e.update(cx, |e, cx| {
                e.set_tab_size(
                    gpui_component::input::TabSize {
                        tab_size,
                        hard_tabs: false,
                    },
                    cx,
                );
                e.set_soft_wrap(wrap, window, cx);
                e.set_line_number(numbers, window, cx);
            });
        }
    }
}

/// Whether a request tab is shown for a request kind. Mirrors the tab strip in
/// `views/request/tabs/mod.rs`: HTTP has Params, Body, Auth, Headers, Scripts and Docs;
/// WebSocket and gRPC have Message (Body), Headers (Metadata for gRPC), Docs, and gRPC
/// also has Proto.
pub(crate) fn tab_shown_for(proto: ReqProto, tab: ReqTab) -> bool {
    match proto {
        ReqProto::Http => !matches!(tab, ReqTab::Proto),
        ReqProto::Ws => matches!(tab, ReqTab::Body | ReqTab::Headers | ReqTab::Docs),
        ReqProto::Grpc => matches!(tab, ReqTab::Body | ReqTab::Headers | ReqTab::Docs | ReqTab::Proto),
    }
}

#[cfg(test)]
mod tab_rule_tests {
    use super::*;

    #[core::prelude::v1::test]
    fn each_request_kind_shows_only_its_own_tabs() {
        let all = [
            ReqTab::Query,
            ReqTab::Body,
            ReqTab::Auth,
            ReqTab::Headers,
            ReqTab::Scripts,
            ReqTab::Docs,
            ReqTab::Proto,
        ];
        let shown = |proto| {
            all.iter()
                .copied()
                .filter(|t| tab_shown_for(proto, *t))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            shown(ReqProto::Http),
            vec![
                ReqTab::Query,
                ReqTab::Body,
                ReqTab::Auth,
                ReqTab::Headers,
                ReqTab::Scripts,
                ReqTab::Docs
            ]
        );
        assert_eq!(shown(ReqProto::Ws), vec![ReqTab::Body, ReqTab::Headers, ReqTab::Docs]);
        assert_eq!(
            shown(ReqProto::Grpc),
            vec![ReqTab::Body, ReqTab::Headers, ReqTab::Docs, ReqTab::Proto]
        );
    }
}
