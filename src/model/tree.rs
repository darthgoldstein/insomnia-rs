//! Workspace tree operations: lookups, moves and bulk edits.

use super::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspace {
    #[serde(default)]
    pub ca_cert: String,
    #[serde(default)]
    pub client_certs: Vec<ClientCert>,
    #[serde(default)]
    pub mock_routes: Vec<MockRoute>,
    pub id: String,
    pub name: String,
    // Files from older builds may lack any of these; they load with empty values rather than being moved aside.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub items: Vec<Item>,
    #[serde(default)]
    pub base_env: String,
    #[serde(default)]
    pub environments: Vec<Environment>,
    pub active_env: Option<String>,
    pub active_request: Option<String>,
    #[serde(default)]
    pub updated: u64,
}

impl Workspace {
    pub fn new(name: &str) -> Self {
        Workspace {
            ca_cert: String::new(),
            client_certs: vec![],
            mock_routes: vec![],
            id: new_id("wrk"),
            name: name.into(),
            description: String::new(),
            items: vec![],
            base_env: "{\n  \n}".into(),
            environments: vec![],
            active_env: None,
            active_request: None,
            updated: now_secs(),
        }
    }

    pub fn item(&self, id: &str) -> Option<&Item> {
        self.items.iter().find(|i| i.id == id)
    }
    pub fn item_mut(&mut self, id: &str) -> Option<&mut Item> {
        self.items.iter_mut().find(|i| i.id == id)
    }

    /// Items in display order (depth-first), skipping collapsed folders' children.
    /// Returns (item index, depth).
    pub fn visible(&self, filter: &str) -> Vec<(usize, usize)> {
        let mut out = vec![];
        let f = filter.trim().to_lowercase();
        self.walk(None, 0, &f, &mut out);
        out
    }

    fn walk(&self, parent: Option<&str>, depth: usize, filter: &str, out: &mut Vec<(usize, usize)>) {
        for (i, it) in self.items.iter().enumerate() {
            if it.parent.as_deref() != parent {
                continue;
            }
            if filter.is_empty() {
                out.push((i, depth));
                if it.is_folder() && it.expanded {
                    self.walk(Some(&it.id), depth + 1, filter, out);
                }
            } else if self.matches(it, filter) {
                out.push((i, depth));
                if it.is_folder() {
                    self.walk(Some(&it.id), depth + 1, filter, out);
                }
            }
        }
    }

    fn matches(&self, it: &Item, filter: &str) -> bool {
        if it.name.to_lowercase().contains(filter) {
            return true;
        }
        if let Some(r) = it.req()
            && (r.url.to_lowercase().contains(filter) || r.method.to_lowercase().contains(filter))
        {
            return true;
        }
        if it.is_folder() {
            return self
                .items
                .iter()
                .any(|c| c.parent.as_deref() == Some(&it.id) && self.matches(c, filter));
        }
        false
    }

    pub fn remove_item(&mut self, id: &str) {
        let children: Vec<String> = self
            .items
            .iter()
            .filter(|i| i.parent.as_deref() == Some(id))
            .map(|i| i.id.clone())
            .collect();
        for c in children {
            self.remove_item(&c);
        }
        self.items.retain(|i| i.id != id);
        if self.active_request.as_deref() == Some(id) {
            self.active_request = None;
        }
    }

    pub fn duplicate_item(&mut self, id: &str, new_parent: Option<Option<String>>) -> Option<String> {
        let src = self.item(id)?.clone();
        let mut copy = src.clone();
        copy.id = new_id(if src.is_folder() { "fld" } else { "req" });
        let top = new_parent.is_none();
        if top {
            copy.name = format!("{} (Copy)", src.name);
        }
        if let Some(p) = new_parent {
            copy.parent = p;
        }
        if let Some(r) = copy.req_mut() {
            for p in r
                .params
                .iter_mut()
                .chain(r.headers.iter_mut())
                .chain(r.body_form.iter_mut())
            {
                p.id = new_id("pair");
            }
        }
        let new_id_s = copy.id.clone();
        let pos = self
            .items
            .iter()
            .position(|i| i.id == id)
            .map(|p| p + 1)
            .unwrap_or(self.items.len());
        if top {
            self.items.insert(pos, copy);
        } else {
            self.items.push(copy);
        }
        if src.is_folder() {
            let kids: Vec<String> = self
                .items
                .iter()
                .filter(|i| i.parent.as_deref() == Some(id))
                .map(|i| i.id.clone())
                .collect();
            for k in kids {
                self.duplicate_item(&k, Some(Some(new_id_s.clone())));
            }
        }
        Some(new_id_s)
    }

    /// Whether `maybe_child` is `ancestor` or lives under it.
    pub fn is_descendant(&self, maybe_child: &str, ancestor: &str) -> bool {
        let mut cur = Some(maybe_child.to_string());
        while let Some(c) = cur {
            if c == ancestor {
                return true;
            }
            cur = self.item(&c).and_then(|i| i.parent.clone());
        }
        false
    }

    /// Move `id` to be placed before `before` (or at the end of `parent` when None).
    pub fn move_item(&mut self, id: &str, parent: Option<String>, before: Option<&str>) {
        if let Some(p) = &parent
            && self.is_descendant(p, id)
        {
            return;
        }
        let Some(pos) = self.items.iter().position(|i| i.id == id) else {
            return;
        };
        let mut it = self.items.remove(pos);
        it.parent = parent;
        let at = before
            .and_then(|b| self.items.iter().position(|i| i.id == b))
            .unwrap_or(self.items.len());
        self.items.insert(at, it);
    }
}
