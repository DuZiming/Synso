// Dev-only leak probe: fresh renderer, REAL-CONDITION mock (fs-changed
// storm + 1.34M totals + long CJK paths). Samples the JS heap every 5s
// for 70s; phase 2 adds rail clicks. Heap climbing monotonically = leak.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = 9481;
const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-leak-${Date.now()}`,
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
async function ev(expression, ms = 5000) {
  return Promise.race([
    send("Runtime.evaluate", { expression, returnByValue: true }).then((r) => r.result?.result?.value),
    delay(ms).then(() => "TIMEOUT"),
  ]);
}
async function heap() {
  return ev(`Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)`);
}
await delay(5000);
console.log("mounted rows:", await ev(`document.querySelectorAll('.list .row').length`));
console.log("── phase 1: 纯事件风暴 70s(无交互)──");
let prev = await heap();
console.log("heap:", prev, "MB");
for (let s = 0; s < 14; s++) {
  await delay(5000);
  const h = await heap();
  console.log("heap:", h, "MB  (Δ" + (typeof h === "number" ? h - prev : "?") + ")");
  prev = typeof h === "number" ? h : prev;
}
console.log("── phase 2: + 点击 ×10 ──");
for (let i = 0; i < 10; i++) {
  await ev(`document.querySelectorAll('.rail .item')[${(i % 5) + 1}]?.click()`, 3000);
  await delay(400);
}
await delay(5000);
console.log("heap after clicks:", await heap(), "MB");
console.log("probe:", await ev(`6*7`, 3000));
chrome.kill();
process.exit(0);
