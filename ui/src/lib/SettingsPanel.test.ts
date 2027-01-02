import { fireEvent, render, screen, waitFor, within } from '@testing-library/svelte';
import { beforeEach, expect, it, vi } from 'vitest';
import SettingsPanel from './SettingsPanel.svelte';
import { backgroundStatus,setBackgroundSettings } from './background';
import { chooseCaptureFolder, getSettings, setAutoSave } from './capture';
import { DEFAULT_SVG_DPI, SVG_DPI_CHOICES, setSvgDpi, svgDpi } from './svg-dpi';
import { DEFAULT_PREFERENCES, resetSettings, setPreferences } from './settings';

vi.mock('@tauri-apps/api/event',()=>({listen:vi.fn().mockResolvedValue(vi.fn())}));
vi.mock('./background',()=>({backgroundStatus:vi.fn().mockResolvedValue({trayAvailable:true,hotkeyAvailable:true,hotkeyError:null,trayNote:null,platform:'macos'}),setBackgroundSettings:vi.fn()}));
vi.mock('./settings', async (original) => ({ ...await original<typeof import('./settings')>(), setPreferences: vi.fn(), resetSettings: vi.fn() }));
vi.mock('./capture', () => ({ getSettings: vi.fn(), setAutoSave: vi.fn(), chooseCaptureFolder: vi.fn() }));
beforeEach(() => {
  vi.mocked(getSettings).mockReset().mockResolvedValue({ captureFolder: null, autoSave: false });
  vi.mocked(setAutoSave).mockReset();
  vi.mocked(chooseCaptureFolder).mockReset();
  vi.mocked(setPreferences).mockReset().mockImplementation(async next => ({ captureFolder: null, autoSave: false, ...next }));
  vi.mocked(resetSettings).mockReset().mockResolvedValue({ captureFolder: null, autoSave: false, ...DEFAULT_PREFERENCES });
  delete document.documentElement.dataset.theme;
});

it('groups every setting by purpose without hiding controls', () => {
  render(SettingsPanel, { close: vi.fn() });
  const appearance = within(screen.getByRole('region', { name: 'Appearance and tools' }));
  const files = within(screen.getByRole('region', { name: 'Files and capture' }));
  const background = within(screen.getByRole('region', { name: 'Background and app' }));
  expect(appearance.getByLabelText('Theme')).toBeTruthy();
  expect(appearance.getByLabelText('Default size')).toBeTruthy();
  expect(files.getByLabelText('SVG resolution')).toBeTruthy();
  expect(files.getByRole('switch', { name: 'Auto-save captures' })).toBeTruthy();
  expect(background.getByLabelText('Global region shortcut')).toBeTruthy();
  expect(background.getByRole('button', { name: 'Third-party notices' })).toBeTruthy();
});

it('shows auto-save off and no folder by default', async () => {
  render(SettingsPanel, { close: vi.fn() });
  await waitFor(() => expect(screen.getByText('Not chosen yet')).toBeTruthy());
  expect((screen.getByRole('switch', { name: 'Auto-save captures' }) as HTMLInputElement).checked).toBe(false);
  expect(screen.getByText('Capture save folder')).toBeTruthy();
});
it('changes the folder through the picker', async () => {
  vi.mocked(chooseCaptureFolder).mockResolvedValue({ captureFolder: '/home/me/Shots', autoSave: false });
  render(SettingsPanel, { close: vi.fn() });
  await waitFor(() => expect(screen.getByText('Not chosen yet')).toBeTruthy());
  await fireEvent.click(screen.getByRole('button', { name: 'Change…' }));
  await waitFor(() => expect(screen.getByText('/home/me/Shots')).toBeTruthy());
  expect(chooseCaptureFolder).toHaveBeenCalledOnce();
});
it('turns auto-save on and reports a failure', async () => {
  vi.mocked(setAutoSave).mockResolvedValueOnce({ captureFolder: null, autoSave: true }).mockRejectedValueOnce(new Error('The settings are unavailable.'));
  render(SettingsPanel, { close: vi.fn() });
  const toggle = await screen.findByRole('switch', { name: 'Auto-save captures' }) as HTMLInputElement;
  await fireEvent.click(toggle);
  await waitFor(() => expect(setAutoSave).toHaveBeenCalledWith(true));
  await waitFor(() => expect(toggle.checked).toBe(true));
  await fireEvent.click(toggle);
  await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('The settings are unavailable.'));
  expect(toggle.checked).toBe(true);
});
it('closes with the Close button and Escape', async () => {
  const close = vi.fn();
  render(SettingsPanel, { close });
  await fireEvent.click(screen.getByRole('button', { name: 'Close' }));
  await fireEvent.keyDown(screen.getByRole('dialog'), { key: 'Escape' });
  expect(close).toHaveBeenCalledTimes(2);
});

