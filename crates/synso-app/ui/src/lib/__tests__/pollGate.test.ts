import { assert, describe, it } from "vitest";
import { pollDue } from "../pollGate";

// 状态栏轮询闸(评审修复 #1):扫描进行中绝不发起 library_stats 轮询——
// 扫描全程持 store 锁,轮询会把异步运行时的工人一个个挂死。
describe("pollDue", () => {
  it("扫描中:即使到期也不轮询", () => {
    assert.isFalse(pollDue(true, 0, 60_000));
  });

  it("非扫描:到期轮询", () => {
    assert.isTrue(pollDue(false, 0, 10_000));
    assert.isFalse(pollDue(false, 0, 9_999));
  });
});
