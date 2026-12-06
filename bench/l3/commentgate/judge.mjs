import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

// Every executable line is compared to this snapshot before stripping TS types.
const ranges = JSON.parse(readFileSync(new URL('./ranges.json', import.meta.url), 'utf8'));
const lines = readFileSync(join(process.argv[2], 'src/backend/comments.ts'), 'utf8').split(/\r?\n/);
function extract(from) {
  const expected = ranges[from];
  expected.forEach((line, index) => assert.equal(lines[from + index - 1], line, 'comments.ts:' + (from + index)));
  return expected.join('\n').replace(/^export /gm, '');
}
const prelude = [35, 38, 45, 54, 58, 82, 93, 99, 108].map(extract).join('\n');
const methods = [171, 174, 178, 190, 264, 284, 305].map(extract).join('\n');
const source = prelude + '\nclass Comments {\n' + methods + '\n}\n';
const api = new Function('COMMENT_BODY_MAX', 'COMMENT_QUOTE_MAX', 'COMMENT_CONTEXT_MAX',
  'wire', 'WireError', 'AI_RESULT_BYTES', 'bytesOf', 'pageOf', 'clipChars', 'redactProviderKeys',
  stripTypeScriptTypes(source) + '\nreturn { id, text, count, hash: s => HASH.test(s), collabActor, moveRenamedComments, messageAnchor, documentAnchor, bodyOf, Comments };'
)(4000, 500, 32, key => key, class extends Error {}, 10, item => item.bytes,
  (all, offset) => ({ items: all.slice(offset), offset }), (s, n) => {
    const end = s.charCodeAt(n - 1);
    return s.slice(0, end >= 0xd800 && end <= 0xdbff ? n - 1 : n);
  }, s => s);

const cases = [];
function add(label, op, args, oracle, shared = false) {
  let expected;
  try { expected = oracle() ?? null; }
  catch (e) {
    const keys = ['originUnknown', 'anchorUnknown', 'bodyEmpty', 'bodyTooLong', 'viewOnlyDevice', 'policyViewer'];
    const key = keys.find(key => e.message.endsWith('.' + key));
    if (!key) throw e;
    expected = { error: key };
  }
  cases.push({ label, op, args, expected, shared });
}
const id = '01234567-89ab-cdef-ABCD-0123456789ab';
const other = id.toLowerCase();
for (const [i, value] of [id, id.toUpperCase(), '', id + '\n', id.replace('-', '_'), 'g' + id.slice(1), id.slice(1), null].entries())
  add('id-' + i, 'id', [value], () => api.id(value), typeof value === 'string');
let seed = 43;
for (let i = 0; i < 96; i++) {
  seed = (Math.imul(1664525, seed) + 1013904223) >>> 0;
  const at = seed % id.length;
  const c = 'Aaz09-/é'[seed >>> 29];
  const value = id.slice(0, at) + c + id.slice(at + 1);
  add('id-random-' + i, 'id', [value], () => api.id(value), true);
}
for (const [i, value] of ['a'.repeat(64), 'A'.repeat(64), 'a'.repeat(63), 'a'.repeat(64) + '\n'].entries())
  add('hash-' + i, 'hash', [value], () => api.hash(value), true);
for (const [i, value] of ['', 'a', '😀', 'éé', '😀a', '한글', null].entries())
  for (const max of [0, 1, 2, 3])
    add('text-' + i + '-' + max, 'text', [value, max], () => api.text(value, max), typeof value === 'string');
for (const value of [0, 1, -1, 1.5, 1e9, 1e9 + 1, null])
  add('count-' + value, 'count', [value], () => api.count(value), Number.isInteger(value));
for (const [i, value] of [null, '', ' ', '\t\n', '\uFEFF\u2000', '\u0085', '\u001c', '\u200b', '\u180e', ' a ',
  'a'.repeat(4000), 'a'.repeat(4001), '😀'.repeat(2000), '😀'.repeat(2001), ' '.repeat(4001),
  ' '.repeat(1048576), 'x'.repeat(1048576)].entries())
  add('body-' + i, 'body', [value], () => api.bodyOf(value), true);

const owner = { kind: 'owner', key: 'k', place: '', readOnly: true };
const editor = { projectId: id, role: 'editor' };
const viewer = { projectId: id, role: 'viewer' };
const participant = { kind: 'participant', key: 'k', personId: 'p', name: '', access: [editor, viewer] };
for (const [i, value] of [
  null, [], owner, { ...owner, readOnly: 1 }, { ...owner, place: 'x'.repeat(201) },
  { ...owner, key: '😀'.repeat(50) }, { ...owner, key: '😀'.repeat(51) },
  { ...owner, key: '' }, { kind: 'alien', key: 'k' },
  participant, { ...participant, personId: '' }, { ...participant, name: '😀'.repeat(101) },
  { ...participant, access: null }, { ...participant, access: [{ ...editor, role: 'admin' }] },
  { ...participant, access: [...Array(999).fill(editor), null] },
  { ...participant, access: [...Array(1000).fill(viewer), null] },
].entries()) add('actor-' + i, 'actor', [value], () => api.collabActor(value));

