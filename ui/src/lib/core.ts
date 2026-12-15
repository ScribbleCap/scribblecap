import type { CanvasTransform } from './canvas-transform';
// The core library running as WebAssembly. The document lives
// inside the module; the UI sends JSON requests (protocol: docs/editor.md) and
// paints the paths it gets back. No geometry is computed here.

export type Pt = [number, number];
export type Box = [number, number, number, number];

export type TextStyle = 'plain' | 'bubble' | 'label';

export type Shape =
  | { kind: 'text'; origin: Pt; text: string; style?: TextStyle; color: string; fontSize: number; font?: string; wrapWidth?: number; align?: 'left' | 'center' | 'right'; attachedTo?: string }
  | { kind: 'stamp'; center: Pt; stamp: string; diameter: number; tailAngle?: number }
  | { kind: 'step'; center: Pt; number: number; color: string; diameter: number }
  | { kind: 'freehand'; tool: 'marker' | 'highlighter'; points: Pt[]; color: string; width: number }
  | { kind: 'arrow'; start: Pt; end: Pt; color: string; width: number; headAtStart?: boolean }
  | { kind: 'line'; start: Pt; end: Pt; color: string; width: number }
  | { kind: 'rectangle'; rect: Box; stroke: string; fill?: string; width: number; cornerRadius?: number }
  | { kind: 'ellipse'; rect: Box; stroke: string; fill?: string; width: number };

/** A path in image pixels: SVG path data plus how to paint it. */
export interface WirePath { d: string; fill?: string; stroke?: string; width?: number; round?: boolean }

/** Undo/redo availability after a history request. */
export interface HistoryState { canUndo: boolean; canRedo: boolean }
/** A state restored by undo/redo: every element, bottom-most first; null if there was no step. */
export interface Restored extends HistoryState { canvas: { width: number; height: number }; backgroundRevision: number; elements: { id: string; shape: Shape; paths: WirePath[] }[] | null }

export interface ClipReport { hidden: string[]; partial: string[]; attachedLabels: string[]; visibleLabels: string[] }
export interface CanvasState extends Restored { report: ClipReport; wouldChange: boolean; changed: boolean }
export interface Core {
  previewCanvas(transform: CanvasTransform): CanvasState;
  applyCanvas(transform: CanvasTransform, revision: number): CanvasState;
  clipping(): ClipReport;
  selectPage(page: number, width: number, height: number): Restored;
  pageDocuments(): Record<string, string>;
  pagePaint(page: number): {id: string; shape: Shape; paths: WirePath[]}[];
  setBackgroundRevision(revision: number): void;
  filterPoints(points: Pt[]): Pt[];
  reset(width: number, height: number): void;
  add(shape: Shape): { id: string; paths: WirePath[] };
  update(id: string, shape: Shape): WirePath[];
  /** Removes the element and any labels attached to it; returns every removed id. */
  remove(id: string): string[];
  /** `[x, y, width, height]` a text shape covers, laid out by the core. */
  measure(shape: Shape): Box;
  document(): string;
  /** End an undoable step (no-op if nothing changed). */
  commit(): HistoryState & { changed: boolean };
  undo(): Restored;
  redo(): Restored;
}

interface Exports {
  memory: WebAssembly.Memory;
  sc_alloc(len: number): number;
  sc_free(ptr: number, len: number): void;
  sc_call(ptr: number, len: number): bigint;
}

export class CoreError extends Error {}

/** Instantiate the core from the module's bytes. */
export async function createCore(bytes: BufferSource): Promise<Core> {
  const { instance } = await WebAssembly.instantiate(bytes, {});
  const wasm = instance.exports as unknown as Exports;
  const encoder = new TextEncoder(), decoder = new TextDecoder();

  function call(request: object): unknown {
    const input = encoder.encode(JSON.stringify(request));
    const ptr = wasm.sc_alloc(input.length);
    new Uint8Array(wasm.memory.buffer, ptr, input.length).set(input);
    const packed = wasm.sc_call(ptr, input.length);
    wasm.sc_free(ptr, input.length);
    const out = Number(packed >> 32n), len = Number(packed & 0xffffffffn);
    // Read before freeing; memory.buffer may have been replaced if memory grew.
    const text = decoder.decode(new Uint8Array(wasm.memory.buffer, out, len));
    wasm.sc_free(out, len);
    const response = JSON.parse(text) as { ok?: unknown; error?: string };
    if (response.error !== undefined) throw new CoreError(response.error);
    return response.ok;
  }

  return {
    previewCanvas: transform => restore(call({ op: 'canvasTransform', transform, revision: null }) as CanvasState) as CanvasState,
    applyCanvas: (transform, revision) => restore(call({ op: 'canvasTransform', transform, revision }) as CanvasState) as CanvasState,
    clipping: () => call({ op: 'clipReport' }) as ClipReport,
    selectPage: (page, width, height) => restore(call({op: 'selectPage', page, canvas: [width, height]}) as Restored),
    pageDocuments: () => call({op: 'pageDocuments'}) as Record<string, string>,
    pagePaint: page => restore({elements: call({op: 'pagePaint', page}), canUndo:false, canRedo:false, backgroundRevision:0} as Restored).elements ?? [],
    setBackgroundRevision: revision => { call({ op: 'setBackgroundRevision', revision }); },
    filterPoints: points => call({ op: 'filterPoints', points }) as Pt[],
    reset: (width, height) => { call({ op: 'reset', canvas: [width, height] }); },
    add: shape => call({ op: 'add', shape }) as { id: string; paths: WirePath[] },
    update: (id, shape) => (call({ op: 'update', id, shape }) as { paths: WirePath[] }).paths,
    remove: id => call({ op: 'remove', id }) as string[],
    measure: shape => call({ op: 'measure', shape }) as Box,
    document: () => call({ op: 'document' }) as string,
    commit: () => call({ op: 'commit' }) as HistoryState & { changed: boolean },
    undo: () => restore(call({ op: 'undo' }) as Restored),
    redo: () => restore(call({ op: 'redo' }) as Restored),
  };
}

let shared: Promise<Core> | null = null;

/** The app's core instance, loaded once from the bundled module. */
export function loadCore(): Promise<Core> {
  shared ??= import('../generated/core.wasm?url')
    .then(module => fetch(module.default))
    .then(response => response.arrayBuffer())
    .then(createCore);
  return shared;
}

// Rust emits Rect as an object; normalize restored rectangles to the UI's tuple.
function restore(state: Restored): Restored {
  if (state.elements) state.elements = state.elements.map(item => {
    if ('rect' in item.shape && !Array.isArray(item.shape.rect)) {
      const r = item.shape.rect as unknown as { x: number; y: number; width: number; height: number };
      return { ...item, shape: { ...item.shape, rect: [r.x,r.y,r.width,r.height] } };
    }
    return item;
  });
  return state;
}
