//! Construction: builds the initial state and wires editor and input events.

use super::*;

/// Text inputs and code editors created once at startup and shared across the views.
struct Inputs {
    dash_filter: Entity<InputState>,
    resp_filter: Entity<InputState>,
    filter: Entity<InputState>,
    quick_input: Entity<InputState>,
    url: Entity<InputState>,
    auth_a: Entity<InputState>,
    auth_b: Entity<InputState>,
    auth_c: Entity<InputState>,
    auth_d: Entity<InputState>,
    auth_e: Entity<InputState>,
    auth_f: Entity<InputState>,
    modal_input: Entity<InputState>,
    proxy_input: Entity<InputState>,
    grpc_input: Entity<InputState>,
    grpc_include_input: Entity<InputState>,
    git_inputs: Vec<Entity<InputState>>,
    runner_inputs: Vec<Entity<InputState>>,
    mock_inputs: Vec<Entity<InputState>>,
    cert_inputs: Vec<Entity<InputState>>,
    noproxy_input: Entity<InputState>,
    req_proxy_input: Entity<InputState>,
    body: Entity<EditorState>,
    gql_vars: Entity<EditorState>,
    docs: Entity<EditorState>,
    pre_script: Entity<EditorState>,
    post_script: Entity<EditorState>,
    resp_view: Entity<EditorState>,
    modal_editor: Entity<EditorState>,
    bulk_editor: Entity<EditorState>,
    folder_headers: Entity<EditorState>,
    folder_pre: Entity<EditorState>,
    folder_post: Entity<EditorState>,
    folder_env: Entity<EditorState>,
    folder_auth_a: Entity<InputState>,
    folder_auth_b: Entity<InputState>,
}

impl Inputs {
    fn new(window: &mut Window, cx: &mut Context<Rustomnia>) -> Self {
        let input = |cx: &mut Context<Rustomnia>, window: &mut Window, ph: &str| {
            let ph = ph.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph))
        };
        let editor = |cx: &mut Context<Rustomnia>, window: &mut Window, lang: &str, ro: bool| {
            let lang = lang.to_string();
            cx.new(|cx| {
                let mut e = EditorState::new(window, cx).language(lang).searchable(true);
                let _ = ro;
                e = e.line_number(true);
                e
            })
        };
        Self {
            dash_filter: input(cx, window, "Filter collections…"),
            resp_filter: input(cx, window, "$.store.books[*].author"),
            filter: input(cx, window, "Filter"),
            quick_input: input(cx, window, "Find a request by name or URL…"),
            url: input(cx, window, "https://api.example.com/path"),
            auth_a: input(cx, window, ""),
            auth_b: input(cx, window, ""),
            auth_c: input(cx, window, ""),
            auth_d: input(cx, window, ""),
            auth_e: input(cx, window, ""),
            auth_f: input(cx, window, ""),
            modal_input: input(cx, window, "Name"),
            proxy_input: input(cx, window, "http://host:port"),
            grpc_input: input(cx, window, "/path/to/service.proto; /path/to/other.proto"),
            grpc_include_input: input(
                cx,
                window,
                "Import folders, such as /path/to/protos; /path/to/third_party",
            ),
            git_inputs: vec![
                input(cx, window, "Path to a local git repository"),
                input(cx, window, "Commit message"),
                input(cx, window, "New branch name"),
                input(cx, window, "User name for the remote"),
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("Token or password")
                        .masked(true)
                }),
            ],
            runner_inputs: vec![
                input(cx, window, "1"),
                input(cx, window, "0"),
                input(cx, window, "Optional CSV or JSON file, one row per iteration"),
            ],
            mock_inputs: vec![
                input(cx, window, "GET"),
                input(cx, window, "/path/:id"),
                input(cx, window, "200"),
            ],
            cert_inputs: vec![
                input(
                    cx,
                    window,
                    "Path to a CA bundle (PEM) trusted for every request in this collection",
                ),
                input(cx, window, "Host, e.g. api.example.com or *.corp.net:8443"),
                input(cx, window, "Certificate file (PEM), or a .p12 or .pfx bundle"),
                input(
                    cx,
                    window,
                    "Private key file (PEM); leave empty for a .p12 or .pfx bundle",
                ),
                cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder("Passphrase, if the key or bundle has one")
                        .masked(true)
                }),
            ],
            noproxy_input: input(cx, window, "localhost,127.0.0.1"),
            req_proxy_input: input(cx, window, "http://host:port"),
            body: editor(cx, window, "json", false),
            gql_vars: editor(cx, window, "json", false),
            docs: editor(cx, window, "markdown", false),
            pre_script: editor(cx, window, "javascript", false),
            post_script: editor(cx, window, "javascript", false),
            resp_view: editor(cx, window, "json", true),
            modal_editor: editor(cx, window, "json", false),
            bulk_editor: editor(cx, window, "plaintext", false),
            folder_headers: editor(cx, window, "plaintext", false),
            folder_pre: editor(cx, window, "javascript", false),
            folder_post: editor(cx, window, "javascript", false),
            folder_env: editor(cx, window, "json", false),
            folder_auth_a: input(cx, window, "Username"),
            folder_auth_b: input(cx, window, "Password or token"),
        }
    }
}

