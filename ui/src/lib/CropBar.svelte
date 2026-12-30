<script lang="ts">
  import type { Box, ClipReport } from './core';
  import type { CanvasTransform } from './canvas-transform';
  import CropConfirm from './CropConfirm.svelte';
  import RotateButtons from './RotateButtons.svelte';
  import { cropRequest, turnRequest } from './crop';
  import type { Size } from './viewport';
  let { rect, image, busy, preview, apply, cancel, closed, dialogChanged, report }: {
    rect: Box | null; image: Size; busy: boolean;
    preview: (request: CanvasTransform) => ClipReport;
    apply: (request: CanvasTransform) => Promise<void>;
    cancel: () => void;
    /** The annotation dialog closed: put focus back on the picture. */
    closed: () => void;
    dialogChanged: (open: boolean) => void;
    report: (cause: unknown) => void;
  } = $props();
  let confirmation: CropConfirm;
  /** Also called by Enter in the editor. */
  export function submit() {
    if (!rect || busy) return;
    try { confirmation.run(cropRequest(rect)); } catch (cause) { report(cause); }
  }
</script>
<div class="crop-bar" role="group" aria-label="Crop picture">
  <!-- Both hints keep their space, so the picture does not shift when a drag starts. -->
  <span class="hint">
    <span class:off={!!rect}>Drag over the part you want to keep. For exact numbers, use ⋯ then Canvas. Esc cancels.</span>
    <span class:off={!rect}>Drag the handles to adjust, or drag inside to move. Enter crops, Esc cancels.</span>
  </span>
  <span class="visually-hidden" aria-live="polite">{rect ? `Crop area ${rect[2]} by ${rect[3]} pixels, ${rect[0]} from the left, ${rect[1]} from the top` : 'Crop mode. No area chosen yet.'}</span>
  <RotateButtons disabled={busy} turn={(operation) => void apply(turnRequest(operation, image))} />
  <button disabled={busy} onclick={cancel}>Cancel</button>
  <button class="apply" disabled={!rect || busy} title={rect ? 'Crop (Enter)' : 'Drag over the picture first'} onclick={submit}>Crop</button>
</div>
<CropConfirm bind:this={confirmation} {preview} {apply} {closed} {dialogChanged} />
<style>
  .crop-bar { flex-shrink: 0; display: flex; flex-wrap: wrap; align-items: center; gap: 6px; padding: 6px 12px; color: var(--ink); background: var(--surface); border-bottom: 1px solid var(--line); font-size: 13px; }
  .hint { flex: 1 1 18rem; display: grid; align-items: center; }
  .hint > span { grid-area: 1 / 1; }
  .off { visibility: hidden; }
  .apply { min-width: 72px; color: #fff; background: var(--accent); border-color: var(--accent); }
  .apply:hover:not(:disabled) { background: var(--accent); border-color: var(--accent); filter: brightness(1.1); }
  .apply:focus-visible { outline: 3px solid var(--ink); outline-offset: 2px; }
  @supports (color: AccentColorText) { .apply { color: AccentColorText; } }
</style>
