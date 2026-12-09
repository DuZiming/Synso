// Dev-only: probe one ?p= combo in a fresh renderer; verdict from a
// raced evaluate. Usage: node devmock/probe1.mjs "<parts>"
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const parts = process.argv[2] ?? "";
const PORT = 9500 + Math.floor(Math.random() * 300);
const chrome = spawn(
  "C:/Program Files/Google/Chrome/Application/chrome.exe",
  [
    "--headless=new",
    `--remote-debugging-port=${PORT}`,
    `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-p1-${Date.now()}`,
    "--no-first-run",
    "--window-size=1200,800",
    `http://127.0.0.1:1421/devmock.html?p=${parts}`,
  ],
  { stdio: "ignore" },
);
try {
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
  const opened = await Promise.race([
    new Promise((res) => { ws.onopen = () => res(true); ws.onerror = () => res(false); }),
    delay(4000).then(() => false),
  ]);
  if (!opened) throw new Error("ws fail");
  const storm = process.argv[3] === "storm";
  const verdict = await Promise.race([
    new Promise((res) => {
      ws.onmessage = (ev) => {
        const m = JSON.parse(ev.data);
        if (m.id === (storm ? 3 : 1)) {
          const v = m.result?.result?.value;
          res(v === 42 ? (storm ? "HEALTHY+STORM" : "HEALTHY") : "ODD:" + JSON.stringify(m.result ?? m.error ?? {}).slice(0, 120));
        }
      };
      if (!storm) {
        ws.send(JSON.stringify({ id: 1, method: "Runtime.evaluate", params: { expression: "6*7", returnByValue: true } }));
      } else {
        setTimeout(() => {
          ws.send(JSON.stringify({ id: 2, method: "Runtime.evaluate", params: { expression: "window.__stormOn = true", returnByValue: true } }));
        }, 500);
        setTimeout(() => {
          ws.send(JSON.stringify({ id: 3, method: "Runtime.evaluate", params: { expression: "6*7", returnByValue: true } }));
        }, 12000);
      }
    }),
    storm ? delay(20000).then(() => "WEDGED-BY-STORM") : delay(6000).then(() => "WEDGED"),
  ]);
  console.log(`p=${parts || "(all)"} → ${verdict}`);
} catch (e) {
  console.log(`p=${parts || "(all)"} → ERR ${e.message}`);
}
chrome.kill();
process.exit(0);
