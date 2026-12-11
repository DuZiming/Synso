// Dev-only CDP profiler for the devmock page: samples the (possibly
// hung) renderer's main thread and prints the hottest self-time frames.
// Usage: node devmock/prof.mjs [url]
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = Number(process.env.CDP_PORT ?? 9444);
const URL = process.argv[2] ?? "http://127.0.0.1:1421/devmock.html";

let chrome = { kill() {} };
if (!process.env.CDP_PORT) {
  chrome = spawn(
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    [
      "--headless=new",
      `--remote-debugging-port=${PORT}`,
      `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-prof-${Date.now()}`,
      "--no-first-run",
      "--window-size=1200,800",
      "about:blank",
    ],
    { stdio: "ignore" },
  );
}

async function getTargets() {
  for (let i = 0; i < 30; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${PORT}/json`);
      return await r.json();
    } catch {
      await delay(500);
    }
  }
  throw new Error("chrome never came up");
}

const targets = await getTargets();
const page = targets.find((t) => t.type === "page" && t.url.includes("devmock")) ?? targets.find((t) => t.type === "page");
if (!page) throw new Error("no page target");
console.log("page target:", page.webSocketDebuggerUrl);

const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => {
  ws.onopen = res;
  ws.onerror = rej;
});

let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => {
  const msg = JSON.parse(ev.data);
  if (msg.id && pending.has(msg.id)) {
    pending.get(msg.id)(msg);
    pending.delete(msg.id);
  }
};
function send(method, params = {}) {
  return new Promise((res) => {
    const id = ++seq;
    pending.set(id, res);
    ws.send(JSON.stringify({ id, method, params }));
  });
}

await send("Profiler.enable");
await send("Profiler.setSamplingInterval", { interval: 200 });
await send("Page.enable");
if (!page.url.includes("devmock")) await send("Page.navigate", { url: URL });
await delay(6000); // let it mount (or wedge)
await send("Profiler.start");
await delay(3000);
const prof = await send("Profiler.stop");
console.log("profiled. now DOM/metrics via fetch of /json is moot; parsing…");

// Aggregate self-time per function.
const p = prof.result.profile;
const nodes = new Map(p.nodes.map((n) => [n.id, n]));
const self = new Map();
const byUrl = new Map();
for (const { id } of p.nodes) self.set(id, 0);
for (const s of p.samples) self.set(s, (self.get(s) ?? 0) + 1);
const hits = p.samples.length;
const rows = [...self.entries()]
  .filter(([, c]) => c > 0)
  .sort((a, b) => b[1] - a[1])
  .slice(0, 18)
  .map(([id, c]) => {
    const n = nodes.get(id);
    const f = n.callFrame;
    const fn = f.functionName || "(anonymous)";
    const url = (f.url || "").replace(/^.*\/dev\//, "").slice(0, 60);
    return `${((c / hits) * 100).toFixed(1)}%  ${fn}  @  ${url}:${f.lineNumber + 1}`;
  });
console.log(`samples=${hits}`);
console.log(rows.join("\n"));

// Also try a quick evaluate with a short manual timeout — proves hang.
const t0 = Date.now();
const evalResult = await Promise.race([
  send("Runtime.evaluate", { expression: "1+1", returnByValue: true }),
  delay(2500).then(() => "EVAL_TIMEOUT (renderer busy)"),
]);
console.log(
  `evaluate: ${typeof evalResult === "string" ? evalResult : JSON.stringify(evalResult.result?.result)} in ${Date.now() - t0}ms`,
);

chrome.kill();
process.exit(0);
