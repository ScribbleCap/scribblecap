import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest';
import { cleanup, fireEvent, render, screen, waitFor, within, act } from '@testing-library/svelte';
import App from './App.svelte';
import { listen } from '@tauri-apps/api/event';
import * as bridge from './lib/bridge';
import * as capture from './lib/capture';
import type { LoadedImage } from './lib/image-packet';

import { transformImage } from './lib/canvas-transform';
vi.mock('./lib/canvas-transform', () => ({ transformImage: vi.fn() }));
import * as background from './lib/background';
vi.mock('./lib/background',()=>({backgroundStatus:vi.fn().mockResolvedValue({trayAvailable:true,hotkeyAvailable:true,hotkeyError:null,trayNote:null,platform:'macos'}),setBackgroundSettings:vi.fn(),backgroundReady:vi.fn().mockResolvedValue(undefined),quitCancelled:vi.fn().mockResolvedValue(undefined),showEditor:vi.fn().mockResolvedValue(undefined),finishQuit:vi.fn().mockResolvedValue(undefined),backgroundCapture:vi.fn()}));
vi.mock('@tauri-apps/api/event', () => ({ listen: vi.fn() }));
/** The core the app loaded last, to read a drawing that is still being dragged. */
const live = vi.hoisted(() => ({ core: null as import('./lib/core').Core | null }));
const platform = vi.hoisted(() => ({ desktop: true, systemShareSupported: true }));
vi.mock('./lib/bridge', () => ({ droppedImage: vi.fn(), pdfPage: vi.fn(), shareImage: vi.fn(), get systemShareSupported() { return platform.systemShareSupported; }, saveImage: vi.fn(), copyImage: vi.fn(), dragImage: vi.fn(), restorePrivacy: vi.fn(), olderCopies: vi.fn(), thirdPartyNotices: vi.fn(), privacyImage: vi.fn(), beginDrag: vi.fn(), cancelDrag: vi.fn(), get desktop() { return platform.desktop; }, openImage: vi.fn(), pasteImage: vi.fn(), browserImage: vi.fn() }));
vi.mock('./lib/capture', () => ({ cancelCapture: vi.fn().mockResolvedValue(undefined), captureState: vi.fn(), captureImage: vi.fn(), captureTimer: vi.fn(), captureResult: vi.fn(), getSettings: vi.fn(), setAutoSave: vi.fn(), chooseCaptureFolder: vi.fn() }));
// The real core WebAssembly module (built by `pnpm test`), loaded from disk; a fresh
// instance per test keeps documents independent.
vi.mock('./lib/core', async original => {
  const actual = await original<typeof import('./lib/core')>();
  const { readFileSync } = await import('node:fs');
  const bytes = readFileSync('src/generated/core.wasm');
  return { ...actual, loadCore: async () => live.core = await actual.createCore(bytes) };
});

function image(name = 'test.png'): LoadedImage { return { name, width: 2, height: 1, pixels: new Uint8ClampedArray([255, 0, 0, 255, 0, 0, 255, 255]) }; }
const transform = vi.fn();
// Each redraw sets the image transform, then a screen-space transform for the image edge.
const viewTransform = () => transform.mock.calls.at(-2);
let resize: ResizeObserverCallback | undefined;
beforeEach(() => {
  platform.desktop = true;
  vi.mocked(transformImage).mockReset();
  vi.mocked(background.backgroundCapture).mockReset().mockResolvedValue(null);
  vi.mocked(background.showEditor).mockClear();vi.mocked(background.finishQuit).mockReset().mockResolvedValue(undefined);vi.mocked(background.quitCancelled).mockClear();
  platform.systemShareSupported = true;
  vi.mocked(bridge.shareImage).mockReset().mockResolvedValue();
  vi.mocked(bridge.openImage).mockReset(); vi.mocked(bridge.pasteImage).mockReset(); transform.mockReset();
  vi.mocked(listen).mockReset().mockResolvedValue(vi.fn());
  vi.mocked(bridge.droppedImage).mockReset();
  vi.mocked(capture.captureState).mockReset().mockResolvedValue({ wayland: false, previous: true });
  vi.mocked(capture.captureImage).mockReset().mockResolvedValue(null);
  vi.mocked(capture.captureTimer).mockReset().mockResolvedValue(null);
  vi.mocked(capture.captureResult).mockReset();
  vi.mocked(capture.getSettings).mockReset().mockResolvedValue({ captureFolder: null, autoSave: false });
  vi.mocked(capture.chooseCaptureFolder).mockReset();
  vi.mocked(bridge.saveImage).mockReset();
  vi.mocked(bridge.olderCopies).mockReset().mockResolvedValue([]);
  vi.mocked(bridge.thirdPartyNotices).mockReset().mockResolvedValue('');
  vi.mocked(bridge.privacyImage).mockReset(); vi.mocked(bridge.restorePrivacy).mockReset();
  vi.mocked(bridge.copyImage).mockReset().mockResolvedValue();
  vi.mocked(bridge.dragImage).mockReset().mockResolvedValue();
  vi.mocked(bridge.beginDrag).mockReset().mockResolvedValue(27);
  vi.mocked(bridge.cancelDrag).mockReset().mockResolvedValue();
  vi.spyOn(HTMLCanvasElement.prototype, 'toDataURL').mockReturnValue('data:image/png;base64,AA==');
  resize = undefined;
  vi.stubGlobal('ResizeObserver', class { constructor(callback: ResizeObserverCallback) { resize = callback; } observe() {} disconnect() {} });
  vi.stubGlobal('ImageData', class { constructor(public data: Uint8ClampedArray, public width: number, public height: number) {} });
  vi.spyOn(HTMLCanvasElement.prototype, 'getContext').mockReturnValue({ scale: vi.fn(), putImageData: vi.fn(), setTransform: transform, clearRect: vi.fn(), fillRect: vi.fn(), drawImage: vi.fn(), createPattern: vi.fn(), strokeRect: vi.fn(), save: vi.fn(), restore: vi.fn(), beginPath: vi.fn(), rect: vi.fn(), clip: vi.fn(), fill: vi.fn(), stroke: vi.fn() } as unknown as CanvasRenderingContext2D);
});

afterEach(() => vi.useRealTimers());

const styleButton = () => screen.getByRole('button', { name: /^Style:/ });
const styleRow = () => screen.queryByRole('group', { name: 'Style' });
/** Pick from the colour and size row, opening it first if it is closed. */
async function pickStyle(name: string) {
  if (!styleRow()) await fireEvent.click(styleButton());
  await fireEvent.click(screen.getByRole('button', { name }));
}

describe('image shell', () => {
  it('starts with an accessible empty state and disabled zoom', () => {
    render(App);
    expect(screen.getByRole('heading', { name: 'Start with a screenshot' })).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Zoom in' }) as HTMLButtonElement).disabled).toBe(true);
  });
  it('captures a region from the start screen', async () => {
    vi.mocked(capture.captureImage).mockResolvedValue(image('Capture.png'));
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Capture a region' }));
    await waitFor(() => expect(screen.getByLabelText('Capture.png, 2 by 1 pixels')).toBeTruthy());
    expect(capture.captureImage).toHaveBeenCalledExactlyOnceWith('region');
  });
  it('opens an image, displays its name and dimensions, and zooms without reloading it', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    expect(screen.getByText('2 × 1 px')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Zoom in' }));
    expect(screen.getByRole('button', { name: '125%' })).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: '125%' }));
    expect(screen.getByRole('button', { name: '100%' })).toBeTruthy();
    expect(bridge.openImage).toHaveBeenCalledTimes(1);
  });
  it('preserves the current image on cancel and on error, and can dismiss the error', async () => {
    vi.mocked(bridge.openImage).mockResolvedValueOnce(image()).mockResolvedValueOnce(null).mockRejectedValueOnce(new Error('Unsupported image'));
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    // With an image open, Open lives in the File menu and on the shortcut.
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(bridge.openImage).toHaveBeenCalledTimes(2));
    await waitFor(() => expect(screen.queryByText('Loading image…')).toBeNull());
    expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Unsupported image'));
    expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Dismiss error' }));
    expect(screen.queryByRole('alert')).toBeNull();
  });
  it('pastes using the platform shortcut and supports keyboard zoom and pan', async () => {
    vi.mocked(bridge.pasteImage).mockResolvedValue(image('Clipboard image'));
    render(App);
    await fireEvent.keyDown(window, { key: 'v', metaKey: true });
    await waitFor(() => expect(screen.getByLabelText('Clipboard image, 2 by 1 pixels')).toBeTruthy());
    await fireEvent.keyDown(window, { key: '=', ctrlKey: true });
    expect(screen.getByRole('button', { name: '125%' })).toBeTruthy();
    const before = viewTransform();
    await fireEvent.keyDown(window, { key: 'ArrowRight' });
    expect(viewTransform()).not.toEqual(before);
    await fireEvent.keyDown(window, { key: '0', metaKey: true });
    expect(screen.getByRole('button', { name: '100%' })).toBeTruthy();
  });
  it('ignores duplicate input requests while native input is pending', async () => {
    let resolve!: (value: LoadedImage | null) => void;
    vi.mocked(bridge.openImage).mockReturnValue(new Promise(done => resolve = done));
    render(App);
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    expect(bridge.openImage).toHaveBeenCalledTimes(1);
    expect(screen.getByText('Loading image…')).toBeTruthy();
    resolve(null);
    await waitFor(() => expect(screen.queryByText('Loading image…')).toBeNull());
  });
  it('pans by dragging, releases pointer capture and handles wheel zoom', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    const viewport = screen.getByRole('region', { name: 'Image viewport' });
    await fireEvent.keyDown(window, { key: 'v' }); // select tool: dragging empty space pans
    const capture = vi.fn(), release = vi.fn();
    Object.assign(viewport, { setPointerCapture: capture, hasPointerCapture: () => true, releasePointerCapture: release });
    await fireEvent.pointerDown(viewport, { pointerId: 1, button: 0, isPrimary: true, clientX: 30, clientY: 40 });
    expect(capture).toHaveBeenCalledWith(1);
    const before = viewTransform();
    await fireEvent.pointerMove(viewport, { pointerId: 1, isPrimary: true, clientX: 90, clientY: 70 });
    expect(viewTransform()).not.toEqual(before);
    await fireEvent.pointerUp(viewport, { pointerId: 1 });
    expect(release).toHaveBeenCalledWith(1);
    expect(viewport.classList.contains('dragging')).toBe(false);
    await fireEvent.wheel(viewport, { deltaY: -10, ctrlKey: true, clientX: 100, clientY: 100 });
    expect(screen.getByRole('button', { name: '111%' })).toBeTruthy();
  });
  it('keeps a fitted image fitted when the viewport is resized', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue({ name: 'big.png', width: 2000, height: 1000, pixels: new Uint8ClampedArray(2000 * 1000 * 4) });
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('big.png, 2000 by 1000 pixels')).toBeTruthy());
    resize?.([{ contentRect: { width: 1040, height: 540 } } as ResizeObserverEntry], {} as ResizeObserver);
    await waitFor(() => expect(screen.getByRole('button', { name: '50%' })).toBeTruthy());
    resize?.([{ contentRect: { width: 540, height: 540 } } as ResizeObserverEntry], {} as ResizeObserver);
    await waitFor(() => expect(screen.getByRole('button', { name: '25%' })).toBeTruthy());
  });
  it('keeps zoom when the viewport is resized', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    await fireEvent.click(screen.getByRole('button', { name: 'Zoom in' }));
    const before = viewTransform();
    resize?.([{ contentRect: { width: 1000, height: 800 } } as ResizeObserverEntry], {} as ResizeObserver);
    await waitFor(() => expect(viewTransform()).not.toEqual(before));
    expect(screen.getByRole('button', { name: '125%' })).toBeTruthy();
  });
});

