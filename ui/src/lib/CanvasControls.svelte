<script lang="ts">
  import type { LoadedImage } from './image-packet';
  import type { ClipReport } from './core';
  import type { CanvasOperation, CanvasTransform } from './canvas-transform';
  let { image, busy, preview, apply, dialogChanged = () => {} }: {
    image: LoadedImage | null; busy: boolean;
    preview: (request: CanvasTransform) => ClipReport;
    apply: (request: CanvasTransform) => Promise<void>;
    dialogChanged?: (open: boolean) => void;
  } = $props();
  let operation = $state<CanvasOperation>('crop');
  let width = $state(1), height = $state(1), x = $state(0), y = $state(0);
  let pending = $state<{ request: CanvasTransform; report: ClipReport } | null>(null);
  let deleteHidden = $state(false), error = $state('');
  let dialog = $state<HTMLDivElement>();
  let applyButton: HTMLButtonElement;
  $effect(() => { if (image) { width = image.width; height = image.height; x = 0; y = 0; } });
  $effect(() => { dialogChanged(!!pending); if (pending) dialog?.focus(); });
  const sized = $derived(['crop', 'resize', 'expand'].includes(operation));
  function cancel() { pending = null; applyButton?.focus(); }
  function submit() {
    if (!image || image.editable || busy) return;
    error = '';
    const request = { operation, outputWidth: width, outputHeight: height, x, y, deleteHidden: false };
    try {
      const report = preview(request);
      if (operation === 'crop' && (report.hidden.length || report.partial.length)) { deleteHidden = false; pending = { request, report }; }
      else void apply(request);
    } catch (cause) { error = cause instanceof Error ? cause.message : String(cause); }
  }
  function confirm() {
    if (!pending) return;
    const request = { ...pending.request, deleteHidden }; cancel(); void apply(request);
  }
</script>
<details class="canvas-controls">
  <summary>Canvas</summary>
  <form onsubmit={(event) => { event.preventDefault(); submit(); }}>
    <fieldset disabled={!image || busy || image.editable || !!pending}>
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
      <button bind:this={applyButton} type="submit" disabled={!image || busy || image.editable || !!pending}>Apply</button>
    </fieldset>
    {#if image?.editable}<p>Canvas transforms on imported editable files are not supported yet.</p>{/if}
    {#if error}<p role="alert">{error}</p>{/if}
  </form>
</details>
{#if pending}
  <div class="crop-backdrop">
    <div bind:this={dialog} role="alertdialog" aria-modal="true" aria-labelledby="crop-title" tabindex="-1" onkeydown={(event) => { if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); cancel(); } if (event.key === 'Tab') { const buttons = [...dialog!.querySelectorAll<HTMLElement>('input,button')]; const index = buttons.indexOf(document.activeElement as HTMLElement); const next = event.shiftKey ? (index <= 0 ? buttons.length - 1 : index - 1) : (index + 1) % buttons.length; event.preventDefault(); buttons[next]?.focus(); } }}>
      <h2 id="crop-title">Crop annotations</h2>
      <p>{pending.report.hidden.length} wholly hidden; {pending.report.partial.length} partly clipped.</p>
      <p>Kept annotations remain in the editable file. Undo or expand the canvas to show them again. Crop is not redaction.</p>
      <label><input type="checkbox" bind:checked={deleteHidden} />Delete hidden annotations</label>
      {#if deleteHidden}<p>Delete {pending.report.hidden.length} wholly hidden annotations and {pending.report.attachedLabels.length} additional attached labels ({pending.report.visibleLabels.length} visible). Partly clipped annotations are kept unless attached to a deleted target. Undo restores them.</p>{/if}
      <button onclick={confirm}>Crop</button><button onclick={cancel}>Cancel</button>
    </div>
  </div>
{/if}
<style>
  .canvas-controls { position: relative; }
  summary { cursor: pointer; padding: .5rem; }
  form { position: absolute; z-index: 5; top: 100%; right: 0; display: grid; gap: .6rem; padding: 1rem; min-width: 16rem; background: Canvas; color: CanvasText; border: 1px solid GrayText; border-radius: .5rem; box-shadow: 0 4px 16px #0003; }
  fieldset { border: 0; padding: 0; margin: 0; display: grid; gap: .6rem; }
  label { display: flex; align-items: center; justify-content: space-between; gap: .7rem; }
  input[type=number] { width: 6rem; }
  input, select { font: inherit; padding: .3rem; }
  .crop-backdrop { position: fixed; inset: 0; z-index: 20; background: #0006; display: grid; place-items: center; }
  [role=alertdialog] { max-width: 32rem; margin: 1rem; padding: 1.25rem; background: Canvas; color: CanvasText; border: 1px solid GrayText; border-radius: .5rem; }
</style>
