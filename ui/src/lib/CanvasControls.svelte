<script lang="ts">
  import type { LoadedImage } from './image-packet';
  import type { ClipReport } from './core';
  import type { CanvasOperation, CanvasTransform } from './canvas-transform';
  import CropConfirm from './CropConfirm.svelte';
  import RotateButtons from './RotateButtons.svelte';
  import { turnRequest } from './crop';
  let { image, busy, pdf = false, preview, apply, dialogChanged = () => {} }: {
    image: LoadedImage | null; busy: boolean; pdf?: boolean;
    preview: (request: CanvasTransform) => ClipReport;
    apply: (request: CanvasTransform) => Promise<void>;
    dialogChanged?: (open: boolean) => void;
  } = $props();
  let operation = $state<CanvasOperation>('crop');
  let width = $state(1), height = $state(1), x = $state(0), y = $state(0);
  let confirming = $state(false), error = $state('');
  let confirmation: CropConfirm;
  let applyButton: HTMLButtonElement;
  $effect(() => { if (image) { width = image.width; height = image.height; x = 0; y = 0; } });
  const sized = $derived(['crop', 'resize', 'expand'].includes(operation));
  function submit() {
    if (!image || image.editable || busy) return;
    error = '';
    try { confirmation.run({ operation, outputWidth: width, outputHeight: height, x, y, deleteHidden: false }); }
    catch (cause) { error = cause instanceof Error ? cause.message : String(cause); }
  }
</script>
<details class="canvas-controls">
  <summary>Canvas</summary>
  <form onsubmit={(event) => { event.preventDefault(); submit(); }}>
    <fieldset disabled={!image || busy || image.editable || confirming}>
      <RotateButtons turn={(operation) => { if (image) void apply(turnRequest(operation, image)); }} />
      <label>Operation <select bind:value={operation}>
        <option value="crop">Crop</option><option value="resize">Resize image</option><option value="expand">Expand canvas</option>
        <option value="clockwise">Rotate clockwise</option><option value="counterclockwise">Rotate counterclockwise</option>
        <option value="horizontal">Flip horizontally</option><option value="vertical">Flip vertically</option>
      </select></label>
      {#if sized}
        <label>Width <input type="number" min="1" step="1" required bind:value={width} /></label>
        <label>Height <input type="number" min="1" step="1" required bind:value={height} /></label>
        {#if operation !== 'resize'}
          <label>{operation === 'crop' ? 'Crop left' : 'Image left'} <input type="number" min="0" step="1" required bind:value={x} /></label>
          <label>{operation === 'crop' ? 'Crop top' : 'Image top'} <input type="number" min="0" step="1" required bind:value={y} /></label>
        {/if}
      {/if}
      <button bind:this={applyButton} type="submit" disabled={!image || busy || image.editable || confirming}>Apply</button>
    </fieldset>
    {#if image?.editable}<p>Canvas transforms on imported editable files are not supported yet.</p>{:else if pdf}<p>Crop, rotate and resize are not available for PDFs yet.</p>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
  </form>
</details>
<CropConfirm bind:this={confirmation} {preview} {apply} closed={() => applyButton?.focus()} dialogChanged={(open) => { confirming = open; dialogChanged(open); }} />
<style>
  .canvas-controls { position: relative; }
  summary { cursor: pointer; padding: .5rem; }
  form { position: absolute; z-index: 5; top: 100%; right: 0; display: grid; gap: .6rem; padding: 1rem; min-width: 16rem; background: Canvas; color: CanvasText; border: 1px solid GrayText; border-radius: .5rem; box-shadow: 0 4px 16px #0003; }
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: .6rem; }
  label { display: flex; align-items: center; justify-content: space-between; gap: .7rem; }
  input[type=number] { width: 6rem; }
  input, select { font: inherit; padding: .3rem; }
</style>