describe('annotation tools', () => {
  const big = (): LoadedImage => ({ name: 'shot.png', width: 400, height: 200, pixels: new Uint8ClampedArray(400 * 200 * 4) });
  async function openBig() {
    vi.mocked(bridge.openImage).mockResolvedValue(big());
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('shot.png, 400 by 200 pixels')).toBeTruthy());
    const viewport = screen.getByRole('region', { name: 'Image viewport' });
    Object.assign(viewport, { setPointerCapture: vi.fn(), hasPointerCapture: () => true, releasePointerCapture: vi.fn(), getBoundingClientRect: () => ({ left: 0, top: 0 }) });
    // jsdom area is 800×600 before any resize: a 400×200 image fits at 100%, offset (200, 200).
    return viewport;
  }
  const drag = async (target: HTMLElement, from: [number, number], to: [number, number]) => {
    await fireEvent.pointerDown(target, { pointerId: 1, button: 0, isPrimary: true, clientX: from[0], clientY: from[1] });
    await fireEvent.pointerMove(target, { pointerId: 1, isPrimary: true, clientX: to[0], clientY: to[1] });
    await fireEvent.pointerUp(target, { pointerId: 1 });
  };
  const pressed = () => screen.getAllByRole('button', { pressed: true }).filter(b => b.closest('[role=toolbar]')).map(b => b.getAttribute('aria-label'));
  it('routes a background capture through the unsaved-work prompt', async () => {
    const viewport=await openBig(); await drag(viewport,[220,220],[300,280]);
    const handler=vi.mocked(listen).mock.calls.find(call=>call[0]==='background-action')![1];
    const pending=handler({event:'background-action',id:0,payload:{kind:'capture',mode:'window',delay:7}});
    await waitFor(()=>expect(screen.getByRole('alertdialog')).toBeTruthy());
    expect(background.showEditor).toHaveBeenCalled();expect(background.backgroundCapture).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole('button',{name:'Cancel'}));await pending;
    expect(background.backgroundCapture).not.toHaveBeenCalled();
  });
  it('projects a privacy drag preview at non-unit zoom after panning', async () => {
    const viewport = await openBig();
    await fireEvent.click(screen.getByRole('button',{name:'Zoom in'}));
    await fireEvent.keyDown(window,{key:' '}); await drag(viewport,[210,210],[260,240]); await fireEvent.keyUp(window,{key:' '});
    const context = vi.mocked(HTMLCanvasElement.prototype.getContext).mock.results[0].value as CanvasRenderingContext2D;
    vi.mocked(context.fillRect).mockClear(); vi.mocked(context.strokeRect).mockClear();
    await fireEvent.keyDown(window,{key:'x'});
    await fireEvent.pointerDown(viewport,{pointerId:2,button:0,isPrimary:true,clientX:280,clientY:260});
    await fireEvent.pointerMove(viewport,{pointerId:2,isPrimary:true,clientX:380,clientY:310});
    expect(vi.mocked(context.fillRect)).toHaveBeenLastCalledWith(280,260,100,50);
    expect(vi.mocked(context.strokeRect)).toHaveBeenLastCalledWith(280,260,100,50);
    expect(context.lineWidth).toBe(2);
    await fireEvent.keyDown(screen.getByRole('button',{name:'Redact'}),{key:'Escape'});
    await fireEvent.pointerUp(viewport,{pointerId:2});
    expect(bridge.privacyImage).not.toHaveBeenCalled();
    expect(screen.queryByText(/Esc to stop/)).toBeNull();
  });
  it('expires status after four seconds and restarts the timer for a new message', async () => {
    await openBig(); vi.useFakeTimers();
    await fireEvent.keyDown(window,{key:'c'}); await fireEvent.keyDown(window,{key:'Enter'});
    expect(screen.getByRole('status').textContent).toContain('Drag over the part');
    await act(() => vi.advanceTimersByTimeAsync(3000));
    await fireEvent.keyDown(window,{key:'Escape'});
    await act(() => vi.advanceTimersByTimeAsync(1000));
    expect(screen.getByRole('status').textContent).toContain('Crop cancelled');
    await act(() => vi.advanceTimersByTimeAsync(3000));
    expect(screen.getByRole('status').textContent).toBe('');
  });

  it('shows messages in the status bar and only announces tool changes', async () => {
    await openBig();
    expect(screen.getByRole('status').closest('footer')).toBeTruthy();
    await fireEvent.keyDown(window,{key:'m'});
    expect(screen.getByRole('status').textContent).toBe('');
    expect(screen.getByText('Marker tool selected').matches('.visually-hidden[aria-live=polite]')).toBe(true);
  });

  it('starts with the arrow tool and switches tools by key and button', async () => {
    await openBig();
    expect(pressed()).toEqual(['Arrow']);
    await fireEvent.keyDown(window, { key: 'r' });
    expect(pressed()).toEqual(['Rectangle']);
    await fireEvent.click(screen.getByRole('button', { name: 'Ellipse' }));
    expect(pressed()).toEqual(['Ellipse']);
    await fireEvent.keyDown(window, { key: 'u' });
    expect(pressed()).toEqual(['Rounded rectangle']);
  });
  it('draws a shape by dragging, ignores a plain click, and paints core paths', async () => {
    const viewport = await openBig();
    const fill = vi.fn();
    vi.stubGlobal('Path2D', class { constructor(public d: string) {} });
    (HTMLCanvasElement.prototype.getContext as unknown as { mockReturnValue(v: unknown): void }).mockReturnValue({ scale: vi.fn(), putImageData: vi.fn(), setTransform: transform, clearRect: vi.fn(), fillRect: vi.fn(), drawImage: vi.fn(), createPattern: vi.fn(), strokeRect: vi.fn(), save: vi.fn(), restore: vi.fn(), beginPath: vi.fn(), rect: vi.fn(), clip: vi.fn(), fill, stroke: vi.fn() });
    await fireEvent.pointerDown(viewport, { pointerId: 1, button: 0, isPrimary: true, clientX: 250, clientY: 250 });
    await fireEvent.pointerUp(viewport, { pointerId: 1 });
    expect(fill).not.toHaveBeenCalled();
    await drag(viewport, [250, 250], [400, 330]);
    await waitFor(() => expect(fill).toHaveBeenCalled());
    const painted = fill.mock.calls.at(-1)![0] as { d: string };
    expect(painted.d).toMatch(/^M /);
  });
  it('draws multi-point marker and translucent highlighter strokes as one undo step', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 'h' });
    await fireEvent.pointerDown(viewport, { pointerId: 1, button: 0, isPrimary: true, clientX: 220, clientY: 220 });
    await fireEvent.pointerMove(viewport, { pointerId: 1, isPrimary: true, clientX: 260, clientY: 240 });
    await fireEvent.pointerMove(viewport, { pointerId: 1, isPrimary: true, clientX: 300, clientY: 220 });
    await fireEvent.pointerUp(viewport, { pointerId: 1 });
    await fireEvent.click(screen.getByRole('button', { name: 'Copy image' }));
    const doc = JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]);
    expect(doc.elements[0]).toMatchObject({ kind: 'freehand', tool: 'highlighter', color: '#E5194A66', width: 24 });
    expect(doc.elements[0].points.length).toBeGreaterThan(2);
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(screen.getByText('Annotations (0)')).toBeTruthy();
  });
  it('applies selected styles and supports keyboard-only creation, selection and resize', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 'r' });
    await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' }));
    await pickStyle('Blue');
    await pickStyle('Size 10 px');
    await fireEvent.click(screen.getByRole('button', { name: 'Resize annotation' }));
    await fireEvent.click(screen.getByRole('button', { name: '1. rectangle' }));
    expect(document.activeElement).toBe(viewport);
    await fireEvent.keyDown(viewport, { key: 'ArrowRight' });
    await fireEvent.keyUp(viewport, { key: 'ArrowRight' });
    await fireEvent.click(screen.getByRole('button', { name: 'Copy image' }));
    const doc = JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]);
    expect(doc.elements[0]).toMatchObject({ stroke: '#007AFFFF', width: 10, rect: { x: 1, y: 0, width: 100, height: 60 } });
    await fireEvent.keyDown(viewport, { key: 'Delete' });
    expect(screen.getByText('Annotations (0)')).toBeTruthy();
  });
  it('places original stamps and renumbers steps after deletion and undo', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 's' });
    await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' }));
    await fireEvent.keyDown(window, { key: 'n' });
    await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' }));
    await fireEvent.click(screen.getByRole('button', { name: '2. step 1' }));
    await fireEvent.keyDown(viewport, { key: 'Delete' });
    expect(screen.getByRole('button', { name: '2. step 1' })).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(screen.getByRole('button', { name: '3. step 2' })).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Copy image' }));
    const doc = JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]);
    expect(doc.elements[0].stamp).toBe('signal-check');
  });
  it('locks colour for stamps, shows their own colour and restores the chosen one', async () => {
    await openBig();
    const preset = () => screen.getByRole('button', { name: 'Blue' }) as HTMLButtonElement;
    const shown = () => document.querySelector<HTMLElement>('.style-button .swatch')!.style.background;
    const reason = 'Stamps have fixed colours.';
    await pickStyle('Blue');
    expect(shown()).toBe('rgb(0, 122, 255)');
    await fireEvent.keyDown(window, { key: 's' });
    expect(preset().matches(':disabled')).toBe(true);
    expect(screen.getByLabelText('Custom colour').matches(':disabled')).toBe(true);
    expect(screen.getByRole('group', { name: 'Colour' }).getAttribute('aria-describedby')).toBe(screen.getByText(reason).id);
    expect(screen.getByRole('button', { name: 'Style: colour fixed for stamps, size 6 px' })).toBeTruthy();
    // The toolbar shows the colour the core really paints for each artwork.
    for (const artwork of ['signal-check', 'signal-alert', 'signal-spark']) {
      await fireEvent.change(screen.getByLabelText('Stamp artwork'), { target: { value: artwork } });
      const beforePlacing = shown();
      await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' }));
      await fireEvent.keyDown(window, { key: 'v' });
      expect(shown()).toBe(beforePlacing);
      await fireEvent.click(styleButton());
      expect(preset().matches(':disabled')).toBe(true);
      await fireEvent.keyDown(window, { key: 's' });
    }
    await pickStyle('Size 10 px');
    await fireEvent.keyDown(window, { key: 'r' });
    expect(preset().matches(':disabled')).toBe(false);
    expect(screen.queryByText(reason)).toBeNull();
    expect(shown()).toBe('rgb(0, 122, 255)');
    await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Copy image' }));
    const doc = JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]);
    expect(doc.elements[2]).toMatchObject({ kind: 'stamp', stamp: 'signal-spark', diameter: 80 });
    expect(doc.elements[3]).toMatchObject({ kind: 'rectangle', stroke: '#007AFFFF', width: 10 });
  });
  const textDoc = async () => {
    await fireEvent.click(screen.getByRole('button', { name: 'Copy image' }));
    return JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]);
  };
  const click = async (target: HTMLElement, at: [number, number]) => {
    await fireEvent.pointerDown(target, { pointerId: 1, button: 0, isPrimary: true, clientX: at[0], clientY: at[1] });
    await fireEvent.pointerUp(target, { pointerId: 1 });
  };
  it('types multi-line plain text as one undo step and removes empty text', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 't' });
    expect(pressed()).toEqual(['Text']);
    await click(viewport, [220, 230]);
    const field = await screen.findByRole('textbox', { name: 'Annotation text' });
    await fireEvent.input(field, { target: { value: 'Look\nhere' } });
    // Tool keys and Delete are ordinary typing inside the text box.
    await fireEvent.keyDown(field, { key: 'r' });
    await fireEvent.keyDown(field, { key: 'Backspace' });
    expect(pressed()).toEqual(['Text']);
    expect(screen.getByText('Annotations (1)')).toBeTruthy();
    await fireEvent.keyDown(field, { key: 'Escape' });
    expect(screen.queryByRole('textbox', { name: 'Annotation text' })).toBeNull();
    const doc = await textDoc();
    expect(doc.elements[0]).toMatchObject({ kind: 'text', text: 'Look\nhere', origin: [20, 30], color: '#E5194AFF', fontSize: 24 });
    expect(doc.elements[0].style).toBeUndefined();
    // An empty text box leaves nothing behind and adds no undo step.
    await click(viewport, [400, 350]);
    await fireEvent.keyDown(await screen.findByRole('textbox', { name: 'Annotation text' }), { key: 'Escape' });
    expect(screen.getByText('Annotations (1)')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(screen.getByText('Annotations (0)')).toBeTruthy();
  });
  it('edits existing text by clicking it with Text or double-clicking it with Select', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 't' });
    await click(viewport, [220, 230]);
    await fireEvent.input(await screen.findByRole('textbox', { name: 'Annotation text' }), { target: { value: 'One' } });
    await click(viewport, [500, 350]); // a click elsewhere only finishes typing
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.getByText('Annotations (1)')).toBeTruthy();
    await click(viewport, [225, 240]);
    const field = await screen.findByRole('textbox', { name: 'Annotation text' });
    expect((field as HTMLTextAreaElement).value).toBe('One');
    await fireEvent.input(field, { target: { value: 'Two' } });
    await fireEvent.keyDown(field, { key: 'Enter', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'v' });
    await fireEvent.dblClick(viewport, { clientX: 225, clientY: 240 });
    await fireEvent.input(await screen.findByRole('textbox', { name: 'Annotation text' }), { target: { value: 'Three' } });
    await fireEvent.blur(screen.getByRole('textbox', { name: 'Annotation text' }));
    expect((await textDoc()).elements.map((e: { text: string }) => e.text)).toEqual(['Three']);
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect((await textDoc()).elements[0].text).toBe('Two');
  });
  it('places speech bubbles and labels that move and delete with their shape', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 't' });
    await fireEvent.change(screen.getByRole('combobox', { name: 'Text style' }), { target: { value: 'bubble' } });
    await click(viewport, [220, 300]);
    await fireEvent.input(await screen.findByRole('textbox', { name: 'Annotation text' }), { target: { value: 'Hi' } });
    await fireEvent.keyDown(screen.getByRole('textbox'), { key: 'Escape' });
    // A label needs a shape under the pointer.
    await fireEvent.click(styleButton());
    await fireEvent.change(screen.getByRole('combobox', { name: 'Text style' }), { target: { value: 'label' } });
    await click(viewport, [500, 250]);
    expect(screen.queryByRole('textbox')).toBeNull();
    expect(screen.getByText('Click a shape to attach a label to it.')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'r' });
    await drag(viewport, [400, 220], [480, 280]);
    await fireEvent.keyDown(window, { key: 't' });
    await click(viewport, [400, 250]);
    await fireEvent.input(await screen.findByRole('textbox', { name: 'Label text' }), { target: { value: 'Box' } });
    await fireEvent.keyDown(screen.getByRole('textbox'), { key: 'Escape' });
    let doc = await textDoc();
    expect(doc.elements.map((e: { kind: string; style?: string }) => e.style ?? e.kind)).toEqual(['bubble', 'rectangle', 'label']);
    expect(doc.elements[2]).toMatchObject({ attachedTo: doc.elements[1].id, origin: [200, 50] });
    // Moving the rectangle carries its label; deleting it removes the label too.
    await fireEvent.keyDown(window, { key: 'v' });
    await drag(viewport, [400, 230], [410, 250]);
    doc = await textDoc();
    expect(doc.elements[1].rect).toMatchObject({ x: 210, y: 40 });
    expect(doc.elements[2].origin).toEqual([210, 70]);
    await fireEvent.keyDown(viewport, { key: 'Delete' });
    expect((await textDoc()).elements.map((e: { kind: string }) => e.kind)).toEqual(['text']);
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect((await textDoc()).elements).toHaveLength(3);
  });
  it('keeps annotations editable across background privacy edits, undo and redo', async () => {
    const viewport = await openBig();
    await drag(viewport,[220,220],[300,280]);
    const large = { name: 'test.png', width: 400, height: 200, pixels: new Uint8ClampedArray(400*200*4) };
    vi.mocked(bridge.privacyImage).mockResolvedValue({ ...large, privacyRevision: 1 });
    vi.mocked(bridge.restorePrivacy).mockImplementation(async revision => ({ ...large, privacyRevision: revision }));
    await fireEvent.click(screen.getByRole('button', { name: 'Apply privacy edit' }));
    await waitFor(() => expect(bridge.privacyImage).toHaveBeenCalled());
    await waitFor(() => expect(screen.getByText('Annotations (1)')).toBeTruthy());
    await waitFor(() => expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false));
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
    await waitFor(() => expect(bridge.restorePrivacy).toHaveBeenCalledWith(0));
    await waitFor(() => expect(screen.getByText(/Earlier picture restored/)).toBeTruthy());
    expect(screen.getByText('Annotations (1)')).toBeTruthy();
    await waitFor(() => expect((screen.getByRole('button', { name: 'Redo' }) as HTMLButtonElement).disabled).toBe(false));
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true,shiftKey:true});
    await waitFor(() => expect(bridge.restorePrivacy).toHaveBeenCalledWith(1));
    await waitFor(() => expect(screen.queryByText(/Earlier picture restored/)).toBeNull());
    await fireEvent.click(screen.getByRole('button', { name: '1. arrow' }));
    await fireEvent.keyDown(viewport,{key:'ArrowRight'}); await fireEvent.keyUp(viewport,{key:'ArrowRight'});
    await fireEvent.click(screen.getByRole('button', { name: 'Copy image' }));
    expect(JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]).elements).toHaveLength(1);
  });
  it('a privacy edit is unsaved work; undoing it back to the saved state is clean (M4-5 integration)', async () => {
    await openBig();
    const large = { name: 'test.png', width: 400, height: 200, pixels: new Uint8ClampedArray(400*200*4) };
    vi.mocked(bridge.privacyImage).mockResolvedValue({ ...large, privacyRevision: 1 });
    vi.mocked(bridge.restorePrivacy).mockImplementation(async revision => ({ ...large, privacyRevision: revision }));
    await fireEvent.click(screen.getByRole('button', { name: 'Apply privacy edit' }));
    await waitFor(() => expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false));
    await fireEvent.click(screen.getByRole('button', { name: 'Capture' }));
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(bridge.restorePrivacy).toHaveBeenCalledWith(0));
    await waitFor(() => expect((screen.getByRole('button', { name: 'Redo' }) as HTMLButtonElement).disabled).toBe(false));
    await fireEvent.click(screen.getByRole('button', { name: 'Capture' }));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledWith('region'));
    // Redo brings the privacy edit back: unsaved again.
    await fireEvent.click(screen.getByRole('button', { name: 'Redo' }));
    await waitFor(() => expect(bridge.restorePrivacy).toHaveBeenCalledWith(1));
    await fireEvent.click(screen.getByRole('button', { name: 'Capture' }));
    expect(screen.getByRole('alertdialog')).toBeTruthy();
  });
  it('names files that still hold the picture from before a redaction, until undone or replaced', async () => {
    await openBig();
    const large = { name: 'test.png', width: 400, height: 200, pixels: new Uint8ClampedArray(400*200*4) };
    vi.mocked(bridge.privacyImage).mockResolvedValue({ ...large, privacyRevision: 1 });
    vi.mocked(bridge.restorePrivacy).mockImplementation(async revision => ({ ...large, privacyRevision: revision }));
    vi.mocked(bridge.olderCopies).mockResolvedValue(['/shots/capture.png']);
    const notice = /still in \/shots\/capture\.png/;
    await fireEvent.click(screen.getByRole('button', { name: 'Apply privacy edit' }));
    await screen.findByText(notice);
    await waitFor(() => expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false));
    vi.mocked(bridge.olderCopies).mockResolvedValue([]);
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(screen.queryByText(notice)).toBeNull());
    await waitFor(() => expect((screen.getByRole('button', { name: 'Redo' }) as HTMLButtonElement).disabled).toBe(false));
    vi.mocked(bridge.olderCopies).mockResolvedValue(['/shots/capture.png']);
    await fireEvent.click(screen.getByRole('button', { name: 'Redo' }));
    await screen.findByText(notice);
    vi.mocked(bridge.olderCopies).mockResolvedValue([]);
    vi.mocked(bridge.saveImage).mockResolvedValue('capture.png');
    await waitFor(() => expect((screen.getByRole('button', { name: 'Save image' }) as HTMLButtonElement).disabled).toBe(false));
    await fireEvent.click(screen.getByRole('button', { name: 'Save image' }));
    await waitFor(() => expect(screen.queryByText(notice)).toBeNull());
  });
  it('keeps naming those files when only the second of two redactions is undone', async () => {
    await openBig();
    const large = { name: 'test.png', width: 400, height: 200, pixels: new Uint8ClampedArray(400*200*4) };
    vi.mocked(bridge.privacyImage).mockResolvedValueOnce({ ...large, privacyRevision: 1 }).mockResolvedValueOnce({ ...large, privacyRevision: 2 });
    vi.mocked(bridge.restorePrivacy).mockImplementation(async revision => ({ ...large, privacyRevision: revision }));
    vi.mocked(bridge.olderCopies).mockResolvedValue(['/shots/capture.png']);
    const idle = () => waitFor(() => expect(document.querySelector('main')?.getAttribute('aria-busy')).toBe('false'));
    for (const edits of [1, 2]) {
      await fireEvent.click(screen.getByRole('button', { name: 'Apply privacy edit' }));
      await waitFor(() => expect(bridge.privacyImage).toHaveBeenCalledTimes(edits));
      await idle();
    }
    await fireEvent.click(screen.getByRole('button', { name: 'Undo' }));
    await waitFor(() => expect(bridge.restorePrivacy).toHaveBeenCalledWith(1));
    await idle();
    expect(screen.getByText(/still in \/shots\/capture\.png/)).toBeTruthy();
  });
  it('warns once per picture that a covering mark can be moved in a saved file, not for an arrow', async () => {
    await openBig();
    vi.mocked(bridge.saveImage).mockResolvedValue('test.png');
    const save = async () => { await waitFor(() => expect((screen.getByRole('button', { name: 'Save image' }) as HTMLButtonElement).disabled).toBe(false)); await fireEvent.click(screen.getByRole('button', { name: 'Save image' })); };
    const add = async (tool: string) => { await fireEvent.click(screen.getByRole('button', { name: tool })); await fireEvent.click(screen.getByRole('button', { name: 'Add annotation' })); };
    await add('Arrow'); await save();
    await screen.findByText('Saved test.png');
    expect(screen.queryByText(/Marks only cover/)).toBeNull();
    await add('Step counter'); await save();
    await screen.findByText(/Marks only cover/);
    await fireEvent.click(screen.getByRole('button', { name: 'Dismiss covering marks notice' }));
    await save();
    await waitFor(() => expect(bridge.saveImage).toHaveBeenCalledTimes(3));
    expect(screen.queryByText(/Marks only cover/)).toBeNull();
  });
  it('says Pixelate is not for secrets where it is used and switches to Redact', async () => {
    await openBig();
    await fireEvent.keyDown(window, { key: 'p' });
    expect(screen.getByText(/Not for secrets/)).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Use Redact instead' }));
    expect(pressed()).toEqual(['Redact']);
    expect(screen.queryByText(/Not for secrets/)).toBeNull();
  });
  it('privacy shortcuts are inert while the capture settings dialog is open (M4-5 integration)', async () => {
    await openBig();
    await fireEvent.click(screen.getByRole('button', { name: 'Capture options' }));
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Settings…' }));
    await fireEvent.keyDown(window, { key: 'p' });
    await fireEvent.keyDown(window, { key: 'x' });
    expect(screen.queryByText(/drag a region to replace background pixels/)).toBeNull();
    expect(screen.getByRole('button', { name: 'Pixelate' }).getAttribute('aria-pressed')).toBe('false');
  });
  it('lays out the title bar: tools including privacy on the right, panels under More', async () => {
    await openBig();
    const header = document.querySelector('header.titlebar')!;
    expect(header.querySelector('button')?.textContent).toContain('Capture');
    expect(screen.queryByRole('button', { name: 'Open image' })).toBeNull();
    const toolbar = screen.getByRole('toolbar', { name: 'Tools' });
    await fireEvent.keyDown(window, { key: 'x' });
    expect(pressed()).toEqual(['Redact']);
    await fireEvent.click(within(toolbar).getByRole('button', { name: 'Pixelate' }));
    expect(pressed()).toEqual(['Pixelate']);
    await fireEvent.click(within(toolbar).getByRole('button', { name: 'Arrow' }));
    expect(pressed()).toEqual(['Arrow']);
    const more = header.querySelector('.more-actions')!;
    for (const name of ['Canvas', 'Privacy']) expect(within(more as HTMLElement).getByText(name)).toBeTruthy();
    expect(within(more as HTMLElement).getByText(/^Annotations/)).toBeTruthy();
    expect(header.querySelector('.style-button[aria-label^="Style: colour #"]')).toBeTruthy();
  });
  it('opens the style row with a drawing tool and hides it after a pick', async () => {
    const viewport = await openBig();
    expect(styleRow()).toBeNull();
    await fireEvent.click(screen.getByRole('button', { name: 'Arrow' }));
    expect(styleRow()).toBeTruthy();
    expect(styleButton().getAttribute('aria-expanded')).toBe('true');
    await fireEvent.click(screen.getByRole('button', { name: 'Green' }));
    expect(styleRow()).toBeNull();
    expect(document.activeElement).toBe(viewport);
    expect(styleButton().getAttribute('aria-label')).toBe('Style: colour #34c759, size 6 px');
    // The Style button brings it back and closes it again.
    await fireEvent.click(styleButton());
    expect(screen.getByRole('button', { name: 'Green' }).getAttribute('aria-pressed')).toBe('true');
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Pink' }));
    await fireEvent.click(styleButton());
    expect(styleRow()).toBeNull();
    await fireEvent.click(styleButton());
    await fireEvent.click(screen.getByRole('button', { name: 'Size 16 px' }));
    expect(styleRow()).toBeNull();
    // Escape closes it first and returns to the button.
    await fireEvent.click(styleButton());
    await fireEvent.keyDown(document.activeElement!, { key: 'Escape' });
    expect(styleRow()).toBeNull();
    expect(document.activeElement).toBe(styleButton());
  });
  it('hides the style row when drawing starts and for tools without a style', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 'r' });
    expect(styleRow()).toBeTruthy();
    await drag(viewport, [220, 220], [320, 280]);
    expect(styleRow()).toBeNull();
    for (const key of ['v', 'x', 'p', 'c']) {
      await fireEvent.keyDown(window, { key: 'm' });
      expect(styleRow()).toBeTruthy();
      await fireEvent.keyDown(window, { key });
      expect(styleRow()).toBeNull();
    }
  });
  it('keeps title-bar menus usable from the keyboard', async () => {
    await openBig();
    const header = document.querySelector('header.titlebar')!;
    const text = screen.getByRole('button', { name: 'Text' });
    text.focus();
    await fireEvent.keyDown(text, { key: 'ArrowRight' });
    // Arrowing onto a menu name neither opens it nor changes the tool.
    const shapes = screen.getByLabelText('Shapes');
    expect(document.activeElement).toBe(shapes);
    expect(shapes.closest('details')!.open).toBe(false);
    expect(pressed()).toEqual(['Arrow']);
    const line = within(shapes.closest('details')!).getByRole('button', { name: 'Line' });
    await fireEvent.click(line);
    expect(pressed()).toEqual(['Line']);
    expect(document.activeElement).toBe(screen.getByLabelText('Shapes: Line'));
    // After a mouse click the picture has focus, so tool keys keep working.
    await fireEvent.click(within(shapes.closest('details')!).getByRole('button', { name: 'Ellipse' }), { detail: 1 });
    expect(document.activeElement).toBe(screen.getByRole('region', { name: 'Image viewport' }));
    const more = header.querySelector<HTMLDetailsElement>('.more-actions')!; more.open = true;
    const canvas = within(more).getByText('Canvas'); canvas.focus();
    await fireEvent.keyDown(canvas, { key: 'Escape' });
    expect(more.open).toBe(false);
    const select = screen.getByLabelText('Tool') as HTMLSelectElement;
    await fireEvent.change(select, { target: { value: 'redact' } });
    expect(pressed()).toEqual(['Redact']);
    expect(select.value).toBe('redact');
    await fireEvent.change(select, { target: { value: 'arrow' } });
    expect(pressed()).toEqual(['Arrow']);
  });
  it('navigates tools with the keyboard and preserves native text-field keys', async () => {
    await openBig();
    const arrow = screen.getByRole('button', { name: 'Arrow' });
    arrow.focus();
    await fireEvent.keyDown(arrow, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Text' }));
    const input = screen.getByLabelText('Start X');
    await fireEvent.keyDown(input, { key: 'h' });
    expect(pressed()).toEqual(['Text']);
    await fireEvent.keyDown(window, { key: 'Escape' });
    const details = input.closest('details')!; details.open = true;
    await fireEvent.keyDown(input, { key: 'Escape' });
    expect(details.open).toBe(false);
    expect(document.activeElement).toBe(details.querySelector('summary'));
  });
  it('discards cancelled strokes without an undo step', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 'm' });
    await fireEvent.pointerDown(viewport, { pointerId: 1, button: 0, isPrimary: true, clientX: 220, clientY: 220 });
    await fireEvent.pointerMove(viewport, { pointerId: 1, isPrimary: true, clientX: 260, clientY: 240 });
    await fireEvent.pointerCancel(viewport, { pointerId: 1 });
    expect(screen.getByText('Annotations (0)')).toBeTruthy();
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(true);
  });
  it('selects, moves and deletes a shape', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 'l' });
    await drag(viewport, [220, 220], [320, 220]);
    await fireEvent.keyDown(window, { key: 'Escape' });
    await fireEvent.keyDown(window, { key: 'v' });
    // Hovering the line in select mode shows the move cursor.
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 270, clientY: 221 });
    expect(viewport.style.cursor).toBe('move');
    await drag(viewport, [270, 221], [270, 261]);
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 270, clientY: 221 });
    expect(viewport.style.cursor).toBe('default');
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 270, clientY: 261 });
    expect(viewport.style.cursor).toBe('move');
    await fireEvent.pointerDown(viewport, { pointerId: 3, button: 0, isPrimary: true, clientX: 270, clientY: 261 });
    await fireEvent.pointerUp(viewport, { pointerId: 3 });
    await fireEvent.keyDown(window, { key: 'Delete' });
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 270, clientY: 261 });
    expect(viewport.style.cursor).toBe('default');
  });
  it('resizes the selected shape by its handle and nudges it with arrow keys', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: 'r' });
    await drag(viewport, [220, 220], [300, 300]);
    // Drag the bottom-right handle further out, then check the outline moved there.
    await drag(viewport, [300, 300], [360, 340]);
    await fireEvent.keyDown(window, { key: 'v' });
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 360, clientY: 320 });
    expect(viewport.style.cursor).toBe('move');
    await fireEvent.pointerDown(viewport, { pointerId: 3, button: 0, isPrimary: true, clientX: 360, clientY: 320 });
    await fireEvent.pointerUp(viewport, { pointerId: 3 });
    await fireEvent.keyDown(window, { key: 'ArrowRight', shiftKey: true });
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 370, clientY: 320 });
    expect(viewport.style.cursor).toBe('move');
    await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: 220, clientY: 260 });
    expect(viewport.style.cursor).toBe('default');
  });
  describe('holding Shift while dragging', () => {
    const at = (x: number, y: number, shiftKey = false) => ({ pointerId: 1, button: 0, isPrimary: true, clientX: x, clientY: y, shiftKey });
    const press = () => fireEvent.keyDown(window, { key: 'Shift', shiftKey: true });
    const release = () => fireEvent.keyUp(window, { key: 'Shift' });
    const shiftDrag = async (target: HTMLElement, from: [number, number], to: [number, number]) => {
      await press();
      await fireEvent.pointerDown(target, at(...from, true));
      await fireEvent.pointerMove(target, at(...to, true));
      await fireEvent.pointerUp(target, at(...to, true));
      await release();
    };
    // Not through Copy: the app does not copy in the middle of a drag.
    const textDoc = async () => JSON.parse(live.core!.document());
    const last = async () => (await textDoc()).elements.at(-1);
    const undoDisabled = () => (screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled;

    it('draws straight lines and arrows, squares and circles', async () => {
      const viewport = await openBig();
      for (const key of ['l', 'a']) {
        await fireEvent.keyDown(window, { key });
        await shiftDrag(viewport, [220, 220], [320, 230]);
        expect(await last()).toMatchObject({ start: [20, 20], end: [120, 20] });
        await fireEvent.keyDown(window, { key: 'Escape' });
      }
      for (const key of ['r', 'u', 'o']) {
        await fireEvent.keyDown(window, { key });
        await shiftDrag(viewport, [400, 300], [340, 280]);
        expect((await last()).rect).toMatchObject({ x: 140, y: 40, width: 60, height: 60 });
        await fireEvent.keyDown(window, { key: 'Escape' });
      }
    });
    it('applies a press or release in the middle of a drag at once, as one undo step', async () => {
      const viewport = await openBig();
      await fireEvent.keyDown(window, { key: 'l' });
      await fireEvent.pointerDown(viewport, at(220, 220));
      // Before the drag starts, Shift draws nothing.
      await press(); await release();
      await fireEvent.pointerMove(viewport, at(320, 230));
      expect(await last()).toMatchObject({ end: [120, 30] });
      await press();
      expect(await last()).toMatchObject({ end: [120, 20] });
      await release();
      expect(await last()).toMatchObject({ end: [120, 30] });
      await press();
      await fireEvent.pointerUp(viewport, at(320, 230, true));
      await release();
      expect(await last()).toMatchObject({ end: [120, 20] });
      await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
      expect((await textDoc()).elements).toEqual([]);
      expect(undoDisabled()).toBe(true);
    });
    it('resizes an endpoint at 45° and a corner in proportion, toggling mid-drag', async () => {
      const viewport = await openBig();
      await fireEvent.keyDown(window, { key: 'l' });
      await drag(viewport, [220, 220], [320, 250]);
      await shiftDrag(viewport, [320, 250], [225, 320]);
      expect(await last()).toMatchObject({ start: [20, 20], end: [20, 120] });
      await fireEvent.keyDown(window, { key: 'Escape' });
      await fireEvent.keyDown(window, { key: 'r' });
      await drag(viewport, [400, 220], [480, 260]);
      await fireEvent.pointerDown(viewport, at(480, 260));
      await fireEvent.pointerMove(viewport, at(560, 260));
      expect((await last()).rect).toMatchObject({ x: 200, y: 20, width: 160, height: 40 });
      await press();
      const { x, y, width, height } = (await last()).rect;
      expect([x, y]).toEqual([200, 20]);
      expect(width).toBeCloseTo(144); expect(height).toBeCloseTo(72);
      await release();
      expect((await last()).rect).toMatchObject({ width: 160, height: 40 });
      await fireEvent.pointerUp(viewport, at(560, 260));
    });
    it('moves along one axis and takes attached labels along', async () => {
      const viewport = await openBig();
      await fireEvent.keyDown(window, { key: 'r' });
      await drag(viewport, [400, 220], [480, 280]);
      await fireEvent.keyDown(window, { key: 't' });
      await fireEvent.change(screen.getByRole('combobox', { name: 'Text style' }), { target: { value: 'label' } });
      await click(viewport, [400, 250]);
      await fireEvent.input(await screen.findByRole('textbox', { name: 'Label text' }), { target: { value: 'Box' } });
      await fireEvent.keyDown(screen.getByRole('textbox'), { key: 'Escape' });
      await fireEvent.keyDown(window, { key: 'v' });
      await fireEvent.pointerDown(viewport, at(400, 230));
      await fireEvent.pointerMove(viewport, at(410, 250));
      await press();
      let [box, label] = (await textDoc()).elements;
      expect(box.rect).toMatchObject({ x: 200, y: 40 }); expect(label.origin).toEqual([200, 70]);
      await release();
      [box, label] = (await textDoc()).elements;
      expect(box.rect).toMatchObject({ x: 210, y: 40 }); expect(label.origin).toEqual([210, 70]);
      await fireEvent.pointerMove(viewport, at(430, 250, true));
      await fireEvent.pointerUp(viewport, at(430, 250, true));
      [box, label] = (await textDoc()).elements;
      expect(box.rect).toMatchObject({ x: 230, y: 20 }); expect(label.origin).toEqual([230, 50]);
    });
    it('does not stay stuck after blur, cancel or lost capture', async () => {
      const viewport = await openBig();
      await fireEvent.keyDown(window, { key: 'l' });
      await fireEvent.pointerDown(viewport, at(220, 220));
      await fireEvent.pointerMove(viewport, at(320, 230));
      await press();
      await fireEvent.blur(window);
      expect(await last()).toMatchObject({ end: [120, 30] });
      await fireEvent.pointerUp(viewport, at(320, 230));
      for (const end of [fireEvent.pointerCancel, fireEvent.lostPointerCapture]) {
        await fireEvent.keyDown(window, { key: 'Escape' });
        const before = (await textDoc()).elements;
        await fireEvent.pointerDown(viewport, at(220, 280));
        await fireEvent.pointerMove(viewport, at(320, 290));
        await press();
        await end(viewport, { pointerId: 1 });
        await release();
        expect((await textDoc()).elements).toEqual(before);
        // If a release is never seen, the next pointer move says Shift is up.
        await press();
        await drag(viewport, [220, 280], [320, 290]);
        expect(await last()).toMatchObject({ start: [20, 80], end: [120, 90] });
        await release();
      }
    });
    it('adds no marker points and leaves tool letters alone', async () => {
      const viewport = await openBig();
      await fireEvent.keyDown(window, { key: 'm' });
      await fireEvent.pointerDown(viewport, at(220, 220));
      await fireEvent.pointerMove(viewport, at(260, 235));
      const before = (await last()).points;
      await press(); await release();
      expect((await last()).points).toEqual(before);
      await fireEvent.pointerUp(viewport, at(260, 235));
      await fireEvent.keyDown(window, { key: 'L', shiftKey: true });
      expect(screen.getByRole('button', { name: 'Marker' }).getAttribute('aria-pressed')).toBe('true');
    });
    it('names the constraint in the tooltips', async () => {
      await openBig();
      expect(screen.getAllByRole('button', { name: 'Line' })[0].title).toBe('Line (L), hold Shift for 45° angles');
      expect(screen.getByRole('button', { name: 'Marker' }).title).toBe('Marker (M)');
    });
  });
  it('undoes and redoes drawing, moving, deleting and nudging', async () => {
    const viewport = await openBig();
    const undo = screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement;
    const redo = screen.getByRole('button', { name: 'Redo' }) as HTMLButtonElement;
    const hoverCursor = async (x: number, y: number) => {
      await fireEvent.pointerMove(viewport, { pointerId: 2, isPrimary: true, clientX: x, clientY: y });
      return viewport.style.cursor;
    };
    expect(undo.disabled && redo.disabled).toBe(true);
    await fireEvent.keyDown(window, { key: 'l' });
    // A click draws nothing, so there is nothing to undo.
    await fireEvent.pointerDown(viewport, { pointerId: 1, button: 0, isPrimary: true, clientX: 250, clientY: 250 });
    await fireEvent.pointerUp(viewport, { pointerId: 1 });
    expect(undo.disabled).toBe(true);
    await drag(viewport, [220, 220], [320, 220]);
    expect(undo.disabled).toBe(false);
    await fireEvent.keyDown(window, { key: 'v' });
    await drag(viewport, [270, 220], [270, 260]);
    expect(await hoverCursor(270, 260)).toBe('move');

    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    expect(await hoverCursor(270, 260)).toBe('default');
    expect(await hoverCursor(270, 220)).toBe('move');
    expect(redo.disabled).toBe(false);
    await fireEvent.click(undo);
    expect(await hoverCursor(270, 220)).toBe('default');
    expect(undo.disabled).toBe(true);

    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true, shiftKey: true });
    expect(await hoverCursor(270, 220)).toBe('move');
    await fireEvent.keyDown(window, { key: 'y', ctrlKey: true });
    expect(await hoverCursor(270, 260)).toBe('move');
    expect(redo.disabled).toBe(true);

    // Held arrow keys are one step, ended by releasing the key.
    await fireEvent.pointerDown(viewport, { pointerId: 3, button: 0, isPrimary: true, clientX: 270, clientY: 260 });
    await fireEvent.pointerUp(viewport, { pointerId: 3 });
    await fireEvent.keyDown(window, { key: 'ArrowDown', shiftKey: true });
    await fireEvent.keyDown(window, { key: 'ArrowDown', shiftKey: true, repeat: true });
    await fireEvent.keyUp(window, { key: 'ArrowDown' });
    expect(await hoverCursor(270, 280)).toBe('move');
    await fireEvent.click(undo);
    expect(await hoverCursor(270, 260)).toBe('move');

    // Delete is undoable; a new edit clears redo.
    await fireEvent.pointerDown(viewport, { pointerId: 4, button: 0, isPrimary: true, clientX: 270, clientY: 260 });
    await fireEvent.pointerUp(viewport, { pointerId: 4 });
    await fireEvent.keyDown(window, { key: 'Delete' });
    expect(await hoverCursor(270, 260)).toBe('default');
    await fireEvent.click(undo);
    expect(await hoverCursor(270, 260)).toBe('move');
    expect(redo.disabled).toBe(false);
    await fireEvent.keyDown(window, { key: 'l' });
    await drag(viewport, [220, 300], [320, 300]);
    expect(redo.disabled).toBe(true);
  });
  it('starts a new history for each opened image', async () => {
    const viewport = await openBig();
    await drag(viewport, [220, 220], [320, 260]);
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false);
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await fireEvent.click(screen.getByRole('button', { name: 'Discard' })); // unsaved annotations: M4-5 prompt
    await waitFor(() => expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(true));
  });
  it('pans with Space held instead of drawing', async () => {
    const viewport = await openBig();
    await fireEvent.keyDown(window, { key: ' ' });
    expect(viewport.style.cursor).toBe('grab');
    const before = viewTransform();
    await drag(viewport, [250, 250], [300, 280]);
    expect(viewTransform()).not.toEqual(before);
    await fireEvent.keyUp(window, { key: ' ' });
    expect(viewport.style.cursor).toBe('crosshair');
  });
});

