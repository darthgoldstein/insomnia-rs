# User guide

This guide covers the basics: first steps, environments and templates, importing and exporting, and keyboard
shortcuts. Plugins are described in [plugins.md](plugins.md).

## Quick start

1. Start the app. The dashboard lists your collections. Create one from the dashboard, or import one with the
   dashboard's **Import** button (see [Import and export](#import-and-export)).
2. Open a collection and create a request with `cmd-n` (`ctrl-n` on Linux and Windows).
3. Type the URL in the URL bar, choose the method, and press **Send** (`cmd-enter`, or `ctrl-enter`).
4. The response appears in the response pane. Its Headers, Console and Timeline tabs show what was sent and
   received.

Requests can be duplicated (`cmd-d`), organised into folders (`cmd-shift-n`), and searched with quick open
(`cmd-p`), which matches request names and URLs. On Linux and Windows each of these uses Ctrl in place of Cmd.

## Where your data is stored

The app keeps everything in one data file, `data.json`, in its own folder:

- macOS: `~/Library/Application Support/insomnia-rs/`
- Linux: `~/.config/insomnia-rs/`
- Windows: the roaming application data folder, under `insomnia-rs`.

Nothing is sent anywhere except the requests you send.

## Environments and templates

Values that change between setups (base URLs, tokens) belong in an environment. Put a variable in a URL,
header or body as `{{ name }}`; the app replaces it with the value from the active environment.

- Environments can be nested: a sub-environment inherits from its parent and overrides some values.
- A private environment is marked as private in an Insomnia export (`isPrivate`); it is still exported.
- A variable that has no value is shown as missing in the URL bar, so a typo is visible.

Built-in template tags are written `{% name %}`: `uuid`, `now`, `timestamp` and `response`.

Typing `{{` or `{%` in the URL bar or the body editor offers the variables and tags that fit what you have typed.

## GraphQL

A GraphQL body has a query editor and a variables editor. **Fetch Schema** sends the standard introspection query to the
request's URL, with its headers, auth and certificates. Once the schema is in, the query editor suggests the fields of the
selection the cursor is in, and a field's arguments inside its parentheses. The schema is kept until the app quits;
**Refresh Schema** fetches it again.

Plugins can add more tags (see [plugins.md](plugins.md)). Typing `{%` offers the tag names.

## Import and export

**Import** (the dashboard's Import button, or the clipboard) reads:

- Insomnia export files (v4, and the older v1 to v3 formats), including environments and folders
- Postman collections (v2.1)
- Postman environment and globals files, which join the open collection as an environment (or become a
  collection of their own when none is open); disabled values are left out
- HAR files exported from a browser's network panel, or a single request or entry copied out of one
- OpenAPI and Swagger documents (JSON or YAML)
- a `curl` command, which becomes one request

Imports that fail say why. A file that is none of these formats is refused rather than guessed at.

**Export** writes the current collection as an Insomnia v4 export file, so it can be imported back or into
Insomnia.

## Menus

On macOS the app's commands are in the menu bar at the top of the screen. On Linux and Windows, where there is no
global menu bar, the **Menu** button at the top right of the window lists the same commands, each with its shortcut.

## Keyboard and screen readers

Every button, tab, row and menu item can be reached with the keyboard: **Tab** moves to the next control and
**Shift-Tab** to the previous one, and **Enter** or **Space** presses the focused control. The focused control has
an outline. Code editors keep Tab for indenting. Each control has a name for screen readers such as VoiceOver.

**Reduce motion** in Preferences shows switches and spinners in their final state instead of animating them.

## Keyboard shortcuts

| Action                   | macOS         | Linux and Windows | Name in `data.json` |
| ------------------------ | ------------- | ----------------- | ------------------- |
| Send request             | `cmd-enter`   | `ctrl-enter`      | `SendRequest`       |
| New request              | `cmd-n`       | `ctrl-n`          | `NewRequest`        |
| New folder               | `cmd-shift-n` | `ctrl-shift-n`    | `NewFolder`         |
| Focus the URL bar        | `cmd-l`       | `ctrl-l`          | `FocusUrl`          |
| Preferences              | `cmd-,`       | `ctrl-,`          | `OpenSettings`      |
| Show or hide the sidebar | `cmd-\`       | `ctrl-\`          | `ToggleSidebar`     |
| Duplicate request        | `cmd-d`       | `ctrl-d`          | `DuplicateRequest`  |
| Close a dialog           | `escape`      | `escape`          | `CloseOverlay`      |
| Dashboard                | `cmd-shift-d` | `ctrl-shift-d`    | `GoDashboard`       |
| Quick open               | `cmd-p`       | `ctrl-p`          | `QuickOpen`         |
| Quit                     | `cmd-q`       | `ctrl-q`          | `Quit`              |

Change a shortcut in Preferences → Keyboard shortcuts: choose **Change**, press the new keys, and press
Escape to cancel. Changes take effect after you restart the app. A shortcut that does not parse is ignored and
the default is used.

Preferences and the empty request pane show each shortcut the way the platform writes it (`⇧ ⌘ N` on macOS,
`Ctrl+Shift+N` elsewhere). In `data.json`, `cmd` is the Command key on macOS and the Super key on Linux and Windows,
and `ctrl` is Control everywhere; a shortcut saved on one platform keeps the same keys on another.