it('reports shortcut registration errors and keeps the settings panel usable',async()=>{
  vi.mocked(setBackgroundSettings).mockRejectedValueOnce(new Error('Shortcut already in use'));
  render(SettingsPanel,{close:vi.fn()});
  await waitFor(()=>expect((screen.getByLabelText('Global region shortcut') as HTMLInputElement).disabled).toBe(false));
  await fireEvent.input(screen.getByLabelText('Global region shortcut'),{target:{value:'Ctrl+Shift+Digit6'}});
  await fireEvent.click(screen.getByRole('button',{name:'Apply background settings'}));
  await waitFor(()=>expect(screen.getByRole('alert').textContent).toContain('already in use'));
});
it('disables unsupported Wayland shortcut configuration with its reason',async()=>{
  vi.mocked(backgroundStatus).mockResolvedValueOnce({trayAvailable:false,hotkeyAvailable:false,hotkeyError:'This desktop has no GlobalShortcuts portal',trayNote:'No tray',platform:'linux'});
  render(SettingsPanel,{close:vi.fn()});
  await waitFor(()=>expect(screen.getByText(/no GlobalShortcuts portal/)).toBeTruthy());
  expect((screen.getByLabelText('Global region shortcut') as HTMLInputElement).disabled).toBe(true);
  expect((screen.getByLabelText('Keep running in the tray/menu bar when the window is closed') as HTMLInputElement).checked).toBe(false);
  expect(screen.queryByLabelText('Hide Dock icon')).toBeNull();
});