describe('Crop tool (M5-14)', () => {
  const shot = (extra: Partial<LoadedImage> = {}): LoadedImage => ({ name: 'shot.png', width: 400, height: 200, pixels: new Uint8ClampedArray(400 * 200 * 4), ...extra });
  async function openShot(extra: Partial<LoadedImage> = {}) {
    vi.mocked(bridge.openImage).mockResolvedValue(shot(extra));
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('shot.png, 400 by 200 pixels')).toBeTruthy());
    const viewport = screen.getByRole('region', { name: 'Image viewport' });
    Object.assign(viewport, { setPointerCapture: vi.fn(), hasPointerCapture: () => true, releasePointerCapture: vi.fn(), getBoundingClientRect: () => ({ left: 0, top: 0 }) });
    return viewport; // 100% at offset (200, 200) in the 800×600 test area
  }
  const drag = async (target: HTMLElement, from: [number, number], to: [number, number]) => {
    await fireEvent.pointerDown(target, { pointerId: 1, button: 0, isPrimary: true, clientX: from[0], clientY: from[1] });
    await fireEvent.pointerMove(target, { pointerId: 1, isPrimary: true, clientX: to[0], clientY: to[1] });
    await fireEvent.pointerUp(target, { pointerId: 1 });
  };
  const tool = () => within(screen.getByRole('toolbar', { name: 'Tools' })).getByRole('button', { name: 'Crop' }) as HTMLButtonElement;
  const bar = () => screen.queryByRole('group', { name: 'Crop picture' });
  const area = () => screen.queryByText(/^Crop area/)?.textContent;
  const cropped = (width: number, height: number) => vi.mocked(transformImage).mockResolvedValue(shot({ width, height, pixels: new Uint8ClampedArray(width * height * 4), privacyRevision: 1 }));

  it('drags, adjusts, moves and nudges an area, then crops with Enter; Undo restores', async () => {
    const viewport = await openShot();
    await fireEvent.keyDown(window, { key: 'c' });
    expect(tool().getAttribute('aria-pressed')).toBe('true');
    expect((within(bar()!).getByRole('button', { name: 'Crop' }) as HTMLButtonElement).disabled).toBe(true);
    await fireEvent.keyDown(window, { key: 'Enter' });
    expect(transformImage).not.toHaveBeenCalled();
    await drag(viewport, [220, 220], [320, 280]);
    expect(area()).toBe('Crop area 100 by 60 pixels, 20 from the left, 20 from the top');
    expect(screen.getByText('100 × 60')).toBeTruthy();
    await drag(viewport, [320, 280], [340, 290]); // bottom-right handle
    expect(area()).toContain('120 by 70 pixels, 20');
    await drag(viewport, [270, 240], [0, 0]); // inside: moves, stopping at the corner
    expect(area()).toBe('Crop area 120 by 70 pixels, 0 from the left, 0 from the top');
    await fireEvent.keyDown(window, { key: 'ArrowRight', shiftKey: true });
    await fireEvent.keyDown(window, { key: 'ArrowDown' });
    expect(area()).toContain('10 from the left, 1 from the top');
    await drag(viewport, [500, 350], [500, 350]); // a plain click keeps the area
    expect(area()).toContain('120 by 70');
    cropped(120, 70);
    await fireEvent.keyDown(window, { key: 'Enter' });
    await waitFor(() => expect(screen.getByText('120 × 70 px')).toBeTruthy());
    expect(transformImage).toHaveBeenCalledWith(expect.anything(), { operation: 'crop', outputWidth: 120, outputHeight: 70, x: 10, y: 1, deleteHidden: false }, expect.any(String));
    expect(bar()).toBeNull();
    vi.mocked(bridge.restorePrivacy).mockResolvedValue(shot({ privacyRevision: 0 }));
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(screen.getByText('400 × 200 px')).toBeTruthy());
  });
  it('crops with the button and draws no annotation while cropping', async () => {
    const viewport = await openShot();
    await fireEvent.click(tool(), { detail: 1 });
    expect(document.activeElement).toBe(viewport);
    await drag(viewport, [100, 100], [900, 260]); // clamped to the image
    expect(area()).toContain('400 by 60 pixels');
    expect(screen.getByText(/^0 annotations/)).toBeTruthy();
    cropped(400, 60);
    await fireEvent.click(within(bar()!).getByRole('button', { name: 'Crop' }));
    await waitFor(() => expect(screen.getByText('400 × 60 px')).toBeTruthy());
  });
  it('leaves without changes on Escape, Cancel or another tool', async () => {
    const viewport = await openShot();
    const leave = [
      () => fireEvent.keyDown(window, { key: 'Escape' }),
      () => fireEvent.click(within(bar()!).getByRole('button', { name: 'Cancel' })),
      () => fireEvent.keyDown(window, { key: 'r' }),
      () => fireEvent.keyDown(window, { key: 'x' }),
    ];
    for (const action of leave) {
      await fireEvent.keyDown(window, { key: 'c' });
      await drag(viewport, [220, 220], [320, 280]);
      await action();
      expect(bar()).toBeNull();
      expect(screen.queryByText('100 × 60')).toBeNull();
    }
    expect(tool().getAttribute('aria-pressed')).toBe('false');
    expect(transformImage).not.toHaveBeenCalled();
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(true);
  });
  it('asks before clipping annotations, and Escape returns to the same area', async () => {
    const viewport = await openShot();
    await drag(viewport, [220, 220], [300, 280]); // an arrow
    await fireEvent.keyDown(window, { key: 'c' });
    await drag(viewport, [260, 220], [500, 350]);
    await fireEvent.keyDown(window, { key: 'Enter' });
    let dialog = screen.getByRole('alertdialog');
    expect(dialog.textContent).toContain('1 partly clipped');
    expect(dialog.textContent).toContain('Crop is not redaction');
    await fireEvent.keyDown(dialog, { key: 'Escape' });
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(area()).toContain('240 by 130');
    expect(transformImage).not.toHaveBeenCalled();
    await fireEvent.keyDown(window, { key: 'Enter' });
    dialog = screen.getByRole('alertdialog');
    cropped(240, 130);
    await fireEvent.click(within(dialog).getByRole('button', { name: 'Crop' }));
    await waitFor(() => expect(screen.getByText('240 × 130 px')).toBeTruthy());
    await fireEvent.keyDown(window, { key: 'r' }); // the keyboard is back with the editor
    expect(screen.getByRole('button', { name: 'Rectangle' }).getAttribute('aria-pressed')).toBe('true');
  });
  it('rotates from the crop bar in one click and keeps the same area', async () => {
    const viewport = await openShot();
    await fireEvent.keyDown(window, { key: 'c' });
    await drag(viewport, [220, 220], [320, 280]);
    vi.mocked(transformImage).mockResolvedValue(shot({ width: 200, height: 400, privacyRevision: 1 }));
    await fireEvent.click(within(bar()!).getByRole('button', { name: 'Rotate right' }));
    await waitFor(() => expect(screen.getByText('200 × 400 px')).toBeTruthy());
    expect(transformImage).toHaveBeenCalledWith(expect.anything(), expect.objectContaining({ operation: 'clockwise' }), expect.any(String));
    expect(area()).toBe('Crop area 60 by 100 pixels, 120 from the left, 20 from the top');
  });
  it('says why it is unavailable for PDFs and imported editable files', async () => {
    const pdf = { token: 1, name: 'shot.png', page: 0, pages: [{ width: 400, height: 200 }] };
    await openShot({ pdf });
    expect(tool().disabled).toBe(true);
    expect(tool().title).toBe('Crop: Not available for PDFs yet');
    await fireEvent.keyDown(window, { key: 'c' });
    expect(bar()).toBeNull();
    expect(screen.getByText('Crop: Not available for PDFs yet.')).toBeTruthy();
    vi.mocked(bridge.openImage).mockResolvedValue({ ...image(), editable: true });
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(tool().title).toContain('imported editable files'));
    expect(tool().disabled).toBe(true);
  });
  it('keeps copy on the platform shortcut and passes through the toolbar without taking focus', async () => {
    await openShot();
    await fireEvent.keyDown(window, { key: 'c', metaKey: true });
    await waitFor(() => expect(bridge.copyImage).toHaveBeenCalledOnce());
    expect(bar()).toBeNull();
    const hide = screen.getByLabelText('Hide');
    hide.focus();
    await fireEvent.keyDown(hide, { key: 'ArrowRight' });
    expect(document.activeElement).toBe(tool());
    expect(bar()).toBeTruthy();
    await fireEvent.keyDown(tool(), { key: 'ArrowRight' });
    expect(bar()).toBeNull();
  });
});

