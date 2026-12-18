//! JavaScript prelude that gives plugins their helper functions.

pub(super) const PRELUDE: &str = r#"
(function () {
  const input = JSON.parse(__INPUT__);
  const sources = JSON.parse(__SOURCES__);
  const logs = [];
  const fmt = (v) => { try { return typeof v === 'string' ? v : JSON.stringify(v); } catch (e) { return String(v); } };
  const console = { log: (...a) => logs.push(a.map(fmt).join(' ')), info: (...a) => logs.push(a.map(fmt).join(' ')), warn: (...a) => logs.push('warn: ' + a.map(fmt).join(' ')), error: (...a) => logs.push('error: ' + a.map(fmt).join(' ')) };
  const env = input.environment || {};
  const rq = input.request;
  const hdrs = rq.headers.map((h) => ({ name: h[0], value: h[1] }));
  const find = (n) => hdrs.find((h) => h.name.toLowerCase() === String(n).toLowerCase());
  const request = {
    getUrl: () => rq.url, setUrl: (u) => { rq.url = String(u); },
    getMethod: () => rq.method, setMethod: (m) => { rq.method = String(m).toUpperCase(); },
    getHeader: (n) => { const h = find(n); return h ? h.value : null; },
    getHeaders: () => hdrs.map((h) => ({ name: h.name, value: h.value })),
    hasHeader: (n) => !!find(n),
    setHeader: (n, v) => { const h = find(n); if (h) h.value = String(v); else hdrs.push({ name: n, value: String(v) }); },
    addHeader: (n, v) => { hdrs.push({ name: n, value: String(v) }); },
    removeHeader: (n) => { for (let i = hdrs.length - 1; i >= 0; i--) if (hdrs[i].name.toLowerCase() === String(n).toLowerCase()) hdrs.splice(i, 1); },
    getBody: () => ({ text: rq.body, mimeType: (find('content-type') || {}).value || '' }),
    setBody: (b) => { rq.body = typeof b === 'string' ? b : (b && b.text) || ''; },
    getEnvironmentVariable: (k) => env[k], getEnvironment: () => Object.assign({}, env),
    setEnvironmentVariable: (k, v) => { env[k] = v; },
  };
  let response = null;
  if (input.response) {
    const r = input.response;
    response = {
      getStatusCode: () => r.code, getStatusMessage: () => r.status, getTime: () => r.time, getBytesRead: () => r.size,
      getHeader: (n) => { const h = r.headers.find((h) => h[0].toLowerCase() === String(n).toLowerCase()); return h ? h[1] : null; },
      getHeaders: () => r.headers.map((h) => ({ name: h[0], value: h[1] })),
      getBody: () => r.body,
    };
  }
  const store = { _d: {}, getItem(k) { return Promise.resolve(this._d[k] === undefined ? null : this._d[k]); }, setItem(k, v) { this._d[k] = v; return Promise.resolve(); }, hasItem(k) { return Promise.resolve(k in this._d); }, removeItem(k) { delete this._d[k]; return Promise.resolve(); } };
  const app = { alert: (t, m) => { logs.push('alert: ' + t + (m ? ' ' + m : '')); return Promise.resolve(); }, prompt: () => Promise.resolve(null), getPath: () => '', showSaveDialog: () => Promise.resolve({ canceled: true }) };

  const plugins = [];
  for (const [name, code] of sources) {
    try {
      const module = { exports: {} };
      const require = (m) => { throw new Error('require("' + m + '") is not available in insomnia-rs plugins'); };
      new Function('module', 'exports', 'require', 'console', code)(module, module.exports, require, console);
      plugins.push({ name, exp: module.exports || {} });
    } catch (e) { logs.push('plugin ' + name + ' failed to load: ' + (e && e.message ? e.message : e)); }
  }
  const asArray = (x) => (Array.isArray(x) ? x : x ? [x] : []);
  const state = { found: false, result: null, error: null };
  const guard = (name, fn) => { try { return fn(); } catch (e) { logs.push('plugin ' + name + ': ' + (e && e.message ? e.message : e)); } };

  if (input.phase === 'request') {
    const ctx = { request, store, app };
    for (const p of plugins) for (const h of asArray(p.exp.requestHooks)) guard(p.name, () => { const r = h(ctx); if (r && r.catch) r.catch((e) => logs.push('plugin ' + p.name + ': ' + e)); });
  } else if (input.phase === 'response') {
    const ctx = { request, response, store, app };
    for (const p of plugins) for (const h of asArray(p.exp.responseHooks)) guard(p.name, () => { const r = h(ctx); if (r && r.catch) r.catch((e) => logs.push('plugin ' + p.name + ': ' + e)); });
  } else if (input.phase === 'tag') {
    const context = Object.assign({}, env, { getEnvironmentVariable: (k) => env[k], getEnvironment: () => Object.assign({}, env) });
    const ctx = { renderPurpose: 'send', context, meta: {}, store, app, util: { models: {} } };
    outer: for (const p of plugins) for (const t of asArray(p.exp.templateTags)) {
      if (t && t.name === input.tag.name && typeof t.run === 'function') {
        state.found = true;
        try {
          const r = t.run(ctx, ...input.tag.args);
          if (r && typeof r.then === 'function') r.then((v) => { state.result = v === undefined || v === null ? '' : String(v); }, (e) => { state.error = String((e && e.message) || e); });
          else state.result = r === undefined || r === null ? '' : String(r);
        } catch (e) { state.error = String((e && e.message) || e); }
        break outer;
      }
    }
  }
  globalThis.__finish = () => JSON.stringify({
    request: { url: rq.url, method: rq.method, headers: hdrs.map((h) => [h.name, h.value]), body: rq.body },
    env, logs, found: state.found, result: state.result, error: state.error,
  });
})();
"#;