it('saves a theme change at once, applies it and tells the editor', async () => {
  const changed = vi.fn();
  render(SettingsPanel, { close: vi.fn(), changed });
  await waitFor(() => expect(screen.getByText('Not chosen yet')).toBeTruthy());
  await fireEvent.change(screen.getByLabelText('Theme'), { target: { value: 'dark' } });
  await waitFor(() => expect(setPreferences).toHaveBeenCalledWith({ ...DEFAULT_PREFERENCES, theme: 'dark' }));
  await waitFor(() => expect(document.documentElement.dataset.theme).toBe('dark'));
  expect(changed).toHaveBeenCalledWith({ ...DEFAULT_PREFERENCES, theme: 'dark' });
});
it('shows saved preferences and saves the tool, export and capture ones', async () => {
  vi.mocked(getSettings).mockResolvedValue({ captureFolder: null, autoSave: false, ...DEFAULT_PREFERENCES, exportFormat: 'webp', toolWidth: 10, hideEditorOnCapture: false } as never);
  render(SettingsPanel, { close: vi.fn() });
  await waitFor(() => expect((screen.getByLabelText('Default export format') as HTMLSelectElement).value).toBe('webp'));
  expect((screen.getByLabelText('Default size') as HTMLSelectElement).value).toBe('10');
  const hide = screen.getByRole('switch', { name: 'Hide ScribbleCap while capturing' }) as HTMLInputElement;
  expect(hide.checked).toBe(false);
  await fireEvent.change(screen.getByLabelText('Default export format'), { target: { value: 'jpeg' } });
  await waitFor(() => expect(setPreferences).toHaveBeenLastCalledWith(expect.objectContaining({ exportFormat: 'jpeg', toolWidth: 10 })));
  await fireEvent.change(screen.getByLabelText('Default size'), { target: { value: '2' } });
  await waitFor(() => expect(setPreferences).toHaveBeenLastCalledWith(expect.objectContaining({ exportFormat: 'jpeg', toolWidth: 2 })));
  await fireEvent.click(hide);
  await waitFor(() => expect(setPreferences).toHaveBeenLastCalledWith(expect.objectContaining({ hideEditorOnCapture: true })));
});
it('puts a preference back and explains when it cannot be saved', async () => {
  vi.mocked(setPreferences).mockRejectedValueOnce(new Error('The settings folder is unavailable'));
  render(SettingsPanel, { close: vi.fn() });
  await waitFor(() => expect(screen.getByText('Not chosen yet')).toBeTruthy());
  await fireEvent.change(screen.getByLabelText('Theme'), { target: { value: 'light' } });
  await waitFor(() => expect(screen.getByRole('alert').textContent).toContain('settings folder is unavailable'));
  expect((screen.getByLabelText('Theme') as HTMLSelectElement).value).toBe('system');
  expect(document.documentElement.dataset.theme).toBeUndefined();
});
it('hiding the tray icon turns off the settings that need it', async () => {
  render(SettingsPanel, { close: vi.fn() });
  const tray = await screen.findByRole('switch', { name: 'Show menu bar icon' }) as HTMLInputElement;
  await waitFor(() => expect(tray.checked).toBe(true));
  await fireEvent.click(tray);
  await waitFor(() => expect(setPreferences).toHaveBeenCalledWith({ ...DEFAULT_PREFERENCES, showTrayIcon: false }));
  const keep = screen.getByLabelText('Keep running in the tray/menu bar when the window is closed') as HTMLInputElement;
  await waitFor(() => expect(keep.disabled).toBe(true));
  expect(keep.checked).toBe(false);
  expect((screen.getByLabelText('Hide Dock icon') as HTMLInputElement).disabled).toBe(true);
});
it('resets every setting only after a confirmation', async () => {
  vi.mocked(getSettings).mockResolvedValue({ captureFolder: '/shots', autoSave: true, ...DEFAULT_PREFERENCES, theme: 'dark' } as never);
  const changed = vi.fn();
  render(SettingsPanel, { close: vi.fn(), changed });
  await waitFor(() => expect(screen.getByText('/shots')).toBeTruthy());
  await fireEvent.click(screen.getByRole('button', { name: 'Reset to defaults…' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Cancel' }));
  expect(resetSettings).not.toHaveBeenCalled();
  await fireEvent.click(screen.getByRole('button', { name: 'Reset to defaults…' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Reset' }));
  await waitFor(() => expect(screen.getByText('Not chosen yet')).toBeTruthy());
  expect(resetSettings).toHaveBeenCalledOnce();
  expect((screen.getByLabelText('Theme') as HTMLSelectElement).value).toBe('system');
  expect(changed).toHaveBeenCalledWith(DEFAULT_PREFERENCES);
});
it('remembers the SVG resolution, and a reset restores it', async () => {
  setSvgDpi(96);
  render(SettingsPanel, { close: vi.fn() });
  const picker = screen.getByLabelText('SVG resolution') as HTMLSelectElement;
  expect(picker.value).toBe('96');
  expect(Array.from(picker.options, option => Number(option.value))).toEqual(SVG_DPI_CHOICES.map(choice => choice.dpi));
  await fireEvent.change(picker, { target: { value: '384' } });
  expect(svgDpi()).toBe(384);
  await fireEvent.click(screen.getByRole('button', { name: 'Reset to defaults…' }));
  await fireEvent.click(screen.getByRole('button', { name: 'Reset' }));
  await waitFor(() => expect(svgDpi()).toBe(DEFAULT_SVG_DPI));
  expect(picker.value).toBe(String(DEFAULT_SVG_DPI));
});
it('opens the third-party notices', async () => {
  const notices = vi.fn();
  render(SettingsPanel, { close: vi.fn(), notices });
  await fireEvent.click(screen.getByRole('button', { name: 'Third-party notices' }));
  expect(notices).toHaveBeenCalledOnce();
});
