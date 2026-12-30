<script lang="ts">
  // Runs a canvas request; a crop that hides or clips annotations asks first.
  // Shared by the Canvas panel and the Crop tool.
  import type { ClipReport } from './core';
  import type { CanvasTransform } from './canvas-transform';
  let { preview, apply, closed, dialogChanged }: {
    preview: (request: CanvasTransform) => ClipReport;
    apply: (request: CanvasTransform) => Promise<void>;
    /** The dialog closed, by either button or Escape: put focus back. */
    closed: () => void;
    dialogChanged: (open: boolean) => void;
  } = $props();
  let pending = $state<{ request: CanvasTransform; report: ClipReport } | null>(null);
  let deleteHidden = $state(false);
  let dialog = $state<HTMLDivElement>();
  $effect(() => {
    if (!pending) return;
    dialogChanged(true); dialog?.focus();
    return () => dialogChanged(false);
  });
  /** Throws when the request is invalid. */
  export function run(request: CanvasTransform) {
    const report = preview(request);
    if (request.operation === 'crop' && (report.hidden.length || report.partial.length)) { deleteHidden = false; pending = { request, report }; }
    else void apply(request);
  }
  function cancel() { pending = null; closed(); }
  function confirm() {
    if (!pending) return;
    const request = { ...pending.request, deleteHidden }; cancel(); void apply(request);
  }
</script>
{#if pending}
  <div class="crop-backdrop">
    <div bind:this={dialog} role="alertdialog" aria-modal="true" aria-labelledby="crop-title" tabindex="-1" onkeydown={(event) => { if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); cancel(); } if (event.key === 'Tab') { const buttons = [...dialog!.querySelectorAll<HTMLElement>('input,button')]; const index = buttons.indexOf(document.activeElement as HTMLElement); const next = event.shiftKey ? (index <= 0 ? buttons.length - 1 : index - 1) : (index + 1) % buttons.length; event.preventDefault(); buttons[next]?.focus(); } }}>
      <h2 id="crop-title">Crop annotations</h2>
      <p>{pending.report.hidden.length} wholly hidden; {pending.report.partial.length} partly clipped.</p>
      <p>Kept annotations remain in the editable file. Undo or expand the canvas to show them again. Crop is not redaction.</p>
      <label class="delete-hidden"><input type="checkbox" bind:checked={deleteHidden} />Delete hidden annotations</label>
      {#if deleteHidden}<p>Delete {pending.report.hidden.length} wholly hidden annotations and {pending.report.attachedLabels.length} additional attached labels ({pending.report.visibleLabels.length} visible). Partly clipped annotations are kept unless attached to a deleted target. Undo restores them.</p>{/if}
      <div class="dialog-actions"><button onclick={confirm}>Crop</button><button onclick={cancel}>Cancel</button></div>
    </div>
  </div>
{/if}
<style>
  .crop-backdrop { position: fixed; inset: 0; z-index: 20; background: #0006; display: grid; place-items: center; }
  [role=alertdialog] { max-width: 32rem; margin: 1rem; padding: 1.25rem; background: Canvas; color: CanvasText; border: 1px solid GrayText; border-radius: .5rem; font-size: 14px; line-height: 1.45; }
  h2 { margin: 0 0 .75rem; font-size: 17px; }
  p { margin: 0 0 .75rem; }
  .delete-hidden { display: flex; align-items: center; gap: .5rem; margin-bottom: .75rem; }
  .dialog-actions { display: flex; gap: .5rem; margin-top: 1rem; }
</style>
