# Keyboard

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
