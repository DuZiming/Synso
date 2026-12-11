import { assert, describe, it, vi } from "vitest";
import { mount, unmount } from "svelte";
import { createNav } from "../../lib/nav";
import Canvas from "../Canvas.svelte";

// 复现渲染泵(真机卡死根因):挂载 Canvas 若存在微任务级反应循环,
// 本测试会在超时内根本跑不到 assert —— 视为复现成功。
// tauri 全量 mock:组件不应触达真实 IPC。
vi.mock("../../lib/tauri", () => ({
  browse: vi.fn(async () => ({ items: [], total: 0 })),
  browseTotal: vi.fn(async () => 0),
  search: vi.fn(async () => ({ hits: [], total: 0 })),
  openPath: vi.fn(async () => {}),
  fileDetail: vi.fn(async () => null),
}));

describe("Canvas mount pump", () => {
  it("挂载后稳定(泵则超时)", async () => {
    const target = document.createElement("div");
    document.body.appendChild(target);
    const nav = createNav();
    const component = mount(Canvas, { target, props: { nav, title: "全部" } });
    // 让所有微任务/宏任务跑 1.5 秒:泵会占满事件循环,此 await 不会被resolve
    // 之前真机是"一挂载就死"——这里同样应当卡到超时。
    await new Promise((r) => setTimeout(r, 1500));
    const rows = target.querySelectorAll(".row").length;
    unmount(component);
    target.remove();
    assert.isAtLeast(rows, 0, "mounted and settled");
  }, 8000);
});
