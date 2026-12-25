# Plugin specification

Plugins are JavaScript files that extend requests and template tags. They follow the shape of Insomnia
plugins, but run in an embedded JavaScript engine (boa), not Node.js.

## Where plugins live

Put `*.js` files in the plugins folder. Preferences → Plugins → **Open folder** opens it. Each file is one
plugin. Files are read on every request, so a change takes effect on the next request; **Reload** only
reports how many files were found.

In Preferences, each file has a switch. A switched-off plugin is not run by requests or tags.

## Module shape

A plugin exports any of these:

```js
module.exports.requestHooks = [
  (context) => {
    context.request.setHeader("X-Trace", "1");
  },
];
module.exports.responseHooks = [
  (context) => {
    console.log(context.response.getStatusCode());
  },
];
module.exports.templateTags = [
  {
    name: "shout",
    displayName: "Shout",
    args: [],
    run: (context, text) => String(text || "").toUpperCase(), // args after context
  },
];
```

- **requestHooks** run before a request is sent. Each hook receives `{ request, store, app }`.
- **responseHooks** run after a response arrives. Each hook receives `{ request, response, store, app }`.
- **templateTags** define `{% name %}` tags. `run(context, ...args)` receives a context with
  `renderPurpose`, `context`, `meta`, `store`, `app` and `util`, followed by the tag's arguments. It may return a value or a promise.

Hooks run file by file, in the order the files were loaded, and within a file in the order listed.

## The context

| Object     | What it holds                                                                                                                                                                                                                                                                         |
| ---------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `request`  | The request being sent: `getUrl`/`setUrl`, `getMethod`/`setMethod`, `getHeader`/`getHeaders`/`hasHeader`/`setHeader`/`addHeader`/`removeHeader`, `getBody`/`setBody`. It also has `getEnvironmentVariable`, `getEnvironment` and `setEnvironmentVariable` for the active environment. |
| `response` | Response hooks only: `getStatusCode`, `getStatusMessage`, `getTime`, `getBytesRead`, `getHeader`/`getHeaders`, `getBody`. It is `null` in request hooks.                                                                                                                              |
| `store`    | Key-value storage with `getItem`, `setItem` and `hasItem`. The methods return promises.                                                                                                                                                                                               |
| `app`      | `alert(title, message)` adds a line to the plugin log. `prompt` returns `null` and `getPath` returns `''`; plugins cannot open dialogs or read paths.                                                                                                                                 |
| `console`  | `log`, `info`, `warn`, `error`. Output appears in the request's console.                                                                                                                                                                                                              |

Header names are matched without regard to case.

## `require()`

There is no Node runtime. `require()` gives a small set of modules instead, and refuses any other name:

| Module                  | What it has                                                                                                                                                 |
| ----------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `path` (or `node:path`) | `join`, `resolve`, `normalize`, `basename`, `dirname`, `extname`, `isAbsolute`, `sep`. Paths use `/`; `resolve` starts at the plugins folder.               |
| `crypto`                | `createHash` and `createHmac` (`md5`, `sha1`, `sha256`, `sha384`, `sha512`), `randomBytes`, `randomUUID`, `getHashes`.                                      |
| `fs`, `fs/promises`     | Read-only: `readFileSync`, `existsSync`, `readdirSync`, `statSync` and their promise forms. Only files inside the plugins folder can be read; writes throw. |
| `buffer`                | `Buffer.from(text, 'utf8' / 'hex' / 'base64')` and `toString` in those encodings. `Buffer` is also a global in plugin code.                                 |
| `./name` or `./name.js` | Another plugin file in the plugins folder, loaded once and shared.                                                                                          |

## Limits

- `require()` covers only the modules above. There is no `child_process`, `http`, `net` or `os`.
- No network access, and no filesystem access outside the read-only `fs` above.
- A loop may run at most 2,000,000 iterations and recursion is limited to 256 frames. A plugin that exceeds
  either is stopped and the error is recorded in the plugin log.
- There is no separate wall-clock limit; the iteration limit is what stops a runaway plugin.
- A plugin that fails to load or throws does not stop the request. The error is recorded and the request
  goes ahead unchanged.

## Template tags

A tag written as `{% name %}` in a URL, header or body calls the first plugin tag with that name. Built-in
tags (`uuid`, `now`, `timestamp`, `response`) take precedence over plugin tags with the same name, so a
plugin cannot replace them.

## Compatibility with Insomnia plugins

This is not a drop-in runtime. Plugins that use Node modules beyond the ones above, network access, the
Insomnia `app` dialogs or file writes will not run here. Check a plugin against this document before relying
on it.

## Example

Preferences → Plugins → **Add example** writes a small example plugin into the plugins folder.
