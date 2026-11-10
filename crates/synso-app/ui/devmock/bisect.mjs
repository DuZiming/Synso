// Dev-only: load devmock?p=<parts> in a FRESH chrome; after N seconds
// probe the renderer: answer = healthy, timeout = wedged. Prints a table.
import { spawn } from "node:child_process";
import { setTimeout as delay } from "node:timers/promises";

const BASE = 9500;
const parts = ["rail", "status", "detail", "canvas", "rail,canvas", "canvas,status", "rail,status,detail", ""];

for (const p of parts) {
  const port = BASE + Math.floor(Math.random() * 200);
  const url = `http://127.0.0.1:1421/devmock.html?p=${p}`;
  const chrome = spawn(
    "C:/Program Files/Google/Chrome/Application/chrome.exe",
    [
      "--headless=new",
      `--remote-debugging-port=${port}`,
      `--user-data-dir=C:/Users/admin/AppData/Local/Temp/synso-bis-${Date.now()}`,
      "--no-first-run",
      "--window-size=1200,800",
      url,
    ],
    { stdio: "ignore" },
  );
  await delay(9000); // load + mount (+ wedge if it's going to)
  let verdict = "no-page";
  try {
    const r = await fetch(`http://127.0.0.1:${port}/json`);
    const ts = await r.json();
    const page = ts.find((t) => t.type === "page" && t.url.includes("devmock"));
    if (page) {
      const ws = new WebSocket(page.webSocketDebuggerUrl);
      const opened = await Promise.race([
        new Promise((res) => { ws.onopen = () => res(true); ws.onerror = () => res(false); }),
        delay(4000).then(() => false),
      ]);
      if (!opened) verdict = "WS_FAIL";
      else {
        verdict = await Promise.race([
          new Promise((res) => {
            let id = 0;
            ws.onmessage = (ev) => {
              const m = JSON.parse(ev.data);
              if (m.id === 1) res(m.result?.result?.value === 42 ? "HEALTHY" : "EVAL_ODD");
            };
            ws.send(JSON.stringify({ id: ++id, method: "Runtime.evaluate", expression: "6*7", returnByValue: true }));
          }),
          delay(5000).then(() => "WEDGED"),
        ]);
      }
    }
  } catch (e) {
    verdict = "ERR " + (e.cause?.code ?? e.message).slice(0, 40);
  }
  console.log(`p=${p || "(all)"}  →  ${verdict}`);
  chrome.kill();
  await delay(1200);
}
process.exit(0);
