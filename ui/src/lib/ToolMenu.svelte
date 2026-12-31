<script lang="ts">
  interface Entry { id: string; label: string; key: string; icon: string; title: string; active: boolean }
  /** One named toolbar button that opens a short list of related tools. `reason` says why it is unavailable. */
  let { label, entries, disabled, reason, pick, clicked }: { label: string; entries: Entry[]; disabled: boolean; reason?: string; pick: (id: string) => void; clicked: () => void } = $props();
  let open = $state(false);
  let summary: HTMLElement;
  const active = $derived(entries.find(entry => entry.active));
  function choose(event: MouseEvent, id: string) {
    open = false;
    pick(id);
    // A key press keeps focus in the toolbar; a click hands it on, so that shortcuts keep working.
    if (event.detail) clicked(); else summary.focus();
  }
</script>
<details class="tool-menu" bind:open>
  <summary bind:this={summary} class="tool named" class:active={!!active} class:unavailable={disabled} aria-disabled={disabled} aria-label={active ? `${label}: ${active.label}` : label}
    title={reason ? `${label}: ${reason}` : `${label}: ${entries.map(entry => `${entry.label} (${entry.key})`).join(', ')}`} tabindex={active ? 0 : -1}
    onclick={(event) => { if (disabled) event.preventDefault(); }}>
    <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d={(active ?? entries[0]).icon} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
    <span class="tool-label">{label}<svg width="7" height="7" viewBox="0 0 10 10" aria-hidden="true"><path d="M1.5 3l3.5 3.5L8.5 3" fill="none" stroke="currentColor" stroke-width="1.8" stroke-linecap="round" stroke-linejoin="round" /></svg></span>
  </summary>
  <div class="tool-list">
    {#each entries as entry (entry.id)}
      <button aria-label={entry.label} aria-keyshortcuts={entry.key} aria-pressed={entry.active} title={entry.title} {disabled} onclick={(event) => choose(event, entry.id)}>
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d={entry.icon} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
        <span>{entry.label}</span><kbd>{entry.key}</kbd>
      </button>
    {/each}
  </div>
</details>
<style>
  .tool-menu { position: relative; }
  summary { list-style: none; cursor: pointer; border: 1px solid transparent; border-radius: 7px; font-weight: 550; }
  summary::-webkit-details-marker { display: none; }
  summary:hover:not(.unavailable) { background: var(--surface); }
  summary.active { color: var(--accent); background: var(--surface); border-color: var(--line); }
  summary.unavailable { opacity: .4; cursor: default; }
  .tool-label { display: inline-flex; align-items: center; gap: 2px; }
  .tool-list { position: absolute; top: calc(100% + 4px); left: 0; z-index: 7; display: grid; gap: 2px; padding: 4px; background: var(--surface); border: 1px solid var(--line); border-radius: 8px; box-shadow: 0 6px 20px rgb(0 0 0 / .2); }
  .tool-list button { display: flex; align-items: center; gap: .6rem; padding: 0 .6rem; border-color: transparent; background: transparent; font-size: 13px; text-align: left; }
  .tool-list button:hover:not(:disabled) { background: var(--hover); }
  .tool-list button[aria-pressed='true'] { color: var(--accent); }
  kbd { margin-left: auto; padding-left: 1rem; font: inherit; color: var(--ink-2); }
  @media (forced-colors: active) { summary.active { outline: 2px solid Highlight; } }
</style>
