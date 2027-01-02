<script lang="ts">
  import fontLicense from './licenses/NotoSans-OFL.txt?raw';
  import { titlebarMenus } from './lib/titlebar-menus';
  import { onMount, onDestroy, tick } from 'svelte';
  import { SvelteMap } from 'svelte/reactivity';
  import { listen } from '@tauri-apps/api/event';
  import * as background from './lib/background';
  import * as bridge from './lib/bridge';
  import AnnotationControls from './lib/AnnotationControls.svelte';
  import PrivacyControls from './lib/PrivacyControls.svelte';
  import StyleControls from './lib/StyleControls.svelte';
  import ToolMenu from './lib/ToolMenu.svelte';
  import CanvasControls from './lib/CanvasControls.svelte';
  import { transformImage, type CanvasTransform } from './lib/canvas-transform';
  import CropBar from './lib/CropBar.svelte';
  import CropOverlay from './lib/CropOverlay.svelte';
  import { cropCursor, cropGrabAt, dragCrop, moveCrop, turnCrop, type CropGrab } from './lib/crop';
  import PdfPages from './lib/PdfPages.svelte';
  import CaptureMenu from './lib/CaptureMenu.svelte';
  import CopyButton from './lib/CopyButton.svelte';
  import SettingsPanel from './lib/SettingsPanel.svelte';
  import StartScreen from './lib/StartScreen.svelte';
  import UnsavedPrompt from './lib/UnsavedPrompt.svelte';
  import * as capture from './lib/capture';
  import { createDirtyTracker } from './lib/dirty';
  import { loadCore, type Box, type Core, type Pt, type Shape, type TextStyle, type WirePath } from './lib/core';
  import type { LoadedImage } from './lib/image-packet';
  import * as settings from './lib/settings';
  import { create, createText, dragHandle, handles, topmostAt, translate, DEFAULT_STYLE, restyle, STAMP_COLORS, resizeShape, boxFrom, TOOL_KEYS, type Handle, type Tool } from './lib/shapes';
  import { constrainCreate, constrainHandle, dominantAxis } from './lib/constrain';
  import { fitViewport, actualSize, zoomAt, panBy, MAX_ZOOM, MIN_ZOOM, type Viewport, type Size } from './lib/viewport';

  /** `box`: the core-measured area of a text element, for hit testing and its handle. */
  interface Item { id: string; shape: Shape; paths: WirePath[]; box?: Box }
  /** `to`: the last pointer position of a drag that Shift can constrain. */
  type Gesture =
    | { kind: 'privacy'; id: number; from: Pt; to: Pt; operation: 'pixelate' | 'redact' }
    | { kind: 'crop'; id: number; grab: CropGrab; from: Pt; original: Box | null }
    | { kind: 'pan'; id: number; x: number; y: number }
    | { kind: 'create'; id: number; element: string; tool: Exclude<Tool, 'select'>; from: Pt; sx: number; sy: number; moved: boolean; to?: Pt }
    | { kind: 'move'; id: number; element: string; from: Pt; original: Shape; labels: { id: string; original: Shape }[]; to?: Pt }
    | { kind: 'resize'; id: number; element: string; handle: Handle; original: Shape; to?: Pt };

  const mac = /Mac|iPhone|iPad/.test(navigator.platform || navigator.userAgent);
  const mod = mac ? '⌘' : 'Ctrl+';
  const TOOLS: { tool: Tool; label: string; key: string; icon: string }[] = [
    { tool: 'select', label: 'Select', key: 'V', icon: 'M5 3l13 8-6 1.5L9 19z' },
    { tool: 'arrow', label: 'Arrow', key: 'A', icon: 'M4 20L18 6M10 5h9v9' },
    { tool: 'text', label: 'Text', key: 'T', icon: 'M5 6V4h14v2M12 4v16M9 20h6' },
    { tool: 'rectangle', label: 'Rectangle', key: 'R', icon: 'M4 6h16v12H4z' },
    { tool: 'roundedRectangle', label: 'Rounded rectangle', key: 'U', icon: 'M8 6h8a4 4 0 014 4v4a4 4 0 01-4 4H8a4 4 0 01-4-4v-4a4 4 0 014-4z' },
    { tool: 'ellipse', label: 'Ellipse', key: 'O', icon: 'M12 6c4.4 0 8 2.7 8 6s-3.6 6-8 6-8-2.7-8-6 3.6-6 8-6z' },
    { tool: 'line', label: 'Line', key: 'L', icon: 'M4 20L20 4' },
    { tool: 'marker', label: 'Marker', key: 'M', icon: 'M3 19l5 2L21 8l-5-5zM12 7l5 5' },
    { tool: 'highlighter', label: 'Highlighter', key: 'H', icon: 'M3 21h10M5 17l6-12 8 4-6 12z' },
    { tool: 'step', label: 'Step counter', key: 'N', icon: 'M12 3a9 9 0 100 18 9 9 0 000-18M10 9l2-2v10M10 17h4' },
    { tool: 'stamp', label: 'Stamp', key: 'S', icon: 'M5 20h14M7 16v-5l3-3V4h4v4l3 3v5z' },
  ];
  /** The toolbar shows three tools directly and the others in named menus. */
  const SINGLE_TOOLS: Tool[] = ['select', 'arrow', 'text'];
  const TOOL_MENUS: { label: string; tools: Tool[] }[] = [
    { label: 'Shapes', tools: ['rectangle', 'roundedRectangle', 'ellipse', 'line'] },
    { label: 'Draw', tools: ['marker', 'highlighter'] },
    { label: 'Steps', tools: ['step', 'stamp'] },
  ];
  const toolLabel = (tool: Tool) => TOOLS.find(t => t.tool === tool)!.label;
  const SHIFT_HINTS: Partial<Record<Tool, string>> = { arrow: '45° angles', line: '45° angles', rectangle: 'a square', roundedRectangle: 'a square', ellipse: 'a circle' };
  const toolTitle = (t: { tool: Tool; label: string; key: string }) => `${t.label} (${t.key})${SHIFT_HINTS[t.tool] ? `, hold Shift for ${SHIFT_HINTS[t.tool]}` : ''}`;
  const PRIVACY_TOOLS: { mode: 'pixelate' | 'redact'; label: string; key: string; icon: string }[] = [
    { mode: 'redact', label: 'Redact', key: 'X', icon: 'M3 9h18v6H3z' },
    { mode: 'pixelate', label: 'Pixelate', key: 'P', icon: 'M4 4h5v5H4zM9 9h6v6H9zM15 4h5v5h-5zM4 15h5v5H4zM15 15h5v5h-5z' },
  ];
  /** The colour and size row: picking a drawing tool opens it, a pick or a press on the picture closes it. */
  let styleOpen = $state(false);
  let styleButton = $state<HTMLButtonElement>();
  /** Screen pixels: how close the pointer must be to a shape or handle. */
  const HIT = 6, HANDLE = 8, CLICK = 3;

  let image = $state.raw<LoadedImage | null>(null);
  let source = $state.raw<HTMLCanvasElement | null>(null);
  let view = $state<Viewport>({ scale: 1, x: 0, y: 0 });
  let area = $state<Size>({ width: 800, height: 600 });
  let stage: HTMLDivElement;
  let canvas = $state<HTMLCanvasElement>();
  let fileInput: HTMLInputElement;
  let notices: HTMLDialogElement;
  let noticesText = $state('');
  let noticesError = $state('');
  async function showNotices() {
    notices.showModal();
    if (noticesText) return;
    noticesError = '';
    try { noticesText = await bridge.thirdPartyNotices(); } catch (cause) { noticesError = String(cause); }
  }
  /** What the app is working on, shown over the picture; empty when it is ready for the next action. */
  let working = $state('');
  const busy = $derived(working !== '');
  let error = $state('');
  /** Short result messages, shown in the status bar for a few seconds. */
  let outputStatus = $state('');
  /** Announced to screen readers only: the toolbar already shows the tool. */
  let toolStatus = $state('');
  $effect(() => {
    const message = outputStatus;
    if (!message) return;
    const timer = window.setTimeout(() => { outputStatus = ''; }, 4000);
    return () => window.clearTimeout(timer);
  });
  /** Files that still show what a privacy edit removed. Stays until dismissed or undone. */
  let olderCopies = $state.raw<string[]>([]);
  let coverNotice = $state(false);
  let coverNoticeSeen = false;
  async function findOlderCopies() {
    if (!bridge.desktop) return;
    try { const paths = await bridge.olderCopies(); if (alive) olderCopies = paths; } catch (cause) { report(cause); }
  }
  /** Marks people use to hide things only cover them in an editable file; say so once per picture. */
  function warnAboutCovering() {
    if (coverNoticeSeen || !items.some(({ shape }) => (shape.kind === 'freehand' && shape.tool === 'marker') || shape.kind === 'stamp' || shape.kind === 'step')) return;
    coverNotice = coverNoticeSeen = true;
  }
  let thumbnail = $state('');
  let shareGesture: { id: number | null; cancelled: boolean } | null = null;
  let alive = true;
  let ratio = $state(1);
  // While fitted, resizing the window re-fits the image (like native image viewers);
  // any manual zoom or pan ends fitting until Fit is chosen again.
  let fitted = $state(false);
  let theme = $state(0);
  let tile: HTMLCanvasElement | null = null;
  let tileColor = '';
  let core: Core | null = null;
  let tool = $state<Tool>('arrow');
  let style = $state({ ...DEFAULT_STYLE });
  /** A changed preference: new shapes use the default style and the canvas repaints for the theme. */
  function preferencesChanged(next: settings.Preferences) {
    const defaults = settings.toolStyle(next);
    if (defaults.color !== toolDefaults.color || defaults.width !== toolDefaults.width) { toolDefaults = defaults; style = { ...defaults }; }
    theme++;
  }
  let toolDefaults = { ...DEFAULT_STYLE };
  let stamp = $state('signal-check');
  /** A stamp's own colour while Stamp is the tool or Select has a stamp selected. */
  const stampColor = $derived.by(() => {
    if (privacyMode) return undefined;
    if (tool === 'stamp') return STAMP_COLORS[stamp];
    const item = tool === 'select' ? items.find(item => item.id === selected) : undefined;
    return item?.shape.kind === 'stamp' ? item.paths[0]?.fill : undefined;
  });
  let textStyle = $state<TextStyle>('plain');
  /** The text element being typed into, and whether this edit created it. */
  let editing = $state.raw<{ id: string; created: boolean } | null>(null);
  let textField = $state<HTMLTextAreaElement>();
  let privacyMode = $state<'pixelate' | 'redact' | null>(null);
  /** Crop mode (M5-14): not a drawing tool. `rect` is null until an area is dragged. */
  let crop = $state.raw<{ rect: Box | null } | null>(null);
  let cropHover = $state<CropGrab>('new');
  let cropBar = $state<CropBar>();
  const drawing = $derived(!privacyMode && !crop);
  /** Why Crop is unavailable; shown in its tooltip and, for the shortcut, as a message. */
  const cropBlocked = $derived(!image ? 'Open an image first' : image.pdf ? 'Not available for PDFs yet' : image.editable ? 'Not available for imported editable files yet' : busy ? 'Wait for the current action to finish' : '');
  let items = $state.raw<Item[]>([]);
  let selected = $state<string | null>(null);
  let gesture = $state.raw<Gesture | null>(null);
  let spaceHeld = $state(false);
  let shiftHeld = false;
  let hovering = $state(false);
  let canUndo = $state(false);
  let canRedo = $state(false);
  // Unsaved work: any change since the last load or Save (see lib/dirty.ts).
  let tracker = createDirtyTracker();
  let pdfRevision = $state(0);
  const pdfTrackers = new SvelteMap<number, ReturnType<typeof createDirtyTracker>>();
  let dirty = $state(false);
  let prompt = $state.raw<((choice: 'save' | 'discard' | 'cancel') => void) | null>(null);
  let settingsOpen = $state(false);
  let quitting = false;
  let canvasDialog = $state(false);
  const modal = $derived(!!prompt || settingsOpen || canvasDialog);
  const syncDirty = () => { dirty = tracker.dirty || [...pdfTrackers.values()].some(page => page.dirty); };
  const paths2d = new WeakMap<WirePath, Path2D>();
  const zoomLabel = $derived(view.scale * 100 < 1 ? `${(view.scale * 100).toPrecision(2)}%` : `${Math.round(view.scale * 100)}%`);
  let clipped = $state({ hidden: 0, partial: 0 });
  // eslint-disable-next-line svelte/prefer-svelte-reactivity -- Session cache is read imperatively, not rendered.
  const browserBackgrounds = new Map<number, LoadedImage>();
  let nextBrowserRevision = 0;
  function updateClipping() { if (core) { const report = core.clipping(); clipped = { hidden: report.hidden.length, partial: report.partial.length }; } }
  function previewCanvas(request: CanvasTransform) { if (!core) throw new Error('Open an image first.'); return core.previewCanvas(request).report; }
  async function transformCanvas(request: CanvasTransform) {
    if (!core || !image || busy || gesture || image.editable || image.pdf) return;
    finishText();
    const current = image, previous = current.privacyRevision ?? 0;
    working = 'Updating picture…'; error = '';
    let nativeChanged = false;
    try {
      const prepared = core.previewCanvas(request);
      const nextItems = measured(prepared.elements ?? []);
      let next = await transformImage(current, request, core.document());
      nativeChanged = bridge.desktop;
      if (!alive) { if (nativeChanged) await bridge.restorePrivacy(previous); return; }
      const nextSource = rasterCanvas(next);
      if (!bridge.desktop && !prepared.wouldChange && next.pixels.length === current.pixels.length && next.pixels.every((value, i) => value === current.pixels[i])) { outputStatus = 'Canvas unchanged.'; return; }
      if (!bridge.desktop) { next = { ...next, privacyRevision: ++nextBrowserRevision }; }
      const state = core.applyCanvas(request, next.privacyRevision!);
      if (!bridge.desktop) { browserBackgrounds.set(previous, current); browserBackgrounds.set(next.privacyRevision!, next); }
      source = nextSource; image = next; items = nextItems;
      ({ canUndo, canRedo } = state);
      if (state.changed) { tracker.step(); syncDirty(); }
      if (!items.some(item => item.id === selected)) selected = null;
      if (crop && request.operation === 'crop') { crop = null; stage.focus(); }
      else if (crop) crop = { rect: crop.rect && (request.operation === 'clockwise' || request.operation === 'counterclockwise') ? turnCrop(crop.rect, request.operation === 'clockwise', current) : null };
      view = fitViewport(next, area); fitted = true; updateClipping();
      outputStatus = state.changed ? 'Canvas changed. Undo restores it.' : 'Canvas unchanged.';
    } catch (cause) { if (nativeChanged) await bridge.restorePrivacy(previous).catch(report); report(cause); }
    finally { if (alive) working = ''; }
  }
  const cursor = $derived(
    gesture?.kind === 'pan' ? 'grabbing'
      : spaceHeld ? 'grab'
      : crop ? cropCursor(gesture?.kind === 'crop' ? gesture.grab : cropHover)
      : gesture?.kind === 'move' || (tool === 'select' && hovering) ? 'move'
      : tool === 'select' ? 'default' : tool === 'text' ? 'text' : 'crosshair');

  async function load(action: () => Promise<LoadedImage | null>, message = 'Loading image…') {
    if (busy) return;
    working = message; error = '';
    try {
      const next = await action();
      if (!next || !alive) return;
      core ??= await loadCore();
      const nextSource = document.createElement('canvas');
      nextSource.width = next.width; nextSource.height = next.height;
      const context = nextSource.getContext('2d');
      if (!context) throw new Error('The image canvas could not be created.');
      context.putImageData(new ImageData(next.pixels, next.width, next.height), 0, 0);
      core.reset(next.width, next.height);
      browserBackgrounds.clear(); nextBrowserRevision = 0; clipped = { hidden: 0, partial: 0 };
      items = []; selected = null; gesture = null; crop = null; canUndo = false; canRedo = false;
      olderCopies = []; coverNotice = coverNoticeSeen = false;
      pdfTrackers.clear(); tracker = createDirtyTracker();
      if (next.pdf) { core.selectPage(next.pdf.page, next.width, next.height); pdfTrackers.set(next.pdf.page, tracker); }
      tracker.reset(); syncDirty();
      source = nextSource; image = next;
      if (next.pdf) { privacyMode = null; }
      view = fitViewport(next, area); fitted = true;
      document.title = `${next.name} — ScribbleCap`;
    } catch (cause) {
      if (alive) error = cause instanceof Error ? cause.message : String(cause);
    } finally { if (alive) working = ''; }
  }
  function rasterCanvas(next: LoadedImage): HTMLCanvasElement {
    const result = document.createElement('canvas'); result.width = next.width; result.height = next.height;
    const context = result.getContext('2d'); if (!context) throw new Error('The image canvas could not be created.');
    context.putImageData(new ImageData(next.pixels,next.width,next.height),0,0); return result;
  }
  async function privacyEdit(rect: [number, number, number, number], operation: 'pixelate' | 'redact') {
    if (!bridge.desktop || !image || image.pdf || !core || busy || gesture) return;
    working = operation === 'redact' ? 'Redacting…' : 'Pixelating…'; error = '';
    const previous = image.privacyRevision ?? 0;
    let changed = false;
    try {
      const next = await bridge.privacyImage(image, rect, operation); changed = true;
      if (!alive) return;
      const nextSource = rasterCanvas(next);
      core.setBackgroundRevision(next.privacyRevision!); commit();
      source = nextSource; image = next;
      outputStatus = `${operation === 'redact' ? 'Redacted' : 'Pixelated'}. Undo restores the picture.`;
      await findOlderCopies();
    } catch (cause) {
      if (changed) await bridge.restorePrivacy(previous).catch(report);
      report(cause);
    } finally { if (alive) working = ''; }
  }
  /** Resolves true when the open image may be replaced: nothing unsaved, or the person chose Save… (and it saved) or Discard. */
  async function confirmReplace(): Promise<boolean> {
    finishText(); commit();
    if (!dirty) return true;
    if (prompt) return false;
    const choice = await new Promise<'save' | 'discard' | 'cancel'>(resolve => { prompt = resolve; });
    prompt = null;
    if (choice === 'save') return saveImage();
    return choice === 'discard';
  }
  /** Ask first, then replace the open image with whatever `action` brings in. */
  async function replaceWith(action: () => Promise<LoadedImage | null>, message?: string) {
    if (busy || !(await confirmReplace()) || !alive) return;
    await load(action, message);
  }
  function openImage() {
    if (bridge.desktop) void replaceWith(bridge.openImage);
    else void confirmReplace().then(ok => { if (ok && alive) fileInput.click(); });
  }
  function drawPdfAnnotations(page: number, context: CanvasRenderingContext2D, scale: number) {
    context.save(); context.scale(scale, scale);
    for (const item of core?.pagePaint(page) ?? []) for (const path of item.paths) paint(context, path);
    context.restore();
  }
  async function changePdfPage(page: number) {
    const info = image?.pdf;
    if (!info || !core || busy || gesture || page < 0 || page >= info.pages.length || page === info.page) return;
    finishText(); commit(); working = 'Loading page…'; error = '';
    try {
      const next = await bridge.pdfPage(info, page);
      if (!alive) return;
      const nextSource = rasterCanvas(next);
      const restored = core.selectPage(page, next.width, next.height);
      items = measured(restored.elements ?? []); selected = null; gesture = null;
      ({canUndo,canRedo} = restored);
      tracker = pdfTrackers.get(page) ?? createDirtyTracker(); pdfTrackers.set(page, tracker);
      image = next; source = nextSource; view = fitViewport(next,area); fitted = true; syncDirty(); updateClipping();
    } catch (cause) { report(cause); }
    finally { if (alive) working = ''; }
  }
  function startCapture(mode: capture.CaptureMode) { void replaceWith(() => capture.captureImage(mode), 'Capturing…'); }
  function startTimer(seconds: number) { void replaceWith(() => capture.captureTimer(seconds), 'Capturing…'); }
  async function clipboardImage() {
    if (bridge.desktop) return bridge.pasteImage();
    if (!navigator.clipboard?.read) throw new Error('Use your browser’s Paste command after copying an image.');
    for (const item of await navigator.clipboard.read()) {
      const type = item.types.find(type => type.startsWith('image/'));
      if (type) return bridge.browserImage(await item.getType(type), 'Clipboard image');
    }
    throw new Error('There is no image on the clipboard. Copy an image and try again.');
  }
  function onDrop(event: DragEvent) {
    event.preventDefault();
    if (bridge.desktop || busy || modal) return;
    const files = Array.from(event.dataTransfer?.files ?? []);
    if (files.length !== 1) { error = 'Drop one image at a time.'; return; }
    void replaceWith(() => bridge.browserImage(files[0], files[0].name));
  }
  function pasteImage() { void replaceWith(clipboardImage); }
  function onPaste(event: ClipboardEvent) {
    if (modal) { event.preventDefault(); return; }
    if (editableTarget(event.target)) return;
    event.preventDefault();
    if (bridge.desktop) pasteImage();
    else {
      const file = Array.from(event.clipboardData?.files ?? []).find(file => file.type.startsWith('image/'));
      if (file) void replaceWith(() => bridge.browserImage(file, 'Clipboard image'));
      else error = 'There is no image on the clipboard. Copy an image and try again.';
    }
  }
  /** Runs a share or save action; true when it ran without failing. */
  async function output(message: string, action: (current: LoadedImage, document: string) => Promise<void>): Promise<boolean> {
    if (!image || !core || busy || gesture) return false;
    finishText(); commit();
    working = message; error = ''; outputStatus = '';
    try {
      if (!bridge.desktop) throw new Error('Image sharing and saving are available in the desktop app.');
      await action(image, core.document());
      return true;
    } catch (cause) { if (alive) report(cause); return false; }
    finally { if (alive) working = ''; }
  }
  function systemShare(event: MouseEvent) {
    const menu = (event.currentTarget as HTMLElement).closest('details');
    const bounds = menu?.querySelector('summary')?.getBoundingClientRect();
    if (!bounds) return;
    const anchor = { x: bounds.x, y: bounds.y, width: bounds.width, height: bounds.height };
    if (menu) menu.open = false;
    void output('Preparing to share…', (image, document) => bridge.shareImage(image, document, anchor));
  }
  /** A new object after each successful copy, for the Copy button's feedback; cleared once another picture is shown. */
  let copied = $state.raw<object | null>(null);
  $effect(() => { if (image) copied = null; });
  function copyImage() { void output('Copying…', async (image, document) => { copied = null; await bridge.copyImage(image, document); if (alive) { outputStatus = 'Image copied'; copied = {}; } }); }
  /** True only when a file was written; a cancelled dialog or a failure is false. Export is not a Save. */
  async function saveImage(saveAs = false, flat = false): Promise<boolean> {
    if (image?.pdf && !flat) { error = 'PDF saving is not available yet. Use Export flat for an image of this annotated page.'; return false; }
    let saved = false;
    await output(flat ? 'Exporting…' : 'Saving…', async (current, document) => {
      const name = await bridge.saveImage(current, document, saveAs, flat);
      if (!name || !alive) return;
      saved = true;
      outputStatus = flat ? `Exported ${name}` : `Saved ${name}`;
      if (!flat) { image = { ...current, name }; window.document.title = `${name} — ScribbleCap`; tracker.saved(); syncDirty(); warnAboutCovering(); }
      if (olderCopies.length) await findOlderCopies();
    });
    return saved && !flat;
  }
  function dragImage() {
    const current = { id: null as number | null, cancelled: false };
    shareGesture = current;
    void output('Preparing image…', async (image, document) => {
      const id = await bridge.beginDrag();
      current.id = id;
      if (current.cancelled || !alive) { await bridge.cancelDrag(id); return; }
      await bridge.dragImage(image, document, id);
      if (alive) warnAboutCovering();
    });
  }
  function cancelShare() {
    if (!shareGesture || !bridge.desktop) return;
    shareGesture.cancelled = true;
    if (shareGesture.id !== null) void bridge.cancelDrag(shareGesture.id).catch(() => {});
  }
  function fit() { if (image) { view = fitViewport(image, area); fitted = true; } }
  function actual() { if (image) { view = actualSize(image, area); fitted = false; } }
  function zoom(factor: number) { if (image) { view = zoomAt(view, view.scale * factor, { x: area.width / 2, y: area.height / 2 }); fitted = false; } }
  function editableTarget(target: EventTarget | null) {
    return target instanceof HTMLElement && (target.isContentEditable || ['INPUT', 'TEXTAREA', 'SELECT'].includes(target.tagName));
  }

  // ----- Editing -----
  function report(cause: unknown) { error = cause instanceof Error ? cause.message : String(cause); }
  /** Send a changed shape to the core and repaint with the paths it returns. */
  function apply(id: string, shape: Shape): boolean {
    if (busy || !core) return false;
    try {
      const paths = core.update(id, shape);
      items = items.map(item => item.id === id ? { id, shape, paths, box: measure(shape) } : item);
      return true;
    } catch (cause) { report(cause); return false; }
  }
  /** The core's layout box for text; other shapes are hit-tested on their parameters. */
  function measure(shape: Shape): Box | undefined { return shape.kind === 'text' && core ? core.measure(shape) : undefined; }
  function measured(list: Item[]): Item[] { return list.map(item => item.shape.kind === 'text' ? { ...item, box: measure(item.shape) } : item); }
  /** Labels attached to an element move with it. */
  function labelsOf(id: string) { return items.filter(item => item.shape.kind === 'text' && item.shape.attachedTo === id).map(item => ({ id: item.id, original: item.shape })); }
  function removeSelected() {
    if (busy || !core || !selected) return;
    try {
      // The core also removes labels attached to the element.
      const removed = core.remove(selected); items = items.filter(item => !removed.includes(item.id)); selected = null;
      let number = 0;
      for (const item of items) if (item.shape.kind === 'step') apply(item.id, { ...item.shape, number: ++number });
    }
    catch (cause) { report(cause); }
  }
  /** End an undoable step. Every finished edit calls this; unchanged steps are dropped. */
  function commit() {
    if (!core) return;
    try {
      const result = core.commit();
      ({ canUndo, canRedo } = result);
      if (result.changed) { tracker.step(); syncDirty(); updateClipping(); pdfRevision++; }
    } catch (cause) { report(cause); }
  }
  async function travel(direction: 'undo' | 'redo') {
    if (!core || !image || gesture || busy) return;
    commit(); // a nudge whose arrow key is still down is its own step, here and in the dirty tracker
    working = direction === 'undo' ? 'Undoing…' : 'Redoing…';
    let changed = false;
    const previousRevision = image.privacyRevision ?? 0;
    let backgroundChanged = false;
    try {
      const restored = direction === 'undo' ? core.undo() : core.redo();
      changed = !!restored.elements;
      if (!restored.elements) return;
      let next = image;
      if (restored.backgroundRevision !== (image.privacyRevision ?? 0)) {
        next = bridge.desktop ? await bridge.restorePrivacy(restored.backgroundRevision) : browserBackgrounds.get(restored.backgroundRevision)!;
        backgroundChanged = true;
        if (!next) throw new Error('That background revision is unavailable.');
        if (!alive) return;
      }
      const nextSource = backgroundChanged ? rasterCanvas(next) : source;
      const nextItems = measured(restored.elements);
      source = nextSource; image = next;
      if (backgroundChanged) { view = fitViewport(next, area); fitted = true; if (crop) crop = { rect: null }; }
      ({ canUndo, canRedo } = restored); items = nextItems; updateClipping();
      if (direction === 'undo') tracker.undo(); else tracker.redo();
      syncDirty(); pdfRevision++;
      outputStatus = direction === 'undo' && backgroundChanged
        ? 'Earlier picture restored, including anything you had hidden.'
        : `${direction === 'undo' ? 'Undid' : 'Redid'} edit. ${items.length} annotations`;
      if (!items.some(item => item.id === selected)) selected = null;
      if (backgroundChanged) await findOlderCopies();
    } catch (cause) {
      if (backgroundChanged && bridge.desktop) await bridge.restorePrivacy(previousRevision).catch(report);
      if (changed) { const rolledBack = direction === 'undo' ? core.redo() : core.undo(); ({ canUndo,canRedo } = rolledBack); }
      report(cause);
    } finally { if (alive) working = ''; }
  }
  function nudge(dx: number, dy: number) {
    const item = items.find(item => item.id === selected);
    if (!item) return;
    apply(item.id, translate(item.shape, dx, dy));
    for (const label of labelsOf(item.id)) apply(label.id, translate(label.original, dx, dy));
  }
  function chooseTool(next: Tool) { if (!gesture && !busy) { finishText(); privacyMode = null; crop = null; tool = next; styleOpen = next !== 'select'; toolStatus = `${toolLabel(next)} tool selected`; } }
  function choosePrivacy(mode: 'pixelate' | 'redact') { if (!gesture && !busy) { crop = null; privacyMode = mode; selected = null; styleOpen = false; } }
  /** Opened from the keyboard, the row takes focus; the row comes later in the tab order. */
  async function toggleStyle(event: MouseEvent) {
    styleOpen = !styleOpen;
    if (styleOpen && !event.detail) { await tick(); document.querySelector<HTMLElement>('#style-row :is(button, select, input):enabled')?.focus(); }
  }
  function closeStyle() { styleOpen = false; stage.focus(); }
  function startCrop() {
    if (cropBlocked) { outputStatus = `Crop: ${cropBlocked}.`; return; }
    if (gesture || crop) return;
    finishText(); privacyMode = null; selected = null; styleOpen = false; cropHover = 'new'; crop = { rect: null };
  }
  function cancelCrop() { crop = null; outputStatus = 'Crop cancelled. Nothing changed.'; stage.focus(); }
  function changeStyle(next: typeof style) {
    if (gesture || busy) return;
    style = next;
    const item = items.find(item => item.id === selected);
    if (item) { apply(item.id, restyle(item.shape, style)); commit(); }
  }

  // ----- Text (M2-4) -----
  /** Place new text at `p`, or open the text already there. Labels attach to the shape under `p`. */
  function startText(p: Pt) {
    if (!core || busy || gesture) return;
    const tolerance = HIT / view.scale;
    const existing = topmostAt(items.filter(item => item.shape.kind === 'text'), p, tolerance);
    if (existing) { editText(existing); return; }
    let target: string | undefined;
    if (textStyle === 'label') {
      target = topmostAt(items.filter(item => item.shape.kind !== 'text'), p, tolerance) ?? undefined;
      if (!target) { outputStatus = 'Click a shape to attach a label to it.'; return; }
    }
    try {
      const shape = createText(p, style, textStyle, target);
      const added = core.add(shape);
      items = [...items, { ...added, shape, box: measure(shape) }];
      selected = added.id; editing = { id: added.id, created: true };
    } catch (cause) { report(cause); }
  }
  function editText(id: string) { if (!busy && !gesture) { selected = id; editing = { id, created: false }; } }
  /** End typing: empty text is removed, anything else is one undo step with its placement. */
  function finishText() {
    const current = editing;
    if (!current) return;
    editing = null;
    const item = items.find(item => item.id === current.id);
    if (item?.shape.kind === 'text' && !item.shape.text.trim()) { selected = item.id; removeSelected(); }
    commit();
    stage?.focus();
  }
  function typeText(text: string) {
    const item = items.find(item => item.id === editing?.id);
    if (item?.shape.kind !== 'text') return;
    // Text the core cannot lay out (for example a glyph outside the bundled font) is refused and reported.
    if (!apply(item.id, { ...item.shape, text }) && textField) textField.value = item.shape.text;
  }
  function textKey(event: KeyboardEvent) {
    // The text box keeps native editing; only finishing keys leave it.
    event.stopPropagation();
    if (event.key === 'Escape' || (event.key === 'Enter' && (event.metaKey || event.ctrlKey))) { event.preventDefault(); finishText(); }
  }
  const editingItem = $derived(editing ? items.find(item => item.id === editing!.id) : undefined);
  $effect(() => { if (editing && textField && document.activeElement !== textField) textField.focus(); });

  function newShape(chosen: Exclude<Tool, 'select'>, from: Pt, to: Pt): Shape {
    const shape = create(chosen, from, to, style);
    if (shape.kind === 'stamp') return { ...shape, stamp };
    if (shape.kind === 'step') return { ...shape, number: 1 + items.filter(item => item.shape.kind === 'step').length };
    return shape;
  }
  function addByKeyboard(from: Pt, to: Pt) {
    if (!core || !image || busy || gesture || tool === 'select') return;
    if (tool === 'text') { startText(to); return; }
    try {
      let shape = newShape(tool, from, to);
      if (shape.kind === 'freehand') shape = { ...shape, points: core.filterPoints(shape.points) };
      const added = core.add(shape); items = [...items, { ...added, shape }]; selected = added.id;
      commit(); outputStatus = `${tool} annotation added`; stage.focus();
    } catch (cause) { report(cause); }
  }
  function selectByKeyboard(id: string) { selected = id; outputStatus = `Selected ${items.findIndex(item => item.id === id) + 1}`; stage.focus(); }
  function resizeByKeyboard(width: number, height: number) {
    const item = items.find(item => item.id === selected);
    if (item && Number.isFinite(width) && Number.isFinite(height) && width > 0 && height > 0) { apply(item.id, resizeShape(item.shape, width, height)); commit(); stage.focus(); }
  }
  function toolbarKey(event: KeyboardEvent) {
    if (!['ArrowLeft', 'ArrowRight', 'Home', 'End'].includes(event.key)) return;
    // Buttons and menu names rove; the lists inside open menus keep normal keys.
    const buttons = [...(event.currentTarget as HTMLElement).querySelectorAll<HTMLElement>(':scope > button:not(:disabled), :scope > details > summary:not([aria-disabled="true"])')];
    const index = buttons.indexOf(event.target as HTMLElement);
    if (index < 0) return;
    event.preventDefault(); event.stopPropagation();
    const next = event.key === 'Home' ? 0 : event.key === 'End' ? buttons.length - 1 : (index + (event.key === 'ArrowRight' ? 1 : -1) + buttons.length) % buttons.length;
    buttons[next]?.focus();
    // Moving onto a menu does not open it; Enter or Space does.
    if (buttons[next] instanceof HTMLButtonElement) buttons[next].click();
  }
  function toImage(event: PointerEvent): Pt {
    const bounds = stage.getBoundingClientRect();
    return [(event.clientX - bounds.left - view.x) / view.scale, (event.clientY - bounds.top - view.y) / view.scale];
  }
  function handleAt(event: PointerEvent): Handle | null {
    const item = items.find(item => item.id === selected);
    if (!item) return null;
    const bounds = stage.getBoundingClientRect();
    const sx = event.clientX - bounds.left, sy = event.clientY - bounds.top;
    for (const { handle, at } of handles(item.shape, item.box)) {
      if (Math.abs(at[0] * view.scale + view.x - sx) <= HANDLE && Math.abs(at[1] * view.scale + view.y - sy) <= HANDLE) return handle;
    }
    return null;
  }

  function onKey(event: KeyboardEvent) {
    if (event.key === 'Shift') setShift(true);
    if (modal) {
      // A modal dialog owns the keyboard; Escape still cancels the unsaved-work prompt if focus slipped out of it.
      if (event.key === 'Escape' && prompt) { event.preventDefault(); prompt('cancel'); }
      return;
    }
    if (event.key === 'Escape' && event.target instanceof Element) {
      const details = event.target.closest<HTMLDetailsElement>('details[open]');
      if (details) { details.open = false; details.querySelector('summary')?.focus(); event.preventDefault(); return; }
    }
    if (event.key === 'Escape' && styleOpen) {
      const inside = event.target instanceof Element && event.target.closest('#style-row');
      styleOpen = false; if (inside) styleButton?.focus();
      event.preventDefault(); return;
    }
    if (event.key === 'Escape') {
      if (gesture?.kind === 'privacy') {
        const id = gesture.id; gesture = null;
        if (stage.hasPointerCapture(id)) stage.releasePointerCapture(id);
      }
      if (crop) {
        if (gesture?.kind === 'crop') { const id = gesture.id; gesture = null; if (stage.hasPointerCapture(id)) stage.releasePointerCapture(id); }
        if (!busy) cancelCrop();
        event.preventDefault(); return;
      }
      privacyMode = null; selected = null; event.preventDefault(); return;
    }
    if (editableTarget(event.target) || event.altKey) return;
    const key = event.key.toLowerCase();
    if (event.metaKey || event.ctrlKey) {
      if (['o', 'v', 'c', 's', 'z', 'y', '+', '=', '-', '0', '1'].includes(key)) event.preventDefault();
      if (key === 'z') travel(event.shiftKey ? 'redo' : 'undo');
      if (key === 'y' && !mac) travel('redo');
      if (key === 'o' && !event.repeat) openImage();
      if (key === 'v' && !event.repeat) pasteImage();
      if (key === 'c' && !event.repeat) copyImage();
      if (key === 's' && !event.repeat) void saveImage(event.shiftKey);
      if (key === '+' || key === '=') zoom(1.25);
      if (key === '-') zoom(0.8);
      if (key === '0') fit();
      if (key === '1') actual();
      return;
    }
    if (event.target instanceof Element && event.target.closest('button, summary, a')) return;
    if (!image || busy) return;
    if (image?.pdf) {
      if (event.key === 'PageDown') { event.preventDefault(); changePdfPage(image.pdf.page + 1); }
      if (event.key === 'PageUp') { event.preventDefault(); changePdfPage(image.pdf.page - 1); }
      if (event.key === 'PageUp' || event.key === 'PageDown' || key === 'p' || key === 'x') return;
    }
    if ((key === 'p' || key === 'x') && bridge.desktop) { event.preventDefault(); choosePrivacy(key === 'p' ? 'pixelate' : 'redact'); return; }
    if (key === 'c' && !event.shiftKey) { event.preventDefault(); startCrop(); return; }
    if (event.key === '[' || event.key === ']') {
      event.preventDefault(); const sizes = [2, 4, 6, 10, 16]; const index = sizes.indexOf(style.width);
      changeStyle({ ...style, width: sizes[Math.max(0, Math.min(4, index + (event.key === ']' ? 1 : -1)))] }); return;
    }
    if (event.key === ' ') { event.preventDefault(); spaceHeld = true; return; }
    if ((event.key === 'Delete' || event.key === 'Backspace') && selected) { event.preventDefault(); removeSelected(); commit(); return; }
    if (!event.shiftKey && TOOL_KEYS[key]) { event.preventDefault(); chooseTool(TOOL_KEYS[key]); return; }
    if (crop && event.key === 'Enter') {
      event.preventDefault();
      if (gesture || event.repeat) return;
      if (crop.rect) cropBar?.submit(); else outputStatus = 'Drag over the part you want to keep first.';
      return;
    }
    const delta: Record<string, [number, number]> = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };
    const d = delta[event.key];
    if (!d) return;
    event.preventDefault();
    if (crop?.rect) { if (!gesture) { const step = event.shiftKey ? 10 : 1; crop = { rect: moveCrop(crop.rect, d[0] * step, d[1] * step, image) }; } }
    else if (selected) { const step = event.shiftKey ? 10 : 1; nudge(d[0] * step, d[1] * step); }
    else { view = panBy(view, -d[0] * 32, -d[1] * 32); fitted = false; }
  }
  function onKeyUp(event: KeyboardEvent) {
    if (event.key === 'Shift') setShift(false);
    if (editableTarget(event.target)) return;
    if (event.key === ' ') spaceHeld = false;
    // Nudges held down or repeated end as one step when the arrow key is released.
    if (event.key.startsWith('Arrow')) commit();
  }
  function onWheel(event: WheelEvent) {
    if (!image) return;
    event.preventDefault();
    const delta = event.deltaMode === 1 ? 16 : event.deltaMode === 2 ? area.height : 1;
    if (event.ctrlKey || event.metaKey) {
      const bounds = stage.getBoundingClientRect();
      view = zoomAt(view, view.scale * Math.exp(-event.deltaY * delta * 0.01), { x: event.clientX - bounds.left, y: event.clientY - bounds.top });
    } else view = panBy(view, -event.deltaX * delta, -event.deltaY * delta);
    fitted = false;
  }
  function down(event: PointerEvent) {
    if (busy || !image || !core || !event.isPrimary || (event.button !== 0 && event.button !== 1)) return;
    styleOpen = false;
    // A click away from the text box only finishes typing.
    if (editing) { event.preventDefault(); finishText(); return; }
    stage.focus(); event.preventDefault(); stage.setPointerCapture(event.pointerId);
    const id = event.pointerId;
    if (event.button === 1 || spaceHeld) { gesture = { kind: 'pan', id, x: event.clientX, y: event.clientY }; return; }
    const p = toImage(event);
    if (privacyMode) { gesture = { kind: 'privacy', id, from: p, to: p, operation: privacyMode }; return; }
    if (crop) { gesture = { kind: 'crop', id, grab: cropGrabAt(crop.rect, p, HANDLE / view.scale), from: p, original: crop.rect }; return; }
    const handle = handleAt(event);
    // With Text, a click places or edits text; only a selected text's own wrap handle is dragged.
    if (tool === 'text' && event.button === 0 && !(handle && items.find(item => item.id === selected)?.shape.kind === 'text')) {
      if (stage.hasPointerCapture(id)) stage.releasePointerCapture(id);
      startText(p); return;
    }
    if (handle && selected) {
      gesture = { kind: 'resize', id, element: selected, handle, original: items.find(item => item.id === selected)!.shape };
      return;
    }
    if (tool === 'select') {
      const hit = topmostAt(items, p, HIT / view.scale);
      selected = hit;
      gesture = hit
        ? { kind: 'move', id, element: hit, from: p, original: items.find(item => item.id === hit)!.shape, labels: labelsOf(hit) }
        : { kind: 'pan', id, x: event.clientX, y: event.clientY };
      return;
    }
    try {
      const shape = newShape(tool, p, p);
      const added = core.add(shape);
      items = [...items, { id: added.id, shape, paths: added.paths }];
      selected = added.id;
      gesture = { kind: 'create', id, element: added.id, tool, from: p, sx: event.clientX, sy: event.clientY, moved: false };
    } catch (cause) { report(cause); }
  }
  function move(event: PointerEvent) {
    if (!gesture && crop) { cropHover = cropGrabAt(crop.rect, toImage(event), HANDLE / view.scale); return; }
    if (!gesture) { if (tool === 'select' && image) hovering = topmostAt(items, toImage(event), HIT / view.scale) !== null; return; }
    if (gesture.id !== event.pointerId) return;
    const g = gesture;
    if (g.kind === 'pan') {
      if (event.clientX !== g.x || event.clientY !== g.y) fitted = false;
      view = panBy(view, event.clientX - g.x, event.clientY - g.y);
      gesture = { ...g, x: event.clientX, y: event.clientY };
      return;
    }
    const p = toImage(event);
    if (g.kind === 'privacy') { gesture = { ...g, to: p }; return; }
    if (g.kind === 'crop') { if (image) crop = { rect: dragCrop(g.grab, g.original, g.from, p, image) }; return; }
    // The pointer event also corrects a Shift press or release the window did not see.
    shiftHeld = event.shiftKey;
    if (g.kind === 'create') {
      if (!g.moved && Math.hypot(event.clientX - g.sx, event.clientY - g.sy) < CLICK) return;
      const current = items.find(item => item.id === g.element)?.shape;
      if (current?.kind === 'freehand') {
        gesture = { ...g, moved: true };
        if (current.points.length < 8192) apply(g.element, { ...current, points: [...current.points, p] });
        return;
      }
      gesture = { ...g, moved: true, to: p };
    } else gesture = { ...g, to: p };
    follow(gesture, p);
  }
  /** Apply a drag to its element with the pointer at `p`, constrained while Shift is held. */
  function follow(g: Gesture, p: Pt) {
    if (g.kind === 'create') apply(g.element, newShape(g.tool, g.from, shiftHeld ? constrainCreate(g.tool, g.from, p) : p));
    else if (g.kind === 'move') {
      let dx = p[0] - g.from[0], dy = p[1] - g.from[1];
      if (shiftHeld) [dx, dy] = dominantAxis(dx, dy);
      apply(g.element, translate(g.original, dx, dy));
      for (const label of g.labels) apply(label.id, translate(label.original, dx, dy));
    }
    else if (g.kind === 'resize') apply(g.element, dragHandle(g.original, g.handle, shiftHeld ? constrainHandle(g.original, g.handle, p) : p));
  }
  /** Shift takes effect at once in the middle of a drag, without a pointer move. */
  function setShift(held: boolean) {
    if (shiftHeld === held) return;
    shiftHeld = held;
    if (gesture && gesture.kind !== 'pan' && gesture.kind !== 'privacy' && gesture.kind !== 'crop' && gesture.to) follow(gesture, gesture.to);
  }
  function up(event: PointerEvent) {
    if (gesture?.id !== event.pointerId) return;
    const g = gesture;
    gesture = null;
    if (stage.hasPointerCapture(event.pointerId)) stage.releasePointerCapture(event.pointerId);
    if (event.type === 'pointercancel' || event.type === 'lostpointercapture') {
      if (g.kind === 'create') removeSelected();
      else if (g.kind === 'crop') crop = { rect: g.original };
      else if (g.kind === 'move' || g.kind === 'resize') { apply(g.element, g.original); if (g.kind === 'move') for (const label of g.labels) apply(label.id, label.original); }
      return;
    }
    if (g.kind === 'privacy' && image) {
      const [left, top, width, height] = boxFrom(g.from, g.to);
      const x = Math.max(0, Math.floor(left)), y = Math.max(0, Math.floor(top));
      const right = Math.min(image.width, Math.ceil(left + width)), bottom = Math.min(image.height, Math.ceil(top + height));
      if (right > x && bottom > y && width * view.scale >= CLICK && height * view.scale >= CLICK) void privacyEdit([x, y, right - x, bottom - y], g.operation);
      return;
    }
    if (g.kind === 'crop') {
      // A click, or a slip of a pixel or two, keeps the area that was there.
      const rect = crop?.rect;
      if (g.grab === 'new' && rect && rect[2] * view.scale < CLICK && rect[3] * view.scale < CLICK) crop = { rect: g.original };
      return;
    }
    // A click without a drag draws nothing.
    if (g.kind === 'create' && !g.moved && g.tool !== 'stamp' && g.tool !== 'step') removeSelected();
    else if (g.kind === 'create' && core) {
      const item = items.find(item => item.id === g.element);
      if (item?.shape.kind === 'freehand') apply(item.id, { ...item.shape, points: core.filterPoints(item.shape.points) });
    }
    if (g.kind !== 'pan') commit();
  }

  function onDoubleClick(event: MouseEvent) {
    if (tool !== 'select' || !image || editing || crop) return;
    const bounds = stage.getBoundingClientRect();
    const p: Pt = [(event.clientX - bounds.left - view.x) / view.scale, (event.clientY - bounds.top - view.y) / view.scale];
    const hit = topmostAt(items.filter(item => item.shape.kind === 'text'), p, HIT / view.scale);
    if (hit) editText(hit);
  }

  onMount(() => {
    let unlisten: (() => void) | undefined;
    let unmenu: (() => void) | undefined;
    let mounted = true;
    const stops: (() => void)[] = [];
    if (bridge.desktop) {
      // Saved theme and tool defaults (M5-2); the defaults stand if they cannot be read.
      void Promise.resolve(capture.getSettings()).then(saved => {
        if (!mounted || !saved) return;
        const next = settings.preferencesOf(saved as settings.AppSettings);
        settings.applyTheme(next.theme); preferencesChanged(next);
      }).catch(() => {});
      void listen<string>('shell-menu', ({ payload }) => {
        if (modal) return; // the unsaved prompt or settings dialog owns input
        if (editableTarget(document.activeElement) && ['undo','redo','copy','paste'].includes(payload)) { document.execCommand(payload); return; }
        const actions: Record<string, () => void> = { open: openImage, paste: pasteImage, copy: copyImage, save: () => saveImage(), 'save-as': () => saveImage(true), export: () => saveImage(true,true), undo: () => travel('undo'), redo: () => travel('redo'), fit, actual, 'zoom-in': () => zoom(1.25), 'zoom-out': () => zoom(.8) };
        actions[payload]?.();
      }).then(stop => { if (mounted) unmenu = stop; else stop(); }).catch(report);
      void listen('shell-file-drop', () => { if (!modal) void replaceWith(bridge.droppedImage); }).then(stop => {
        if (mounted) unlisten = stop; else stop();
      }).catch(cause => { if (alive) error = String(cause); });
      // The capture's image is fetched from Rust once the overlays finish (M4-5).
      const subscribe = (name: string, handler: (payload: unknown) => void) => {
        void listen(name, event => handler(event.payload)).then(stop => {
          if (mounted) stops.push(stop); else stop();
        }).catch(cause => { if (alive) error = String(cause); });
      };
      void listen<background.BackgroundAction>('background-action', async ({payload:action}) => {
        if (action.kind === 'show') return;
        if (action.kind === 'error') { error=action.message; return; }
        if (action.kind === 'quit') {
          if (quitting) return; // the first request answers for both
          // Every request gets an answer: a logout or shutdown may be waiting for it.
          if (prompt) { await background.quitCancelled().catch(report); return; }
          quitting=true;
          let leaving=false;
          try {
            await capture.cancelCapture();
            while(busy && alive) await new Promise(resolve=>window.setTimeout(resolve,50));
            if (!alive) return;
            settingsOpen=false;
            if (await confirmReplace()) { await background.finishQuit(); leaving=true; }
          } catch (cause) { report(cause); }
          finally {
            quitting=false;
            if (!leaving) await background.quitCancelled().catch(report);
          }
          return;
        }
        if (action.kind === 'settings' && settingsOpen) return;
        if (busy || modal) { error='Finish the current action before starting another background request.'; return; }
        if (action.kind === 'settings') { settingsOpen=true; return; }
        if (action.kind === 'capture') {
          if (dirty) await background.showEditor().catch(report);
          await replaceWith(() => background.backgroundCapture(action.mode,action.delay), 'Capturing…');
        }
      }).then(stop => { if(mounted) {stops.push(stop);void background.backgroundReady().catch(report);}else stop(); }).catch(report);
      subscribe('capture-ready', () => { void load(capture.captureResult); });
      subscribe('capture-save-failed', message => { error = String(message); });
    }
    ratio = window.devicePixelRatio || 1;
    const observer = new ResizeObserver(entries => {
      const bounds = entries[0].contentRect;
      if (!bounds.width || !bounds.height) return;
      const next = { width: bounds.width, height: bounds.height };
      view = fitted && image ? fitViewport(image, next) : panBy(view, (next.width - area.width) / 2, (next.height - area.height) / 2);
      area = next; ratio = window.devicePixelRatio || 1;
    });
    observer.observe(stage);
    // Repaint the canvas when the system switches between light and dark.
    const scheme = window.matchMedia?.('(prefers-color-scheme: dark)');
    const onScheme = () => { theme++; };
    scheme?.addEventListener?.('change', onScheme);
    // Moving to a display with another scale factor changes the ratio without a resize.
    stops.push(settings.watchPixelRatio(() => { ratio = window.devicePixelRatio || 1; }));
    return () => { mounted = false; unlisten?.(); unmenu?.(); stops.forEach(stop => stop()); observer.disconnect(); scheme?.removeEventListener?.('change', onScheme); };
  });
  onDestroy(() => { alive = false; cancelShare(); });

  function paint(context: CanvasRenderingContext2D, path: WirePath) {
    if (typeof Path2D === 'undefined') return;
    let shape = paths2d.get(path);
    if (!shape) { shape = new Path2D(path.d); paths2d.set(path, shape); }
    if (path.fill) { context.fillStyle = path.fill; context.fill(shape, 'nonzero'); return; }
    context.strokeStyle = path.stroke ?? '#000'; context.lineWidth = path.width ?? 1;
    context.lineCap = path.round ? 'round' : 'butt'; context.lineJoin = path.round ? 'round' : 'miter'; context.miterLimit = 4;
    context.stroke(shape);
  }

  $effect(() => {
    const background = source, annotations = items;
    if (!background) { thumbnail = ''; return; }
    const timer = window.setTimeout(() => {
      const preview = window.document.createElement('canvas');
      const scale = Math.min(80 / background.width, 56 / background.height);
      preview.width = Math.max(1, Math.round(background.width * scale));
      preview.height = Math.max(1, Math.round(background.height * scale));
      const context = preview.getContext('2d');
      if (!context) return;
      context.scale(scale, scale); context.drawImage(background, 0, 0);
      for (const item of annotations) for (const path of item.paths) paint(context, path);
      thumbnail = preview.toDataURL('image/png');
    }, 120);
    return () => window.clearTimeout(timer);
  });

  $effect(() => {
    if (!canvas || !source) return;
    const width = Math.max(1, Math.round(area.width * ratio)), height = Math.max(1, Math.round(area.height * ratio));
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const context = canvas.getContext('2d');
    if (!context) return;
    context.setTransform(1, 0, 0, 1, 0, 0); context.clearRect(0, 0, canvas.width, canvas.height);
    context.setTransform(ratio * view.scale, 0, 0, ratio * view.scale, view.x * ratio, view.y * ratio);
    void theme;
    const styles = getComputedStyle(stage);
    const token = (name: string, fallback: string) => styles.getPropertyValue(name).trim() || fallback;
    const checker = token('--checker', '#e4e5e8');
    if (!tile || tileColor !== checker) {
      // Built once per theme rather than on every redraw.
      tile = document.createElement('canvas'); tile.width = 16; tile.height = 16; tileColor = checker;
      const tileContext = tile.getContext('2d');
      if (tileContext) {
        tileContext.fillStyle = '#fff'; tileContext.fillRect(0, 0, 16, 16);
        tileContext.fillStyle = checker; tileContext.fillRect(0, 0, 8, 8); tileContext.fillRect(8, 8, 8, 8);
      }
    }
    // Shadow under the image, then the image, then a hairline edge so dark images
    // stay distinct from a dark canvas. Shadow and edge are in screen pixels.
    context.shadowColor = token('--image-shadow', 'rgba(0,0,0,.22)');
    context.shadowBlur = 14 * ratio; context.shadowOffsetY = 2 * ratio;
    context.fillStyle = context.createPattern(tile, 'repeat') ?? '#fff';
    context.fillRect(0, 0, source.width, source.height);
    context.shadowColor = 'transparent'; context.shadowBlur = 0; context.shadowOffsetY = 0;
    context.imageSmoothingEnabled = view.scale < 1;
    context.drawImage(source, 0, 0);
    // Annotations, clipped to the image like the flat export.
    context.save();
    context.beginPath(); context.rect(0, 0, source.width, source.height); context.clip();
    for (const item of items) if (item.id !== editing?.id) for (const path of item.paths) paint(context, path);
    context.restore();
    context.setTransform(ratio, 0, 0, ratio, 0, 0);
    context.strokeStyle = token('--image-edge', 'rgba(0,0,0,.18)'); context.lineWidth = 1 / ratio;
    const half = 0.5 / ratio;
    context.strokeRect(view.x - half, view.y - half, source.width * view.scale + 2 * half, source.height * view.scale + 2 * half);
    // Selection handles in screen pixels, in the system accent colour.
    if (gesture?.kind === 'privacy') {
      const [x,y,w,h] = boxFrom(gesture.from,gesture.to);
      context.fillStyle = 'rgba(0,0,0,0.45)'; context.fillRect(x * view.scale + view.x,y * view.scale + view.y,w * view.scale,h * view.scale);
      context.strokeStyle = token('--accent', '#0a64d8'); context.lineWidth = 2; context.strokeRect(x * view.scale + view.x,y * view.scale + view.y,w * view.scale,h * view.scale);
    }
    const chosen = items.find(item => item.id === selected);
    if (chosen && gesture?.kind !== 'create' && !editing) {
      context.setTransform(ratio, 0, 0, ratio, 0, 0);
      context.lineWidth = 1.5; context.strokeStyle = token('--accent', '#0a64d8'); context.fillStyle = '#fff';
      for (const { at } of handles(chosen.shape, chosen.box)) {
        const x = at[0] * view.scale + view.x, y = at[1] * view.scale + view.y;
        context.fillRect(x - 4, y - 4, 8, 8); context.strokeRect(x - 4, y - 4, 8, 8);
      }
    }
  });
