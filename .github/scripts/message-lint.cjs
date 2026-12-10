// Checks PR titles and commit messages against docs/contributing/commits.md.
const { execFileSync } = require('node:child_process');

const MAX_SUBJECT = 72;
const MAX_BODY = 72;
// A roadmap task id (M4-2, M1-4b, D1-D3) or an issue (#123).
const REF = String.raw`(?:[A-Z]+\d+(?:-[A-Z]?\d+[a-z]?)*|#\d+)`;
const TRAILING_REF = new RegExp(String.raw`\(${REF}(?:(?:, | and )${REF})*\)$`);
const TYPE_PREFIX = /^[a-z]+(?:\([^)]*\))?!?:/i;
// Common non-imperative first words; "-ed"/"-ing" forms are caught generally.
const NON_IMPERATIVE = new Set([
  'adds', 'fixes', 'updates', 'removes', 'changes', 'implements', 'makes',
  'moves', 'renames', 'improves', 'refactors', 'bumps', 'uses', 'supports',
]);
const ALLOWED_ED_ING = new Set(['embed', 'need', 'feed', 'speed', 'seed', 'bring', 'string']);

// Returns { errors, warnings } for one subject line.
function checkSubject(subject, { requireRef }) {
  const errors = [];
  const warnings = [];
  if (!subject.trim()) return { errors: ['subject is empty'], warnings };
  if (subject !== subject.trim()) errors.push('subject has leading or trailing whitespace');
  if (subject.length > MAX_SUBJECT) errors.push(`subject is ${subject.length} characters; the limit is ${MAX_SUBJECT}`);
  if (TYPE_PREFIX.test(subject)) errors.push('subject must not start with a type prefix such as "feat:" or "fix:"');
  else if (!/^[A-Z]/.test(subject)) errors.push('subject must start with a capital letter (no emoji or lowercase)');
  if (/[.!?]$/.test(subject)) errors.push('subject must not end with punctuation');
  const first = subject.split(/\s/)[0].toLowerCase();
  if (NON_IMPERATIVE.has(first) || (/(?:ed|ing)$/.test(first) && !ALLOWED_ED_ING.has(first))) {
    errors.push(`subject must use the imperative mood ("${first}" -> e.g. "Add", "Fix")`);
  }
  if (!TRAILING_REF.test(subject)) {
    const message = 'subject should end with the roadmap task id or issue, e.g. "(M4-2)" or "(#123)"';
    (requireRef ? errors : warnings).push(message);
  }
  return { errors, warnings };
}

// Checks a full commit message: subject, blank line, wrapped body.
function checkCommit(message) {
  const lines = message.replace(/\r\n/g, '\n').replace(/\n+$/, '').split('\n');
  const result = checkSubject(lines[0], { requireRef: false });
  if (lines.length > 1 && lines[1] !== '') result.errors.push('second line must be blank');
  lines.slice(2).forEach((line, i) => {
    // URLs and trailers cannot always be wrapped.
    if (line.length > MAX_BODY && !/https?:\/\//.test(line) && !/^[\w-]+: /.test(line)) {
      result.errors.push(`body line ${i + 3} is ${line.length} characters; the limit is ${MAX_BODY}`);
    }
  });
  return result;
}

function isBot(login) {
  return /\[bot\]$/.test(login ?? '');
}

// Entry point for actions/github-script. Returns true when everything passes.
function lint(context, core, git = execFileSync) {
  const pr = context.payload.pull_request;
  if (!pr) return true;
  if (isBot(pr.user?.login)) {
    core.info(`Skipping messages from ${pr.user.login}.`);
    return true;
  }
  let ok = true;
  const report = (label, { errors, warnings }) => {
    for (const w of warnings) core.warning(`${label}: ${w}`);
    for (const e of errors) core.error(`${label}: ${e}`);
    if (errors.length) ok = false;
  };
  report(`PR title "${pr.title}"`, checkSubject(pr.title, { requireRef: true }));

  const log = git('git', ['log', '--no-merges', '--format=%H%x00%an%x00%B%x00', `${pr.base.sha}..${pr.head.sha}`], {
    encoding: 'utf8', maxBuffer: 16 * 1024 * 1024,
  }).split('\0');
  for (let i = 0; i + 2 < log.length; i += 3) {
    const sha = log[i].trim();
    if (isBot(log[i + 1])) continue;
    report(`Commit ${sha.slice(0, 7)}`, checkCommit(log[i + 2]));
  }
  if (!ok) core.setFailed('Commit or PR title rules not met: see docs/contributing/commits.md');
  return ok;
}

module.exports = { checkSubject, checkCommit, lint };
