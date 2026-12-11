<script lang="ts">
  import { onMount } from "svelte";
  import { t } from "../i18n";
  import { humanBytes, formatTime } from "../lib/format";
  import { formatExt } from "../lib/extLabel";
  import { fileDetail } from "../lib/tauri";
  import type { BrowseItem, FileDetail } from "../lib/types";

  // Detail panel v1 (v1 UI plan 1 · Task 9, spec §5/§8): the section
  // order the spec fixes — preview / colors / tags / folders / info.
  // Everything data-less today renders as a labeled placeholder (the
  // 占位原则: thumbnails, color cards, tags and folders arrive with
  // plans 2-3); 基本信息 is REAL (browse row + file_detail's ctime and
  // hash state). The pin keeps the panel mounted; unpinned, it collapses
  // to an edge arrow 800ms after the pointer leaves.

  interface Props {
    file: BrowseItem | null;
    onpin?: (pinned: boolean) => void;
  }

  let { file, onpin }: Props = $props();

  let pinned = $state(loadPin());
  let collapsed = $state(false);
  let detail = $state<FileDetail | null>(null);
  let leaveTimer: ReturnType<typeof setTimeout> | undefined;

  const EXT_KIND_LABEL: Record<string, "detail.kindImage" | "detail.kindVideo" | "detail.kindAudio" | "detail.kindDoc"> = {
    png: "detail.kindImage", jpg: "detail.kindImage", jpeg: "detail.kindImage", gif: "detail.kindImage",
    webp: "detail.kindImage", bmp: "detail.kindImage", tif: "detail.kindImage", tiff: "detail.kindImage",
    svg: "detail.kindImage", heic: "detail.kindImage", avif: "detail.kindImage",
    mp4: "detail.kindVideo", mov: "detail.kindVideo", mkv: "detail.kindVideo", avi: "detail.kindVideo",
    wmv: "detail.kindVideo", flv: "detail.kindVideo", webm: "detail.kindVideo", m4v: "detail.kindVideo",
    mpg: "detail.kindVideo", mpeg: "detail.kindVideo", ts: "detail.kindVideo", mxf: "detail.kindVideo",
    wav: "detail.kindAudio", mp3: "detail.kindAudio", flac: "detail.kindAudio", aac: "detail.kindAudio",
    ogg: "detail.kindAudio", m4a: "detail.kindAudio", wma: "detail.kindAudio", opus: "detail.kindAudio",
    pdf: "detail.kindDoc", doc: "detail.kindDoc", docx: "detail.kindDoc", xls: "detail.kindDoc",
    xlsx: "detail.kindDoc", ppt: "detail.kindDoc", pptx: "detail.kindDoc", txt: "detail.kindDoc",
    md: "detail.kindDoc", csv: "detail.kindDoc",
  };

  function loadPin(): boolean {
    try {
      return localStorage.getItem("synso.detailPin.v1") === "1";
    } catch {
      return false;
    }
  }
  function togglePin(): void {
    pinned = !pinned;
    try {
      localStorage.setItem("synso.detailPin.v1", pinned ? "1" : "0");
    } catch {
      /* preference just won't persist */
    }
    onpin?.(pinned);
    if (pinned) collapsed = false;
  }

  // Collapse is a pointer-affordance only: keyboard users keep the panel
  // (focus stays reachable); reduced-motion skips the transition.
  function scheduleCollapse(): void {
    if (pinned) return;
    clearTimeout(leaveTimer);
    leaveTimer = setTimeout(() => (collapsed = true), 800);
  }
  function cancelCollapse(): void {
    clearTimeout(leaveTimer);
    collapsed = false;
  }

  $effect(() => {
    const id = file?.id;
    detail = null;
    if (id === undefined) return;
    void fileDetail(id)
      .then((d) => (detail = d))
      .catch(() => (detail = null));
  });

  onMount(() => () => clearTimeout(leaveTimer));

  const hashBadge = $derived.by(() => {
    if (!detail) return "";
    if (detail.hash_full !== null) return $t("detail.hashFull");
    if (detail.hash_first !== null) return $t("detail.hashFirst");
    return $t("detail.hashNone");
  });
</script>

