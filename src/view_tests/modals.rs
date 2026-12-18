use super::*;

#[gpui::test]
fn every_modal_renders(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let modals = [
        Modal::Name(NameKind::NewRequest(None, ReqProto::Http)),
        Modal::Env,
        Modal::Cookies,
        Modal::Settings,
        Modal::Import,
        Modal::Text("text body".into()),
        Modal::Code("curl https://example.test".into()),
        Modal::Certs,
        Modal::Mock,
        Modal::Runner,
        Modal::Git,
        Modal::About,
    ];
    for modal in modals {
        show_modal(window, &mut vcx, Some(modal));
    }
    show_modal(window, &mut vcx, None);
}
