<script lang="ts">
  import type { Snippet } from 'svelte';
  import type { Style } from './shapes';
  /**
   * The colour and size row. `done` runs after each pick, so the row can close.
   * `fixedColor` is set for stamps, whose artwork has its own colour: the choices are disabled.
   */
  let { style, fixedColor, disabled, change, done, extra }: { style: Style; fixedColor?: string; disabled: boolean; change: (style: Style) => void; done: () => void; extra?: Snippet } = $props();
  const colours = [
    ['#e5194a', 'Pink'], ['#ff9500', 'Orange'], ['#ffcc00', 'Yellow'], ['#34c759', 'Green'],
    ['#007aff', 'Blue'], ['#af52de', 'Purple'], ['#ffffff', 'White'], ['#000000', 'Black'],
  ];
  const sizes = [2, 4, 6, 10, 16];
  const custom = $derived(!fixedColor && !colours.some(([color]) => color === style.color));
  function choose(next: Style) { change(next); done(); }
</script>
<div class="style-row" id="style-row" role="group" aria-label="Style">
  {@render extra?.()}
  <fieldset disabled={disabled || !!fixedColor} aria-describedby={fixedColor ? 'fixed-colour-reason' : undefined}><legend>Colour</legend>
    {#if fixedColor}<span id="fixed-colour-reason" class="reason">Stamps have fixed colours.</span>{/if}
    {#each colours as [color, name] (color)}
      <button type="button" class="swatch" aria-label={name} title={name} aria-pressed={!fixedColor && style.color === color} style:background={color} onclick={() => choose({ ...style, color })}></button>
    {/each}
    <label class="custom" class:chosen={custom}>Custom <input type="color" aria-label="Custom colour" value={style.color} oninput={(event) => change({ ...style, color: event.currentTarget.value })} onchange={done} /></label>
  </fieldset>
  <fieldset {disabled}><legend>Size</legend>
    {#each sizes as size (size)}
      <button type="button" class="size" aria-label={`Size ${size} px`} title={`${size} px`} aria-pressed={style.width === size} onclick={() => choose({ ...style, width: size })}><span style:height={`${size}px`}></span></button>
    {/each}
  </fieldset>
</div>
<style>
  .style-row { position: absolute; top: 0; left: 0; right: 0; z-index: 5; display: flex; flex-wrap: wrap; align-items: center; justify-content: flex-end; gap: 6px 14px; padding: 6px 12px; background: var(--surface); border-bottom: 1px solid var(--line); font-size: 13px; }
  fieldset { display: flex; align-items: center; gap: 6px; min-width: 0; margin: 0; padding: 0; border: 0; }
  legend { float: left; padding: 0; color: var(--ink-2); }
  .swatch { width: 24px; min-height: 24px; padding: 0; border: 1px solid GrayText; border-radius: 50%; }
  .size { display: grid; place-items: center; width: 34px; min-height: 28px; padding: 0; border-color: transparent; background: transparent; }
  .size span { width: 20px; border-radius: 8px; background: currentColor; }
  button[aria-pressed='true'], .custom.chosen { outline: 2px solid var(--accent); outline-offset: 2px; }
  .size[aria-pressed='true'] { color: var(--accent); outline-offset: -2px; }
  .custom { display: flex; align-items: center; gap: 6px; padding: 0 4px; border-radius: 6px; }
  .custom input { width: 30px; height: 24px; padding: 0; border: 0; background: none; }
  @media (max-width: 860px) { .style-row { gap: 6px 10px; } .size { width: 28px; } legend { font-size: 12px; } }
  .reason { color: var(--ink-2); }
  fieldset:disabled .swatch { opacity: .4; }
</style>
