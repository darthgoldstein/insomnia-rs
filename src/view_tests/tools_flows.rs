//! Menu tools that touch the plugin folder and the gRPC proto picker.

use super::*;
use crate::app::MenuAction;

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("insomnia-tools-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

#[gpui::test]
fn the_example_plugin_is_created_once_in_the_plugin_folder(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let folder = scratch("example").join("plugins");
    let target = folder.clone();
    act(window, &mut vcx, move |app, _, _| app.plugin_dir = target.clone());

    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::PluginsExample, w, cx)
    });
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert!(toast.starts_with("Created "), "{toast}");
    assert!(std::fs::read_dir(&folder).expect("folder").count() == 1);

    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::PluginsExample, w, cx)
    });
    let toast = act(window, &mut vcx, |app, _, _| app.toast.clone()).unwrap_or_default();
    assert_eq!(toast, "The example plugin already exists");
}

#[gpui::test]
fn the_example_plugin_reports_a_folder_it_cannot_create(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    // A file where the folder should be makes creating it fail.
    let blocker = scratch("blocked");
    let file = blocker.join("not-a-folder");
    std::fs::write(&file, "x").expect("blocker");
    let target = file.join("plugins");
    act(window, &mut vcx, move |app, _, _| app.plugin_dir = target.clone());

    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::PluginsExample, w, cx)
    });
    assert_eq!(
        act(window, &mut vcx, |app, _, _| app.toast.clone()).as_deref(),
        Some("Could not create the example plugin")
    );
}

#[gpui::test]
fn the_grpc_proto_picker_loads_the_chosen_file(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    let proto = scratch("picker").join("picked.proto");
    std::fs::write(
        &proto,
        "syntax = \"proto3\";\npackage t;\nmessage M { string a = 1; }\nservice Echo { rpc Say(M) returns (M); }\n",
    )
    .expect("proto");
    let chosen = proto.clone();
    act(window, &mut vcx, |app, w, cx| {
        app.run_action(MenuAction::GrpcPick, w, cx)
    });
    vcx.simulate_path_prompt_response(move |_| Some(vec![chosen.clone()]));
    frame(window, &mut vcx);
    let shown = act(window, &mut vcx, |app, _, cx| {
        app.grpc_input.read(cx).value().to_string()
    });
    assert_eq!(shown, proto.display().to_string());
}
