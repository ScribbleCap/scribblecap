<script lang="ts">
  // Drawn over the picture; pointer events go to the viewport underneath.
  import type { Box } from './core';
  import { cropHandles, toScreen } from './crop';
  import type { Size, Viewport } from './viewport';
  let { rect, image, view, area }: { rect: Box; image: Size; view: Viewport; area: Size } = $props();
  const box = $derived(toScreen(rect, view));
  const whole = $derived(toScreen([0, 0, image.width, image.height], view));
  const path = ([x, y, w, h]: Box) => `M${x} ${y}h${w}v${h}h${-w}z`;
  // The size sits above the rectangle, or just inside it when there is no room above.
  const left = $derived(Math.max(4, Math.min(area.width - 110, box[0])));
  const top = $derived(Math.max(4, Math.min(area.height - 28, box[1] >= 32 ? box[1] - 28 : box[1] + 10)));
</script>
<svg aria-hidden="true">
  <path class="dim" fill-rule="evenodd" d={path(whole) + path(box)} />
  <path class="edge-back" d={path(box)} /><path class="edge" d={path(box)} />
  {#each cropHandles(rect) as { handle, at } (handle)}
    <rect class="handle" x={at[0] * view.scale + view.x - 5} y={at[1] * view.scale + view.y - 5} width="10" height="10" rx="2" />
  {/each}
</svg>
<span class="size" aria-hidden="true" style:left={`${left}px`} style:top={`${top}px`}>{rect[2]} × {rect[3]}</span>
<style>
  svg { position: absolute; inset: 0; width: 100%; height: 100%; pointer-events: none; }
  .dim { fill: rgb(0 0 0 / 55%); }
  .edge, .edge-back { fill: none; }
  .edge-back { stroke: #fff; stroke-width: 3; }
  .edge { stroke: var(--accent); stroke-width: 1.5; }
  .handle { fill: #fff; stroke: var(--accent); stroke-width: 1.5; }
  .size { position: absolute; padding: 2px 7px; color: var(--ink); background: var(--surface); border: 1px solid var(--line); border-radius: 6px; font-size: 12px; font-variant-numeric: tabular-nums; white-space: nowrap; pointer-events: none; }
</style>
