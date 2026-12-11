// Dev-only driver: click the devmock UI hard and watch the JS heap.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const PORT = 9445;
const URL = process.argv[2] ?? "http://127.0.0.1:1421/devmock.html";

const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    "--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-stress-1",
    "--no-first-run",
    "--window-size=1200,800",
    URL,
  ],
  { stdio: "ignore" },
);

async function getTarget() {
  for (let i = 0; i < 30; i++) {
    try {
      const r = await fetch(`http://127.0.0.1:${PORT}/json`);
      const ts = await r.json();
      const p = ts.find((t) => t.type === "page" && t.url.includes("devmock"));
      if (p) return p;
    } catch {
      /* chrome starting */
    }
    await delay(500);
  }
  throw new Error("no devmock page");
}
const page = await getTarget();
const ws = new WebSocket(page.webSocketDebuggerUrl);
await new Promise((res, rej) => { ws.onopen = res; ws.onerror = rej; });

let seq = 0;
const pending = new Map();
ws.onmessage = (ev) => {
  const m = JSON.parse(ev.data);
  if (m.id && pending.has(m.id)) { pending.get(m.id)(m); pending.delete(m.id); }
};
function send(method, params = {}) {
  return new Promise((res) => {
    const id = ++seq;
    pending.set(id, res);
    ws.send(JSON.stringify({ id, method, params }));
  });
}
async function ev(expression) {
  const r = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  return r.result?.result?.value;
}

await delay(4000); // mount
console.log("mounted:", await ev(`!!document.querySelector('.list .row')`));

async function heap() {
  return await ev(`(performance.memory ? Math.round(performance.memory.usedJSHeapSize/1048576) : -1)`);
}

// Round 1: rail-scope cycling ×40 (the user's click pattern)
const t0 = await heap();
for (let i = 0; i < 40; i++) {
  const idx = (i % 5) + 2; // rail items: 1=全部,2..5=图片..文档
  await ev(`document.querySelectorAll('.rail .item')[${idx}].click()`);
  await delay(120);
}
await delay(1500);
const t1 = await heap();

// Round 2: row selections + sorts + search mode
for (let i = 0; i < 30; i++) {
  await ev(`(document.querySelectorAll('.list .row')[3] ?? {}).click?.()`);
  await ev(`document.querySelector('.hcell')?.click()`);
  await delay(60);
}
await ev(`document.getElementById('canvas-search').value='f'`);
await ev(`document.getElementById('canvas-search').dispatchEvent(new Event('input',{bubbles:true}))`);
await delay(800);
const t2 = await heap();
await delay(3000);
const t3 = await heap();

console.log(`heap MB: start=${t0} after-40-scopes=${t1} after-30-rows+sorts+search=${t2} +3s-settle=${t3}`);
console.log("rows:", await ev(`document.querySelectorAll('.list .row').length`));
console.log("active row:", await ev(`!!document.querySelector('.row.active')`));
const verdict = t3 - t0 < 60 ? "PASS (Δ<60MB)" : "SUSPECT (Δ≥60MB)";
console.log("verdict:", verdict);
chrome.kill();
process.exit(0);