const quote = { quote: 'x', prefix: '', suffix: '' };
const doc = { ...quote, version: null, from: 0, to: 1, line: 0 };
for (const [i, value] of [undefined, null, quote, { ...quote, quote: '😀'.repeat(250) }, { ...quote, quote: '😀'.repeat(251) },
  { ...quote, prefix: 'x'.repeat(33) }, { ...quote, suffix: false }].entries())
  add('message-' + i, 'message', [value !== undefined, value], () => api.messageAnchor(value));
for (const [i, value] of [undefined, null, doc, { ...doc, version: undefined }, { ...doc, version: 'a'.repeat(64), bufferVersion: 0 },
  { ...doc, version: 'A'.repeat(64) }, { ...doc, from: 2 }, { ...doc, from: -1 }, { ...doc, to: 1.5 },
  { ...doc, to: 1e9, line: 1e9 }, { ...doc, line: 1e9 + 1 }, { ...doc, bufferVersion: null },
  { ...doc, suffix: 'x'.repeat(33) }].entries()) {
  add('document-' + i, 'document', [value !== undefined, value], () => api.documentAnchor(value));
  if (value && Number.isInteger(value.line) && api.count(value.line)) {
    add('line-' + i, 'line', [value.line], () => api.documentAnchor({ ...doc, line: value.line }).line, true);
  }
}

const gate = policy => Object.assign(new api.Comments(), { deps: { viewerComment: () => policy } });
for (const writable of [false, true])
  add('write-' + writable, 'write', [writable], () => { gate().needWrite(writable); return true; }, true);
for (const [i, actor] of [owner, participant, { ...participant, access: [viewer, editor] }].entries()) {
  for (const project of [id, other, '', null]) for (const policy of [false, true, null]) {
    add('viewer-' + i + '-' + project + '-' + policy, 'viewer', [actor, project, policy], () => gate(policy).viewerBlocked(actor, project));
    add('policy-' + i + '-' + project + '-' + policy, 'policy', [actor, project, policy], () => {
      gate(policy).needPolicy(actor, project); return true;
    });
  }
  for (const author of [{ kind: 'owner', place: 'elsewhere' }, { kind: 'participant', personId: 'p' }, { kind: 'participant', personId: 'P' }])
    add('author-' + i + '-' + (author.personId ?? 'owner'), 'author', [actor, author], () => gate().sameAuthor(actor, author), true);
}
for (const [from, to] of [['dir/old', 'other/new'], ['old', 'new'], ['😀/old', '한/새'], ['parent/old', '/'], ['/old', 'x']])
  add('rename-' + from, 'rename', [from, to], () => {
    let result;
    api.moveRenamedComments(from, to, (_, target) => { result = target; return 1; }, assert.fail);
    return result;
  }, true);

for (const [total, offset, size] of [[0, 0, 0], [3, 0, 10], [3, 1, 9], [3, 3, 0], [3, 5, 0], [8, 0, 11], [8, 0, 0]]) {
  const host = gate();
  host.deps.store = { listCommentThreadHeads: () => Array.from({ length: total }, () => ({})), threadComments: () => [] };
  host.view = () => ({});
  host.summary = () => ({ bytes: size });
  const page = host.summaryPage(owner, {}, offset, true);
  add('next-' + [total, offset, size], 'next', [total, offset, page.threads.length], () => page.nextOffset, true);
  // The fake pageOf returns all reads so we can observe the inclusive read budget.
  add('read-' + [total, offset, size], 'reads', [total, offset, size, 10], () => page.threads.length, true);
}
for (const units of [0, 999, 1000, 1001, 2000]) {
  const page = gate().commentsPage({ id: 't', comments: [{ body: 'x'.repeat(units) }] }, 0);
  add('clip-' + units, 'clip', [units, 1000], () => page.comments[0].bodyTruncated === true, true);
}
for (const [i, [createdAt, resolvedAt, comments, shown]] of [
  ['1', undefined, [], []],
  ['1', '9', [{ createdAt: '3', editedAt: '8' }], [{ body: 'one' }]],
  ['2', '3', [{ createdAt: '1', deletedAt: '9' }, { createdAt: '4' }], [{ body: 'hidden', deleted: true }, { body: 'next' }]],
  ['', '', [{ createdAt: '😀', editedAt: '\ue000' }], [{ body: 'x'.repeat(200) }]],
].entries()) add('summary-' + i, 'summary', [createdAt, resolvedAt, comments, shown], () => {
  const { updatedAt, preview, commentCount } = gate().summary({ comments }, { id: 't', createdAt, resolvedAt, comments: shown });
  return { updatedAt, preview, commentCount };
});

process.stdout.write(JSON.stringify(cases));
