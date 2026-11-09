import { assert, describe, it, beforeEach, afterEach } from "vitest";
import { mount, unmount } from "svelte";
import TitleBar from "../TitleBar.svelte";

// TitleBar 的三枚窗口按钮必须是真按钮:可聚焦、可点,且自身不带
// data-tauri-drag-region——带了会被拖拽区吞掉点击(计划 Review Focus #5)。
describe("TitleBar", () => {
  let target: HTMLElement;
  let component: ReturnType<typeof mount> | null = null;

  beforeEach(() => {
    target = document.createElement("div");
    document.body.appendChild(target);
  });

  afterEach(() => {
    if (component) unmount(component);
    component = null;
    target.remove();
  });

  it("渲染三枚 data-window-btn 窗口按钮", () => {
    component = mount(TitleBar, { target, props: { title: "Synso" } });
    const btns = target.querySelectorAll("button[data-window-btn]");
    assert.equal(btns.length, 3);
  });

  it("按钮不携带 data-tauri-drag-region(拖拽区不得吞点击)", () => {
    component = mount(TitleBar, { target, props: { title: "Synso" } });
    const btns = target.querySelectorAll("button[data-window-btn]");
    for (const b of btns) {
      assert.isFalse(b.hasAttribute("data-tauri-drag-region"));
    }
  });

  it("按钮按 DOM 顺序可聚焦(键盘可达)", () => {
    component = mount(TitleBar, { target, props: { title: "Synso" } });
    const btns = target.querySelectorAll<HTMLButtonElement>(
      "button[data-window-btn]",
    );
    for (const b of btns) {
      b.focus();
      assert.equal(document.activeElement, b);
    }
  });

  it("标题文案渲染", () => {
    component = mount(TitleBar, { target, props: { title: "婚礼剪辑项目" } });
    assert.include(target.textContent ?? "", "婚礼剪辑项目");
  });
});