</script>

<svelte:window ondrop={onDrop} ondragover={(event) => event.preventDefault()} onkeydown={onKey} onkeyup={onKeyUp} onpaste={onPaste} onblur={() => { spaceHeld = false; setShift(false); }} onpointerup={cancelShare} onpointercancel={cancelShare} />
<main aria-busy={busy} class:mac={mac && bridge.desktop} class:pdf={!!image?.pdf}>
  <header use:titlebarMenus class="titlebar" data-tauri-drag-region>
    {#if bridge.desktop}<CaptureMenu {busy} capture={startCapture} timer={startTimer} settings={() => settingsOpen = true} />{/if}
    <!-- Left: Capture, then history. Open and Paste are in the File menu, the shortcuts and the empty state. -->
    <div class="history-actions">
      <button class="tool" aria-label="Undo" title={`Undo (${mod}Z)`} disabled={!canUndo || !!gesture} onclick={() => travel('undo')}>
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d="M9 14L4 9l5-5M4 9h10a6 6 0 010 12h-3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
      <button class="tool" aria-label="Redo" title={mac ? 'Redo (⇧⌘Z)' : 'Redo (Ctrl+Y)'} disabled={!canRedo || !!gesture} onclick={() => travel('redo')}>
        <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d="M15 14l5-5-5-5M20 9H10a6 6 0 000 12h3" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
      </button>
    </div>
    <!-- Right: tools, then colour and size, then more, then share. -->
    <div class="right-actions">
      <div class="tools" role="toolbar" tabindex="-1" aria-label="Tools" onkeydown={toolbarKey}>
        {#each TOOLS.filter(t => SINGLE_TOOLS.includes(t.tool)) as t (t.tool)}
          <button class="tool named" tabindex={drawing && tool === t.tool ? 0 : -1} aria-keyshortcuts={t.key} aria-label={t.label} aria-pressed={drawing && tool === t.tool} title={toolTitle(t)} disabled={!image || busy} onclick={() => chooseTool(t.tool)}>
            <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d={t.icon} fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
            <span class="tool-label">{t.label}</span>
          </button>
        {/each}
        {#each TOOL_MENUS as menu (menu.label)}
          <ToolMenu label={menu.label} disabled={!image || busy} pick={(id) => chooseTool(id as Tool)} clicked={() => stage.focus()}
            entries={TOOLS.filter(t => menu.tools.includes(t.tool)).map(t => ({ ...t, id: t.tool, title: toolTitle(t), active: drawing && tool === t.tool }))} />
        {/each}
        <ToolMenu label="Hide" disabled={!image || busy || !!image.pdf || !bridge.desktop} reason={!bridge.desktop ? 'only in the desktop app' : image?.pdf ? 'not available for PDFs yet' : undefined}
          pick={(id) => choosePrivacy(id as 'pixelate' | 'redact')} clicked={() => stage.focus()}
          entries={PRIVACY_TOOLS.map(p => ({ ...p, id: p.mode, title: `${p.label} (${p.key})`, active: privacyMode === p.mode }))} />
        <!-- Arrowing along the toolbar only enters the mode; a click or a second press moves to the picture. -->
        <button class="tool named" tabindex={crop ? 0 : -1} aria-keyshortcuts="C" aria-label="Crop" aria-pressed={!!crop} title={cropBlocked ? `Crop: ${cropBlocked}` : 'Crop (C)'} disabled={!!cropBlocked} onclick={(event) => { const again = !!crop; startCrop(); if (crop && (again || event.detail)) stage.focus(); }}>
          <svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d="M7 2v15h15M2 7h15v15" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg>
          <span class="tool-label">Crop</span>
        </button>
      </div>
      <label class="compact-tools">Tool <select value={crop ? 'crop' : privacyMode ?? tool} disabled={!image || busy} onchange={(event) => { const v = event.currentTarget.value; if (v === 'crop') startCrop(); else if (v === 'pixelate' || v === 'redact') { if (!image?.pdf) choosePrivacy(v); } else chooseTool(v as Tool); }}>{#each TOOLS as t (t.tool)}<option value={t.tool}>{t.label} ({t.key})</option>{/each}{#each PRIVACY_TOOLS as p (p.mode)}<option value={p.mode} disabled={!bridge.desktop || !!image?.pdf}>{p.label} ({p.key})</option>{/each}<option value="crop" disabled={!!cropBlocked}>Crop (C)</option></select></label>
      <button class="tool named style-button" bind:this={styleButton} aria-expanded={styleOpen} aria-controls={styleOpen ? 'style-row' : undefined} aria-label={stampColor ? `Style: colour fixed for stamps, size ${style.width} px` : `Style: colour ${style.color}, size ${style.width} px`} title="Style: colour and size" disabled={!image || busy || !!gesture} onclick={toggleStyle}>
        <span class="current"><span class="swatch" style:background={stampColor ?? style.color}></span><span class="size" style:height={`${Math.min(style.width, 10)}px`}></span></span>
        <span class="tool-label">Style</span>
      </button>
      <details class="more-actions">
        <summary aria-label="More: canvas, annotations and privacy" title="More">⋯</summary>
        <div class="more-panel">
          <CanvasControls image={image?.pdf ? null : image} pdf={!!image?.pdf} busy={busy || !!gesture} preview={previewCanvas} apply={transformCanvas} dialogChanged={(open) => canvasDialog = open} />
          <AnnotationControls {items} {selected} {tool} toolLabel={toolLabel(tool)} disabled={!image || busy || !!gesture} add={addByKeyboard} select={selectByKeyboard} resize={resizeByKeyboard} />
          <PrivacyControls {image} disabled={!!image?.pdf || busy || !!gesture || !bridge.desktop} apply={privacyEdit} />
        </div>
      </details>
      <CopyButton {copied} disabled={!image || busy} shortcut={`${mod}C`} copy={copyImage} />
      <details class="share-actions"><summary aria-label="Share" title="Share"><svg width="18" height="18" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 15V3M8 7l4-4 4 4M5 11v9h14v-9" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" /></svg></summary><div>
        {#if bridge.systemShareSupported}<button onclick={systemShare} disabled={!image || busy}>Share…</button>{/if}
        <button onclick={() => saveImage()} disabled={!image || busy || !!image.pdf} title={`Save (${mod}S)`}>Save image</button>
        <button onclick={() => saveImage(true)} disabled={!image || busy || !!image.pdf} title={`Save as (${mod}Shift+S)`}>Save as…</button>
        <button onclick={() => saveImage(true, true)} disabled={!image || busy}>Export flat…</button>
      </div></details>
    </div>
  </header>
  {#if privacyMode}<p class="privacy-notice">Drag over the area to {privacyMode}. <span>Esc to stop</span>{#if privacyMode === 'pixelate'}<strong>Not for secrets: pixelated text can sometimes be worked out.</strong> <button onclick={() => privacyMode = 'redact'}>Use Redact instead</button>{/if}</p>{/if}
  {#if crop && image}<CropBar bind:this={cropBar} rect={crop.rect} {image} {busy} preview={previewCanvas} apply={transformCanvas} cancel={cancelCrop} closed={() => stage.focus()} dialogChanged={(open) => canvasDialog = open} {report} />{/if}
  {#if olderCopies.length}<div class="safety-notice" role="status"><span>The picture from before this edit is still in {olderCopies.join(' and ')}. Delete {olderCopies.length === 1 ? 'that file' : 'those files'} if you don't want it kept.</span><button onclick={() => olderCopies = []} aria-label="Dismiss earlier copies notice">×</button></div>{/if}
  {#if coverNotice}<div class="safety-notice" role="status"><span>Marks only cover the picture: anyone who opens this file in ScribbleCap can move them. To hide something for good, use Redact. Copy and Export flat share a picture whose marks can't be moved.</span><button onclick={() => coverNotice = false} aria-label="Dismiss covering marks notice">×</button></div>{/if}
  {#if clipped.hidden || clipped.partial}<p class="privacy-notice" aria-live="polite">{clipped.hidden} hidden and {clipped.partial} partly clipped annotations remain editable and in saved files. Expand the canvas or Undo to reveal them.</p>{/if}
  {#if error}<div class="error" role="alert"><span>{error}</span><button onclick={() => error = ''} aria-label="Dismiss error">×</button></div>{/if}
  {#if image?.pdf}<p class="privacy-notice">PDF annotations are session-only. Export each page as an image. PDF Save and privacy tools are not available yet.</p>{/if}
  <div class="workspace">
    {#if styleOpen && image}
      <StyleControls {style} fixedColor={stampColor} disabled={busy || !!gesture} change={changeStyle} done={closeStyle}>
        {#snippet extra()}{#if tool === 'text'}<label class="text-style-choice">Text style <select bind:value={textStyle} onchange={closeStyle}><option value="plain">Plain</option><option value="bubble">Speech bubble</option><option value="label">Label on a shape</option></select></label>{/if}{#if tool === 'stamp'}<label class="stamp-choice">Stamp artwork <select bind:value={stamp} onchange={closeStyle}><option value="signal-check">Signal check</option><option value="signal-alert">Signal alert</option><option value="signal-spark">Signal spark</option></select></label>{/if}{/snippet}
      </StyleControls>
    {/if}
    {#if image?.pdf}<PdfPages info={image.pdf} busy={busy || !!gesture} select={changePdfPage} revision={pdfRevision} draw={drawPdfAnnotations} />{/if}
    <!-- svelte-ignore a11y_no_noninteractive_tabindex (The viewport is focusable for keyboard editing and panning; toolbar buttons provide zoom.) -->
    <div class="viewport" bind:this={stage} role="region" aria-label="Image viewport" aria-describedby="viewport-help annotation-help" tabindex="0" style:cursor={image ? cursor : undefined} onwheel={onWheel} onpointerdown={down} onpointermove={move} onpointerup={up} onpointercancel={up} onlostpointercapture={up} onpointerleave={() => hovering = false} ondblclick={onDoubleClick}>
      {#if image}<canvas bind:this={canvas} aria-label={`${image.name}, ${image.width} by ${image.height} pixels`}></canvas>
        {#if crop?.rect}<CropOverlay rect={crop.rect} {image} {view} {area} />{/if}
        {#if editingItem?.shape.kind === 'text'}
          {@const t = editingItem.shape}
          {@const box = editingItem.box ?? [t.origin[0], t.origin[1], t.fontSize, t.fontSize * 1.4]}
          <textarea bind:this={textField} class="text-entry" class:bubble={t.style === 'bubble'} class:wrapped={t.wrapWidth !== undefined} aria-label={t.style === 'label' ? 'Label text' : 'Annotation text'} placeholder="Type" spellcheck="true"
            style:left={`${t.origin[0] * view.scale + view.x}px`} style:top={`${t.origin[1] * view.scale + view.y}px`}
            style:font-size={`${t.fontSize * view.scale}px`} style:color={t.color}
            style:width={`${Math.max(box[2] * view.scale, t.fontSize * view.scale) + t.fontSize * view.scale}px`} style:height={`${Math.max(box[3], t.fontSize * 1.4) * view.scale}px`}
            value={t.text} oninput={(event) => typeText(event.currentTarget.value)} onkeydown={textKey} onkeyup={(event) => event.stopPropagation()} onblur={finishText} onpointerdown={(event) => event.stopPropagation()}></textarea>
        {/if}
      {:else}
        <StartScreen desktop={bridge.desktop} {busy} {mod} capture={() => startCapture('region')} open={openImage} paste={pasteImage} />
      {/if}
    </div>
    <span class="visually-hidden" aria-live="polite">{toolStatus}</span>
    {#if image && bridge.desktop && !crop}<button class="drag-out" disabled={busy} style:left={`${Math.max(8, Math.min(area.width - 120, view.x + image.width * view.scale - 112))}px`} style:top={`${Math.max(8, Math.min(area.height - 48, view.y + image.height * view.scale))}px`} onpointerdown={(event) => { if (event.button === 0) { event.preventDefault(); dragImage(); } }} onclick={(event) => { if (event.detail === 0) copyImage(); }} aria-label="Drag image out; Enter copies the image" title="Drag this image into another app; Enter copies"><img src={thumbnail} alt="" draggable="false" /><span>Drag out</span></button>{/if}
    <span class="visually-hidden" aria-live="polite">{items.length} annotations. {selected ? `Selected annotation ${items.findIndex(item => item.id === selected) + 1}` : 'No annotation selected'}.</span>
    {#if busy}<div class="loading" role="status">{working}</div>{/if}
  </div>
  <footer class="statusbar">
    <span class="file-info" title={image?.name}>{image ? image.name : 'No image open'}</span>
    {#if image}<span class="dimensions">{image.width.toLocaleString()} × {image.height.toLocaleString()} px</span>{/if}
    <span id="viewport-help" class="visually-hidden">{image?.pdf ? 'Draw annotations on this PDF page. Use Annotations for keyboard creation, selection and resizing. Hold Space to pan. Arrow keys move the selection. PageUp and PageDown change pages. PDF Save and privacy tools are unavailable.' : image ? 'Drag to draw. Privacy tools edit the background and keep session undo. Use Annotations for keyboard creation, selection and resizing; Privacy for numeric regions; Canvas for exact crops. Press C to crop. Hold Space to pan. Arrow keys move the selection.' : `${mod}O to open, ${mod}V to paste.`}</span>
    <!-- The desktop app has these in Settings, which the browser version lacks. -->
    {#if !bridge.desktop}<button onclick={() => void showNotices()}>Third-party notices</button>{/if}
    <span class="output-status" role="status" aria-live="polite" title={outputStatus || undefined}>{outputStatus}</span>
    <div class="zoom-actions" aria-label="Zoom controls">
      <button onclick={fit} disabled={!image} title={`Fit image (${mod}0)`}>Fit</button>
      <button class="square" onclick={() => zoom(0.8)} disabled={!image || view.scale <= MIN_ZOOM} aria-label="Zoom out">−</button>
      <button class="zoom-value" onclick={actual} disabled={!image} title={`Actual size (${mod}1)`}>{image ? zoomLabel : '100%'}</button>
      <button class="square" onclick={() => zoom(1.25)} disabled={!image || view.scale >= MAX_ZOOM} aria-label="Zoom in">＋</button>
    </div>
  </footer>
  <dialog bind:this={notices} aria-labelledby="notices-title">
    <h2 id="notices-title">Third-party notices</h2>
    {#if noticesText}
      <pre>{noticesText}</pre>
    {:else}
      <p>{noticesError ? `The full list could not be opened: ${noticesError}` : 'Loading…'}</p>
      <p>ScribbleCap is licensed under MIT OR Apache-2.0. Its Noto Sans font has its own licence:</p>
      <pre>{fontLicense}</pre>
    {/if}
    <form method="dialog"><button>Close notices</button></form>
  </dialog>
  {#if prompt}<UnsavedPrompt choose={prompt} pdf={!!image?.pdf} />{/if}
  {#if settingsOpen}<SettingsPanel close={() => settingsOpen = false} changed={preferencesChanged} notices={() => void showNotices()} />{/if}
  <input class="file-input" bind:this={fileInput} type="file" accept="image/png,image/jpeg,image/webp,image/tiff,image/bmp,image/gif" aria-label="Choose an image" onchange={() => { const file = fileInput.files?.[0]; if (file) void load(() => bridge.browserImage(file, file.name)); fileInput.value = ''; }} />
</main>

<style>
  dialog { max-width: min(42rem, 92vw); max-height: 85vh; color: var(--ink); background: var(--surface); border: 1px solid var(--line); border-radius: .6rem; }
  dialog pre { white-space: pre-wrap; font-size: 12px; }
  .compact-tools { display: none; }
  .right-actions { display: flex; align-items: center; gap: 6px; margin-left: auto; }
  .right-actions :global(.tool.named) { display: grid; justify-items: center; align-content: center; gap: 1px; width: auto; min-width: 48px; min-height: 38px; padding: 2px 4px; }
  .right-actions :global(.tool-label) { font-size: 11px; line-height: 1.2; }
  .style-button[aria-expanded='true'] { color: var(--accent); background: var(--surface); border-color: var(--line); }
  .current { display: flex; align-items: center; gap: 4px; height: 18px; }
  .current .swatch { width: 16px; height: 16px; border: 1px solid GrayText; border-radius: 50%; }
  .current .size { width: 12px; min-height: 2px; border-radius: 2px; background: currentColor; }
  /* Title-bar widths per breakpoint are worked out in docs/editor.md (Layout). */
  @media (max-width: 1250px) { .right-actions { gap: 4px; } .tools { gap: 2px; } }
  @media (max-width: 720px) { .tools { display: none; } .compact-tools { display: flex; gap: .3rem; align-items: center; } }
  .more-actions { position: relative; }
  .more-actions > summary { cursor: pointer; padding: .5rem; list-style: none; font-size: 18px; line-height: 1; }
  .more-panel { position: absolute; top: 100%; right: 0; z-index: 6; max-height: calc(100dvh - 4rem); overflow: auto; display: grid; gap: .2rem; min-width: 12rem; padding: .4rem; background: var(--surface); border: 1px solid var(--line); border-radius: .5rem; }
  /* The panels open in place inside More rather than as their own popovers. */
  .more-panel :global(details > :not(summary)) { position: static; width: auto; max-width: min(23rem, 90vw); box-shadow: none; }
  .share-actions { position: relative; }
  .share-actions summary { cursor: pointer; padding: .5rem; display: grid; place-items: center; list-style: none; }
  .share-actions summary::-webkit-details-marker { display: none; }
  @media (max-width: 1000px) {
    .history-actions .tool { width: 28px; }
    .right-actions :global(.tool.named) { min-width: 40px; padding-inline: 2px; }
    .right-actions :global(.tool-label svg) { display: none; }
    .more-actions > summary, .share-actions summary { padding-inline: .3rem; }
  }
  .share-actions > div { position: absolute; top: 100%; right: 0; z-index: 5; display: grid; gap: .4rem; min-width: 9rem; padding: .5rem; background: var(--surface); border: 1px solid var(--line); border-radius: .5rem; }
  .output-status { flex: 1; min-width: 0; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; text-align: right; color: var(--ink); }
  .drag-out { position: absolute; z-index: 3; display: flex; align-items: center; gap: .4rem; padding: .2rem .5rem; cursor: grab; box-shadow: 0 2px 10px #0003; }
  /* Typing happens in a native text box over the canvas; the core paints the result when typing ends. */
  .text-entry { position: absolute; z-index: 2; margin: 0; padding: 0; border: 1px dashed var(--accent); outline: none; resize: none; overflow: hidden; background: rgba(255,255,255,.85); font-family: 'Noto Sans', system-ui, sans-serif; line-height: 1.362; white-space: pre; }
  .text-entry.bubble { border-radius: .3em; }
  .text-entry.wrapped { white-space: pre-wrap; }
  .drag-out img { width: 40px; height: 28px; object-fit: contain; }
</style>
