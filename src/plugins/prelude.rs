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

  // The require shim: path, crypto, a read-only fs limited to the plugins folder, and other plugin files.
  const HEX = '\u0000hex:';
  const path = (() => {
    const norm = (p) => {
      const abs = p.startsWith('/');
      const out = [];
      for (const part of p.split('/')) {
        if (part === '' || part === '.') continue;
        if (part === '..') { if (out.length && out[out.length - 1] !== '..') out.pop(); else if (!abs) out.push('..'); }
        else out.push(part);
      }
      const s = (abs ? '/' : '') + out.join('/');
      return s || (abs ? '/' : '.');
    };
    const fix = (p) => String(p).replace(/\\/g, '/');
    const m = {
      sep: '/', delimiter: ':',
      normalize: (p) => { const t = fix(p); const n = norm(t); return t.endsWith('/') && n !== '/' ? n + '/' : n; },
      join: (...ps) => norm(ps.map(fix).filter((p) => p !== '').join('/')),
      resolve: (...ps) => { let r = input.pluginDir || '/'; for (const p of ps.map(fix)) r = p.startsWith('/') ? p : r + '/' + p; return norm(r); },
      isAbsolute: (p) => fix(p).startsWith('/'),
      basename: (p, ext) => { const b = fix(p).replace(/\/+$/, '').split('/').pop() || ''; return ext && b.endsWith(ext) ? b.slice(0, -ext.length) : b; },
      dirname: (p) => { const t = fix(p).replace(/\/+$/, ''); const i = t.lastIndexOf('/'); return i < 0 ? '.' : i === 0 ? '/' : t.slice(0, i); },
      extname: (p) => { const b = m.basename(p); const i = b.lastIndexOf('.'); return i <= 0 ? '' : b.slice(i); },
    };
    m.posix = m;
    return m;
  })();
  const utf8Hex = (s) => __hex(String(s));
  const Buffer = {
    _hex(hex) { return { __hex: hex, length: hex.length / 2, toString: (enc) => __encode(hex, enc || 'utf8'), toJSON: () => ({ type: 'Buffer', hex }) }; },
    from(v, enc) {
      if (v && v.__hex !== undefined) return Buffer._hex(v.__hex);
      const s = String(v);
      if (enc === 'hex') return Buffer._hex(s.toLowerCase());
      if (enc === 'base64' || enc === 'base64url') return Buffer._hex(__encode(__b64hex(s), 'hex'));
      return Buffer._hex(utf8Hex(s));
    },
    isBuffer: (v) => !!(v && v.__hex !== undefined),
  };
  const b64 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/';
  const __b64hex = (s) => { const t = String(s).replace(/-/g, '+').replace(/_/g, '/').replace(/[^A-Za-z0-9+/]/g, ''); let bits = 0, n = 0, h = ''; for (const c of t) { n = (n << 6) | b64.indexOf(c); bits += 6; if (bits >= 8) { bits -= 8; h += ((n >> bits) & 255).toString(16).padStart(2, '0'); } } return h; };
  const asData = (d, enc) => (d && d.__hex !== undefined ? HEX + d.__hex : enc === 'hex' ? HEX + String(d) : enc === 'base64' ? HEX + __b64hex(d) : String(d));
  const crypto = {
    createHash(alg) {
      const parts = [];
      return {
        update(d, enc) { const a = asData(d, enc); parts.push(a.startsWith(HEX) ? a.slice(HEX.length) : utf8Hex(a)); return this; },
        digest(enc) { const h = __hash(alg, HEX + parts.join('')); return enc ? __encode(h, enc) : Buffer._hex(h); },
      };
    },
    createHmac(alg, key) {
      const parts = [];
      const k = asData(key);
      return {
        update(d, enc) { const a = asData(d, enc); parts.push(a.startsWith(HEX) ? a.slice(HEX.length) : utf8Hex(a)); return this; },
        digest(enc) { const h = __hmac(alg, k, HEX + parts.join('')); return enc ? __encode(h, enc) : Buffer._hex(h); },
      };
    },
    randomBytes: (n) => Buffer._hex(__random(n)),
    randomUUID: () => { const h = __random(16).split(''); h[12] = '4'; h[16] = '89ab'[parseInt(h[16], 16) & 3]; const s = h.join(''); return s.slice(0, 8) + '-' + s.slice(8, 12) + '-' + s.slice(12, 16) + '-' + s.slice(16, 20) + '-' + s.slice(20); },
    getHashes: () => ['md5', 'sha1', 'sha256', 'sha384', 'sha512'],
  };
  const readOnly = (op) => () => { throw new Error('fs.' + op + ' is not available: plugins can only read files'); };
  const resolveIn = (p) => path.resolve(String(p));
  const fs = {
    readFileSync(p, opts) { const enc = typeof opts === 'string' ? opts : opts && opts.encoding; const full = resolveIn(p); return enc ? __encode(__read(full), enc) : Buffer._hex(__read(full)); },
    existsSync: (p) => __stat(resolveIn(p)) !== 'null',
    readdirSync: (p) => JSON.parse(__list(resolveIn(p))),
    statSync(p) { const s = __stat(resolveIn(p)); if (s === 'null') throw new Error('ENOENT: no such file or directory, stat ' + p); const o = JSON.parse(s); return { size: o.size, isFile: () => o.file, isDirectory: () => o.dir }; },
  };
  for (const op of ['writeFileSync', 'appendFileSync', 'mkdirSync', 'rmSync', 'unlinkSync', 'renameSync', 'copyFileSync', 'writeFile', 'appendFile', 'mkdir', 'rm', 'unlink', 'rename']) fs[op] = readOnly(op);
  fs.promises = {
    readFile: (p, o) => new Promise((ok, no) => { try { ok(fs.readFileSync(p, o)); } catch (e) { no(e); } }),
    readdir: (p) => new Promise((ok, no) => { try { ok(fs.readdirSync(p)); } catch (e) { no(e); } }),
    stat: (p) => new Promise((ok, no) => { try { ok(fs.statSync(p)); } catch (e) { no(e); } }),
    writeFile: () => Promise.reject(new Error('fs.writeFile is not available: plugins can only read files')),
  };
  const builtins = { path, crypto, fs, 'fs/promises': fs.promises, buffer: { Buffer } };
  const byName = {};
  for (const [name, code] of sources) byName[name] = code;
  const loaded = {};
  const load = (name, code) => {
    if (loaded[name]) return loaded[name].exports;
    const module = { exports: {} };
    loaded[name] = module;
    new Function('module', 'exports', 'require', 'console', 'Buffer', code)(module, module.exports, req, console, Buffer);
    return module.exports;
  };
  const req = (m) => {
    const name = String(m).replace(/^node:/, '');
    if (builtins[name]) return builtins[name];
    if (name.startsWith('./')) {
      const file = name.slice(2);
      for (const f of [file, file + '.js']) if (byName[f] !== undefined) return load(f, byName[f]);
    }
    throw new Error('require("' + m + '") is not available in insomnia-rs plugins; available: path, crypto, fs (read-only), and other plugin files as ./name');
  };

  const plugins = [];
  for (const [name, code] of sources) {
    try {
      plugins.push({ name, exp: load(name, code) || {} });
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