describe('native file drops', () => {
  it('consumes native drops without accepting a frontend path and removes its listener', async () => {
    const stop = vi.fn();
    vi.mocked(listen).mockResolvedValue(stop);
    vi.mocked(bridge.droppedImage).mockResolvedValue(image('dropped.png'));
    const mounted = render(App);
    await waitFor(() => expect(listen).toHaveBeenCalledWith('shell-file-drop', expect.any(Function)));
    const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'shell-file-drop')![1];
    handler({ event: 'shell-file-drop', id: 0, payload: null });
    await waitFor(() => expect(screen.getByLabelText('dropped.png, 2 by 1 pixels')).toBeTruthy());
    expect(bridge.droppedImage).toHaveBeenCalledWith();
    mounted.unmount();
    expect(stop).toHaveBeenCalledTimes(9); // the app's five and the start screen's four
  });
  it('keeps the current image when a native drop is rejected', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    vi.mocked(bridge.droppedImage).mockRejectedValue(new Error('Drop one image at a time.'));
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    vi.mocked(listen).mock.calls.find(call => call[0] === 'shell-file-drop')![1]({ event: 'shell-file-drop', id: 0, payload: null });
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Drop one image at a time.'));
    expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy();
  });
});

describe('file output with the real editing core', () => {
  async function openAndDraw() {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    const viewport = screen.getByRole('region', { name: 'Image viewport' });
    Object.assign(viewport, { setPointerCapture: vi.fn(), hasPointerCapture: () => true, releasePointerCapture: vi.fn() });
    await fireEvent.pointerDown(viewport, { pointerId: 10, button: 0, isPrimary: true, clientX: 400, clientY: 300 });
    await fireEvent.pointerMove(viewport, { pointerId: 10, isPrimary: true, clientX: 450, clientY: 320 });
    await fireEvent.pointerUp(viewport, { pointerId: 10 });
  }
  it('transforms annotations in one step and restores dimensions and document on undo/redo', async () => {
    await openAndDraw();
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
    await waitFor(() => expect(bridge.copyImage).toHaveBeenCalledOnce());
    const before = vi.mocked(bridge.copyImage).mock.calls[0][1];
    expect((screen.getByRole('button', { name: 'Apply' }) as HTMLButtonElement).disabled).toBe(false);
    const next = { ...image(), width: 1, height: 2, privacyRevision: 1 };
    vi.mocked(transformImage).mockResolvedValue(next);
    await fireEvent.change(screen.getByLabelText('Operation'), { target: { value: 'clockwise' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    await waitFor(() => expect(screen.getByText('1 × 2 px')).toBeTruthy());
    expect(transformImage).toHaveBeenCalledWith(image(), expect.objectContaining({ operation: 'clockwise' }), before);
    vi.mocked(bridge.restorePrivacy).mockResolvedValue({ ...image(), privacyRevision: 0 });
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(screen.getByText('2 × 1 px')).toBeTruthy());
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
    await waitFor(() => expect(bridge.copyImage).toHaveBeenCalledTimes(2));
    expect(vi.mocked(bridge.copyImage).mock.calls[1][1]).toBe(before);
    vi.mocked(bridge.restorePrivacy).mockResolvedValue(next);
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(screen.getByText('1 × 2 px')).toBeTruthy());
  });
  const operations: [string, Record<string, number>, number, number][] = [
    ['crop', { Width: 1, Height: 1, 'Crop left': 1, 'Crop top': 0 }, 1, 1],
    ['resize', { Width: 4, Height: 2 }, 4, 2],
    ['expand', { Width: 4, Height: 3, 'Image left': 1, 'Image top': 1 }, 4, 3],
    ['clockwise', {}, 1, 2], ['counterclockwise', {}, 1, 2],
    ['horizontal', {}, 2, 1], ['vertical', {}, 2, 1],
  ];
  it.each(operations)('%s maps annotations in one history step that undo and redo restore exactly', async (operation, fields, w, h) => {
    await openAndDraw();
    const copied = async (n: number) => {
      await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
      await waitFor(() => expect(bridge.copyImage).toHaveBeenCalledTimes(n));
      return vi.mocked(bridge.copyImage).mock.calls[n - 1][1];
    };
    const before = await copied(1);
    const next = { ...image(), width: w, height: h, privacyRevision: 1 };
    vi.mocked(transformImage).mockResolvedValue(next);
    await fireEvent.change(screen.getByLabelText('Operation'), { target: { value: operation } });
    for (const [label, value] of Object.entries(fields)) await fireEvent.input(screen.getByLabelText(label), { target: { value: String(value) } });
    await fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    if (operation === 'crop') await fireEvent.click(within(await screen.findByRole('alertdialog')).getByRole('button', { name: 'Crop' }));
    await waitFor(() => expect(screen.getByText(`${w} × ${h} px`)).toBeTruthy());
    const after = await copied(2);
    const parsed = JSON.parse(after);
    expect(parsed.canvas).toEqual({ width: w, height: h });
    expect(parsed.elements).toHaveLength(1);
    expect(parsed.elements[0].kind).toBe('arrow');
    expect(after).not.toBe(before);
    vi.mocked(bridge.restorePrivacy).mockResolvedValue({ ...image(), privacyRevision: 0 });
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await waitFor(() => expect(screen.getByText('2 × 1 px')).toBeTruthy());
    expect(await copied(3)).toBe(before);
    vi.mocked(bridge.restorePrivacy).mockResolvedValue(next);
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(screen.getByText(`${w} × ${h} px`)).toBeTruthy());
    expect(await copied(4)).toBe(after);
  });
  it('keeps the document and undo history intact when a native transform fails', async () => {
    await openAndDraw();
    vi.mocked(transformImage).mockRejectedValue(new Error('Background history is full'));
    await fireEvent.change(screen.getByLabelText('Operation'), { target: { value: 'horizontal' } });
    await fireEvent.click(screen.getByRole('button', { name: 'Apply' }));
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Background history is full'));
    expect(screen.getByText('2 × 1 px')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
    await waitFor(() => expect(bridge.copyImage).toHaveBeenCalledOnce());
    expect(JSON.parse(vi.mocked(bridge.copyImage).mock.calls[0][1]).elements).toEqual([]);
    expect(bridge.restorePrivacy).not.toHaveBeenCalled();
  });
  it('blocks raster transforms for an imported editable image', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue({ ...image(), editable: true });
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    expect((screen.getByRole('button', { name: 'Apply' }) as HTMLButtonElement).disabled).toBe(true);
  });
  it('sends current editable annotations for copy, save, save-as and native drag', async () => {
    vi.mocked(bridge.saveImage).mockResolvedValue('saved.png');
    await openAndDraw();
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
    await waitFor(() => expect(bridge.copyImage).toHaveBeenCalledOnce());
    const document = vi.mocked(bridge.copyImage).mock.calls[0][1];
    expect(JSON.parse(document).elements).toHaveLength(1);
    expect(JSON.parse(document).elements[0].kind).toBe('arrow');
    await waitFor(() => expect(screen.getByRole('status').textContent).toBe('Image copied'));
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(screen.getByLabelText('saved.png, 2 by 1 pixels')).toBeTruthy());
    expect(bridge.saveImage).toHaveBeenCalledWith(image(), document, true, false);
    const handle = screen.getByRole('button', { name: 'Drag image out; Enter copies the image' });
    await fireEvent.pointerDown(handle, { button: 0 });
    await waitFor(() => expect(bridge.dragImage).toHaveBeenCalledWith(image('saved.png'), document, 27));
    await fireEvent.pointerUp(window);
    expect(bridge.cancelDrag).toHaveBeenCalledWith(27);
  });
  it.each(['notes.jpg', 'notes.webp'])('keeps the %s Save As destination for the next Save', async (name) => {
    vi.mocked(bridge.saveImage).mockResolvedValue(name);
    await openAndDraw();
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true, shiftKey: true });
    await waitFor(() => expect(screen.getByLabelText(`${name}, 2 by 1 pixels`)).toBeTruthy());
    const savedDocument = vi.mocked(bridge.saveImage).mock.calls[0][1];
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(bridge.saveImage).toHaveBeenCalledTimes(2));
    expect(bridge.saveImage).toHaveBeenLastCalledWith(image(name), savedDocument, false, false);
  });
  it('cancels a released pointer while Rust is still allocating a gesture ID', async () => {
    let allocated!: (id: number) => void;
    vi.mocked(bridge.beginDrag).mockReturnValue(new Promise(resolve => { allocated = resolve; }));
    await openAndDraw();
    await fireEvent.pointerDown(screen.getByRole('button', { name: 'Drag image out; Enter copies the image' }), { button: 0 });
    await waitFor(() => expect(bridge.beginDrag).toHaveBeenCalledOnce());
    await fireEvent.pointerUp(window);
    allocated(81);
    await waitFor(() => expect(bridge.cancelDrag).toHaveBeenCalledWith(81));
    expect(bridge.dragImage).not.toHaveBeenCalled();
  });
  it('preserves the image and annotations after cancelled saves and output failures', async () => {
    vi.mocked(bridge.saveImage).mockResolvedValueOnce(null).mockRejectedValueOnce(new Error('Disk full'));
    await openAndDraw();
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(bridge.saveImage).toHaveBeenCalledOnce());
    await waitFor(() => expect(screen.queryByText('Loading image…')).toBeNull());
    expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Disk full'));
    expect(JSON.parse(vi.mocked(bridge.saveImage).mock.calls[1][1]).elements).toHaveLength(1);
    expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy();
  });
});

