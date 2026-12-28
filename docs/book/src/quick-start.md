# Quick start

1. Start the app. The dashboard lists your collections. Create one with **Create**, or bring one in with
   **Import** (see [Import and export](import-export.md)).
2. Open a collection and create a request with `cmd-n` (`ctrl-n` on Linux and Windows).
3. Type the URL in the URL bar, choose the method, and press **Send** (`cmd-enter`, or `ctrl-enter`).
4. The response appears in the response pane. Its Headers, Console and Timeline tabs show what was sent and
   received.

Requests can be duplicated (`cmd-d`), organised into folders (`cmd-shift-n`), and found with Quick Open (`cmd-p`),
which matches request names and URLs. On Linux and Windows each of these uses Ctrl in place of Cmd.

## Where your data is stored

The app keeps everything in one data file, `data.json`, in its own folder:

- macOS: `~/Library/Application Support/rustomnia/`
- Linux: `~/.config/rustomnia/`
- Windows: the roaming application data folder, under `rustomnia`.

A portable copy (the Windows portable zip, or any copy with a file named `portable` beside the program) keeps the file
in a `data` folder beside the program, with its backups and plugins. Its passwords and keys are still in the secret
store of the computer it runs on, so they do not move with the folder.

Passwords, tokens and other secrets are kept in the system's secret store (the macOS Keychain, Windows Credential
Manager or the Secret Service on Linux) rather than in the file. Where there is no secret store, they stay in the
file and the app says so.

Builds from before the rename kept their data in an `insomnia-rs` folder; the first start moves it.

Nothing is sent anywhere except the requests you send and the git commands you start.
