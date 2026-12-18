//! Construction: builds the initial state and wires editor and input events.

use super::*;

impl Insomnia {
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

        let input = |cx: &mut Context<Self>, window: &mut Window, ph: &str| {
            let ph = ph.to_string();
            cx.new(|cx| InputState::new(window, cx).placeholder(ph))
        };
        let editor = |cx: &mut Context<Self>, window: &mut Window, lang: &str, ro: bool| {
            let lang = lang.to_string();
            cx.new(|cx| {
                let mut e = EditorState::new(window, cx).language(lang).searchable(true);
                let _ = ro;
                e = e.line_number(true);
                e
            })
        };

        let dash_filter = input(cx, window, "Filter collections…");
        let resp_filter = input(cx, window, "$.store.books[*].author");
        let filter = input(cx, window, "Filter");
        let url = input(cx, window, "https://api.example.com/path");
        let auth_a = input(cx, window, "");
        let auth_b = input(cx, window, "");
        let auth_c = input(cx, window, "");
        let auth_d = input(cx, window, "");
        let auth_e = input(cx, window, "");
        let auth_f = input(cx, window, "");
        let modal_input = input(cx, window, "Name");
        let proxy_input = input(cx, window, "http://host:port");
        let grpc_input = input(cx, window, "/path/to/service.proto");
        let git_inputs = vec![
            input(cx, window, "Path to a local git repository"),
            input(cx, window, "Commit message"),
        ];
        let mock_inputs = vec![
            input(cx, window, "GET"),
            input(cx, window, "/path/:id"),
            input(cx, window, "200"),
        ];
        let cert_inputs = vec![
            input(
                cx,
                window,
                "Path to a CA bundle (PEM) trusted for every request in this collection",
            ),
            input(cx, window, "Host, e.g. api.example.com or *.corp.net:8443"),
            input(cx, window, "Certificate file (PEM)"),
            input(cx, window, "Private key file (PEM)"),
        ];
        let noproxy_input = input(cx, window, "localhost,127.0.0.1");
        let body = editor(cx, window, "json", false);
        let gql_vars = editor(cx, window, "json", false);
        let docs = editor(cx, window, "markdown", false);
        let pre_script = editor(cx, window, "javascript", false);
        let post_script = editor(cx, window, "javascript", false);
        let resp_view = editor(cx, window, "json", true);
        let modal_editor = editor(cx, window, "json", false);
        let bulk_editor = editor(cx, window, "plaintext", false);

        let mut app = Insomnia {
            host: std::sync::Arc::new(crate::platform::System),
            pal: pal0,
            data,
            cur_ws: None,
            dash_filter,
            filter,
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
            resp_view,
            responses: HashMap::new(),
            sending: HashSet::new(),
            send_gen: HashMap::new(),
            history: HashMap::new(),
            repeat_gen: 0,
            repeat_secs: None,
            menu: None,
            modal: None,
            modal_input,
            proxy_input,
            cert_inputs,
            mock_inputs,
            mock: None,
            ws_conns: HashMap::new(),
            grpc_input,
            ac: None,
            grpc_cache: HashMap::new(),
            grpc_busy: HashSet::new(),
            grpc_results: HashMap::new(),
            runner: vec![],
            runner_running: false,
            runner_gen: 0,
            git_inputs,
            git_log: String::new(),
            noproxy_input,
            modal_editor,
            code_lang: 0,
            env_sel: None,
            env_error: None,
            toast: startup_notice,
            toast_gen: 0,
            drag: None,
            subs: vec![],
            row_subs: vec![],
            focus: cx.focus_handle(),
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
        let me = cx.entity();
        let sub = window.observe_window_appearance(move |window, cx| {
            me.update(cx, |this, cx| {
                if this.data.settings.auto_theme {
                    this.refresh_theme(window, cx);
                }
            });
        });
        self.subs.push(sub);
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
        let s = cx.subscribe_in(&self.resp_filter, window, |this, _, ev: &InputEvent, window, cx| {
            if matches!(ev, InputEvent::Change) {
                this.show_response(window, cx);
                cx.notify();
            }
        });
        self.subs.push(s);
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
        let s = cx.subscribe_in(
            &self.grpc_input.clone(),
            window,
            |this, _, ev: &InputEvent, w, cx| match ev {
                InputEvent::Change => this.on_edit(cx),
                InputEvent::PressEnter { .. } => this.grpc_load(w, cx),
                _ => {}
            },
        );
        self.subs.push(s);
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