describe('capture from the editor', () => {
  const PROMPT = ['Save…', 'Discard', 'Cancel'];
  async function openImage() {
    vi.mocked(bridge.openImage).mockResolvedValueOnce(image());
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    const viewport = screen.getByRole('region', { name: 'Image viewport' });
    Object.assign(viewport, { setPointerCapture: vi.fn(), hasPointerCapture: () => true, releasePointerCapture: vi.fn() });
    return viewport;
  }
  async function draw(viewport: HTMLElement) {
    await fireEvent.pointerDown(viewport, { pointerId: 10, button: 0, isPrimary: true, clientX: 400, clientY: 300 });
    await fireEvent.pointerMove(viewport, { pointerId: 10, isPrimary: true, clientX: 450, clientY: 320 });
    await fireEvent.pointerUp(viewport, { pointerId: 10 });
  }
  const promptButtons = () => Array.from(screen.getByRole('alertdialog').querySelectorAll('button')).map(b => b.textContent?.trim());
  const clickCapture = () => fireEvent.click(screen.getByRole('button', { name: 'Capture' }));
  const dirtyDoc = async () => { render(App); const viewport = await openImage(); await draw(viewport); };

  it('captures without asking when nothing is unsaved', async () => {
    render(App);
    await clickCapture();
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledWith('region'));
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });
  it('captures an untouched open image without asking', async () => {
    render(App);
    await openImage();
    await clickCapture();
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledWith('region'));
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });
  it('asks Save/Discard/Cancel before replacing unsaved annotations', async () => {
    await dirtyDoc();
    await clickCapture();
    expect(promptButtons()).toEqual(PROMPT);
    expect(capture.captureImage).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(capture.captureImage).not.toHaveBeenCalled();
    // the annotation is still there: undo is still possible
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false);
    await clickCapture();
    await fireEvent.click(screen.getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledWith('region'));
  });
  it('asks before a timer capture too, and only then starts the countdown', async () => {
    await dirtyDoc();
    await fireEvent.click(screen.getByRole('button', { name: 'Capture options' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Timer' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: '5 s' }));
    expect(capture.captureTimer).not.toHaveBeenCalled();
    await fireEvent.click(screen.getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(capture.captureTimer).toHaveBeenCalledWith(5));
  });
  it('Save… captures only after a successful save', async () => {
    vi.mocked(bridge.saveImage).mockResolvedValueOnce(null).mockResolvedValueOnce('test.png');
    await dirtyDoc();
    await clickCapture();
    await fireEvent.click(screen.getByRole('button', { name: 'Save…' }));
    await waitFor(() => expect(bridge.saveImage).toHaveBeenCalledOnce());
    await waitFor(() => expect(screen.queryByRole('alertdialog')).toBeNull());
    expect(capture.captureImage).not.toHaveBeenCalled();
    await clickCapture();
    await fireEvent.click(screen.getByRole('button', { name: 'Save…' }));
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledWith('region'));
    expect(bridge.saveImage).toHaveBeenCalledTimes(2);
    // saved work no longer asks
    await clickCapture();
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledTimes(2));
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });
  it('does not capture when Save… fails', async () => {
    vi.mocked(bridge.saveImage).mockRejectedValueOnce(new Error('Disk full'));
    await dirtyDoc();
    await clickCapture();
    await fireEvent.click(screen.getByRole('button', { name: 'Save…' }));
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Disk full'));
    expect(capture.captureImage).not.toHaveBeenCalled();
  });
  it('the same prompt guards Open, Paste and Drop', async () => {
    await dirtyDoc();
    const pasted = image('pasted.png');
    vi.mocked(bridge.pasteImage).mockResolvedValue(pasted);
    vi.mocked(bridge.droppedImage).mockResolvedValue(image('dropped.png'));
    vi.mocked(bridge.openImage).mockResolvedValue(image('opened.png'));
    const cases: [string, () => unknown, () => unknown][] = [
      ['open', () => fireEvent.keyDown(window, { key: 'o', ctrlKey: true }), () => bridge.openImage],
      ['paste', () => fireEvent.keyDown(window, { key: 'v', ctrlKey: true }), () => bridge.pasteImage],
      ['native drop', () => vi.mocked(listen).mock.calls.find(call => call[0] === 'shell-file-drop')![1]({ event: 'shell-file-drop', id: 0, payload: null }), () => bridge.droppedImage],
    ];
    vi.mocked(bridge.openImage).mockClear();
    for (const [, act, fn] of cases) {
      await act();
      expect(promptButtons()).toEqual(PROMPT);
      expect(vi.mocked(fn() as () => unknown)).not.toHaveBeenCalled();
      await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
      expect(vi.mocked(fn() as () => unknown)).not.toHaveBeenCalled();
    }
    await cases[1][1]();
    await fireEvent.click(screen.getByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(screen.getByLabelText('pasted.png, 2 by 1 pixels')).toBeTruthy());
  });
  it('becomes clean again after undoing back to the saved state', async () => {
    vi.mocked(bridge.saveImage).mockResolvedValue('test.png');
    render(App);
    const viewport = await openImage();
    await draw(viewport);
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    await waitFor(() => expect(bridge.saveImage).toHaveBeenCalledOnce());
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('Saved'));
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await clickCapture();
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true, shiftKey: true });
    await clickCapture();
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledOnce());
  });
  it('Export flat does not count as saving', async () => {
    vi.mocked(bridge.saveImage).mockResolvedValue('flat.png');
    await dirtyDoc();
    await fireEvent.click(screen.getByLabelText('Share', { selector: 'summary' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Export flat…' }));
    await waitFor(() => expect(bridge.saveImage).toHaveBeenCalledOnce());
    await waitFor(() => expect(screen.getByRole('status').textContent).toContain('Exported'));
    await clickCapture();
    expect(screen.getByRole('alertdialog')).toBeTruthy();
  });
  it('loads the capture when capture-ready arrives', async () => {
    vi.mocked(capture.captureResult).mockResolvedValue(image('Screenshot 2026-11-25 at 10.00.00.png'));
    render(App);
    await waitFor(() => expect(listen).toHaveBeenCalledWith('capture-ready', expect.any(Function)));
    const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'capture-ready')![1];
    handler({ event: 'capture-ready', id: 0, payload: null });
    await waitFor(() => expect(screen.getByLabelText('Screenshot 2026-11-25 at 10.00.00.png, 2 by 1 pixels')).toBeTruthy());
    expect(capture.captureResult).toHaveBeenCalledOnce();
  });
  it('shows an immediate capture result (Full screen) as the open image', async () => {
    vi.mocked(capture.captureImage).mockResolvedValue(image('Screenshot.png'));
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Capture options' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Full screen' }));
    await waitFor(() => expect(capture.captureImage).toHaveBeenCalledWith('screen'));
    await waitFor(() => expect(screen.getByLabelText('Screenshot.png, 2 by 1 pixels')).toBeTruthy());
  });
  it('keeps the image and shows a backend or permission error', async () => {
    vi.mocked(capture.captureImage).mockRejectedValue(new Error('Screen capture needs permission. Allow ScribbleCap in System Settings → Privacy & Security → Screen & System Audio Recording, then try again.'));
    render(App);
    await openImage();
    await clickCapture();
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('System Settings → Privacy & Security → Screen & System Audio Recording'));
    expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy();
    vi.mocked(capture.captureImage).mockRejectedValue('A capture is already in progress.');
    await clickCapture();
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('A capture is already in progress.'));
  });
  it('shows a failed capture auto-save while the capture stays open', async () => {
    render(App);
    await waitFor(() => expect(listen).toHaveBeenCalledWith('capture-save-failed', expect.any(Function)));
    const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'capture-save-failed')![1];
    handler({ event: 'capture-save-failed', id: 0, payload: 'The capture folder is full.' });
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('The capture folder is full.'));
  });
  it('keeps shortcuts, paste and drop inert while the prompt is open, and Escape cancels', async () => {
    await dirtyDoc();
    await clickCapture();
    expect(screen.getByRole('alertdialog')).toBeTruthy();
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'Delete' });
    await fireEvent.keyDown(window, { key: 'r' });
    await fireEvent.keyDown(window, { key: 'v', ctrlKey: true });
    await fireEvent.paste(window);
    await fireEvent.drop(window);
    vi.mocked(listen).mock.calls.find(call => call[0] === 'shell-file-drop')![1]({ event: 'shell-file-drop', id: 0, payload: null });
    expect(bridge.pasteImage).not.toHaveBeenCalled();
    expect(bridge.droppedImage).not.toHaveBeenCalled();
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false);
    expect(screen.getByRole('button', { name: 'Arrow' }).getAttribute('aria-pressed')).toBe('true');
    await fireEvent.keyDown(window, { key: 'Escape' });
    expect(screen.queryByRole('alertdialog')).toBeNull();
    expect(capture.captureImage).not.toHaveBeenCalled();
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false);
  });
  it('keeps shortcuts inert while settings are open', async () => {
    await dirtyDoc();
    await fireEvent.click(screen.getByRole('button', { name: 'Capture options' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Settings…' }));
    await fireEvent.keyDown(window, { key: 'z', ctrlKey: true });
    await fireEvent.keyDown(window, { key: 'r' });
    expect((screen.getByRole('button', { name: 'Undo' }) as HTMLButtonElement).disabled).toBe(false);
    expect(screen.getByRole('button', { name: 'Arrow' }).getAttribute('aria-pressed')).toBe('true');
  });
  it('keeps Tab inside the prompt', async () => {
    await dirtyDoc();
    await clickCapture();
    const cancel = screen.getByRole('button', { name: 'Cancel' });
    cancel.focus();
    await fireEvent.keyDown(cancel, { key: 'Tab' });
    expect(document.activeElement).toBe(screen.getByRole('button', { name: 'Save…' }));
    await fireEvent.keyDown(screen.getByRole('button', { name: 'Save…' }), { key: 'Tab', shiftKey: true });
    expect(document.activeElement).toBe(cancel);
  });
  it('Discard and Cancel on the native drop path', async () => {
    await dirtyDoc();
    vi.mocked(bridge.droppedImage).mockResolvedValue(image('dropped.png'));
    const drop = () => vi.mocked(listen).mock.calls.find(call => call[0] === 'shell-file-drop')![1]({ event: 'shell-file-drop', id: 0, payload: null });
    drop();
    await fireEvent.click(await screen.findByRole('button', { name: 'Cancel' }));
    expect(bridge.droppedImage).not.toHaveBeenCalled();
    drop();
    await fireEvent.click(await screen.findByRole('button', { name: 'Discard' }));
    await waitFor(() => expect(screen.getByLabelText('dropped.png, 2 by 1 pixels')).toBeTruthy());
  });
  it('accepts a single dropped file in the browser', async () => {
    platform.desktop = false;
    render(App);
    vi.mocked(bridge.browserImage).mockResolvedValue(image('first.png'));
    const file = new File([new Uint8Array(1)], 'first.png', { type: 'image/png' });
    await fireEvent.drop(window, { dataTransfer: { files: [file] } });
    await waitFor(() => expect(screen.getByLabelText('first.png, 2 by 1 pixels')).toBeTruthy());
    expect(screen.queryByRole('alertdialog')).toBeNull();
  });
  it('ignores drops while busy in the browser and rejects several files', async () => {
    platform.desktop = false;
    render(App);
    const file = new File([new Uint8Array(1)], 'a.png');
    await fireEvent.drop(window, { dataTransfer: { files: [file, file] } });
    expect(screen.getByRole('alert').textContent).toContain('Drop one image at a time.');
  });
  it('opens the settings panel from the menu', async () => {
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Capture options' }));
    await fireEvent.click(screen.getByRole('menuitem', { name: 'Settings…' }));
    expect(screen.getByRole('dialog', { name: 'Settings' })).toBeTruthy();
    expect((await screen.findByRole('switch', { name: 'Auto-save captures' }) as HTMLInputElement).checked).toBe(false);
  });
});

it('shows a queued startup argument error without preventing the editor from opening', async () => {
  render(App);
  await waitFor(() => expect(vi.mocked(listen).mock.calls.some(call => call[0] === 'background-action')).toBe(true));
  const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'background-action')![1];
  await handler({ event: 'background-action', id: 0, payload: { kind: 'error', message: 'Usage: scribblecap-app capture' } });
  expect(screen.getByRole('alert').textContent).toContain('Usage: scribblecap-app capture');
  expect(screen.getByRole('button', { name: 'Open an image' })).toBeTruthy();
});
describe('copy button', () => {
  const button = () => screen.getByRole('button', { name: 'Copy image' }) as HTMLButtonElement;
  const text = () => button().textContent?.trim();
  const settle = (ms = 0) => act(() => vi.advanceTimersByTimeAsync(ms));
  const openMenu = () => fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
  async function open(next = image()) {
    vi.mocked(bridge.openImage).mockResolvedValue(next);
    render(App);
    await openMenu();
    await waitFor(() => expect(button().disabled).toBe(false));
    vi.useFakeTimers();
  }
  it('sits beside Share, not in it, and is disabled without an image', async () => {
    render(App);
    expect(text()).toBe('Copy');
    expect(button().disabled).toBe(true);
    expect(button().closest('details')).toBeNull();
    expect(button().nextElementSibling?.matches('.share-actions')).toBe(true);
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
    expect(bridge.copyImage).not.toHaveBeenCalled();
    expect(text()).toBe('Copy');
  });
  it('copies, shows Copied for a moment, and announces it once', async () => {
    await open();
    expect(button().title).toMatch(/^Copy image \((⌘|Ctrl\+)C\)$/);
    await fireEvent.click(button()); await settle();
    expect(bridge.copyImage).toHaveBeenCalledOnce();
    expect(text()).toBe('Copied');
    // The name is stable, so only the status message is announced.
    expect(button().getAttribute('aria-label')).toBe('Copy image');
    expect(screen.getByRole('status').textContent).toBe('Image copied');
    await settle(1499);
    expect(text()).toBe('Copied');
    await settle(1);
    expect(text()).toBe('Copy');
  });
  it('is disabled and does not claim success while the copy is running', async () => {
    await open();
    let finish!: () => void;
    vi.mocked(bridge.copyImage).mockReturnValue(new Promise<void>(resolve => { finish = resolve; }));
    await fireEvent.click(button()); await settle();
    expect(button().disabled).toBe(true);
    expect(text()).toBe('Copy');
    finish(); await settle();
    expect(button().disabled).toBe(false);
    expect(text()).toBe('Copied');
  });
  it('shows the error and never Copied when copying fails, even just after a success', async () => {
    await open();
    await fireEvent.click(button()); await settle();
    expect(text()).toBe('Copied');
    vi.mocked(bridge.copyImage).mockRejectedValueOnce(new Error('Clipboard is locked'));
    await fireEvent.click(button()); await settle();
    expect(screen.getByRole('alert').textContent).toContain('Clipboard is locked');
    expect(text()).toBe('Copy');
  });
  it('gives the same feedback for the shortcut and the Edit menu', async () => {
    await open();
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true }); await settle();
    expect(text()).toBe('Copied');
    await settle(1500);
    expect(text()).toBe('Copy');
    const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'shell-menu')![1];
    handler({ event: 'shell-menu', id: 0, payload: 'copy' }); await settle();
    expect(bridge.copyImage).toHaveBeenCalledTimes(2);
    expect(text()).toBe('Copied');
  });
  it('restarts the time on a second copy', async () => {
    await open();
    await fireEvent.click(button()); await settle(1000);
    await fireEvent.click(button()); await settle(1000);
    expect(text()).toBe('Copied');
    await settle(500);
    expect(text()).toBe('Copy');
  });
  it('does not keep Copied for the next image', async () => {
    await open();
    await fireEvent.click(button()); await settle();
    expect(text()).toBe('Copied');
    vi.mocked(bridge.openImage).mockResolvedValue(image('next.png'));
    await openMenu(); await settle();
    expect(screen.getByLabelText('next.png, 2 by 1 pixels')).toBeTruthy();
    expect(text()).toBe('Copy');
  });
  it('copies a PDF page', async () => {
    await open({ ...image('notes.pdf'), pdf: { token: 3, name: 'notes.pdf', page: 0, pages: [{ width: 2, height: 1 }] } });
    await fireEvent.click(button()); await settle();
    expect(bridge.copyImage).toHaveBeenCalledOnce();
    expect(text()).toBe('Copied');
  });
  it('clears its timer when the app closes', async () => {
    await open();
    await fireEvent.click(button()); await settle();
    const clear = vi.spyOn(window, 'clearTimeout');
    cleanup();
    expect(clear).toHaveBeenCalled();
    expect(vi.getTimerCount()).toBe(0);
  });
});

