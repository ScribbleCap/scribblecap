<script lang="ts">
  import { listen } from '@tauri-apps/api/event';
  import { backgroundStatus,setBackgroundSettings,type BackgroundStatus } from './background';
  import { onMount } from 'svelte';
  import { chooseCaptureFolder, getSettings, setAutoSave, type CaptureSettings } from './capture';
  import { applyTheme, preferencesOf, resetSettings, setPreferences, DEFAULT_PREFERENCES, TOOL_WIDTHS, type AppSettings, type Preferences } from './settings';
  import { DEFAULT_SVG_DPI, SVG_DPI_CHOICES, setSvgDpi, svgDpi } from './svg-dpi';
  let { close, changed, notices }: { close: () => void; changed?: (preferences: Preferences) => void; notices?: () => void } = $props();
  /** Kept on this device by svg-dpi.ts, not in the settings file. */
  let dpi = $state(svgDpi());
  function chooseDpi(next: number) { setSvgDpi(next); dpi = next; }
  let settings = $state<CaptureSettings>({ captureFolder: null, autoSave: false });
  let preferences = $state<Preferences>({ ...DEFAULT_PREFERENCES });
  let confirmReset = $state(false);
  function adopt(next: AppSettings) {
    settings = next; preferences = preferencesOf(next);
    hotkey = next.captureHotkey ?? hotkey; keepRunning = next.keepRunning ?? true; hideDock = next.hideDockIcon ?? false;
  }
  /** Saves one changed preference at once; a failure puts the saved value back. */
  async function prefer(change: Partial<Preferences>) {
    const before = preferences;
    preferences = { ...preferences, ...change }; error = '';
    try { adopt(await setPreferences(preferences)); applyTheme(preferences.theme); changed?.(preferences); }
    catch (cause) { preferences = before; fail(cause); }
  }
  async function reset() {
    confirmReset = false; error = '';
    try { adopt(await resetSettings()); chooseDpi(DEFAULT_SVG_DPI); applyTheme(preferences.theme); changed?.(preferences); status = await backgroundStatus(); }
    catch (cause) { fail(cause); }
  }
  let error = $state('');
  let status = $state<BackgroundStatus>({trayAvailable:false,hotkeyAvailable:false,hotkeyError:null,trayNote:null,platform:''});
  let hotkey = $state('CmdOrCtrl+Shift+Digit2');
  let keepRunning = $state(true), hideDock = $state(false);
  let saving = $state(false);
  import { trapTab } from './focus-trap';
  let closeButton: HTMLButtonElement;
  let dialog: HTMLDivElement;
  const fail = (cause: unknown) => { error = cause instanceof Error ? cause.message : String(cause); };
  onMount(() => {
    closeButton.focus();
    getSettings().then(adopt).catch(fail);
    backgroundStatus().then(next => status=next).catch(fail);
    let mounted=true;let stop:(()=>void)|undefined;
    void listen<BackgroundStatus>('background-status',event=>{status=event.payload;}).then(unlisten=>{if(mounted)stop=unlisten;else unlisten();}).catch(fail);
    return()=>{mounted=false;stop?.();};
  });
  async function change() {
    error = '';
    try { settings = await chooseCaptureFolder(); } catch (cause) { fail(cause); }
  }
  async function toggle(event: Event) {
    const input = event.currentTarget as HTMLInputElement;
    error = '';
    try { settings = await setAutoSave(input.checked); } catch (cause) { fail(cause); }
    input.checked = settings.autoSave;
  }
  async function saveBackground() {
    saving=true;error='';
    try {adopt(await setBackgroundSettings(hotkey,keepRunning,hideDock));status=await backgroundStatus();}
    catch(cause){fail(cause);}finally{saving=false;}
  }
  function onKey(event: KeyboardEvent) {
    if (event.key === 'Escape') { event.preventDefault(); event.stopPropagation(); close(); }
    else trapTab(event, dialog);
  }
