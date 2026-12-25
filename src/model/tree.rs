//! Workspace tree operations: lookups, moves and bulk edits.

use super::*;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Workspace {
    /// A request collection, or a mock server whose content is its routes.
    #[serde(default, skip_serializing_if = "WorkspaceKind::is_collection")]
    pub kind: WorkspaceKind,
    #[serde(default)]
    pub ca_cert: String,
    #[serde(default)]
    pub client_certs: Vec<ClientCert>,
    #[serde(default)]
    pub mock_routes: Vec<MockRoute>,
    /// Folder settings by folder id: headers, auth and scripts shared by the requests inside.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub folders: BTreeMap<String, FolderSettings>,
    pub id: String,
    pub name: String,
    // Files from older builds may lack any of these; they load with empty values rather than being moved aside.
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub items: Vec<Item>,
    /// The request tabs that were open, restored when the collection is opened again.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub open_tabs: Vec<String>,
    #[serde(default)]
    pub base_env: String,
    #[serde(default)]
    pub environments: Vec<Environment>,
    pub active_env: Option<String>,
    pub active_request: Option<String>,
    #[serde(default)]
    pub updated: u64,
    /// This collection's cookie jar: cookies its responses set, sent back with its requests.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub cookies: Vec<Cookie>,
}

/// What a workspace holds.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum WorkspaceKind {
    /// Requests, folders and environments.
    #[default]
    Collection,
    /// A mock server's routes.
    Mock,
}

impl WorkspaceKind {
    pub fn is_collection(&self) -> bool {
        *self == WorkspaceKind::Collection
    }
}

impl Workspace {
    /// The collection as it is shared through git: private environments and the cookie jar are left out.
    pub fn shared_copy(&self) -> Workspace {
        let mut w = self.clone();
        w.environments.retain(|e| !e.private);
        w.cookies.clear();
        w
    }

    /// The folders that contain `parent`, outermost first; `parent` itself is the last one.
    fn folder_chain(&self, parent: Option<&str>) -> Vec<String> {
        let mut chain: Vec<String> = vec![];
        let mut cur = parent.map(str::to_string);
        while let Some(id) = cur {
            if chain.contains(&id) {
                break;
            }
            cur = self.item(&id).and_then(|i| i.parent.clone());
            chain.push(id);
        }
        chain.reverse();
        chain
    }

    /// The settings of a folder, or empty ones when it has none.
    pub fn folder_settings(&self, id: &str) -> FolderSettings {
        self.folders.get(id).cloned().unwrap_or_default()
    }

    /// Remove an item and everything under it, with the folder settings of those folders, for a move to
    /// another collection. Returns nothing when there is no such item.
    pub fn take_subtree(&mut self, id: &str) -> (Vec<Item>, Vec<(String, FolderSettings)>) {
        if self.item(id).is_none() {
            return (vec![], vec![]);
        }
        let mut ids: Vec<String> = vec![id.to_string()];
        let mut next = 0;
        while next < ids.len() {
            let cur = ids[next].clone();
            for it in &self.items {
                if it.parent.as_deref() == Some(cur.as_str()) && !ids.contains(&it.id) {
                    ids.push(it.id.clone());
                }
            }
            next += 1;
        }
        let (mut items, mut rest) = (vec![], vec![]);
        for it in std::mem::take(&mut self.items) {
            if ids.contains(&it.id) {
                items.push(it);
            } else {
                rest.push(it);
            }
        }
        self.items = rest;
        let folders = ids
            .iter()
            .filter_map(|fid| self.folders.remove(fid).map(|f| (fid.clone(), f)))
            .collect();
        (items, folders)
    }

    /// The environments an environment is nested in, nearest first. A loop in the data stops the walk.
    pub fn env_ancestors(&self, id: &str) -> Vec<String> {
        let mut out: Vec<String> = vec![];
        let mut cur = self
            .environments
            .iter()
            .find(|e| e.id == id)
            .and_then(|e| e.parent.clone());
        while let Some(p) = cur {
            if out.len() > 32 || out.contains(&p) || p == id {
                break;
            }
            cur = self
                .environments
                .iter()
                .find(|e| e.id == p)
                .and_then(|e| e.parent.clone());
            out.push(p);
        }
        out
    }

    /// The environment layers that apply to a request, in merge order (later wins): the base environment, then
    /// the environments of the request's parent folders (outermost first), then the active environment and the
    /// environments it is nested in (outermost first). A nesting loop stops where it would repeat.
    pub fn env_layers(&self, request: Option<&str>) -> Vec<&str> {
        let mut out = vec![self.base_env.as_str()];
        if let Some(id) = request {
            let parent = self.item(id).and_then(|i| i.parent.clone());
            for folder in self.folder_chain(parent.as_deref()) {
                match self.folders.get(&folder).map(|f| f.environment.as_str()) {
                    Some(e) if !e.is_empty() => out.push(e),
                    _ => {}
                }
            }
        }
        let mut chain: Vec<&str> = vec![];
        let mut seen: Vec<String> = vec![];
        let mut cur = self.active_env.clone();
        while let Some(id) = cur {
            if chain.len() > 32 {
                break;
            }
            let Some(e) = self.environments.iter().find(|e| e.id == id) else {
                break;
            };
            if seen.contains(&e.id) {
                break;
            }
            seen.push(e.id.clone());
            chain.push(e.data.as_str());
            cur = e.parent.clone();
        }
        out.extend(chain.into_iter().rev());
        out
    }