describe('system share', () => {
  it('hides the native share item on Linux', () => {
    platform.systemShareSupported = false;
    render(App);
    screen.getByLabelText('Share', { selector: 'summary' }).closest('details')!.open = true;
    expect(screen.queryByText('Share…', { selector: 'button' })).toBeNull();
  });
  it('shares the current document and button anchor, closes the menu, and reports failure', async () => {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    vi.mocked(bridge.shareImage).mockRejectedValueOnce(new Error('Share panel unavailable'));
    const rect = { x: 52, y: 8, width: 50, height: 28 } as DOMRect;
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Open an image' }));
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    const menu = screen.getByLabelText('Share', { selector: 'summary' }).closest('details')!;
    menu.open = true;
    vi.spyOn(menu.querySelector('summary')!, 'getBoundingClientRect').mockReturnValue(rect);
    await fireEvent.click(screen.getByRole('button', { name: 'Share…' }));
    await waitFor(() => expect(bridge.shareImage).toHaveBeenCalled());
    expect(vi.mocked(bridge.shareImage).mock.calls[0][2]).toEqual(rect);
    expect(menu.open).toBe(false);
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Share panel unavailable'));
  });
});

describe('PDF viewing', () => {
  it('opens a multi-page PDF, navigates without losing the session and enables annotation tools', async () => {
    const info = { token: 12, name: 'pages.pdf', page: 0, pages: [{width:200,height:300},{width:300,height:200}] };
    vi.mocked(bridge.openImage).mockResolvedValue({ ...image('pages.pdf'), pdfPage: true, pdf: info });
    vi.mocked(bridge.pdfPage).mockImplementation(async (_info, page) => ({ ...image('pages.pdf'), pdfPage:true, pdf: {...info,page} }));
    render(App);
    await fireEvent.click(screen.getByRole('button', {name:'Open an image'}));
    await waitFor(() => expect(screen.getByLabelText('PDF pages')).toBeTruthy());
    expect((screen.getByRole('button',{name:'Stamp'}) as HTMLButtonElement).disabled).toBe(false);
    const canvasApply = document.querySelector<HTMLButtonElement>('.canvas-controls button[type=submit]')!;
    expect(canvasApply.disabled).toBe(true);
    expect(canvasApply.closest('fieldset')!.disabled).toBe(true);
    await fireEvent.click(screen.getByRole('button',{name:'Next PDF page'}));
    await waitFor(() => expect((screen.getByLabelText('PDF page number') as HTMLInputElement).value).toBe('2'));
    expect(bridge.pdfPage).toHaveBeenCalledWith(info,1);
    expect((screen.getByRole('button',{name:'Next PDF page'}) as HTMLButtonElement).disabled).toBe(true);
  });
});