</script>
<div class="scrim">
  <div class="panel" bind:this={dialog} role="dialog" aria-modal="true" aria-label="Settings" tabindex="-1" onkeydown={onKey}>
    <h2>Settings</h2>
    {#if error}<p class="problem" role="alert">{error}</p>{/if}
    <div class="settings-grid">
    <section class="settings-group" aria-label="Appearance and tools">
    <h3>Appearance</h3>
    <div class="setting"><label for="theme"><strong>Theme</strong></label>
      <select id="theme" value={preferences.theme} onchange={(event) => prefer({ theme: event.currentTarget.value as Preferences['theme'] })}>
        <option value="system">Match system</option><option value="light">Light</option><option value="dark">Dark</option>
      </select></div>
    <h3>Tools</h3>
    <div class="setting"><label for="tool-color"><strong>Default colour</strong></label>
      <input id="tool-color" type="color" value={preferences.toolColor} onchange={(event) => prefer({ toolColor: event.currentTarget.value })} /></div>
    <div class="setting"><label for="tool-width"><strong>Default size</strong></label>
      <select id="tool-width" value={preferences.toolWidth} onchange={(event) => prefer({ toolWidth: Number(event.currentTarget.value) })}>
        {#each TOOL_WIDTHS as size (size)}<option value={size}>{size} px</option>{/each}
      </select></div>
    </section>
    <section class="settings-group" aria-label="Files and capture">
    <h3>Opening</h3>
    <div class="setting"><div><label for="svg-resolution"><strong>SVG resolution</strong></label><span id="svg-hint" class="wrap">Used for the next SVG you open, drop or paste.</span></div>
      <select id="svg-resolution" aria-describedby="svg-hint" value={dpi} onchange={(event) => chooseDpi(Number(event.currentTarget.value))}>
        {#each SVG_DPI_CHOICES as choice (choice.dpi)}<option value={choice.dpi}>{choice.label}</option>{/each}
      </select></div>
    <h3>Saving</h3>
    <div class="setting"><div><label for="export-format"><strong>Default export format</strong></label><span id="export-hint" class="wrap">Export opens on this format. Save always writes an editable PNG.</span></div>
      <select id="export-format" aria-describedby="export-hint" value={preferences.exportFormat} onchange={(event) => prefer({ exportFormat: event.currentTarget.value as Preferences['exportFormat'] })}>
        <option value="png">PNG</option><option value="jpeg">JPEG</option><option value="webp">WebP</option>
      </select></div>
    <h3>Capture</h3>
    <div class="setting">
      <div><strong id="folder-label">Capture save folder</strong><span class="folder" title={settings.captureFolder ?? undefined}>{settings.captureFolder ?? 'Not chosen yet'}</span></div>
      <button aria-describedby="folder-label" onclick={change}>Change…</button>
    </div>
    <div class="setting">
      <div><strong id="auto-save-label">Auto-save captures</strong><span id="auto-save-hint">Save each new capture to the folder above as soon as it is taken.</span></div>
      <input type="checkbox" role="switch" aria-labelledby="auto-save-label" aria-describedby="auto-save-hint" checked={settings.autoSave} onchange={toggle} />
    </div>
    <div class="setting">
      <div><strong id="hide-editor-label">Hide ScribbleCap while capturing</strong><span id="hide-editor-hint" class="wrap">Turn off to include the editor window in a capture.</span></div>
      <input type="checkbox" role="switch" aria-labelledby="hide-editor-label" aria-describedby="hide-editor-hint" checked={preferences.hideEditorOnCapture} onchange={(event) => prefer({ hideEditorOnCapture: event.currentTarget.checked })} />
    </div>
    </section>
    <section class="settings-group" aria-label="Background and app">
    <h3>Background</h3>
    <div class="setting">
      <div><strong id="tray-icon-label">Show {status.platform === 'macos' ? 'menu bar' : 'tray'} icon</strong><span id="tray-icon-hint" class="wrap">Without it, closing the window quits ScribbleCap{status.platform === 'macos' ? ' and the Dock icon stays visible' : ''}.</span></div>
      <input type="checkbox" role="switch" aria-labelledby="tray-icon-label" aria-describedby="tray-icon-hint" checked={preferences.showTrayIcon && status.trayAvailable} disabled={!status.trayAvailable} onchange={(event) => prefer({ showTrayIcon: event.currentTarget.checked })} />
    </div>
    <form onsubmit={(event)=>{event.preventDefault();void saveBackground();}}>
      <div class="setting"><label for="capture-hotkey"><strong>Global region shortcut</strong></label><input id="capture-hotkey" bind:value={hotkey} disabled={!status.hotkeyAvailable || saving} /></div>
      <p class="help">Use modifiers and a key, for example CmdOrCtrl+Shift+Digit2. The shortcut works while another app is focused.</p>
      {#if status.hotkeyDescription}<p class="help">Registered shortcut: {status.hotkeyDescription}</p>{/if}
      {#if status.hotkeyError}<p class="problem" role="status">{status.hotkeyError}</p>{/if}
      <div class="setting"><label for="keep-running">Keep running in the tray/menu bar when the window is closed</label><input id="keep-running" type="checkbox" checked={keepRunning && status.trayAvailable && preferences.showTrayIcon} disabled={!status.trayAvailable || !preferences.showTrayIcon || saving} onchange={(event)=>keepRunning=event.currentTarget.checked} /></div>
      {#if status.trayNote}<p class="help">{status.trayNote}</p>{/if}
      {#if status.platform==='macos'}<div class="setting"><label for="hide-dock">Hide Dock icon</label><input id="hide-dock" type="checkbox" checked={hideDock && preferences.showTrayIcon} disabled={!status.trayAvailable || !preferences.showTrayIcon || saving} onchange={(event)=>hideDock=event.currentTarget.checked} /></div>{/if}
      <button type="submit" disabled={saving}>Apply background settings</button>
    </form>
    <h3>About</h3>
    <div class="setting"><span class="wrap">Licences of the software in ScribbleCap.</span><button onclick={notices}>Third-party notices</button></div>
    </section>
    </div>
    <div class="row">
      {#if confirmReset}
        <span class="confirm" role="alert">Reset every setting, including the capture folder and shortcut?</span>
        <button onclick={reset}>Reset</button><button onclick={() => confirmReset = false}>Cancel</button>
      {:else}
        <button class="reset" onclick={() => confirmReset = true}>Reset to defaults…</button>
      {/if}
      <button bind:this={closeButton} onclick={close}>Close</button>
    </div>
  </div>
</div>
<style>
  .scrim { position: fixed; inset: 0; z-index: 20; display: grid; place-items: center; background: rgb(0 0 0 / .35); }
  .panel { width: min(72rem, calc(100vw - 2rem)); padding: 1.2rem 1.4rem; background: var(--surface); color: var(--ink); border: 1px solid var(--line); border-radius: .7rem; box-shadow: 0 8px 30px rgb(0 0 0 / .3); }
  .settings-grid { display: grid; grid-template-columns: repeat(3, minmax(0, 1fr)); gap: 1.4rem; }
  .settings-group { min-width: 0; }
  @media (max-width: 70rem) { .settings-grid { grid-template-columns: repeat(2, minmax(0, 1fr)); } }
  @media (max-width: 48rem) { .settings-grid { grid-template-columns: 1fr; gap: .5rem; } .panel { width: min(30rem, calc(100vw - 2rem)); } }
  h2 { margin: 0 0 .8rem; font-size: 1rem; }
  .setting { display: flex; align-items: center; justify-content: space-between; gap: 1rem; padding: .6rem 0; border-top: 1px solid var(--line); }
  .setting div { display: grid; gap: .15rem; min-width: 0; }
  .setting span { color: var(--ink-2); font-size: .8rem; overflow: hidden; text-overflow: ellipsis; white-space: nowrap; }
  .setting #auto-save-hint { white-space: normal; }
  .problem { margin: 0 0 .6rem; padding: .4rem .6rem; color: var(--error-ink); background: var(--error-bg); border-radius: .4rem; font-size: .8rem; }
  .help { font-size:.8rem;color:var(--ink-2);white-space:normal; }
  .panel {max-height:90dvh;overflow:auto;}
  h3 { margin: .9rem 0 .2rem; font-size: .75rem; font-weight: 600; color: var(--ink-2); text-transform: uppercase; letter-spacing: .04em; }
  .setting .wrap { white-space: normal; }
  select, input[type='color'] { font: inherit; font-size: 12px; min-height: 28px; color: var(--ink); background: var(--surface); border: 1px solid var(--line); border-radius: 6px; }
  .row { display: flex; justify-content: flex-end; align-items: center; gap: .5rem; margin-top: .6rem; flex-wrap: wrap; }
  .reset { margin-right: auto; } .confirm { margin-right: auto; font-size: .8rem; }
</style>
