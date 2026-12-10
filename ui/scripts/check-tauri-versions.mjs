import process from 'node:process';
import { log } from 'node:console';
import { readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { resolve, dirname } from 'node:path';

export function assertTauriVersions(rust, javascript) {
  const minor = version => /^\d+\.\d+/.exec(version)?.[0];
  if (!minor(rust) || minor(rust) !== minor(javascript)) {
    throw new Error(`Tauri versions must share a major/minor: Rust ${rust}, @tauri-apps/api ${javascript}. Update the compatible stack together.`);
  }
}
export function lockedTauriVersion(lockfile) {
  const packages = lockfile.split('[[package]]').filter(block => /^name = "tauri"$/m.test(block));
  if (packages.length !== 1) throw new Error('Expected one resolved Tauri runtime in Cargo.lock.');
  const version = /^version = "([^"]+)"$/m.exec(packages[0])?.[1];
  if (!version) throw new Error('Tauri version is missing from Cargo.lock.');
  return version;
}
if (process.argv[1] && resolve(process.argv[1]) === fileURLToPath(import.meta.url)) {
  const ui = resolve(dirname(fileURLToPath(import.meta.url)), '..');
  const api = JSON.parse(readFileSync(resolve(ui, 'node_modules/@tauri-apps/api/package.json'), 'utf8'));
  assertTauriVersions(lockedTauriVersion(readFileSync(resolve(ui, '../Cargo.lock'), 'utf8')), api.version);
  log('Tauri Rust/API major and minor versions match.');
}
