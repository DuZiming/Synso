import { assert, describe, it, beforeEach } from "vitest";
import {
  DEFAULT_COLUMNS,
  loadColumns,
  saveColumns,
} from "../columns";

// 列显隐/顺序持久化(计划任务7):往返、坏 JSON 回默认、非法列名剔除。
describe("columns", () => {
  beforeEach(() => {
    localStorage.clear();
  });

  it("默认列序(定稿列表:名/路径、格式、大小、分辨率、标签、∈目录、修改)", () => {
    assert.deepEqual(DEFAULT_COLUMNS, [
      "name",
      "ext",
      "size",
      "res",
      "tags",
      "dirs",
      "mtime",
    ]);
  });

  it("save→load 往返(含重排)", () => {
    saveColumns(["size", "name", "res", "ext", "tags", "dirs", "mtime"]);
    assert.deepEqual(loadColumns(), [
      "size",
      "name",
      "res",
      "ext",
      "tags",
      "dirs",
      "mtime",
    ]);
  });

  it("空 localStorage 回默认", () => {
    assert.deepEqual(loadColumns(), DEFAULT_COLUMNS);
  });

  it("坏 JSON 回默认", () => {
    localStorage.setItem("synso.cols.v1", "not json");
    assert.deepEqual(loadColumns(), DEFAULT_COLUMNS);
  });

  it("子集往返:隐藏列在重启后保持隐藏", () => {
    saveColumns(["name", "size", "res", "mtime"]);
    assert.deepEqual(loadColumns(), ["name", "size", "res", "mtime"]);
  });

  it("空数组与重复列名回默认", () => {
    saveColumns([]);
    assert.deepEqual(loadColumns(), DEFAULT_COLUMNS);
    saveColumns(["name", "name", "size"]);
    assert.deepEqual(loadColumns(), DEFAULT_COLUMNS);
  });

  it("未知列名被剔除(其余子集照常生效);非数组回默认", () => {
    localStorage.setItem("synso.cols.v1", JSON.stringify(["bogus", "name"]));
    assert.deepEqual(loadColumns(), ["name"]);
    localStorage.setItem("synso.cols.v1", JSON.stringify("just a string"));
    assert.deepEqual(loadColumns(), DEFAULT_COLUMNS);
  });
});
