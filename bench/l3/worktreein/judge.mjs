import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import fs from 'node:fs';
import path from 'node:path';
import { isDeepStrictEqual } from 'node:util';

const [lair, rangesFile, fixture, ...outputs] = process.argv.slice(2);
// The pinned Lair lines are cut from the copy by number and checked by sha256 (run.py RANGES); none are stored here.
const files = new Map();
const cuts = JSON.parse(fs.readFileSync(rangesFile, 'utf8')).map(([file, first, last, digest]) => {
  if (!files.has(file)) {
    const lines = fs.readFileSync(path.join(lair, file), 'utf8').split(/\r?\n/);
    if (lines.at(-1) === '') lines.pop();
    files.set(file, lines);
  }
  const lines = files.get(file).slice(first - 1, last);
  assert.equal(createHash('sha256').update(lines.join('\n')).digest('hex'), digest, `${file}:${first}-${last}`);
  return {file, lines};
});
const readersFile = 'src/backend/inputs/worktrees.ts';
assert.equal(files.get(readersFile).length, 129, readersFile);

const v = {
  string: () => x => typeof x === 'string',
  boolean: () => x => typeof x === 'boolean',
  literal: value => x => value === x,
  picklist: values => x => values.includes(x),
  regex: pattern => x => pattern.test(x),
  minLength: min => x => x.length >= min,
  maxLength: max => x => x.length <= max,
  check: predicate => predicate,
  pipe: (...checks) => x => checks.every(check => check(x)),
  optional: check => x => x === undefined || check(x),
  object: entries => x => x !== null && typeof x === 'object' &&
    Object.entries(entries).every(([key, check]) => check(x[key])),
  is: (schema, value) => schema(value),
};
// Limits, the identifier pattern and the shared schemas first, then the readers file without its header and imports.
const source = [
  ...cuts.filter(c => c.file !== readersFile).flatMap(c => c.lines),
  ...files.get(readersFile).slice(7),
].join('\n')
  .replace(/^export const /gm, 'const ')
  .replace(/^export function fits\(schema: v\.GenericSchema, value: unknown\): boolean/m, 'function fits(schema, value)')
  .replace(/\(max: number,/g, '(max,')
  .replace(/ as (?:'[^']+'(?: \| '[^']+')*|string|boolean)/g, '')
  .replace(/ satisfies InputReaders<WorktreesInputKind>;/, ';');
const readers = new Function('v', source + '\nreturn WORKTREES_INPUTS;')(v);

const shapes = {
  'worktree-status': [['worktreeId']],
  'worktree-prep-view': [['action', 'sourceRoot'], ['action', 'worktreeId'], ['action', 'cwd']],
  'worktree-prep': [['action', 'sourceRoot', 'command'], ['action', 'sourceRoot', 'hash'], ['action', 'worktreeId']],
  'worktree-merge-view': [['action', 'worktreeId']],
  'worktree-merge': [['action', 'worktreeId', 'method', 'message', 'expectHead'], ['action', 'worktreeId'], ['action', 'worktreeId', 'discard', 'deleteBranch']],
  'copy-view': [['action', 'worktreeId']],
  'copy-change': [['action', 'worktreeId', 'expect'], ['action', 'worktreeId', 'discard']],
  'branch-view': [['action', 'folder'], ['action', 'worktreeId'], ['action', 'worktreeId', 'path'],
    ['action', 'sessionId'], ['action', 'sessionId', 'path', 'after'],
    ['action', 'sessionId', 'delegationId', 'attemptId'], ['action', 'sessionId', 'delegationId', 'attemptId', 'path']],
  'branch-change': [['action', 'folder', 'name'], ['action', 'folder', 'name']],
};

// A required text field that is not a string travels as empty text: every predicate on those rejects empty text.
const text = x => typeof x === 'string' ? Buffer.from(x).toString('hex') || '-' : '-';
const optional = x => `${Number(typeof x === 'string')} ${text(x)}`;
const field = x => `${x === undefined ? 0 : typeof x === 'string' ? 1 : 2} ${text(x)}`;
const boolean = x => typeof x === 'boolean' ? 1 + Number(x) : 0;
const encode = {
  'worktree-status': r => [text(r.worktreeId)],
  'worktree-prep-view': r => [text(r.action), text(r.sourceRoot), text(r.worktreeId), text(r.cwd)],
  'worktree-prep': r => [text(r.action), text(r.sourceRoot), optional(r.command), text(r.hash), text(r.worktreeId)],
  'worktree-merge-view': r => [text(r.action), text(r.worktreeId)],
  'worktree-merge': r => [text(r.action), text(r.worktreeId), text(r.method), optional(r.message), text(r.expectHead), boolean(r.discard), boolean(r.deleteBranch), optional(r.planStepToken)],
  'copy-view': r => [text(r.action), text(r.worktreeId)],
  'copy-change': r => [text(r.action), text(r.worktreeId), text(r.expect), boolean(r.discard)],
  'branch-view': r => [text(r.action), text(r.folder), text(r.worktreeId), text(r.path), text(r.sessionId), field(r.turnId), text(r.after), text(r.delegationId), text(r.attemptId)],
  'branch-change': r => [text(r.action), text(r.folder), optional(r.name), field(r.from)],
};
const cases = JSON.parse(fs.readFileSync(fixture, 'utf8'));
const clip = (_, value) => typeof value === 'string' && value.length > 80
  ? {prefix: value.slice(0, 40), utf16Length: value.length}
  : value;
if (outputs[0] === '--wire') {
  fs.writeFileSync(outputs[1], cases.map(([kind, r]) => [kind, ...encode[kind](r)].join(' ')).join('\n') + '\n');
} else {
  const expected = cases.map(([kind, r]) => readers[kind](r));
  const reports = outputs.map(file => {
    const answers = fs.readFileSync(file, 'utf8').trimEnd().split('\n').map(line => JSON.parse(line));
    assert.equal(answers.length, cases.length, file);
    let differences = 0;
    const examples = [];
    answers.forEach(([code, keepStep, keepTurn, keepFrom], i) => {
      const [kind, r] = cases[i];
      const fields = shapes[kind][code - 1];
      assert.ok(code === 0 || fields, `invalid verdict ${code} for ${kind}`);
      const got = code === 0 ? undefined : {kind};
      if (got) {
        for (const field of fields) got[field] = r[field];
        if (keepStep) got.planStepToken = r.planStepToken;
        if (keepTurn) got.turnId = r.turnId;
        if (keepFrom) got.from = r.from;
      }
      if (!isDeepStrictEqual(got, expected[i]) || (code === 0 && (keepStep || keepTurn || keepFrom))) {
        differences++;
        if (examples.length < 4) examples.push({i, kind, r, got: got ?? null, expected: expected[i] ?? null});
      }
    });
    return {differences, examples};
  });
  process.stdout.write(JSON.stringify(reports, clip));
}
