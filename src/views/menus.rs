//! Context menus for the request tree and WebSocket panes.
use super::*;

pub fn ws_menu(id: &str) -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("Rename", MenuAction::WsRename(id.into())),
        MenuItemDef::new("Duplicate", MenuAction::WsDuplicate(id.into())),
        MenuItemDef::new("Export", MenuAction::WsExport(id.into())),
        MenuItemDef::new("Delete", MenuAction::WsDelete(id.into()))
            .danger()
            .sep(),
    ]
}

/// Commands that do nothing until a collection is open. The in-window menu leaves them out on the dashboard;
/// their keyboard shortcuts stay bound.
const NEED_COLLECTION: [&str; 7] = [
    "NewRequest",
    "NewFolder",
    "DuplicateRequest",
    "QuickOpen",
    "GoDashboard",
    "FocusUrl",
    "SendRequest",
];

/// The in-window menu on Linux and Windows: the app menu bar's items, a group per menu, each with the key
/// that runs it. With no collection open (`in_collection` false) the commands that need one are left out.
pub fn app_menu(keys: &std::collections::BTreeMap<String, String>, in_collection: bool) -> Vec<MenuItemDef> {
    let mut out = vec![];
    for menu in crate::bootstrap::menus() {
        let mut first = !out.is_empty();
        for item in menu.items {
            let MenuItem::Action { name, action, .. } = item else {
                continue;
            };
            let needs = NEED_COLLECTION
                .iter()
                .any(|n| action.name().ends_with(&format!("::{n}")));
            if needs && !in_collection {
                continue;
            }
            let shortcut = crate::bootstrap::SHORTCUTS
                .iter()
                .find(|(n, ..)| action.name().ends_with(&format!("::{n}")))
                .map(|(n, ..)| crate::bootstrap::key_label(&crate::bootstrap::key_in_effect(n, keys)));
            let label = shortcut.map_or_else(|| name.to_string(), |k| format!("{name}   {k}"));
            let mut def = MenuItemDef::new(label, MenuAction::Command(action.name()));
            if first {
                def = def.sep();
                first = false;
            }
            out.push(def);
        }
    }
    out
}

/// The dashboard's Create menu.
pub fn create_menu() -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("Request Collection", MenuAction::NewWorkspace),
        MenuItemDef::new("Mock Server", MenuAction::NewMock),
    ]
}

pub fn new_request_items(parent: Option<String>) -> Vec<MenuItemDef> {
    vec![
        MenuItemDef::new("HTTP Request", MenuAction::NewRequestIn(parent.clone(), ReqProto::Http)),
        MenuItemDef::new(
            "WebSocket Request",
            MenuAction::NewRequestIn(parent.clone(), ReqProto::Ws),
        ),
        MenuItemDef::new("gRPC Request", MenuAction::NewRequestIn(parent, ReqProto::Grpc)),
    ]
}

pub fn item_menu(id: &str, folder: bool, http: bool) -> Vec<MenuItemDef> {
    let mut v = vec![];
    if folder {
        v.extend(new_request_items(Some(id.to_string())));
        v.push(MenuItemDef::new("New Folder", MenuAction::NewFolderIn(Some(id.into()))));
        v.push(MenuItemDef::new("Settings", MenuAction::FolderSettings(id.into())));
    }
    v.push(MenuItemDef::new("Duplicate", MenuAction::ItemDuplicate(id.into())).sep());
    if !folder && http {
        v.push(MenuItemDef::new(
            "Generate Client Code",
            MenuAction::ItemGenerateCode(id.into()),
        ));
        v.push(MenuItemDef::new("Copy as cURL", MenuAction::ItemCopyCurl(id.into())));
        v.push(MenuItemDef::new("Settings", MenuAction::ItemSettings(id.into())));
    }
    v.push(MenuItemDef::new("Rename", MenuAction::ItemRename(id.into())).sep());
    v.push(MenuItemDef::new("Delete", MenuAction::ItemDelete(id.into())).danger());
    v
}

#[cfg(test)]
mod tests {
    use super::{item_menu, new_request_items, ws_menu};

    #[test]
    fn websocket_menu_offers_rename_duplicate_export_and_delete() {
        assert_eq!(ws_menu("w1").len(), 4);
    }

    #[test]
    fn new_request_menu_has_one_entry_per_protocol() {
        assert_eq!(new_request_items(None).len(), 3);
        assert_eq!(new_request_items(Some("f".into())).len(), 3);
    }

    #[test]
    fn folder_menus_add_request_and_folder_entries() {
        assert_eq!(item_menu("f", true, false).len(), 8);
    }

    #[test]
    fn http_request_menus_add_code_and_curl_entries() {
        assert_eq!(item_menu("r", false, true).len(), 6);
        assert_eq!(item_menu("r", false, false).len(), 3);
    }
}
