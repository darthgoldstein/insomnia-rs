//! Environment and tag resolution for a request about to be sent.

use super::*;

impl Rustomnia {
    /// Persist `environment.set/unset` calls from a script into the active (or base) environment.
    pub(crate) fn apply_env_diff(&mut self, before: &serde_json::Value, after: &serde_json::Value) {
        let Some((changed, removed)) = env_changes(before, after) else {
            return;
        };
        let Some(w) = self.ws_mut() else { return };
        let sub = w
            .active_env
            .clone()
            .and_then(|id| w.environments.iter().position(|e| e.id == id));
        match sub {
            Some(i) => {
                let text = std::mem::take(&mut w.environments[i].data);
                w.environments[i].data = merge_env_text(&text, changed, removed);
            }
            None => {
                let text = std::mem::take(&mut w.base_env);
                w.base_env = merge_env_text(&text, changed, removed);
            }
        }
        self.data.save();
    }

    /// Expand `{% response ... %}` chaining tags using the latest stored responses.
    pub(crate) fn resolve_tags(&self, r: &mut RequestData, plugins: &[(String, String)], env: &serde_json::Value) {
        let look = |id: &str| {
            self.responses
                .get(id)
                .cloned()
                .or_else(|| self.history.get(id).and_then(|h| h.first().cloned()))
        };
        let f = |s: &mut String| {
            if s.contains("{%") {
                *s = http::resolve_response_tags(s, &look);
                if !plugins.is_empty() {
                    *s = plugins::expand_tags(s, plugins, env);
                }
            }
        };
        f(&mut r.url);
        f(&mut r.body_text);
        f(&mut r.body_vars);
        for p in r
            .params
            .iter_mut()
            .chain(r.headers.iter_mut())
            .chain(r.body_form.iter_mut())
            .chain(r.path_params.iter_mut())
        {
            f(&mut p.name);
            f(&mut p.value);
        }
        for a in [
            &mut r.auth.a,
            &mut r.auth.b,
            &mut r.auth.c,
            &mut r.auth.d,
            &mut r.auth.e,
            &mut r.auth.f,
        ] {
            f(a);
        }
    }
}
