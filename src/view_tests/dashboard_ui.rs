//! The dashboard: workspace cards open their menus on right click and from the more button.

use super::request_view::click_menu;
use super::*;
use crate::app::NameKind;

fn right_click(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext, selector: &'static str) {
    let at = vcx.debug_bounds(selector).expect("card is drawn").center();
    vcx.simulate_mouse_down(at, gpui::MouseButton::Right, gpui::Modifiers::default());
    vcx.simulate_mouse_up(at, gpui::MouseButton::Right, gpui::Modifiers::default());
    frame(window, vcx);
}

fn workspace_names(window: WindowHandle<Rustomnia>, vcx: &mut VisualTestContext) -> Vec<String> {
    act(window, vcx, |app, _, _| {
        app.data.workspaces.iter().map(|w| w.name.clone()).collect()
    })
}

#[gpui::test]
fn workspace_cards_open_their_menu_on_right_click_and_from_the_more_button(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Card", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.go_dashboard(cx));
    frame(window, &mut vcx);

    right_click(window, &mut vcx, "ws-card-0");
    assert!(
        act(window, &mut vcx, |app, _, _| app.menu.is_some()),
        "right click opens the card menu"
    );
    act(window, &mut vcx, |app, _, _| app.menu = None);
    frame(window, &mut vcx);

    click_menu(window, &mut vcx, "ws-more-0", "Duplicate");
    let names = workspace_names(window, &mut vcx);
    assert!(names.iter().any(|n| n == "Card (Copy)"), "{names:?}");
}

#[gpui::test]
fn the_card_menu_can_rename_the_workspace(cx: &mut TestAppContext) {
    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.create_workspace("Old name", window, cx)
    });
    act(window, &mut vcx, |app, _, cx| app.go_dashboard(cx));
    frame(window, &mut vcx);
    click_menu(window, &mut vcx, "ws-more-0", "Rename");
    assert!(act(window, &mut vcx, |app, _, _| matches!(
        app.modal,
        Some(Modal::Name(NameKind::RenameWorkspace(_)))
    )));
}

#[gpui::test]
fn a_card_shows_the_git_sync_folder_and_branch_only_for_a_collection_in_the_repository(cx: &mut TestAppContext) {
    let repo = std::env::temp_dir().join(format!("rustomnia-card-git-{}", std::process::id()));
    crate::test_util::remove_tree(&repo);
    std::fs::create_dir_all(repo.join(".git")).unwrap();
    std::fs::write(repo.join(".git/HEAD"), "ref: refs/heads/main\n").unwrap();
    std::fs::write(repo.join("Synced.rustomnia.json"), "{}").unwrap();

    let (window, mut vcx) = open_app(cx);
    act(window, &mut vcx, |app, window, cx| {
        app.data.workspaces.clear();
        app.create_workspace("Synced", window, cx);
        app.create_workspace("Local only", window, cx);
        app.data.settings.git_dir = repo.to_string_lossy().into_owned();
        app.go_dashboard(cx);
    });
    frame(window, &mut vcx);
    let synced = act(window, &mut vcx, |app, _, _| {
        let mut list: Vec<_> = app.data.workspaces.iter().collect();
        list.sort_by_key(|w| std::cmp::Reverse(w.updated));
        list.iter().position(|w| w.name == "Synced").unwrap()
    });
    let lines: Vec<bool> = (0..2)
        .map(|i| {
            vcx.debug_bounds(Box::leak(format!("ws-git-{i}").into_boxed_str()))
                .is_some()
        })
        .collect();
    assert!(
        lines[synced],
        "the collection in the repository shows where it is kept: {lines:?}"
    );
    assert!(
        !lines[1 - synced],
        "a collection that is not in the repository shows nothing: {lines:?}"
    );
    crate::test_util::remove_tree(&repo);
}