    /// The request as it is sent: headers, auth and scripts from its parent folders applied.
    /// A request header overrides a folder header of the same name, and an inner folder overrides an outer one.
    /// Inherited auth comes from the nearest folder that sets auth. Pre-request scripts run outermost first,
    /// post-response scripts innermost first.
    pub fn effective_request(&self, id: &str) -> Option<RequestData> {
        let item = self.item(id)?;
        let mut r = item.req()?.clone();
        let folders: Vec<FolderSettings> = self
            .folder_chain(item.parent.as_deref())
            .iter()
            .filter_map(|f| self.folders.get(f).cloned())
            .collect();

        let layers: Vec<&[Pair]> = folders
            .iter()
            .map(|f| f.headers.as_slice())
            .chain(std::iter::once(r.headers.as_slice()))
            .collect();
        let mut headers = vec![];
        for (i, layer) in layers.iter().enumerate() {
            for h in layer.iter() {
                let overridden = layers[i + 1..].iter().any(|later| {
                    later
                        .iter()
                        .any(|l| l.enabled && !l.name.is_empty() && l.name.eq_ignore_ascii_case(&h.name))
                });
                if !overridden {
                    headers.push(h.clone());
                }
            }
        }
        r.headers = headers;

        if r.auth.kind == AuthKind::Inherit {
            r.auth = folders
                .iter()
                .rev()
                .find(|f| !matches!(f.auth.kind, AuthKind::None | AuthKind::Inherit))
                .map(|f| f.auth.clone())
                .unwrap_or_default();
        }

        let pre: Vec<String> = folders
            .iter()
            .map(|f| f.pre_script.clone())
            .chain(std::iter::once(r.pre_script.clone()))
            .filter(|s| !s.trim().is_empty())
            .collect();
        r.pre_script = pre.join("\n");
        let post: Vec<String> = std::iter::once(r.post_script.clone())
            .chain(folders.iter().rev().map(|f| f.post_script.clone()))
            .filter(|s| !s.trim().is_empty())
            .collect();
        r.post_script = post.join("\n");
        Some(r)
    }

    /// A mock server: a workspace whose content is its routes.
    pub fn new_mock(name: &str) -> Self {
        Workspace {
            kind: WorkspaceKind::Mock,
            id: new_id("mck"),
            ..Workspace::new(name)
        }
    }

    pub fn is_mock(&self) -> bool {
        self.kind == WorkspaceKind::Mock
    }

    pub fn new(name: &str) -> Self {
        Workspace {
            kind: WorkspaceKind::Collection,
            ca_cert: String::new(),
            client_certs: vec![],
            mock_routes: vec![],
            folders: BTreeMap::new(),
            open_tabs: vec![],
            id: new_id("wrk"),
            name: name.into(),
            description: String::new(),
            items: vec![],
            base_env: "{\n  \n}".into(),
            environments: vec![],
            active_env: None,
            active_request: None,
            updated: now_secs(),
            cookies: vec![],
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
    ///
    /// With a filter, an item is listed when it matches or a folder holds something that matches, and every
    /// folder is shown open. The children of each item are looked up once, so this stays linear in the number of
    /// items: it runs on every frame.
    pub fn visible(&self, filter: &str) -> Vec<(usize, usize)> {
        let f = filter.trim().to_lowercase();
        let mut children: HashMap<Option<&str>, Vec<usize>> = HashMap::new();
        for (i, it) in self.items.iter().enumerate() {
            children.entry(it.parent.as_deref()).or_default().push(i);
        }
        let shown = if f.is_empty() {
            vec![]
        } else {
            let mut shown = vec![false; self.items.len()];
            self.mark_matches(None, &f, &children, &mut shown);
            shown
        };
        let mut out = vec![];
        self.walk(None, 0, &shown, &children, &mut out);
        out
    }

    /// Marks in `shown` every child of `parent` that matches `filter` or holds a match; says whether any did.
    fn mark_matches(
        &self,
        parent: Option<&str>,
        filter: &str,
        children: &HashMap<Option<&str>, Vec<usize>>,
        shown: &mut [bool],
    ) -> bool {
        let mut any = false;
        for &i in children.get(&parent).map(Vec::as_slice).unwrap_or_default() {
            let it = &self.items[i];
            let inner = it.is_folder() && self.mark_matches(Some(&it.id), filter, children, shown);
            if inner || Self::matches(it, filter) {
                shown[i] = true;
                any = true;
            }
        }
        any
    }

    fn walk(
        &self,
        parent: Option<&str>,
        depth: usize,
        shown: &[bool],
        children: &HashMap<Option<&str>, Vec<usize>>,
        out: &mut Vec<(usize, usize)>,
    ) {
        let filtered = !shown.is_empty();
        for &i in children.get(&parent).map(Vec::as_slice).unwrap_or_default() {
            if filtered && !shown[i] {
                continue;
            }
            let it = &self.items[i];
            out.push((i, depth));
            if it.is_folder() && (filtered || it.expanded) {
                self.walk(Some(&it.id), depth + 1, shown, children, out);
            }
        }
    }

    fn matches(it: &Item, filter: &str) -> bool {
        it.name.to_lowercase().contains(filter)
            || it
                .req()
                .is_some_and(|r| r.url.to_lowercase().contains(filter) || r.method.to_lowercase().contains(filter))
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
        self.folders.remove(id);
        if self.active_request.as_deref() == Some(id) {
            self.active_request = None;
        }
    }

    pub fn duplicate_item(&mut self, id: &str, new_parent: Option<Option<String>>) -> Option<String> {
        let src = self.item(id)?.clone();
        let mut copy = src.clone();
        copy.id = new_id(if src.is_folder() { "fld" } else { "req" });
        if let Some(settings) = self.folders.get(id).cloned() {
            self.folders.insert(copy.id.clone(), settings);
        }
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
