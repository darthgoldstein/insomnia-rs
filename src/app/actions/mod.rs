//! Menu and keyboard action dispatch.

mod items;
mod mock;
mod request;
mod tools;

use super::*;

impl Rustomnia {
    pub fn open_menu(&mut self, pos: Point<Pixels>, items: Vec<MenuItemDef>, min_width: f32, cx: &mut Context<Self>) {
        self.menu = Some(MenuState { pos, items, min_width });
        cx.notify();
    }

    pub fn run_action(&mut self, a: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.menu = None;
        let rest = self
            .item_action(a, window, cx)
            .and_then(|a| self.request_action(a, window, cx))
            .and_then(|a| self.tool_action(a, window, cx))
            .and_then(|a| self.mock_action(a, window, cx));
        debug_assert!(rest.is_none(), "every menu action is handled by one group");
        cx.notify();
    }

    /// Execute the action stored in a Confirm modal.
    pub fn confirm_action(&mut self, a: MenuAction, window: &mut Window, cx: &mut Context<Self>) {
        self.modal = None;
        match a {
            MenuAction::ItemDelete(id) => self.delete_item(&id, window, cx),
            MenuAction::WsDelete(id) => {
                self.data.workspaces.retain(|w| w.id != id);
                if self.cur_ws.as_deref() == Some(id.as_str()) {
                    self.cur_ws = None;
                }
                self.data.save();
            }
            other => self.run_action(other, window, cx),
        }
        cx.notify();
    }
}
