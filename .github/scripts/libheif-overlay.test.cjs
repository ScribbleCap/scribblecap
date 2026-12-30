const { test } = require('node:test');
const assert = require('node:assert/strict');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const { spawnSync } = require('node:child_process');

function fixture(t) {
  const root = fs.mkdtempSync(path.join(os.tmpdir(), 'scribblecap-port-test-'));
  t.after(() => fs.rmSync(root, { recursive: true, force: true }));
  const source = path.join(root, 'source');
  fs.mkdirSync(source);
  const manifest = {
    name: 'libheif', dependencies: ['libde265', { name: 'vcpkg-cmake', host: true }],
    'default-features': ['hevc'], features: { aom: { dependencies: ['aom'] } },
  };
  fs.writeFileSync(path.join(source, 'vcpkg.json'), JSON.stringify(manifest));
  fs.writeFileSync(path.join(source, 'portfile.cmake'), 'OPTIONS\n        -DWITH_DAV1D=OFF\n');
  fs.writeFileSync(path.join(source, 'original.patch'), 'keep pinned upstream patches\n');
  return { source, output: path.join(root, 'overlay'), manifest };
}
function run({ source, output }) {
  return spawnSync('python3', [path.join(__dirname, 'make-libheif-overlay.py'), source, output], { encoding: 'utf8' });
}
test('release overlay removes mandatory HEVC, keeps AVIF and leaves upstream unchanged', t => {
  const data = fixture(t);
  const result = run(data);
  assert.equal(result.status, 0, result.stderr);
  const overlay = JSON.parse(fs.readFileSync(path.join(data.output, 'vcpkg.json')));
  assert.deepEqual(overlay.dependencies, [{ name: 'vcpkg-cmake', host: true }]);
  assert.deepEqual(overlay['default-features'], []);
  assert.deepEqual(overlay.features.aom.dependencies, ['aom']);
  const options = fs.readFileSync(path.join(data.output, 'portfile.cmake'), 'utf8');
  assert.match(options, /-DWITH_LIBDE265=OFF/);
  assert.match(options, /-DWITH_LIBDE265_PLUGIN=OFF/);
  assert.deepEqual(JSON.parse(fs.readFileSync(path.join(data.source, 'vcpkg.json'))), data.manifest);
  assert.equal(fs.readFileSync(path.join(data.output, 'original.patch'), 'utf8'), 'keep pinned upstream patches\n');
});
test('an unexpected upstream dependency layout fails before creating an overlay', t => {
  const data = fixture(t);
  data.manifest.dependencies = [];
  fs.writeFileSync(path.join(data.source, 'vcpkg.json'), JSON.stringify(data.manifest));
  const result = run(data);
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /review its HEVC dependencies/);
  assert.equal(fs.existsSync(data.output), false);
});