{#if collapsed}
  <button
    class="edge glass"
    title={$t("detail.expand")}
    aria-label={$t("detail.expand")}
    onmouseenter={cancelCollapse}
    onclick={cancelCollapse}
  >
    ‹
  </button>
{:else}
  <aside
    class="panel glass"
    onmouseleave={scheduleCollapse}
    onmouseenter={cancelCollapse}
    aria-label={$t("detail.aria")}
  >
    <header class="head">
      <span class="title">{$t("detail.title")}</span>
      <button
        class="pin"
        class:on={pinned}
        title={pinned ? $t("detail.unpin") : $t("detail.pin")}
        aria-label={$t("detail.pin")}
        aria-pressed={pinned}
        onclick={togglePin}
      >
        <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.7" stroke-linecap="round" stroke-linejoin="round"><path d="M9 3.5h6l-1 5 3.5 3.5h-11L10 8.5l-1-5zM12 12v8.5"/></svg>
      </button>
    </header>

    {#if file}
      <!-- 预览:占位(缩略图管线=计划3) -->
      <section class="sec">
        <div class="preview placeholder" title={$t("detail.previewSoon")}>
          <span class="ext-glyph">{(file.ext ?? "?").toUpperCase().slice(0, 4)}</span>
        </div>
      </section>

      <!-- 颜色:占位(色卡=计划3) -->
      <section class="sec">
        <h4>{$t("detail.colors")}</h4>
        <div class="swatches" title={$t("detail.colorsSoon")}>
          {#each { length: 6 } as _}
            <span class="sw empty"></span>
          {/each}
        </div>
      </section>

      <!-- 标签:占位(计划2) -->
      <section class="sec">
        <h4>{$t("detail.tags")}</h4>
        <div class="chips">
          <span class="chip placeholder">{$t("detail.tagsSoon")}</span>
        </div>
      </section>

      <!-- 文件夹:占位(计划2) -->
      <section class="sec">
        <h4>{$t("detail.folders")}</h4>
        <div class="chips">
          <span class="chip placeholder">{$t("detail.foldersSoon")}</span>
        </div>
      </section>

      <!-- 基本信息:真实数据 -->
      <section class="sec">
        <h4>{$t("detail.info")}</h4>
        <dl>
          <div><dt>{$t("detail.name")}</dt><dd title={file.name}>{file.name}</dd></div>
          <div><dt>{$t("detail.size")}</dt><dd class="num">{humanBytes(file.size)}</dd></div>
          <div><dt>{$t("detail.format")}</dt>
            <dd>{formatExt(file.ext, EXT_KIND_LABEL[file.ext ?? ""] ? $t(EXT_KIND_LABEL[file.ext ?? ""]) : null)}</dd></div>
          <div><dt>{$t("detail.resolution")}</dt><dd>—</dd></div>
          <div><dt>{$t("detail.added")}</dt><dd>—</dd></div>
          <div><dt>{$t("detail.created")}</dt>
            <dd class="num">{detail?.ctime ? formatTime(detail.ctime) : "—"}</dd></div>
          <div><dt>{$t("detail.modified")}</dt>
            <dd class="num">{file.mtime > 0 ? formatTime(file.mtime) : "—"}</dd></div>
          <div><dt>{$t("detail.hash")}</dt>
            <dd><span class="badge" class:full={detail?.hash_full !== null && detail !== null}>{hashBadge}</span></dd></div>
        </dl>
      </section>
    {:else}
      <div class="empty">{$t("detail.empty")}</div>
    {/if}
  </aside>
{/if}

<style>
  .panel {
    width: 225px;
    flex-shrink: 0;
    border-radius: var(--radius-m);
    padding: 11px 13px;
    overflow: hidden auto;
    transition: opacity 0.15s ease;
  }
  .edge {
    width: 18px;
    align-self: stretch;
    border-radius: var(--radius-s);
    border: none;
    color: var(--text-3);
    font-size: 14px;
    cursor: pointer;
  }
  .head {
    display: flex;
    align-items: center;
    justify-content: space-between;
    margin-bottom: 6px;
  }
  .title {
    font-weight: 700;
    font-size: 12.5px;
  }
  .pin {
    width: 24px;
    height: 24px;
    border-radius: var(--radius-s);
    border: 1px solid var(--border);
    background: rgba(255, 255, 255, 0.7);
    color: var(--text-3);
    display: flex;
    align-items: center;
    justify-content: center;
    cursor: pointer;
    transform: rotate(35deg);
  }
  .pin.on {
    background: var(--accent-soft);
    color: var(--accent-strong);
    border-color: var(--accent);
  }
  .pin svg {
    width: 13px;
    height: 13px;
  }
  .sec {
    margin-top: 8px;
  }
  .sec h4 {
    margin: 0 0 5px;
    font-size: 10.5px;
    color: var(--text-3);
    font-weight: 600;
  }
  .preview {
    aspect-ratio: 4 / 3;
    border-radius: var(--radius-s);
    display: flex;
    align-items: center;
    justify-content: center;
    background: rgba(255, 255, 255, 0.5);
  }
  .ext-glyph {
    font-weight: 700;
    color: var(--text-3);
    font-size: 15px;
    letter-spacing: 0.05em;
  }
  .swatches {
    display: flex;
    gap: 6px;
  }
  .sw {
    width: 21px;
    height: 21px;
    border-radius: 50%;
  }
  .sw.empty {
    border: 1.5px dashed var(--border);
    background: none;
  }
  .chips {
    display: flex;
    gap: 5px;
    flex-wrap: wrap;
  }
  .chip.placeholder {
    border: 1px dashed var(--border);
    color: var(--text-3);
    border-radius: 11px;
    padding: 2px 9px;
    font-size: 10.5px;
  }
  dl {
    margin: 0;
    display: flex;
    flex-direction: column;
    gap: 5px;
    font-size: 11.5px;
  }
  dl div {
    display: flex;
    gap: 8px;
    min-width: 0;
  }
  dt {
    width: 60px;
    flex-shrink: 0;
    color: var(--text-3);
    font-weight: 400;
  }
  dd {
    margin: 0;
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .badge {
    border: 1px solid var(--border);
    border-radius: 9px;
    padding: 1px 8px;
    font-size: 10.5px;
    color: var(--text-2);
  }
  .badge.full {
    border-color: var(--accent);
    color: var(--accent-strong);
    background: var(--accent-soft);
  }
  .empty {
    color: var(--text-3);
    font-size: 12px;
    padding: 18px 4px;
    text-align: center;
  }
  @media (prefers-reduced-motion: reduce) {
    .panel {
      transition: none;
    }
  }
</style>
