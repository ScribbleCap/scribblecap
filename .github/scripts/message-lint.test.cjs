const { test } = require('node:test');
const assert = require('node:assert/strict');
const { checkSubject, checkCommit, lint } = require('./message-lint.cjs');

const pr = { requireRef: true };

test('accepts well-formed subjects with task ids or issues', () => {
  for (const s of [
    'Add Windows Graphics Capture backend (M4-2)',
    'Render text styles and step numbers with bundled glyph paths (M1-4b)',
    'Follow system light/dark, keep images fitted on resize (D1-D3)',
    'Fix crash when saving an empty document (#123)',
    'Mark M0-3 and M1-8 done in the roadmap (M0-3, M1-8)',
    'Embed editable documents in PNG, JPEG and WebP (M1-8)',
  ]) {
    assert.deepEqual(checkSubject(s, pr), { errors: [], warnings: [] }, s);
  }
});

test('rejects malformed subjects', () => {
  for (const s of [
    '',
    'feat: add capture (M4-2)',
    'fix(core): crash (#1)',
    'add capture backend (M4-2)',
    'Add capture backend. (M4-2)'.replace(' (M4-2)', '.'),
    'Added capture backend (M4-2)',
    'Adding capture backend (M4-2)',
    'Fixes capture backend (M4-2)',
    `Add ${'x'.repeat(70)} (M4-2)`,
    ' Add capture backend (M4-2)',
    '✨ Add capture backend (M4-2)',
  ]) {
    assert.notEqual(checkSubject(s, pr).errors.length, 0, JSON.stringify(s));
  }
});

test('missing reference fails PR titles but only warns on commits', () => {
  assert.equal(checkSubject('Fix typo in README', pr).errors.length, 1);
  const commit = checkSubject('Fix typo in README', { requireRef: false });
  assert.deepEqual([commit.errors.length, commit.warnings.length], [0, 1]);
});

test('commit body needs a blank line and wrapped lines, except URLs and trailers', () => {
  assert.deepEqual(checkCommit('Add thing (M1-1)\n\nWhy it matters.\n\nCo-Authored-By: A Very Long Name Indeed <someone.with.a.long.address@example.com>\n').errors, []);
  assert.deepEqual(checkCommit(`Add thing (M1-1)\n\nSee https://example.com/${'a'.repeat(80)}`).errors, []);
  assert.equal(checkCommit('Add thing (M1-1)\nbody').errors.length, 1);
  assert.equal(checkCommit(`Add thing (M1-1)\n\n${'word '.repeat(20)}`).errors.length, 1);
});

function fakeCore() {
  const calls = { error: [], warning: [], info: [], failed: [] };
  return {
    calls,
    error: m => calls.error.push(m), warning: m => calls.warning.push(m),
    info: m => calls.info.push(m), setFailed: m => calls.failed.push(m),
  };
}
const context = (title, login = 'someone') => ({
  payload: { pull_request: { title, user: { login }, base: { sha: 'b' }, head: { sha: 'h' } } },
});
const gitLog = entries => (cmd, args) => {
  assert.equal(cmd, 'git');
  assert.equal(args.at(-1), 'b..h');
  return entries.map(([sha, author, body]) => `${sha}\0${author}\0${body}\0`).join('\n');
};

test('lint checks the PR title and every non-bot commit', () => {
  const core = fakeCore();
  const ok = lint(context('Add capture (M4-2)'), core, gitLog([
    ['aaaaaaa1', 'Dev', 'Add capture (M4-2)\n'],
    ['bbbbbbb2', 'Dev', 'wip\n'],
    ['ccccccc3', 'dependabot[bot]', 'Bump serde from 1.0 to 1.1\n'],
  ]));
  assert.equal(ok, false);
  assert.ok(core.calls.error.every(m => m.startsWith('Commit bbbbbbb')));
  assert.equal(core.calls.failed.length, 1);
});

test('lint skips bot-authored PRs', () => {
  const core = fakeCore();
  assert.equal(lint(context('Bump serde from 1.0 to 1.1', 'dependabot[bot]'), core, assert.fail), true);
});
