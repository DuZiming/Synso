// Dev-only inspector: attach to an ALREADY-RUNNING headless Chrome
// (CDP_PORT env) or spawn one; stream console live; report DOM state.
// Survives wedged renderers (logs stream before the final report).
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = Number(process.env.CDP_PORT ?? 9446);
const URL = process.argv[2] ?? "http://127.0.0.1:1421/devmock.html";
let chrome = { kill() {} };
if (!process.env.CDP_PORT) {
  chrome = spawn(
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    [
      "--headless=new",
      `--remote-debugging-port=${PORT}`,
      `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-p-${Date.now()}`,
      "--no-first-run",
      "--window-size=1200,800",
      "about:blank",
    ],
    { stdio: "ignore" },
  );
}

async function getTarget() {
  for (let i = 0; i < 40; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${PORT}/json`);
      const ts = await r.json();
      const p = ts.find((t) => t.type === "page" && (t.url.includes("devmock") || t.url === "about:blank"));
      if (p) return p;
    } catch { /* starting */ }
    await delay(500);
  }
  throw new Error("no page target");
}
const page = await getTarget();
console.log("attached:", page.url);
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });
let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
  if (m.method === "Runtime.consoleAPICalled") {
    const line = m.params.type + ": " + m.params.args.map((a) => a.value ?? a.description ?? "").join(" ");
    console.log("[live]", line.slice(0, 160));
  }
  if (m.method === "Runtime.exceptionThrown") {
    console.log("[live-EXC]", JSON.stringify(m.params.exceptionDetails.exception ?? {}).slice(0, 300));
  }
};
function send(method, params = {}) {
  return new Promise((res) => { const id = ++seq; pending.set(id, res); ws.send(JSON.stringify({ id, method, params })); });
}
async function ev(expression) {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true });
  return r.result?.result?.value;
}
await send("Runtime.enable");
await send("Page.enable");
if (!page.url.includes("devmock")) {
  await send("Page.navigate", { url: URL });
}
await delay(5000);
console.log("state:", await ev("JSON.stringify({shell: !!document.querySelector('.shell'), rail: document.querySelectorAll('.rail .item').length, rows: document.querySelectorAll('.list .row').length, heapMB: Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)})"));
await delay(5000);
console.log("state+5s:", await ev("JSON.stringify({rows: document.querySelectorAll('.list .row').length, heapMB: Math.round((performance.memory||{usedJSHeapSize:0}).usedJSHeapSize/1048576)})"));
chrome.kill();
process.exit(0);
