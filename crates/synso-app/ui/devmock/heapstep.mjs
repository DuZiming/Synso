// Dev-only: heap before/after a single browse invoke in the REAL app.
// Attaches via CDP to the devmock page (mock backend) vs the real app.
// Usage: node devmock/heapstep.mjs [url]
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = 9490;
const URL = process.argv[2] ?? "http://127.0.0.1:1421/devmock.html";
const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-hs-${Date.now()}`,
    "--no-first-run",
    "--window-size=1200,800",
    URL,
  ],
  { stdio: "ignore" },
);
let page = null;
for (let i = 0; i < 24; i++) {
  try {
    const r = await fetch(`http://127.0.0.1:${PORT}/json`);
    const ts = await r.json();
    page = ts.find((t) => t.type === "page" && t.url.includes("devmock"));
    if (page) break;
  } catch { /* boot */ }
  await delay(500);
}
if (!page) throw new Error("no page");
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
};
function send(method, params = {}) {
  return new Promise((res) => { const id = ++seq; pending.set(id, res); ws.send(JSON.stringify({ id, method, params })); });
}
async function ev(expression, ms = 10000) {
  const r = await Promise.race([
    send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true }),
    delay(ms).then(() => null),
  ]);
  return r?.result?.value;
}
const heap = () => ev(`Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)`);

await delay(5000);
console.log("── heap around 20 sequential scope switches ──");
for (let i = 0; i < 20; i++) {
  const before = await heap();
  const t0 = Date.now();
  await ev(`document.querySelectorAll('.rail .item')[${(i % 5) + 1}].click()`, 5000);
  await delay(300); // let the browse resolve
  const after = await heap();
  const dt = Date.now() - t0;
  console.log(`click ${i + 1}: ${before}→${after}MB (Δ${after - before}) ${dt}ms`);
}
await delay(3000);
const settle = await heap();
console.log(`settled: ${settle}MB`);
console.log("PROBE_DONE");
chrome.kill();
process.exit(0);
