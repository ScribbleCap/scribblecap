const { test } = require('node:test');
const assert = require('node:assert/strict');
const { mkdtempSync, mkdirSync, writeFileSync, readdirSync, existsSync } = require('node:fs');
const { execFileSync, spawnSync } = require('node:child_process');
const { createHash } = require('node:crypto');
const os = require('node:os');
const path = require('node:path');

const script = path.join(__dirname, 'libheif-source.py');

function setup(checksum) {
  const root = mkdtempSync(path.join(os.tmpdir(), 'libheif-source-'));
  const port = path.join(root, 'port');
  mkdirSync(port);
  const upstream = path.join(root, 'upstream.tar.gz');
  writeFileSync(upstream, 'upstream source');
  const sha = checksum ?? createHash('sha512').update('upstream source').digest('hex');
  writeFileSync(path.join(port, 'vcpkg.json'), JSON.stringify({ name: 'libheif', version: '9.8.7' }));
  writeFileSync(path.join(port, 'portfile.cmake'), `vcpkg_from_github(REPO strukturag/libheif SHA512 ${sha})\n`);
  writeFileSync(path.join(port, 'fix.diff'), 'patch');
  return { port, upstream, out: path.join(root, 'out') };
}

test('the source archive holds the upstream source, our patches and the build scripts', () => {
  const { port, upstream, out } = setup();
  execFileSync('python3', [script, port, out, '--upstream', upstream]);
  assert.deepEqual(readdirSync(out), ['libheif-9.8.7-source.tar.gz']);
  const names = execFileSync('tar', ['-tzf', path.join(out, 'libheif-9.8.7-source.tar.gz')], { encoding: 'utf8' });
  for (const name of ['libheif-9.8.7.tar.gz', 'port/portfile.cmake', 'port/fix.diff', 'build/bundle-libheif.sh', 'build/vcpkg-triplets/', 'README.txt']) {
    assert.ok(names.includes(`libheif-9.8.7-source/${name}`), `${name} missing from\n${names}`);
  }
});

test('a source that is not the one we built is refused', () => {
  const { port, upstream, out } = setup('0'.repeat(128));
  const result = spawnSync('python3', [script, port, out, '--upstream', upstream], { encoding: 'utf8' });
  assert.notEqual(result.status, 0);
  assert.match(result.stderr, /checksum/);
  assert.ok(!existsSync(out));
});
