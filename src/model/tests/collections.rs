//! Moving an item and everything under it out of a collection.
use super::*;

fn item(id: &str, parent: Option<&str>, kind: ItemKind) -> Item {
    Item {
        id: id.into(),
        parent: parent.map(String::from),
        name: id.into(),
        expanded: true,
        kind,
    }
}

#[test]
fn taking_a_folder_takes_its_children_and_their_folder_settings() {
    let mut ws = Workspace::new("w");
    ws.items.push(item("f", None, ItemKind::Folder));
    ws.items.push(item("g", Some("f"), ItemKind::Folder));
    ws.items.push(item("r", Some("g"), ItemKind::Request(Box::default())));
    ws.items.push(item("keep", None, ItemKind::Request(Box::default())));
    ws.folders.insert(
        "g".into(),
        FolderSettings {
            environment: "{\"x\":1}".into(),
            ..Default::default()
        },
    );
    ws.folders.insert("other".into(), FolderSettings::default());
    let (items, folders) = ws.take_subtree("f");
    let ids: Vec<&str> = items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(ids, vec!["f", "g", "r"]);
    assert_eq!(folders.len(), 1, "only the folders that were taken");
    assert_eq!(folders[0].0, "g");
    let left: Vec<&str> = ws.items.iter().map(|i| i.id.as_str()).collect();
    assert_eq!(left, vec!["keep"]);
    assert!(ws.folders.contains_key("other"));
    assert!(!ws.folders.contains_key("g"));
}

#[test]
fn taking_a_missing_item_takes_nothing() {
    let mut ws = Workspace::new("w");
    ws.items.push(item("keep", None, ItemKind::Folder));
    let (items, folders) = ws.take_subtree("nope");
    assert!(items.is_empty() && folders.is_empty());
    assert_eq!(ws.items.len(), 1);
}
