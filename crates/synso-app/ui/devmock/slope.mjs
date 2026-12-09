// Dev-only heap-slope probe: accelerated fs-changed storm (150ms), heap
// samples every 6s for ~66s. A positive slope = the renderer leak.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const parts = process.argv[2] ?? "";
const PORT = 9560 + Math.floor(Math.random() * 200);
const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-slope-${Date.now()}`,
    "--no-first-run",
    "--window-size=1200,800",
    `http://127.0.0.1:1421/devmock.html?p=${parts}`,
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
async function ev(expression, ms = 5000) {
  return Promise.race([
    send("Runtime.evaluate", { expression, returnByValue: true }).then((r) => r.result?.result?.value),
    delay(ms).then(() => "TIMEOUT"),
  ]);
}
const heap = () => ev(`Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)`);
await delay(4000);
await ev(`window.__stormOn = true`);
console.log(`p=${parts || "(all)"} storm on (150ms) — heap every 6s:`);
const samples = [];
for (let i = 0; i < 11; i++) {
  const h = await heap();
  samples.push(h);
  console.log(`  t=${i * 6}s heap=${h}MB`);
  await delay(6000);
}
const nums = samples.filter((s) => typeof s === "number");
if (nums.length >= 3) {
  const slope = (nums[nums.length - 1] - nums[0]) / ((nums.length - 1) * 6);
  console.log(`slope ≈ ${slope.toFixed(2)} MB/s → ${slope > 0.05 ? "LEAK" : "flat"}`);
}
chrome.kill();
process.exit(0);
