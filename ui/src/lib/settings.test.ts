import { expect, it, vi } from 'vitest';
import { applyTheme, DEFAULT_PREFERENCES, preferencesOf, toolStyle, watchPixelRatio } from './settings';

it('fills in preferences an older settings file does not hold', () => {
  expect(preferencesOf(null)).toEqual(DEFAULT_PREFERENCES);
  expect(preferencesOf({ theme: 'dark', toolWidth: 10 })).toEqual({ ...DEFAULT_PREFERENCES, theme: 'dark', toolWidth: 10 });
  expect(preferencesOf({ hideEditorOnCapture: false }).hideEditorOnCapture).toBe(false);
  expect(toolStyle({ ...DEFAULT_PREFERENCES, toolColor: '#007aff', toolWidth: 2 })).toEqual({ color: '#007aff', width: 2 });
});

it('marks the root for a forced theme and clears it for System', () => {
  const root = document.createElement('div');
  applyTheme('dark', root);
  expect(root.dataset.theme).toBe('dark');
  applyTheme('light', root);
  expect(root.dataset.theme).toBe('light');
  applyTheme('system', root);
  expect(root.dataset.theme).toBeUndefined();
});

it('reports every display scale change and stops when asked', () => {
  const listeners: (() => void)[] = [];
  const removed: (() => void)[] = [];
  const queries: string[] = [];
  const view = {
    devicePixelRatio: 1,
    matchMedia: (query: string) => {
      queries.push(query);
      return {
        addEventListener: (_: string, listener: () => void) => listeners.push(listener),
        removeEventListener: (_: string, listener: () => void) => removed.push(listener),
      };
    },
  } as unknown as Window;
  const changed = vi.fn();
  const stop = watchPixelRatio(changed, view);
  expect(queries).toEqual(['(resolution: 1dppx)']);
  (view as { devicePixelRatio: number }).devicePixelRatio = 2;
  listeners[0]();
  expect(changed).toHaveBeenCalledOnce();
  // Re-armed for the new scale, with the old listener removed.
  expect(queries).toEqual(['(resolution: 1dppx)', '(resolution: 2dppx)']);
  expect(removed).toEqual([listeners[0]]);
  stop();
  expect(removed).toEqual([listeners[0], listeners[1]]);
  expect(watchPixelRatio(changed, {} as Window)).toBeTypeOf('function');
});