it('retains independent annotations and undo when switching PDF pages', async () => {
  const info = {token:9,name:'notes.pdf',page:0,pages:[{width:2,height:1},{width:2,height:1}]};
  vi.mocked(bridge.openImage).mockResolvedValue({...image('notes.pdf'),pdf:info});
  vi.mocked(bridge.pdfPage).mockImplementation(async (_info,page) => ({...image('notes.pdf'),pdf:{...info,page}}));
  render(App);
  await fireEvent.click(screen.getByRole('button',{name:'Open an image'}));
  await waitFor(() => expect(screen.getByLabelText('PDF pages')).toBeTruthy());
  await fireEvent.keyDown(window,{key:'a'});
  const more = screen.getByLabelText('More: canvas, annotations and privacy').closest('details')!; more.open = true;
  const annotations = screen.getByText('Annotations (0)').closest('details')!; annotations.open = true;
  await fireEvent.click(screen.getByRole('button',{name:'Add annotation'}));
  expect(screen.getByText('Annotations (1)')).toBeTruthy();
  await fireEvent.click(screen.getByRole('button',{name:'Next PDF page'}));
  await waitFor(() => expect((screen.getByLabelText('PDF page number') as HTMLInputElement).value).toBe('2'));
  expect(screen.getByText('Annotations (0)')).toBeTruthy();
  await fireEvent.keyDown(window,{key:'o',ctrlKey:true});
  await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
  await fireEvent.click(screen.getByRole('button',{name:'Cancel'}));
  expect(bridge.openImage).toHaveBeenCalledTimes(1);
  await fireEvent.click(screen.getByRole('button',{name:'Previous PDF page'}));
  await waitFor(() => expect(screen.getByText('Annotations (1)')).toBeTruthy());
  await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
  await waitFor(() => expect(screen.getByText('Annotations (0)')).toBeTruthy());
});