impl Rustomnia {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (mut data, startup_notice) = Data::load();
        let sys_dark = matches!(
            window.appearance(),
            WindowAppearance::Dark | WindowAppearance::VibrantDark
        );
        let pal0 = Pal::by_name(&effective_theme(&data.settings, sys_dark));
        let dark = pal0.dark;
        if data.workspaces.is_empty() {
            data = seed_data(data);
        }
        gpui_component::Theme::change(
            if dark {
                gpui_component::ThemeMode::Dark
            } else {
                gpui_component::ThemeMode::Light
            },
            Some(window),
            cx,
        );
        apply_theme(&pal0, cx);

        let Inputs {
            dash_filter,
            resp_filter,
            filter,
            quick_input,
            url,
            auth_a,
            auth_b,
            auth_c,
            auth_d,
            auth_e,
            auth_f,
            modal_input,
            proxy_input,
            grpc_input,
            grpc_include_input,
            git_inputs,
            runner_inputs,
            mock_inputs,
            cert_inputs,
            noproxy_input,
            req_proxy_input,
            body,
            gql_vars,
            docs,
            pre_script,
            post_script,
            resp_view,
            modal_editor,
            bulk_editor,
            folder_headers,
            folder_pre,
            folder_post,
            folder_env,
            folder_auth_a,
            folder_auth_b,
        } = Inputs::new(window, cx);
        let cookie_inputs = ["example.com", "/", "name", "value"]
            .map(|ph| cx.new(|cx| InputState::new(window, cx).placeholder(ph)))
            .to_vec();
        let body_hints = std::rc::Rc::new(std::cell::RefCell::new(BodyHints::default()));
        let provider = std::rc::Rc::new(BodyCompletions {
            hints: body_hints.clone(),
        });
        body.update(cx, |e, _| e.lsp_mut().completion_provider = Some(provider));

