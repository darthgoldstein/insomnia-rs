use super::*;
#[test]
fn finds_path_params() {
    assert_eq!(
        path_param_names("https://a.b/users/:id/posts/:post_id?x=:no"),
        vec!["id", "post_id"]
    );
    assert!(path_param_names("http://localhost:8080").is_empty());
}
