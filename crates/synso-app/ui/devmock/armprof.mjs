// Dev-only: arm the profiler on a quiet page, THEN flip the storm on,
// and capture the pump's frames from the first second.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = 9482;
const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-arm-${Date.now()}`,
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
await send("Profiler.enable");
await send("Profiler.setSamplingInterval", { interval: 200 });
await delay(3000); // quiet mount
console.log("quiet probe:", await ev(`6*7`, 3000));
await send("Profiler.start");
await ev(`window.__stormOn = true`, 3000);
console.log("storm armed, profiling 8s…");
await delay(8000);
const prof = await Promise.race([
  send("Profiler.stop"),
  delay(6000).then(() => null),
]);
if (!prof) {
  console.log("PROFILER STOP TIMEOUT");
  chrome.kill();
  process.exit(1);
}
const p = prof.result.profile;
const nodes = new Map(p.nodes.map((n) => [n.id, n]));
const self = new Map();
for (const { id } of p.nodes) self.set(id, 0);
for (const s of p.samples) self.set(s, (self.get(s) ?? 0) + 1);
const hits = p.samples.length;
const rows = [...self.entries()]
  .filter(([, c]) => c > 0)
  .sort((a, b) => b[1] - a[1])
  .slice(0, 20)
  .map(([id, c]) => {
    const f = nodes.get(id).callFrame;
    const fn = f.functionName || "(anonymous)";
    const url = (f.url || "").replace(/^http:\/\/127\.0\.0\.1:1421\//, "").slice(0, 70);
    return `${((c / hits) * 100).toFixed(1)}%  ${fn}  @  ${url}:${f.lineNumber + 1}`;
  });
console.log(`samples=${hits}`);
console.log(rows.join("\n"));
console.log("post-storm probe:", await ev(`6*7`, 2500));
chrome.kill();
process.exit(0);
