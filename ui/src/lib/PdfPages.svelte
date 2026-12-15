<script lang="ts">
  import { untrack } from 'svelte';
  import type { PdfInfo } from './image-packet';
  import { pdfPage } from './bridge';
  let { info, busy, select, revision = 0, draw }: { info: PdfInfo; busy: boolean; select: (page: number) => void; revision?: number; draw?: (page: number, context: CanvasRenderingContext2D, scale: number) => void } = $props();
  let thumbnails = $state<Record<number, string>>({});
  let error = $state('');
  const cache: Record<string, HTMLCanvasElement> = {};
  let cachedToken = -1;
  const visible = $derived(Array.from({ length: Math.min(9, info.pages.length) }, (_, i) => Math.max(0, Math.min(info.page - 4, info.pages.length - 9)) + i));
  $effect(() => {
    const snapshot = info, pages = visible, generation = revision;
    if (cachedToken !== info.token) { for (const key in cache) delete cache[key]; cachedToken = info.token; }
    let cancelled = false;
    thumbnails = {}; error = '';
    void untrack(async () => {
      for (const page of pages) {
        try {
          const key = `${snapshot.token}/${page}`;
          let background = cache[key];
          if (!background) {
            const image = await pdfPage(snapshot, page, true);
            if (cancelled) return;
            background = document.createElement('canvas'); background.width = image.width; background.height = image.height;
            background.getContext('2d')?.putImageData(new ImageData(image.pixels, image.width, image.height), 0, 0);
            // Keep only the visible thumbnail window, never full-size page images.
            for (const old in cache) if (!pages.some(index => old === `${snapshot.token}/${index}`)) delete cache[old];
            cache[key] = background;
          }
          if (cancelled || generation !== revision) return;
          const canvas = document.createElement('canvas'); canvas.width = background.width; canvas.height = background.height;
          const context = canvas.getContext('2d');
          if (context) { context.drawImage(background,0,0); draw?.(page,context,canvas.width / Math.floor(Math.min(4096, Math.max(1, snapshot.pages[page].width * 2)))); }
          thumbnails[page] = canvas.toDataURL('image/png');
        } catch (cause) { if (!cancelled) error = String(cause); return; }
      }
    });
    return () => { cancelled = true; };
  });
</script>
<aside aria-label="PDF pages" class="pdf-pages">
  <div class="navigation">
    <button aria-label="Previous PDF page" disabled={busy || info.page === 0} onclick={() => select(info.page - 1)}>‹</button>
    <label>Page <input aria-label="PDF page number" type="number" min="1" max={info.pages.length} value={info.page + 1} disabled={busy} onchange={event => { const page = event.currentTarget.valueAsNumber - 1; if (Number.isInteger(page) && page >= 0 && page < info.pages.length) select(page); }} /></label>
    <button aria-label="Next PDF page" disabled={busy || info.page + 1 === info.pages.length} onclick={() => select(info.page + 1)}>›</button>
  </div>
  <p>{info.pages.length} pages</p>
  {#each visible as page (page)}
    <button class="page" class:current={page === info.page} aria-label={`PDF page ${page + 1}`} aria-current={page === info.page ? 'page' : undefined} disabled={busy} onclick={() => select(page)}>
      {#if thumbnails[page]}<img src={thumbnails[page]} alt="" />{/if}<span>{page + 1}</span>
    </button>
  {/each}
  {#if error}<p role="status">Thumbnail unavailable</p>{/if}
</aside>
<style>
  .pdf-pages { flex: 0 0 144px; overflow-y: auto; padding: 8px; border-right: 1px solid var(--line); background: var(--surface); }
  .navigation { display: flex; align-items: center; gap: 4px; }
  .navigation label { font-size: 12px; }
  input { width: 48px; }
  p { font-size: 12px; color: var(--ink-2); }
  .page { display: flex; flex-direction: column; width: 100%; align-items: center; padding: 6px; margin-bottom: 6px; }
  .page.current { outline: 2px solid var(--accent); outline-offset: -2px; }
  img { width: 100%; height: auto; }
</style>
