import { assert, describe, it } from "vitest";
import { virtualRange } from "../virtualList";

// 虚拟窗口数学(计划任务7,Review Focus #2):1.8M 行深滚、空表、
// 视口小于行高,全部不得越界。
describe("virtualRange", () => {
  it("空表:零窗口", () => {
    assert.deepEqual(virtualRange(0, 30, 0, 600), { start: 0, count: 0 });
  });

  it("1.8M 行滚到底:窗口贴尾不越界", () => {
    const r = virtualRange(1_800_000, 30, 53_999_970, 600);
    // 滚到最后一行(start=1,799,999 在视口顶):窗口覆盖它且恰以表尾收边
    assert.isTrue(r.start <= 1_799_999 && 1_799_999 < r.start + r.count);
    assert.equal(r.start + r.count, 1_800_000);
    // 视口 20 行 + 上下 overscan 6×2 = 32
    assert.isAtLeast(r.count, 21);
    assert.isAtMost(r.count, 32);
  });

  it("视口小于行高:至少 2 行(当前行+邻行可见)", () => {
    const r = virtualRange(10, 100, 0, 50);
    assert.isAtLeast(r.count, 2);
  });

  it("顶部:从 0 开始,不越下界", () => {
    const r = virtualRange(100, 30, 0, 600);
    assert.equal(r.start, 0);
    assert.isAtMost(r.start + r.count, 100);
  });

  it("scrollTop 超出总高:钳到最后一个完整窗口", () => {
    const r = virtualRange(100, 30, 100_000, 600);
    assert.isTrue(r.start >= 0);
    assert.isAtMost(r.start + r.count, 100);
    assert.isAtLeast(r.start, 100 - (r.count + 1));
  });
});
