import { assert, describe, it } from "vitest";
import { formatStats, pct } from "../../lib/statsFormat";

// 状态栏格式化(计划任务6):零值安全(Review Focus #3——空库不得出
// NaN/undefined)、百分比除零、"—" 占位。
describe("statsFormat", () => {
  it("pct: 分母 0 返回占位,永不出 NaN", () => {
    assert.equal(pct(62, 100), "62%");
    assert.equal(pct(0, 0), "—");
    assert.equal(pct(50, 0), "—");
    assert.equal(pct(1, 3), "33%");
    assert.isFalse(pct(0, 0).includes("NaN"));
  });

  it("空库:四段俱全、无 NaN/undefined", () => {
    const empty = {
      files: 0,
      dirs: 0,
      totalBytes: 0,
      hashedFirst: 0,
      hashedFull: 0,
      hashSkipped: 0,
      lastScanAt: null,
    };
    const segs = formatStats(empty);
    assert.equal(segs.length, 4);
    for (const seg of segs) {
      assert.isString(seg);
      assert.isFalse(seg.includes("NaN"), `segment "${seg}" must not be NaN`);
      assert.isFalse(seg.includes("undefined"), `no undefined in "${seg}"`);
    }
    assert.include(segs[0], "0"); // 索引 0 也要显示数字
    assert.include(segs[1], "—"); // hash 百分比占位
    assert.include(segs[2], "0 B"); // 容量
    assert.include(segs[3], "—"); // 上次更新未知
  });

  it("有数库:各段带真实值", () => {
    const stats = {
      files: 1_800_000,
      dirs: 240_000,
      totalBytes: 6.4 * 1024 ** 4,
      hashedFirst: 900_000,
      hashedFull: 1_116_000,
      hashSkipped: 310,
      lastScanAt: 1_790_000_000,
    };
    const segs = formatStats(stats);
    assert.include(segs[0], "1,800,000");
    assert.include(segs[1], "62%"); // 1,116,000/1,800,000
    assert.include(segs[1], "310"); // 跳过计数
    assert.include(segs[2], "TB"); // 6.4 TB 量级
    assert.notInclude(segs[3], "—"); // 有上次更新
  });
});
