const { test } = require('node:test');
const assert = require('node:assert/strict');
const { readFileSync } = require('node:fs');
const { execFileSync } = require('node:child_process');
const path = require('node:path');

test('the release dependency pin names the upstream commit, not its annotated tag', () => {
  const script = readFileSync(path.join(__dirname, 'bundle-libheif.sh'), 'utf8');
  const tag = /^vcpkg_tag=([^\s]+)$/m.exec(script)?.[1];
  const commit = /^vcpkg_commit=([a-f0-9]{40})$/m.exec(script)?.[1];
  assert.ok(tag, 'release script must declare its vcpkg tag');
  assert.ok(commit, 'release script must pin a full commit SHA');
  const ref = `refs/tags/${tag}`;
  const output = execFileSync('git', ['ls-remote', 'https://github.com/microsoft/vcpkg.git', ref, `${ref}^{}`], { encoding: 'utf8', timeout: 30000 });
  const refs = new Map(output.trim().split('\n').filter(Boolean).map(line => {
    const [sha, name] = line.split(/\s+/);
    return [name, sha];
  }));
  assert.ok(refs.has(ref), 'the pinned release tag must exist');
  assert.equal(commit, refs.get(`${ref}^{}`) ?? refs.get(ref), 'the release script verifies and checks out the peeled commit');
});
