import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [lairCopy, casesPath, expectedPath] = process.argv.slice(2);
const [header, ...excerpt] = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8')
  .split('\n');
assert.equal(header, '// @source src/server/host-controller.ts 32-43,45-58');
const [, sourcePath, ranges] = header.match(/^\/\/ @source (\S+) (\S+)$/);
const source = readFileSync(join(lairCopy, sourcePath), 'utf8').split('\n');
const pinnedLines = ranges.split(',').flatMap(range => {
  const [first, last] = range.split('-').map(Number);
  return source.slice(first - 1, last);
});
assert.deepEqual(excerpt, [...pinnedLines, ''], 'Lair excerpt differs from pinned source lines');
const { closedBackupOutcome, closedRequestMessage } = runInNewContext(
  stripTypeScriptTypes(excerpt.join('\n')) + '\n({closedBackupOutcome, closedRequestMessage})',
);

const kindCodes = new Map([[undefined, 0], ['aborted', 1], ['failed', 2], ['unknown', 3]]);
const flags = [false, true];
const kinds = [undefined, '', 'aborted', 'failed', 'unknown', 'x', 'Aborted'];
const longFolder = '백업 폴더 ' + 'x'.repeat(186);
assert.equal(Buffer.byteLength(longFolder), 200);
const folders = [undefined, '', 'short', longFolder];
const deletions = [undefined, true, false];
const details = [undefined, '', 'd', 'detail '.repeat(40)];
const errors = [undefined, '', 'e', '서버 오류 '.repeat(40)];
const hex = value => Buffer.from(value ?? '', 'utf8').toString('hex');
const cases = [];
const expected = [];
const counts = { kind: 0, source: 0, message: 0 };

function add(entry, args, output) {
  cases.push([entry, ...args].map(value => typeof value === 'boolean' ? Number(value) : value).join('\t'));
  expected.push(output);
  counts[entry]++;
}

function evaluate(item, confirmed) {
  const { backup, deferredError: error, deferredOutcome: outcome } = item;
  const { kind, folder, deleted, detail } = outcome ?? {};
  const result = closedBackupOutcome(item, { confirmed });
  const kindCode = kindCodes.get(result?.kind);
  assert.notEqual(kindCode, undefined);
  add('kind', [backup, error !== undefined, hex(kind), confirmed], kindCode);

  // When error and detail share text, the selected kind resolves the collision.
  let causeCode = 0;
  if (result?.kind === 'failed') {
    assert.notEqual(error, undefined);
    assert.equal(result.cause, error);
    causeCode = 1;
  } else if (result?.cause !== undefined) {
    assert.equal(result.kind, 'unknown');
    assert.ok(detail);
    assert.equal(result.cause, detail);
    causeCode = 2;
  }
  add('source', [kindCode, Boolean(detail)], causeCode);
  add('message', [error !== undefined, hex(error), hex(kind), hex(folder), Boolean(deleted),
    detail !== undefined, hex(detail), confirmed], 'm' + hex(closedRequestMessage(item, { confirmed })));
}

function* product(domains, prefix = []) {
  if (domains.length === 0) {
    yield prefix;
    return;
  }
  const [domain, ...rest] = domains;
  for (const value of domain) yield* product(rest, [...prefix, value]);
}

for (const [backup, kind, folder, deleted, detail, error, confirmed] of
  product([flags, kinds, folders, deletions, details, errors, flags])) {
  evaluate({ backup, deferredError: error, deferredOutcome: { kind, folder, deleted, detail } }, confirmed);
}
for (const [backup, error, confirmed] of product([flags, errors, flags])) {
  evaluate({ backup, deferredError: error }, confirmed);
}

// Cause-source ABI rows include values the kind entry cannot produce.
for (const [kind, detailNonempty] of product([[-1, 0, 1, 2, 3, 4], flags])) {
  add('source', [kind, detailNonempty], kind === 2 ? 1 : Number(kind === 3 && detailNonempty) * 2);
}

// Reach the byte limit in each text slot, including actual copies and concatenations.
const limit = 'x'.repeat(1048576);
for (const [kind, folder, detail, error] of [
  [limit, '', undefined, 'e'],
  ['aborted', limit, undefined, undefined],
  ['failed', '', limit, undefined],
  ['failed', '', '', limit],
  ['x', '', undefined, limit],
]) {
  evaluate({ backup: true, deferredError: error, deferredOutcome: { kind, folder, deleted: true, detail } }, true);
}

let state = 0x51a1c105;
function random() {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return state >>> 0;
}
const pick = values => values[random() % values.length];
function randomText() {
  return Array.from({ length: random() % 65 }, () => pick(['a', '한', '🚀', '\0', '\t', '\n', ' '])).join('');
}
for (let i = 0; i < 4096; i++) {
  const text = randomText();
  evaluate({
    backup: pick(flags),
    deferredError: pick([...errors, text]),
    deferredOutcome: {
      kind: pick([...kinds, text]), folder: pick([...folders, text]),
      deleted: pick(deletions), detail: pick([...details, text]),
    },
  }, pick(flags));
}

writeFileSync(casesPath, cases.join('\n') + '\n');
writeFileSync(expectedPath, expected.join('\n') + '\n');
console.log('Node judge: ' + Object.entries(counts).map(([entry, count]) => count + ' ' + entry).join(', '));