        let mut app = Rustomnia {
            host: std::sync::Arc::new(crate::platform::System),
            pal: pal0,
            data,
            cur_ws: None,
            dash_filter,
            filter,
            quick_input,
            sidebar_visible: true,
            tabs: vec![],
            blanks: vec![],
            show_desc: false,
            bulk: false,
            bulk_editor,
            path_rows: vec![],
            path_subs: vec![],
            resp_filter,
            url,
            body,
            gql_vars,
            docs,
            pre_script,
            post_script,
            script_post: false,
            auth_a,
            auth_b,
            auth_c,
            auth_d,
            auth_e,
            auth_f,
            params: vec![],
            headers: vec![],
            form: vec![],
            loaded_req: None,
            req_tab: ReqTab::Body,
            resp_tab: RespTab::Preview,
            resp_raw: false,
            console_full: false,
            resp_view,
            responses: HashMap::new(),
            pdf_preview: None,
            body_hints,
            gql_schemas: HashMap::new(),
            gql_fetching: None,
            editor_options: None,
            req_proxy_custom: false,
            pill_edit: None,
            ac_shown: false,
            cookie_edit: None,
            cookie_inputs,
            sending: HashSet::new(),
            send_gen: HashMap::new(),
            history: HashMap::new(),
            repeat_gen: 0,
            plugin_dir: plugins::dir(),
            repeat_secs: None,
            menu: None,
            modal: None,
            modal_input,
            proxy_input,
            cert_inputs,
            mock_inputs,
            mock: None,
            mock_ws: None,
            ws_conns: HashMap::new(),
            ws_binary: HashSet::new(),
            ws_history: HashMap::new(),
            log_list: {
                let list = ListState::new(0, ListAlignment::Top, px(400.));
                list.set_follow_mode(FollowMode::Tail);
                list
            },
            log_key: 0,
            grpc_streams: HashMap::new(),
            grpc_input,
            grpc_include_input,
            ac: None,
            grpc_cache: HashMap::new(),
            grpc_busy: HashSet::new(),
            grpc_reflecting: None,
            grpc_cancel: HashMap::new(),
            grpc_results: HashMap::new(),
            runner: vec![],
            runner_running: false,
            runner_gen: 0,
            runner_inputs,
            runner_data: None,
            runner_iterations: 1,
            runner_open: None,
            git_inputs,
            git_log: String::new(),
            git_branches: None,
            git_diff: None,
            noproxy_input,
            req_proxy_input,
            modal_editor,
            folder_headers,
            folder_pre,
            folder_post,
            folder_env,
            folder_auth_a,
            folder_auth_b,
            folder_auth_kind: AuthKind::None,
            code_lang: 0,
            env_sel: None,
            env_error: None,
            toast: startup_notice,
            pill_preview: None,
            toast_gen: 0,
            newer_version: None,
            save_gen: 0,
            save_pending: false,
            drag: None,
            subs: vec![],
            row_subs: vec![],
            focus: cx.focus_handle(),
            shortcut_capture: None,
        };
        for _ in 0..3 {
            let blank = app.make_row(&Pair::new("", ""), window, cx);
            app.blanks.push(blank);
        }
        app.wire(window, cx);
        app
    }

    /// Subscribe to the long-lived editors.
    pub(crate) fn wire(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // Typing still waiting to be saved is written when the window goes away (and by the Quit action).
        cx.on_release(|this, _| this.flush_save()).detach();
        self.wire_theme(window, cx);
        self.wire_request_inputs(window, cx);
        self.wire_settings_inputs(window, cx);
    }

    /// Re-theme when the system appearance changes while auto theme is on.
    fn wire_theme(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let me = cx.entity();
        let sub = window.observe_window_appearance(move |window, cx| {
            me.update(cx, |this, cx| this.on_system_appearance(window, cx));
        });
        self.subs.push(sub);
    }

    /// The system appearance changed: re-theme when auto theme is on.
    pub(crate) fn on_system_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.data.settings.auto_theme {
            self.refresh_theme(window, cx);
        }
    }

    /// Editors and inputs of the request pane: URL, auth, bodies, key/value blanks, bulk and response filter.
    fn wire_request_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for e in [
            &self.url,
            &self.auth_a,
            &self.auth_b,
            &self.auth_c,
            &self.auth_d,
            &self.auth_e,
            &self.auth_f,
        ] {
            let is_url = e.entity_id() == self.url.entity_id();
            let s = cx.subscribe_in(e, window, move |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => {
                    if is_url {
                        this.pill_edit = None;
                        this.sync_path_rows(window, cx);
                        this.refresh_url_pills(cx);
                        this.update_autocomplete(cx);
                    }
                    this.on_edit(cx)
                }
                InputEvent::PressEnter { .. } if is_url => this.send(window, cx),
                _ => {}
            });
            self.subs.push(s);
        }
        for e in [
            &self.body,
            &self.gql_vars,
            &self.docs,
            &self.pre_script,
            &self.post_script,
        ] {
            let s = cx.subscribe_in(e, window, |this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.on_edit(cx);
                }
            });
            self.subs.push(s);
        }
        for kind_idx in 0..3usize {
            let kind = [KvKind::Params, KvKind::Headers, KvKind::Form][kind_idx];
            for which in 0..2usize {
                let e = if which == 0 {
                    self.blanks[kind_idx].name.clone()
                } else {
                    self.blanks[kind_idx].value.clone()
                };
                let s = cx.subscribe_in(&e, window, move |this, _, ev: &InputEvent, window, cx| {
                    if matches!(ev, InputEvent::Change) {
                        this.promote_blank(kind, which, window, cx);
                    }
                });
                self.subs.push(s);
            }
        }
        let s = cx.subscribe_in(&self.bulk_editor, window, |this, _, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change) {
                this.on_bulk_change(cx);
            }
        });
        self.subs.push(s);
        // Quick Open refreshes as its text changes, and Enter opens the first match.
        let s = cx.subscribe_in(
            &self.quick_input,
            window,
            |this, _, ev: &InputEvent, window, cx| match ev {
                InputEvent::Change => cx.notify(),
                InputEvent::PressEnter { .. } => {
                    if let Some(id) = this.quick_open_matches(cx).first().map(|m| m.0.clone()) {
                        this.quick_open_pick(&id, window, cx);
                    }
                }
                _ => {}
            },
        );
        self.subs.push(s);
        let s = cx.subscribe_in(&self.resp_filter, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::Change) {
                this.show_response(window, cx);
                cx.notify();
            }
        });
        self.subs.push(s);
    }

    /// Sidebar and dashboard filters, the certificate, gRPC, proxy and modal inputs.
    fn wire_settings_inputs(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for e in [&self.filter, &self.dash_filter] {
            let s = cx.subscribe_in(e, window, |_this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            });
            self.subs.push(s);
        }
        let s = cx.subscribe_in(
            &self.cert_inputs[0].clone(),
            window,
            |this, _, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    this.save_ca(cx);
                }
            },
        );
        self.subs.push(s);
        for e in [self.grpc_input.clone(), self.grpc_include_input.clone()] {
            let s = cx.subscribe_in(&e, window, |this, _, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => this.on_edit(cx),
                InputEvent::PressEnter { .. } => this.grpc_load(w, cx),
                _ => {}
            });
            self.subs.push(s);
        }
        for which in 0..2 {
            let ent = if which == 0 {
                self.proxy_input.clone()
            } else {
                self.noproxy_input.clone()
            };
            let s = cx.subscribe_in(&ent, window, move |this, st, ev: &InputEvent, _w, cx| {
                if matches!(ev, InputEvent::Change) {
                    let v = st.read(cx).value().to_string();
                    if which == 0 {
                        this.data.settings.proxy = v
                    } else {
                        this.data.settings.no_proxy = v
                    }
                    this.data.save();
                }
            });
            self.subs.push(s);
        }
        let s = cx.subscribe_in(&self.req_proxy_input, window, |this, st, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change)
                && this.req_proxy_custom
                && let Some(Modal::RequestSettings(id)) = this.modal.clone()
            {
                let v = st.read(cx).value().to_string();
                this.set_request_proxy(&id, Some(v), cx);
            }
        });
        self.subs.push(s);
        let s = cx.subscribe_in(&self.modal_input, window, |this, _, ev: &InputEvent, window, cx| {
            if let InputEvent::PressEnter { .. } = ev {
                this.confirm_modal(window, cx);
            }
        });
        self.subs.push(s);
        let s = cx.subscribe_in(&self.modal_editor, window, |this, _, ev: &InputEvent, _w, cx| {
            if matches!(ev, InputEvent::Change) {
                this.on_modal_editor_change(cx);
            }
        });
        self.subs.push(s);
    }
}
