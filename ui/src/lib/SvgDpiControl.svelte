<script lang="ts">
  import { SVG_DPI_CHOICES, setSvgDpi, svgDpi } from './svg-dpi';
  let { disabled = false }: { disabled?: boolean } = $props();
  let value = $state(svgDpi());
</script>

<label class="svg-dpi" title="Resolution used when an SVG is opened, dropped or pasted. Applies to the next SVG.">SVG
  <select aria-label="SVG open resolution" {disabled} {value} onchange={(event) => { value = Number(event.currentTarget.value); setSvgDpi(value); }}>
    {#each SVG_DPI_CHOICES as choice (choice.dpi)}<option value={choice.dpi}>{choice.label}</option>{/each}
  </select>
</label>

<style>
  .svg-dpi { display: flex; align-items: center; gap: 4px; white-space: nowrap; }
  .svg-dpi select { font: inherit; }
</style>