describe('per-page PDF editing', () => {
  const info = { token: 22, name: 'annotate.pdf', page: 0, pages: [{width:200,height:100},{width:150,height:200}] };
  const pageImage = (page: number): LoadedImage => {
    const width = page === 0 ? 400 : 300, height = page === 0 ? 200 : 400;
    return { name:info.name, width, height, pixels:new Uint8ClampedArray(width * height * 4), pdfPage:true, pdf:{...info,page} };
  };
  async function openPdf() {
    vi.mocked(bridge.openImage).mockResolvedValue(pageImage(0));
    vi.mocked(bridge.pdfPage).mockImplementation(async (_info, page) => pageImage(page));
    render(App);
    await fireEvent.click(screen.getByRole('button',{name:'Open an image'}));
    await waitFor(() => expect(screen.getByLabelText('PDF pages')).toBeTruthy());
    const viewport = screen.getByRole('region',{name:'Image viewport'});
    Object.assign(viewport,{setPointerCapture:vi.fn(),hasPointerCapture:()=>true,releasePointerCapture:vi.fn(),getBoundingClientRect:()=>({left:0,top:0})});
    return viewport;
  }
  async function draw(viewport: HTMLElement) {
    await fireEvent.pointerDown(viewport,{pointerId:1,button:0,isPrimary:true,clientX:270,clientY:230});
    await fireEvent.pointerMove(viewport,{pointerId:1,isPrimary:true,clientX:350,clientY:280});
    await fireEvent.pointerUp(viewport,{pointerId:1});
  }
  async function copyDocument() {
    const calls = vi.mocked(bridge.copyImage).mock.calls.length;
    await fireEvent.keyDown(window,{key:'c',ctrlKey:true});
    await waitFor(()=>expect(bridge.copyImage).toHaveBeenCalledTimes(calls+1));
    await waitFor(()=>expect(document.querySelector('main')?.getAttribute('aria-busy')).toBe('false'));
    return JSON.parse(vi.mocked(bridge.copyImage).mock.calls.at(-1)![1]);
  }
  async function page(number: number) {
    await fireEvent.change(screen.getByLabelText('PDF page number'),{target:{value:String(number)}});
    await waitFor(()=>expect((screen.getByLabelText('PDF page number') as HTMLInputElement).value).toBe(String(number)));
    await waitFor(()=>expect(document.querySelector('main')?.getAttribute('aria-busy')).toBe('false'));
  }
  it.each([
    ['a','arrow'],['l','line'],['r','rectangle'],['u','rectangle'],['o','ellipse'],
    ['m','freehand'],['h','freehand'],['s','stamp'],['n','step'],
  ])('draws %s on a PDF using the existing core and output path', async (key,kind) => {
    const viewport=await openPdf();
    await fireEvent.keyDown(window,{key}); await draw(viewport);
    const document=await copyDocument();
    expect(document.elements).toHaveLength(1); expect(document.elements[0].kind).toBe(kind);
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
    expect((await copyDocument()).elements).toHaveLength(0);
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true,shiftKey:true});
    expect((await copyDocument()).elements).toHaveLength(1);
  });
  it('restores page-local elements, dimensions and undo/redo, including dirty work on another page', async () => {
    const viewport=await openPdf();
    await fireEvent.keyDown(window,{key:'a'}); await draw(viewport);
    const first=await copyDocument(); expect(first.canvas).toEqual({width:400,height:200});
    await page(2); expect((await copyDocument()).elements).toEqual([]);
    await fireEvent.keyDown(window,{key:'s'}); await draw(viewport);
    expect((await copyDocument()).elements[0].kind).toBe('stamp');
    await page(1);
    expect(await copyDocument()).toEqual(first);
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
    expect((await copyDocument()).elements).toEqual([]);
    // Page 2 still has an annotation, so closing/replacing must ask.
    await fireEvent.keyDown(window,{key:'o',ctrlKey:true});
    await waitFor(()=>expect(screen.getByRole('alertdialog')).toBeTruthy());
    expect(screen.getByText('Discard PDF annotations?')).toBeTruthy();
    expect(within(screen.getByRole('alertdialog')).queryByRole('button',{name:'Save…'})).toBeNull();
    await fireEvent.click(screen.getByRole('button',{name:'Cancel'}));
    await page(2); const second=await copyDocument();
    expect(second.canvas).toEqual({width:300,height:400}); expect(second.elements[0].kind).toBe('stamp');
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
    expect((await copyDocument()).elements).toEqual([]);
    await page(1); await fireEvent.keyDown(window,{key:'z',ctrlKey:true,shiftKey:true});
    expect(await copyDocument()).toEqual(first);
  });
  it('moves, resizes, recolours and deletes PDF annotations through keyboard controls', async () => {
    const viewport=await openPdf();
    await fireEvent.keyDown(window,{key:'r'});
    await fireEvent.click(screen.getByRole('button',{name:'Add annotation'}));
    await pickStyle('Blue');
    await pickStyle('Size 10 px');
    await fireEvent.click(screen.getByRole('button',{name:'Resize annotation'}));
    await fireEvent.click(screen.getByRole('button',{name:'1. rectangle'}));
    await fireEvent.keyDown(viewport,{key:'ArrowRight',shiftKey:true});
    await fireEvent.keyUp(viewport,{key:'ArrowRight'});
    const edited=await copyDocument();
    expect(edited.elements[0]).toMatchObject({stroke:'#007AFFFF',width:10,rect:{x:10,y:0,width:100,height:60}});
    await page(2); await page(1); expect(await copyDocument()).toEqual(edited);
    await fireEvent.click(screen.getByRole('button',{name:'1. rectangle'}));
    await fireEvent.keyDown(viewport,{key:'Delete'});
    expect((await copyDocument()).elements).toHaveLength(0);
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
    expect(await copyDocument()).toEqual(edited);
  });
  it('commits text before navigation and preserves the page on a render failure', async () => {
    const viewport=await openPdf();
    await fireEvent.keyDown(window,{key:'t'});
    await fireEvent.pointerDown(viewport,{pointerId:1,button:0,isPrimary:true,clientX:270,clientY:230});
    const textarea=screen.getByRole('textbox',{name:'Annotation text'});
    await fireEvent.input(textarea,{target:{value:'Page one note'}});
    await page(2); await page(1);
    expect((await copyDocument()).elements[0].text).toBe('Page one note');
    vi.mocked(bridge.pdfPage).mockRejectedValueOnce(new Error('Page rendering failed'));
    await fireEvent.click(screen.getByRole('button',{name:'Next PDF page'}));
    await waitFor(()=>expect(screen.getByRole('alert').textContent).toContain('Page rendering failed'));
    expect((await copyDocument()).elements[0].text).toBe('Page one note');
    expect((screen.getByLabelText('PDF page number') as HTMLInputElement).value).toBe('1');
  });
  it('does not navigate mid-drag or allow privacy shortcuts, and never treats export as saving all pages', async () => {
    const viewport=await openPdf();
    await fireEvent.keyDown(window,{key:'a'});
    await fireEvent.pointerDown(viewport,{pointerId:1,button:0,isPrimary:true,clientX:270,clientY:230});
    await fireEvent.keyDown(window,{key:'PageDown'});
    expect((screen.getByRole('button',{name:'Next PDF page'}) as HTMLButtonElement).disabled).toBe(true);
    expect((screen.getByLabelText('PDF page number') as HTMLInputElement).value).toBe('1');
    await fireEvent.pointerMove(viewport,{pointerId:1,isPrimary:true,clientX:350,clientY:280});
    await fireEvent.pointerUp(viewport,{pointerId:1});
    await fireEvent.keyDown(window,{key:'x'}); await fireEvent.keyDown(window,{key:'p'});
    expect(screen.queryByText(/Esc to stop/)).toBeNull(); expect(bridge.privacyImage).not.toHaveBeenCalled();
    vi.mocked(bridge.saveImage).mockResolvedValue('page.png');
    await fireEvent.click(screen.getByRole('button',{name:'Export flat…'}));
    await waitFor(()=>expect(bridge.saveImage).toHaveBeenCalled());
    expect(JSON.parse(vi.mocked(bridge.saveImage).mock.calls[0][1]).elements).toHaveLength(1);
    await fireEvent.keyDown(window,{key:'o',ctrlKey:true});
    await waitFor(()=>expect(screen.getByRole('alertdialog')).toBeTruthy());
    vi.mocked(bridge.openImage).mockResolvedValue(image('new.png'));
    await fireEvent.click(screen.getByRole('button',{name:'Discard'}));
    await waitFor(()=>expect(screen.getByLabelText('new.png, 2 by 1 pixels')).toBeTruthy());
    expect((await copyDocument()).elements).toEqual([]);
    expect(screen.queryByLabelText('PDF pages')).toBeNull();
  });
});

describe('uncommitted nudges and per-page clipping', () => {
  async function openAnnotated(loaded: LoadedImage) {
    vi.mocked(bridge.openImage).mockResolvedValue(loaded);
    render(App);
    await fireEvent.click(screen.getByRole('button',{name:'Open an image'}));
    await waitFor(() => expect(screen.getByLabelText(`${loaded.name}, 2 by 1 pixels`)).toBeTruthy());
    await fireEvent.keyDown(window,{key:'a'});
    screen.getByLabelText('More: canvas, annotations and privacy').closest('details')!.open = true;
    screen.getByText('Annotations (0)').closest('details')!.open = true;
    await fireEvent.click(screen.getByRole('button',{name:'Add annotation'}));
    expect(screen.getByText('Annotations (1)')).toBeTruthy();
    return screen.getByLabelText('Image viewport');
  }

  it('still asks before replacing annotated work after undoing a nudge that is held down', async () => {
    const viewport = await openAnnotated(image());
    await fireEvent.keyDown(viewport,{key:'ArrowRight'});
    await fireEvent.keyDown(window,{key:'z',ctrlKey:true});
    expect(screen.getByText('Annotations (1)')).toBeTruthy();
    await fireEvent.keyDown(window,{key:'o',ctrlKey:true});
    await fireEvent.click(within(await screen.findByRole('alertdialog')).getByRole('button',{name:'Cancel'}));
    expect(bridge.openImage).toHaveBeenCalledTimes(1);
  });

  it('shows the clipping notice only on the PDF page it belongs to', async () => {
    const info = {token:9,name:'notes.pdf',page:0,pages:[{width:2,height:1},{width:2,height:1}]};
    vi.mocked(bridge.pdfPage).mockImplementation(async (_info,page) => ({...image('notes.pdf'),pdf:{...info,page}}));
    const onPage = (page: string) => waitFor(() => expect((screen.getByLabelText('PDF page number') as HTMLInputElement).value).toBe(page));
    const viewport = await openAnnotated({...image('notes.pdf'),pdf:info});
    await fireEvent.keyDown(viewport,{key:'ArrowRight',shiftKey:true});
    await fireEvent.keyUp(viewport,{key:'ArrowRight',shiftKey:true});
    expect(screen.getByText(/1 hidden and 0 partly clipped/)).toBeTruthy();
    await fireEvent.keyDown(viewport,{key:'PageDown'});
    await onPage('2');
    expect(screen.queryByText(/partly clipped annotations/)).toBeNull();
    await fireEvent.keyDown(viewport,{key:'PageUp'});
    await onPage('1');
    expect(screen.getByText(/1 hidden and 0 partly clipped/)).toBeTruthy();
  });
});

describe('busy message', () => {
  const settle = () => act(() => Promise.resolve());
  async function open() {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    render(App);
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
  }
  const pill = () => document.querySelector('.loading')?.textContent;
  it('names a copy, a save and an export instead of saying that an image loads', async () => {
    await open();
    let finish!: () => void;
    const pending = () => new Promise<never>(done => { finish = done as () => void; });
    vi.mocked(bridge.copyImage).mockImplementationOnce(pending);
    await fireEvent.keyDown(window, { key: 'c', ctrlKey: true });
    expect(pill()).toBe('Copying…');
    finish(); await settle(); await waitFor(() => expect(pill()).toBeUndefined());
    vi.mocked(bridge.saveImage).mockImplementationOnce(pending);
    await fireEvent.keyDown(window, { key: 's', ctrlKey: true });
    expect(pill()).toBe('Saving…');
    finish(); await waitFor(() => expect(pill()).toBeUndefined());
    vi.mocked(bridge.saveImage).mockImplementationOnce(pending);
    await fireEvent.click(screen.getByRole('button', { name: 'Export flat…' }));
    expect(pill()).toBe('Exporting…');
    finish(); await waitFor(() => expect(pill()).toBeUndefined());
  });
  it('names a capture', async () => {
    vi.mocked(capture.captureImage).mockReturnValueOnce(new Promise(() => {}));
    render(App);
    await fireEvent.click(screen.getByRole('button', { name: 'Capture a region' }));
    await waitFor(() => expect(pill()).toBe('Capturing…'));
  });
});

it('announces a tool by its visible name', async () => {
  vi.mocked(bridge.openImage).mockResolvedValue(image());
  render(App);
  await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
  await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
  await fireEvent.keyDown(window, { key: 'u' });
  expect(screen.getByText('Rounded rectangle tool selected')).toBeTruthy();
  expect(screen.getByText('Add with rounded rectangle')).toBeTruthy();
  expect(document.body.textContent).not.toContain('roundedRectangle');
});

it('opens Settings from the app menu, and a second request leaves it open without an error', async () => {
  render(App);
  await waitFor(() => expect(vi.mocked(listen).mock.calls.some(call => call[0] === 'background-action')).toBe(true));
  const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'background-action')![1];
  const request = () => act(() => handler({ event: 'background-action', id: 0, payload: { kind: 'settings' } }));
  await request(); await request();
  expect(screen.getByRole('dialog', { name: 'Settings' })).toBeTruthy();
  expect(screen.queryByRole('alert')).toBeNull();
});

describe('quit request', () => {
  async function setup(unsaved: boolean) {
    vi.mocked(bridge.openImage).mockResolvedValue(image());
    render(App);
    await waitFor(() => expect(vi.mocked(listen).mock.calls.some(call => call[0] === 'background-action')).toBe(true));
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(screen.getByLabelText('test.png, 2 by 1 pixels')).toBeTruthy());
    if (unsaved) {
      await fireEvent.keyDown(window, { key: 'a' });
      await fireEvent.click(screen.getByRole('button', { name: 'Add annotation', hidden: true }));
    }
    const handler = vi.mocked(listen).mock.calls.find(call => call[0] === 'background-action')![1];
    return () => handler({ event: 'background-action', id: 0, payload: { kind: 'quit' } }) as unknown as Promise<void>;
  }
  const answer = (name: string) => fireEvent.click(screen.getByRole('button', { name }));
  it('quits without a prompt when nothing is unsaved', async () => {
    await (await setup(false))();
    expect(background.finishQuit).toHaveBeenCalledOnce();
    expect(background.quitCancelled).not.toHaveBeenCalled();
  });
  it('reports Cancel once, so that a waiting logout stops, and asks again next time', async () => {
    const quit = await setup(true);
    const first = quit();
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    await quit(); // a second request while the prompt shows
    expect(screen.getAllByRole('alertdialog')).toHaveLength(1);
    expect(background.quitCancelled).not.toHaveBeenCalled();
    await answer('Cancel'); await first;
    expect(background.quitCancelled).toHaveBeenCalledOnce();
    expect(background.finishQuit).not.toHaveBeenCalled();
    const again = quit();
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    await answer('Discard'); await again;
    expect(background.finishQuit).toHaveBeenCalledOnce();
    expect(background.quitCancelled).toHaveBeenCalledOnce();
  });
  it('keeps the app open when the save is cancelled', async () => {
    const quit = await setup(true);
    vi.mocked(bridge.saveImage).mockResolvedValueOnce(null);
    const pending = quit();
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    await answer('Save…'); await pending;
    expect(background.finishQuit).not.toHaveBeenCalled();
    expect(background.quitCancelled).toHaveBeenCalledOnce();
  });
  it('answers at once when another unsaved-work prompt is open', async () => {
    const quit = await setup(true);
    await fireEvent.keyDown(window, { key: 'o', ctrlKey: true });
    await waitFor(() => expect(screen.getByRole('alertdialog')).toBeTruthy());
    await quit();
    expect(background.quitCancelled).toHaveBeenCalledOnce();
    expect(background.finishQuit).not.toHaveBeenCalled();
    expect(screen.getAllByRole('alertdialog')).toHaveLength(1);
  });
  it('answers when the app cannot finish quitting', async () => {
    vi.mocked(background.finishQuit).mockRejectedValueOnce(new Error('Quit failed'));
    await (await setup(false))();
    await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('Quit failed'));
    expect(background.quitCancelled).toHaveBeenCalledOnce();
  });
});

describe('third-party notices', () => {
  const open = async () => {
    // jsdom has no modal dialogs.
    HTMLDialogElement.prototype.showModal ??= function (this: HTMLDialogElement) { this.open = true; };
    render(App);
    expect(bridge.thirdPartyNotices).not.toHaveBeenCalled();
    // In the desktop app the notices and the SVG resolution live in Settings, not in the status bar.
    expect(document.querySelector('.statusbar')?.textContent).not.toMatch(/notices|SVG/);
    await fireEvent.click(screen.getByRole('button', { name: 'Capture options' }));
    await fireEvent.click(await screen.findByRole('menuitem', { name: 'Settings…' }));
    await fireEvent.click(screen.getByRole('button', { name: 'Third-party notices' }));
  };
  it('shows the full bundled list, loaded only when opened', async () => {
    vi.mocked(bridge.thirdPartyNotices).mockResolvedValue('serde 1.0 — MIT OR Apache-2.0');
    await open();
    expect(await screen.findByText(/serde 1\.0/)).toBeTruthy();
    expect(bridge.thirdPartyNotices).toHaveBeenCalledOnce();
  });
  it('explains a missing list and still shows the font licence', async () => {
    vi.mocked(bridge.thirdPartyNotices).mockRejectedValue('THIRD-PARTY-NOTICES.txt is missing');
    await open();
    expect(await screen.findByText(/THIRD-PARTY-NOTICES\.txt is missing/)).toBeTruthy();
    expect(screen.getByText(/SIL OPEN FONT LICENSE/)).toBeTruthy();
  });
});
