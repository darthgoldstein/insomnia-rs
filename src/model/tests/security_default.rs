use super::Settings;

#[test]
fn tls_verification_is_on_by_default() {
    assert!(Settings::default().validate_ssl);
}
