<script lang="ts">
  import type { Turn } from './crop';
  let { turn, disabled = false }: { turn: (operation: Turn) => void; disabled?: boolean } = $props();
  const TURNS: { operation: Turn; label: string; icon: string }[] = [
    { operation: 'counterclockwise', label: 'Rotate left', icon: 'M4 4v6h6M4.6 10a8 8 0 11-.3 5' },
    { operation: 'clockwise', label: 'Rotate right', icon: 'M20 4v6h-6M19.4 10a8 8 0 10.3 5' },
  ];
</script>
<div class="rotate-buttons">
  {#each TURNS as t (t.operation)}
    <button type="button" {disabled} title={`${t.label} a quarter turn`} onclick={() => turn(t.operation)}>
      <svg width="16" height="16" viewBox="0 0 24 24" aria-hidden="true"><path d={t.icon} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>{t.label}
    </button>
  {/each}
</div>
<style>
  .rotate-buttons { display: flex; gap: 6px; }
  button { display: inline-flex; align-items: center; gap: 6px; }
</style>
