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
    }
    v.push(MenuItemDef::new("Duplicate", MenuAction::ItemDuplicate(id.into())).sep());
    if !folder && http {
        v.push(MenuItemDef::new(
            "Generate Client Code",
            MenuAction::ItemGenerateCode(id.into()),
        ));
        v.push(MenuItemDef::new("Copy as cURL", MenuAction::ItemCopyCurl(id.into())));
    }
    v.push(MenuItemDef::new("Rename", MenuAction::ItemRename(id.into())).sep());
    v.push(MenuItemDef::new("Delete", MenuAction::ItemDelete(id.into())).danger());
    v
}
