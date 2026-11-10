// Dev-only: fresh renderer → load → CLICK rail items ×12 → probe health
// + heap. One shot, deterministic profile dir.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = 9477;
const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-clickprobe-${Date.now()}`,
    "--no-first-run",
    "--window-size=1200,800",
    "http://127.0.0.1:1421/devmock.html",
  ],
  { stdio: "ignore" },
);
async function attach() {
  for (let i = 0; i < 30; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${PORT}/json`);
      const ts = await r.json();
      const p = ts.find((t) => t.type === "page" && t.url.includes("devmock"));
      if (p) return p;
    } catch { /* boot */ }
    await delay(500);
  }
  throw new Error("no page");
}
const page = await attach();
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
async function ev(expression, ms = 4000) {
  return Promise.race([
    send("Runtime.evaluate", { expression, returnByValue: true }).then((r) => r.result?.result?.value),
    delay(ms).then(() => "TIMEOUT"),
  ]);
}
await delay(5000);
console.log("mounted:", await ev(`!!document.querySelector('.list .row')`));
console.log("heap0:", await ev(`Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)`));
for (let i = 0; i < 12; i++) {
  const r = await ev(`(() => { const el = document.querySelectorAll('.rail .item')[${(i % 5) + 1}]; el?.click(); return el ? 'ok' : 'missing'; })()`, 4000);
  if (i % 4 === 3) console.log(`click ${i + 1}: ${r}`);
  if (r === "TIMEOUT") break;
  await delay(250);
}
await delay(1500);
console.log("rows:", await ev(`document.querySelectorAll('.list .row').length`));
console.log("heap1:", await ev(`Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)`));
console.log("probe:", await ev(`6*7`, 3000));
chrome.kill();
process.exit(0);
