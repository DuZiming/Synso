import { assert, describe, it } from "vitest";
import { formatExt } from "../extLabel";

// 扩展名 → 可读格式(计划任务9):大小写归一、空值占位、未知直出大写。
describe("formatExt", () => {
  it("常见类型带类别词", () => {
    const out = formatExt("png", "图片");
    assert.include(out, "PNG");
    assert.include(out, "图片");
  });

  it("null / 空串 → 占位符", () => {
    assert.equal(formatExt(null, null), "—");
    assert.equal(formatExt("", null), "—");
  });

  it("大小写与点前缀归一", () => {
    assert.include(formatExt(".PDF", "文档"), "PDF");
    assert.include(formatExt("Mkv", "视频"), "MKV");
  });

  it("未知扩展名 → 大写直出,无类别词", () => {
    const out = formatExt("zqx", null);
    assert.include(out, "ZQX");
    assert.notInclude(out, "图片");
  });
});
