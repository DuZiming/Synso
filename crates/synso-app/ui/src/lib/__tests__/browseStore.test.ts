import { assert, describe, it, vi } from "vitest";
import { createBrowseStore, PAGE } from "../browseStore";
import type { BrowseItem, BrowsePage } from "../types";

// 浏览数据源(计划任务8):页缓存/LRU/深页定位/错误保旧。
// fetcher 注入,browse 与 search 两种模式共用同一分页逻辑。
function item(i: number): BrowseItem {
  return { id: i + 1, path: `d/f${i}.txt`, name: `f${i}.txt`, size: i, mtime: 1, ext: "txt" };
}
function pageOf(offset: number, limit: number, total = 100_000): BrowsePage {
  const items: BrowseItem[] = [];
  for (let i = offset; i < Math.min(offset + limit, total); i++) items.push(item(i));
  return { items, total };
}

async function settle(): Promise<void> {
  await Promise.resolve();
  await Promise.resolve();
  await Promise.resolve();
}

describe("createBrowseStore", () => {
  it("初始:取第 0 页,ready 态,total 对齐", async () => {
    const fetcher = vi.fn((o: number, l: number) => Promise.resolve(pageOf(o, l)));
    const s = createBrowseStore(fetcher);
    s.ensure(0, 20);
    await settle();
    assert.equal(s.snapshot.state, "ready");
    assert.equal(s.snapshot.total, 100_000);
    assert.equal(s.snapshot.items[0].name, "f0.txt");
    assert.equal(fetcher.mock.calls[0][0], 0);
  });

  it("深页:loadPage(1799000) 请求含该行的页(50 对齐)", async () => {
    const fetcher = vi.fn((o: number, l: number) => Promise.resolve(pageOf(o, l)));
    const s = createBrowseStore(fetcher);
    s.ensure(1_799_000, 1_799_010);
    await settle();
    const offsets = fetcher.mock.calls.map((c) => c[0] as number);
    assert.ok(
      offsets.some((o) => o <= 1_799_000 && 1_799_000 < o + PAGE * 2),
      `requested offsets ${offsets} must cover 1799000`,
    );
    for (const o of offsets) assert.equal(o % PAGE, 0);
  });

  it("LRU:超 40 页逐出最旧,回访触发重取", async () => {
    const fetcher = vi.fn((o: number, l: number) => Promise.resolve(pageOf(o, l)));
    const s = createBrowseStore(fetcher);
    // 41 页(0..40)
    for (let p = 0; p <= 40; p++) {
      s.ensure(p * PAGE, p * PAGE + 1);
      await settle();
    }
    const callsAfterFill = fetcher.mock.calls.length;
    assert.isTrue(callsAfterFill >= 41);
    // 页 0 已被逐出(超出 40 页上限),回访必须重取 offset 0
    s.ensure(0, 10);
    await settle();
    const saw0 = fetcher.mock.calls.filter((c) => c[0] === 0).length;
    assert.isAtLeast(saw0, 2, "page 0 must have been evicted and refetched");
  });

  it("错误态:state=error 且不清空已有 items", async () => {
    let fail = false;
    const fetcher = (o: number, l: number) =>
      fail ? Promise.reject(new Error("boom")) : Promise.resolve(pageOf(o, l));
    const s = createBrowseStore(fetcher);
    s.ensure(0, 20);
    await settle();
    // resident 窗口扩展到连续缓存段(至少覆盖请求区间)
    const before = s.snapshot.items.length;
    assert.isAtLeast(before, 20);
    // 滚到未缓存页且后端失败
    fail = true;
    s.ensure(50_000, 50_010);
    await settle();
    assert.equal(s.snapshot.state, "error");
    assert.equal(s.snapshot.items.length, before, "old items survive the failure");
  });

  it("空洞:中间页缺失时只发布连续段,不得错位", async () => {
    let failOffset = -1;
    const fetcher = (o: number, l: number) =>
      o === failOffset
        ? Promise.reject(new Error("boom"))
        : Promise.resolve(pageOf(o, l));
    const s = createBrowseStore(fetcher);
    // 先齐页 0..3
    s.ensure(0, 200);
    await settle();
    assert.isAtLeast(s.snapshot.items.length, 200);
    // 换源重置后制造空洞:页 0,1,3 成功、页 2(offset 100)失败
    s.reset();
    failOffset = 100;
    const fetcher2 = (o: number, l: number) =>
      o === 100
        ? Promise.reject(new Error("boom"))
        : Promise.resolve(pageOf(o, l));
    // 直接再开一个 store 更简单可控
    const s2 = createBrowseStore(fetcher2);
    s2.ensure(0, 200);
    await settle();
    await settle();
    // 对齐不变式:发布的任何窗口都必须 items[i] === 绝对第 offset+i 行
    // ——旧实现跳过空洞把页 3 的行顶到页 2 的位置(items[99] 是 f249)
    const { items, offset } = s2.snapshot;
    assert.isAtLeast(items.length, 1);
    for (let i = 0; i < items.length; i++) {
      assert.equal(items[i].name, `f${offset + i}.txt`, `row ${i} must align`);
    }
  });

  it("reset:换数据源清缓存并回到第 0 页", async () => {
    const fetcher = vi.fn((o: number, l: number) => Promise.resolve(pageOf(o, l)));
    const s = createBrowseStore(fetcher);
    s.ensure(5_000, 5_010);
    await settle();
    s.reset();
    assert.equal(s.snapshot.items.length, 0);
    s.ensure(0, 10);
    await settle();
    assert.equal(s.snapshot.items[0].name, "f0.txt");
  });
});
