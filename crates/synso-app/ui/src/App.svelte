<script lang="ts">
  import { onMount } from "svelte";
  import { initI18n, t } from "./i18n";
  import { quickInfo, settingsGet } from "./lib/tauri";
  import { createNav } from "./lib/nav";
  import Shell from "./shell/Shell.svelte";
  import Wizard from "./welcome/Wizard.svelte";

  // Routing (v1 UI plan 1 · Task 5): on mount, settings_get decides
  // wizard vs shell (`first_run_done`). The wizard owns the first scan;
  // its `onfinished` flips this view to the shell, which mounts fresh
  // with its own nav history. The language selector now lives only in
  // the settings page and the wizard; the shell's TitleBar hosts the
  // quick-search summon instead of the old top bar.

  let view = $state<"loading" | "wizard" | "shell">("loading");
  // Transient toast (e.g. global shortcut unavailable — Task 15).
  let toast = $state<string | null>(null);
  let toastTimer: ReturnType<typeof setTimeout> | undefined;

  const nav = createNav();

  function showToast(message: string): void {
    toast = message;
    clearTimeout(toastTimer);
    toastTimer = setTimeout(() => (toast = null), 10_000);
  }

  function wizardFinished(): void {
    view = "shell";
  }

  onMount(() => {
    void (async () => {
      try {
        await initI18n();
        const settings = await settingsGet();
        view = settings.first_run_done ? "shell" : "wizard";
      } catch {
        // Engine unreachable: degrade to the shell (the rail keeps its
        // last counts) instead of bricking the window on "loading".
        view = "shell";
      }
      // Task 15: when the global shortcut could not be registered at
      // startup (taken or invalid), tell the user about the fallback
      // button — the quick window stays reachable regardless.
      try {
        const info = await quickInfo();
        if (!info.registered) showToast($t("toast.shortcut"));
      } catch {
        // quick_info itself unreachable — same degraded state as above.
      }
    })();

    return () => clearTimeout(toastTimer);
  });
</script>

{#if view === "loading"}
  <div class="booting"></div>
{:else if view === "wizard"}
  <Wizard onfinished={wizardFinished} />
{:else}
  <Shell {nav} />
{/if}

{#if toast}
  <div class="toast" role="status">
    <span>{toast}</span>
    <button class="toast-x" aria-label={$t("a11y.dismiss")} onclick={() => (toast = null)}
      >×</button
    >
  </div>
{/if}
