<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import { backgroundStatus, type BackgroundStatus } from './background';
  import { captureShortcut } from './shortcut-label';
  let { desktop, busy, mod, capture, open, paste }: {
    desktop: boolean;
    busy: boolean;
    /** The platform's shortcut prefix: ⌘ or Ctrl+. */
    mod: string;
    capture: () => void;
    open: () => void;
    paste: () => void;
  } = $props();
  let shortcut = $state<string | null>(null);
  let dropping = $state(false);
  const held = $derived(mod === '⌘' ? 'Meta' : 'Control');

  onMount(() => {
    if (!desktop) return;
    let mounted = true, heard = false;
    const stops: (() => void)[] = [];
    // The shortcut and the drop outline are extras: without them the buttons still work.
    const subscribe = <T,>(name: string, handler: (payload: T) => void) =>
      listen<T>(name, event => handler(event.payload)).then(stop => { if (mounted) stops.push(stop); else stop(); }).catch(() => {});
    // Sent on every registration, so a change in Settings shows at once. It is newer than the first reading.
    void subscribe<BackgroundStatus>('background-status', status => { heard = true; shortcut = captureShortcut(status); })
      .then(backgroundStatus).then(status => { if (mounted && !heard) shortcut = captureShortcut(status); }).catch(() => {});
    void subscribe<{ paths: string[] }>('tauri://drag-enter', ({ paths }) => { dropping = paths.length > 0; });
    void subscribe('tauri://drag-leave', () => { dropping = false; });
    void subscribe('tauri://drag-drop', () => { dropping = false; });
    return () => { mounted = false; stops.forEach(stop => stop()); };
  });
  function dragOver(event: DragEvent) { if (!desktop && event.dataTransfer?.types.includes('Files')) dropping = true; }
  function dragLeave(event: DragEvent) { if (!desktop && !event.relatedTarget) dropping = false; }
</script>
<svelte:window ondragover={dragOver} ondragleave={dragLeave} ondrop={() => dropping = false} />
{#snippet keys(label: string)}<kbd aria-hidden="true">{label}</kbd>{/snippet}
<div class="start" class:dropping>
  <div class="content">
    <svg class="art" width="104" height="92" viewBox="0 0 104 92" aria-hidden="true"><path d="M20 32V13h20M64 13h20v19M84 60v19H64M40 79H20V60" fill="none" stroke="currentColor" stroke-width="3" stroke-linecap="round"/><path d="M35 59 67 32M52 33l17-3-4 18" fill="none" stroke="var(--mark)" stroke-width="7" stroke-linecap="round" stroke-linejoin="round"/></svg>
    {#if desktop}
      <h1>Start with a screenshot</h1>
      <p>Capture part of your screen, then add arrows, text and more.</p>
      <button class="main" onclick={capture} disabled={busy}>Capture a region</button>
      <p class="hint">{#if shortcut}Shortcut from any app: <kbd>{shortcut}</kbd>{/if}</p>
    {:else}
      <h1>Start with a picture</h1>
      <p>Open one, then add arrows, text and more.</p>
    {/if}
    <div class="row">
      <button class:main={!desktop} onclick={open} disabled={busy} aria-keyshortcuts={`${held}+O`}>Open an image {@render keys(`${mod}O`)}</button>
      <button onclick={paste} disabled={busy} aria-keyshortcuts={`${held}+V`}>Paste {@render keys(`${mod}V`)}</button>
    </div>
    {#if desktop}
      <p class="note">Or drop an image, SVG or PDF on this window.</p>
    {:else}
      <p class="note">Or drop an image on this page.<br />To capture your screen, open SVGs or PDFs, or save, use the desktop app.</p>
    {/if}
  </div>
</div>
<style>
  /* Scrolls when large text does not fit; the auto margin centres without cutting off the top. */
  .start { display: flex; height: 100%; padding: 20px; overflow: auto; text-align: center; }
  .content { display: flex; flex-direction: column; align-items: center; max-width: 30rem; margin: auto; }
  .art { flex-shrink: 0; margin-bottom: 16px; opacity: .75; }
  h1 { margin: 0 0 8px; }
  p { margin: 0 0 20px; font-size: 14px; line-height: 1.5; }
  /* Quieter than --ink but, unlike --ink-2, still readable on the stage. */
  .hint, .note, button:not(.main) kbd { opacity: .75; }
  /* Keeps its line while empty, so nothing jumps when the shortcut arrives. */
  .hint { min-height: 1.5em; margin: 8px 0 16px; font-size: 13px; }
  .note { margin: 20px 0 0; font-size: 13px; }
  kbd { font: inherit; }
  .row { display: flex; flex-wrap: wrap; justify-content: center; gap: 8px; }
  button { min-height: 36px; padding: 0 16px; font-size: 13px; }
  button kbd { margin-left: 6px; font-weight: 400; }
  button:focus-visible { outline-offset: 2px; }
  .main, .main:hover:not(:disabled) { color: #fff; background: #0a64d8; border-color: transparent; }
  @supports (color: AccentColor) and (color: AccentColorText) {
    .main, .main:hover:not(:disabled) { color: AccentColorText; background: AccentColor; }
  }
  .main:hover:not(:disabled) { box-shadow: 0 1px 6px var(--image-shadow); }
  .dropping { outline: 2px dashed var(--accent); outline-offset: -10px; }
  @media (forced-colors: active) { .art, .hint, .note, button:not(.main) kbd { opacity: 1; } }
</style>
