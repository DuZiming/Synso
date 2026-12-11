import { assert, describe, it } from "vitest";
import { createNav } from "../../lib/nav";

// 导航历史(计划任务5):open 压栈清前进栈、back/forward 在栈内移动、
// 重复打开同视图不入栈。
describe("createNav", () => {
  const libAll = { kind: "library", scope: { kind: "all" } } as const;
  const libImg = {
    kind: "library",
    scope: { kind: "byType", value: { t: "image" } },
  } as const;
  const flame = { kind: "tool", tool: "flame" } as const;
  const settings = { kind: "settings" } as const;

  it("初始视图即 current,双向皆不可走", () => {
    const nav = createNav(libAll);
    assert.deepEqual(nav.snapshot.current, libAll);
    assert.isFalse(nav.snapshot.canBack);
    assert.isFalse(nav.snapshot.canForward);
  });

  it("open→open→back 回到首个且可前进", () => {
    const nav = createNav(libAll);
    nav.open(libImg);
    nav.open(flame);
    assert.deepEqual(nav.snapshot.current, flame);
    nav.back();
    assert.deepEqual(nav.snapshot.current, libImg);
    assert.isTrue(nav.snapshot.canForward);
    nav.back();
    assert.deepEqual(nav.snapshot.current, libAll);
    assert.isFalse(nav.snapshot.canBack);
  });

  it("back 后 open 新视图则前进栈清空", () => {
    const nav = createNav(libAll);
    nav.open(libImg);
    nav.open(flame);
    nav.back(); // 现在在 libImg,前进栈里有 flame
    nav.open(settings);
    assert.deepEqual(nav.snapshot.current, settings);
    assert.isFalse(nav.snapshot.canForward, "前进栈必须被清空");
  });

  it("forward 走到之前的位置", () => {
    const nav = createNav(libAll);
    nav.open(libImg);
    nav.back();
    nav.forward();
    assert.deepEqual(nav.snapshot.current, libImg);
    assert.isFalse(nav.snapshot.canForward);
  });

  it("重复 open 同一视图不入栈", () => {
    const nav = createNav(libAll);
    nav.open(libAll);
    nav.open(libAll);
    assert.isFalse(nav.snapshot.canBack, "同视图重复 open 不产生历史");
    const nav2 = createNav(libImg);
    nav2.open({
      kind: "library",
      scope: { kind: "byType", value: { t: "image" } },
    });
    assert.isFalse(nav2.snapshot.canBack, "等值 scope 视为同一视图");
  });
});
