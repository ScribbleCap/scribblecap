import { test } from 'node:test';
import assert from 'node:assert/strict';
import { assertTauriVersions, lockedTauriVersion } from '../../ui/scripts/check-tauri-versions.mjs';
test('allows compatible patch releases but rejects the actual mismatched main combination', () => {
  assert.doesNotThrow(() => assertTauriVersions('2.12.7','2.12.5'));
  assert.throws(() => assertTauriVersions('2.12.7','2.13.0'), /Update the compatible stack together/);
});
test('reads the resolved runtime rather than a different Tauri package', () => {
  assert.equal(lockedTauriVersion('[[package]]\nname = "tauri-build"\nversion = "2.8.0"\n[[package]]\nname = "tauri"\nversion = "2.12.7"\n'), '2.12.7');
  assert.throws(() => lockedTauriVersion('[[package]]\nname = "tauri-build"\nversion = "2.8.0"\n'));
});
