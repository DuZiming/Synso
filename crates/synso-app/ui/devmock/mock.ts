// Dev-only mock of the Tauri IPC surface so the real Shell components
// run in a plain browser (devmock.html) for renderer-side debugging —
// memory-leak hunting without the native shell. Never bundled into the
// app (only referenced by devmock.html, a dev-only vite input).

type Invoke = (cmd: string, args: Record<string, unknown>) => Promise<unknown>;

const FAKE_TOTAL = 800_000;

function itemAt(i: number) {
  return {
    id: i + 1,
    path: `D:\\素材库\\分组${Math.floor(i / 500)}\\file_${i}.mp4`,
    name: `file_${i}.mp4`,
    size: 1_000_000 + ((i * 7919) % 400_000_000),
    mtime: 1_700_000_000 + ((i * 13) % 31_536_000),
    ext: "mp4",
  };
}

const scopeTotal = (scope: unknown): number => {
  const s = scope as { kind: string; value?: { t: string } };
  if (s?.kind === "all") return FAKE_TOTAL;
  const t = s?.value?.t ?? "other";
  return Math.floor(FAKE_TOTAL * ({ image: 0.3, video: 0.4, audio: 0.05, doc: 0.15, other: 0.1 } as Record<string, number>)[t]);
};

const invoke: Invoke = async (cmd, args) => {
  await new Promise((r) => setTimeout(r, 5 + Math.random() * 20));
  switch (cmd) {
    case "browse": {
      const { scope, sort, offset, limit } = args as never as {
        scope: unknown; sort: { key: string; desc: boolean }; offset: number; limit: number;
      };
      // Sort orders are approximated (id-order permutations) — the store
      // logic under test doesn't care about exact ordering.
      const base = sort.key === "size" ? [] : [];
      void base;
      const total = scopeTotal(scope);
      const items = Array.from({ length: Math.min(limit, Math.max(0, total - offset)) }, (_, k) => {
        const i = offset + k;
        return sort.key === "size"
          ? { ...itemAt(FAKE_TOTAL - i), id: i + 1 }
          : itemAt(i);
      });
      return { items, total };
    }
    case "browse_total":
      return scopeTotal(args.scope);
    case "library_stats":
      return {
        files: FAKE_TOTAL, dirs: 90_000, totalBytes: 6.4e12,
        hashedFirst: 90_000, hashedFull: 500_000, hashSkipped: 310,
        lastScanAt: Math.floor(Date.now() / 1000) - 3600,
      };
    case "file_detail":
      return { id: args.id as number, ctime: 1_690_000_000, atime: 1_700_000_000, hash_first: 11, hash_full: 22 };
    case "search": {
      const { offset, limit } = args as never as { offset: number; limit: number };
      const total = 12_345;
      return { hits: Array.from({ length: Math.min(limit, total - offset) }, (_, k) => ({ ...itemAt(offset + k), is_dir: false })), total };
    }
    case "engine_stats":
      return { files: FAKE_TOTAL, dirs: 90_000, warm: true, internedBytes: 85_000_000 };
    case "settings_get":
      return { first_run_done: true, language: "auto" } as never;
    case "list_volumes":
      return [
        { path: "C:\\", label: "系统", total_bytes: 2e12, available_bytes: 1.2e12 },
        { path: "D:\\", label: "素材", total_bytes: 4e12, available_bytes: 0.8e12 },
      ];
    case "plugin:event|listen":
      // v2's listen() registers through the event plugin's invoke; the
      // id is opaque. No real events will ever fire.
      return Math.floor(Math.random() * 1e9);
    case "plugin:event|unlisten":
      return null;
    case "open_path":
    case "quick_show":
    case "reveal_path":
      return null;
    case "quick_info":
      return { registered: true } as never;
    default:
      console.warn("[devmock] unhandled invoke:", cmd);
      return null;
  }
};

// @tauri-apps/api v2 reads window.__TAURI_INTERNALS__ (invoke + metadata)
// and window.__TAURI__.event.listen for the event API.
(window as never as Record<string, unknown>).__TAURI_INTERNALS__ = {
  invoke,
  metadata: { currentWindow: { label: "main" }, currentWebview: { label: "main" } },
  plugins: {},
  transformCallback: (cb: unknown) => cb as number,
};
(window as never as Record<string, unknown>).__TAURI__ = {
  event: {
    listen: async () => () => {},
    emit: async () => {},
  },
  window: {
    getCurrentWindow: () => ({
      minimize() {}, toggleMaximize() {}, close() {}, startDragging() {},
    }),
  },
};
console.info("[devmock] Tauri IPC mocked —", "click away");
