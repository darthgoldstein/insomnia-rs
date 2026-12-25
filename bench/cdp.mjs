// Evaluate JavaScript in a page of a Chromium-based app over its DevTools debugging port, and print the result.
// Used only to set up Insomnia for bench/compare.py (dismiss the welcome screens, fill the import form, pick a
// request); every timed action is sent as a key press, the same way for both apps.
//
//   node bench/cdp.mjs <port> <part of the page URL> '<expression>'
const [port, match, expr] = process.argv.slice(2);
const list = await (await fetch(`http://127.0.0.1:${port}/json/list`)).json();
const page = list.find((p) => p.type === "page" && p.url.includes(match));
if (!page) {
  console.log(JSON.stringify(`no page matching ${match}`));
  process.exit(1);
}
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((r) => ws.addEventListener("open", r));
ws.send(
  JSON.stringify({
    id: 1,
    method: "Runtime.evaluate",
    params: { expression: expr, awaitPromise: true, returnByValue: true },
  }),
);
ws.addEventListener("message", (e) => {
  const m = JSON.parse(e.data);
  if (m.id === 1) {
    const r = m.result?.result;
    console.log(JSON.stringify(r && "value" in r ? r.value : (m.result ?? null)));
    process.exit(0);
  }
});
