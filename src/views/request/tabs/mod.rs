//! Request tabs: Params, Body, Auth, Headers, Docs and the tab content.

mod headers;
mod message;
mod proto;
mod query;
mod scripts;

use super::*;

impl Rustomnia {
    pub(super) fn request_tabs(
        &mut self,
        p: Pal,
        proto: ReqProto,
        req: &RequestData,
        (nparams, nheaders, body_set, auth_set, docs_set): (usize, usize, bool, bool, bool),
        (ws_live, ws_connecting): (bool, bool),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (impl IntoElement + use<>, AnyElement) {
        let t =
            |id: &'static str, label: &str, count: Option<usize>, dot: bool, tab: ReqTab, cx: &mut Context<Self>| {
                let mut d = tab_label(id, label.to_string(), count, self.req_tab == tab, &p)
                    .debug_selector(move || id.to_string())
                    .on_click(cx.listener(move |this, _, _w, cx| {
                        this.req_tab = tab;
                        cx.notify();
                    }));
                if dot {
                    d = d.child(tab_dot(&p));
                }
                d
            };
        let tabs = h_flex()
            .h(lh_sm())
            .flex_none()
            .w_full()
            .items_center()
            .border_b_1()
            .border_color(p.hl_md)
            .bg(p.bg)
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-params", "Params", Some(nparams), false, ReqTab::Query, cx))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-body", "Body", None, body_set, ReqTab::Body, cx))
            })
            .when(proto != ReqProto::Http, |d| {
                d.child(t(
                    "t-body",
                    "Message",
                    None,
                    !req.body_text.is_empty(),
                    ReqTab::Body,
                    cx,
                ))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t("t-auth", "Auth", None, auth_set, ReqTab::Auth, cx))
            })
            .child(t(
                "t-headers",
                if proto == ReqProto::Grpc { "Metadata" } else { "Headers" },
                Some(nheaders),
                false,
                ReqTab::Headers,
                cx,
            ))
            .when(proto == ReqProto::Grpc, |d| {
                d.child(t(
                    "t-proto",
                    "Proto",
                    None,
                    !req.grpc_proto.is_empty() || req.grpc_reflect,
                    ReqTab::Proto,
                    cx,
                ))
            })
            .when(proto == ReqProto::Http, |d| {
                d.child(t(
                    "t-scripts",
                    "Scripts",
                    None,
                    !(req.pre_script.is_empty() && req.post_script.is_empty()),
                    ReqTab::Scripts,
                    cx,
                ))
            })
            .child(t("t-docs", "Docs", None, docs_set, ReqTab::Docs, cx));

        let content: AnyElement = match self.req_tab {
            ReqTab::Body if proto != ReqProto::Http => self.tab_message(p, proto, (ws_live, ws_connecting), cx),
            ReqTab::Proto => self.tab_proto(p, req, cx),
            ReqTab::Body => self.render_body_tab(req, window, cx).into_any_element(),
            ReqTab::Auth => self.render_auth_tab(req, cx).into_any_element(),
            ReqTab::Query => self.tab_query(p, req, cx),
            ReqTab::Headers => self.tab_headers(p, cx),
            ReqTab::Scripts => self.tab_scripts(p, cx),
            ReqTab::Docs => div()
                .size_full()
                .child(Editor::new(&self.docs).h(relative(1.)))
                .into_any_element(),
        };
        (tabs, content)
    }
}
