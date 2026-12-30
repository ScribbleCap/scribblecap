<script lang="ts">
  /** `copied` is a new object after each successful copy, or null when there is nothing to confirm. */
  let { copied, disabled, shortcut, copy }: { copied: object | null; disabled: boolean; shortcut: string; copy: () => void } = $props();
  const FEEDBACK_MS = 1500;
  let confirming = $state(false);
  $effect(() => {
    confirming = !!copied;
    if (!copied) return;
    const timer = window.setTimeout(() => { confirming = false; }, FEEDBACK_MS);
    return () => window.clearTimeout(timer);
  });
</script>
<!-- The name stays the same while the text changes: the app's status message already announces the copy. -->
<button class="copy" class:confirming {disabled} aria-label="Copy image" title={`Copy image (${shortcut})`} onclick={copy}>
  <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true"><path d={confirming ? 'M5 13l5 5L20 7' : 'M9 9h11v11H9zM5 15H4V4h11v1'} fill="none" stroke="currentColor" stroke-width={confirming ? 3 : 2} stroke-linecap="round" stroke-linejoin="round" /></svg>
  <span class="label">{confirming ? 'Copied' : 'Copy'}</span>
</button>
<style>
  .copy { flex-shrink: 0; display: inline-flex; align-items: center; gap: .35rem; }
  .copy.confirming { color: var(--accent); border-color: currentColor; }
  .label { text-align: left; }
  /* Reserves the width of the longer word, so the title bar does not move. */
  .label::after { content: 'Copied'; display: block; height: 0; overflow: hidden; visibility: hidden; }
  @media (max-width: 980px) { .copy { width: 34px; padding: 0; justify-content: center; } .label { display: none; } }
</style>
