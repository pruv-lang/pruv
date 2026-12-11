// Compare the checked source cuts without importing the backend service.
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [work, copy, seedArg, countArg] = process.argv.slice(2);
const pin = 'fc7754176';
function source(path, hash) {
  const blob = copy
    ? readFileSync(join(copy, path))
    : execFileSync('git', ['-C', process.env.LAIR_REPO ?? join(process.env.HOME, 'Projects/lair'), 'show', `${pin}:${path}`]);
  assert.equal(createHash('sha256').update(blob).digest('hex'), hash, path);
  return (first, last) => blob.toString('utf8').split('\n').slice(first - 1, last).join('\n');
}

const decision = source('src/backend/attachment-pick.ts', 'e95d5fa37ff9ac9c6a21a8762ff0edaa2af82fbb86e6753a4545acde11d1151b');
const common = source('src/backend/requests/common.ts', '087ed24574e6e90557854ef9f787ff1b265e870adafcf084cde008727621e888');
const wire = source('src/shared/i18n/wire.ts', '22c11805f4389ccf19c39683332e55212c1fd8f6bee85bdce210b4204ba2a3ad');
const pick = decision(11, 19);
const upload = decision(22, 25);
const find = decision(31, 38);

function compile({ s = pick, u = upload, f = find } = {}) {
  const cut = [common(71, 71), wire(31, 34), wire(187, 195), s, u, decision(28, 28), f].join('\n');
  const code = stripTypeScriptTypes(cut.replaceAll('export ', ''));
  return new Function(`${code}\nreturn { selectedAttachments, uploadedAttachment, findUpload, identifier, WireError };`)();
}
const oracle = compile();
const sessionKey = 'abcdef00-0000-0000-0000-000000000001';
const otherSession = 'abcdef00-0000-0000-0000-000000000002';
const uploadKey = '00000000-abcd-0000-0000-000000000001';
const noUpload = '00000000-abcd-0000-0000-000000000002';
const zero = '00000000-0000-0000-0000-000000000000';
const rawIds = [
  sessionKey, sessionKey.toUpperCase(), otherSession, uploadKey, uploadKey.toUpperCase(),
  noUpload, zero, null, 42, false, {}, [], '', 'bogus', `${uploadKey.slice(0, -1)}g`, uploadKey + '\n',
  uploadKey.replace('ab', 'ａｂ'), uploadKey.replace('-', '_'),
];

const attachment = (id, uploadId, ms) => ({ id, uploadId, scene: { ms } });
const batch = (...attachments) => ({ attachments });
const session = (pendingAttachments, queue = [], turns = []) => ({ pendingAttachments, queue, turns });
const staged = [
  attachment('a', uploadKey, 11), attachment('a', uploadKey, 12),
  attachment('b', undefined, 21), attachment('probe-stored', zero, 31),
];
const q = [batch(), batch(attachment('q1', uploadKey, 41), attachment('q2', uploadKey, 42)), batch(attachment('q3', uploadKey, 43))];
const t = [batch(attachment('t1', uploadKey, 51)), batch(attachment('t2', uploadKey, 52))];
const stocked = session(staged, q, t);
const queued = session([], q, t);
const sent = session([], [], t);
const empty = session(undefined, undefined, [batch()]);
const oldest = [batch(attachment('uppercase-stored', uploadKey.toUpperCase(), 61))];
const links = [['', []], ['send', [attachment('linked', undefined, 71), attachment('linked', undefined, 72)]]];
const P = (label, ids, request, shared = links, current = stocked) => ({ label, op: 'P', ids, request, shared, current });
const U = (label, current, key) => ({ label, op: 'U', current, key });
const F = (label, sid, key, sessions = [[sessionKey, stocked]]) => ({ label, op: 'F', sid, key, sessions });

const fixed = [
  P('absent-request-with-links', ['a', 'a', 'b']),
  P('empty-request-empty-override', ['a'], ''),
  P('empty-request-has-nonempty-link', ['a'], '', [['', links[1][1]]]),
  P('missing-linked-key', ['b', 'a'], 'absent'),
  P('linked-list-order-and-mutation', ['missing'], 'send'),
  P('missing-after-success', ['a', 'missing']),
  P('missing-pending-field', ['a'], undefined, [], empty),
  P('default-id-list', undefined, undefined),
  P('empty-id-list', [], undefined),
  P('unicode-and-empty-staged-ids', ['말', '', '말'], '', [], session([attachment('말', undefined, 1), attachment('', '', 2)])),
  U('pending-before-queue-before-sent', stocked, uploadKey),
  U('queue-first-within-and-across-batches', queued, uploadKey),
  U('sent-first', sent, uploadKey),
  U('missing-upload', stocked, noUpload),
  U('direct-lookup-is-case-sensitive', session([], oldest, t), uploadKey.toUpperCase()),
  U('direct-lookup-probe-is-not-special', stocked, zero),
  F('normalize-uppercase-upload', sessionKey, uploadKey.toUpperCase()),
  F('session-case-sensitive-miss', sessionKey.toUpperCase(), uploadKey),
  F('session-case-sensitive-hit', sessionKey.toUpperCase(), uploadKey, [[sessionKey.toUpperCase(), stocked]]),
  F('session-absent', otherSession, uploadKey),
  F('upload-absent', sessionKey, noUpload),
  F('probe-with-stored-match', sessionKey, zero),
  F('probe-does-not-invent-session', otherSession, zero),
  F('session-number', 42, uploadKey),
  F('upload-null', sessionKey, null),
  F('upload-array', sessionKey, [uploadKey]),
  F('bad-upload-format-before-session-lookup', otherSession, uploadKey + '\n'),
  F('malformed-session', 'wrong', uploadKey),
];

let state = Number(seedArg) >>> 0;
function rand(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const take = xs => xs[rand(xs.length)];
const randomFiles = () => Array.from({ length: rand(6) }, () =>
  attachment(take(['a', 'b', 'c', '', '말']), take([undefined, uploadKey, noUpload, zero, uploadKey.toUpperCase()]), rand(700)));
const randomRows = () => Array.from({ length: rand(4) }, () => rand(4) ? batch(...randomFiles()) : {});
const randomSession = () => session(rand(5) ? randomFiles() : undefined, rand(5) ? randomRows() : null, randomRows());
function generated(index) {
  const label = `seed-${index}`;
  const current = randomSession();
  switch (index % 3) {
    case 0:
      return P(label, rand(5) ? Array.from({ length: rand(6) }, () => take(['a', 'b', 'c', '', '말'])) : undefined,
        take([undefined, '', 'send', 'miss']), rand(3) ? [['', randomFiles()], ['send', randomFiles()]] : [], current);
    case 1:
      return U(label, current, take([uploadKey, noUpload, zero, uploadKey.toUpperCase(), '']));
    default:
      return F(label, rand(2) ? sessionKey : take(rawIds), rand(2) ? uploadKey : take(rawIds),
        rand(4) ? [[otherSession, randomSession()], [sessionKey, current]] : []);
  }
}

const text = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const optional = s => s === undefined ? '-' : text(s);
const raw = s => typeof s === 'string' ? text(s) : '-';
const pack = (items, encode) => [items.length, ...items.flatMap(encode)];
const words = items => items.join(' ');
const file = a => [text(a.id), optional(a.uploadId), a.scene.ms];
const row = b => pack(b.attachments ?? [], file);
const current = s => [...pack(s.pendingAttachments ?? [], file), ...pack(s.queue ?? [], row), ...pack(s.turns, row)];
const shared = links => pack(links, ([key, files]) => [text(key), ...pack(files, file)]);
const sessions = entries => pack(entries, ([key, value]) => [text(key), ...current(value)]);
const error = thrown => ['error', text(thrown.i18n.key), text(thrown.message),
  Object.hasOwn(thrown.i18n, 'args') ? 'args' : '-', thrown.code !== undefined ? text(thrown.code) : '-'];

function fixture(c) {
  if (c.op === 'P') return words(['P', ...current(c.current), ...pack(c.ids ?? [], id => [text(id)]), optional(c.request), ...shared(c.shared)]);
  if (c.op === 'U') return words(['U', ...current(c.current), text(c.key)]);
  return words(['F', ...sessions(c.sessions), raw(c.sid), raw(c.key)]);
}

function evaluate(api, original) {
  const c = structuredClone(original);
  if (c.op === 'P') {
    let outcome;
    try {
      const files = api.selectedAttachments(c.current, c.ids, c.request, new Map(c.shared));
      outcome = ['ok', ...pack(files, file)];
      if (files.length) files[0].scene.ms = -43;
      outcome.push(...pack(files, file));
    } catch (thrown) {
      if (!(thrown instanceof api.WireError)) throw thrown;
      outcome = error(thrown);
    }
    return words([...outcome, '|', ...current(c.current), ...shared(c.shared)]);
  }
  if (c.op === 'U') {
    const result = api.uploadedAttachment(c.current, c.key);
    return words([...(result === undefined ? ['none'] : ['file', ...file(result)]), '|', ...current(c.current)]);
  }
  let outcome;
  try {
    const result = api.findUpload(new Map(c.sessions), c.sid, c.key);
    outcome = result === null ? ['null'] : ['found', optional(result.attachmentId ?? undefined)];
  } catch (thrown) {
    if (!(thrown instanceof api.WireError)) throw thrown;
    outcome = error(thrown);
  }
  return words([...outcome, '|', ...sessions(c.sessions)]);
}

function auxiliary(c) {
  if (c.op === 'U') {
    const files = c.current.pendingAttachments ?? [];
    const target = oracle.uploadedAttachment(session(files), c.key);
    return words(['index', target === undefined ? '-' : files.indexOf(target)]);
  }
  if (c.op === 'F') {
    const valid = s => typeof s === 'string' && oracle.identifier.test(s);
    return words(['uuid', Number(valid(c.sid)), Number(valid(c.key)), valid(c.key) ? text(c.key.toLowerCase()) : '-']);
  }
  return '-';
}

function change(text, from, to) {
  assert.equal(text.split(from).length, 2, from);
  return text.replace(from, to);
}
const mutants = [
  ['ignore_empty_link_override', { s: change(pick, 'if (linked)', 'if (linked?.length)') }],
  ['linked_without_request', { s: change(pick, 'requestId === undefined ? undefined : shared?.get(requestId)', "shared?.get(requestId ?? '')") }],
  ['skip_missing_pending', { s: change(change(pick, 'if (!file) throw new WireError(wire(\'wireRequests.service.stagedAttachMissing\'), \'이 대화의 대기 첨부를 찾을 수 없어. 전송하지 않았어.\');', 'if (!file) return undefined;'), '  });', '  }).filter(Boolean);') }],
  ['share_result_aliases', { s: change(change(pick, 'structuredClone(linked)', 'linked'), 'structuredClone(file)', 'file') }],
  ['turns_first', { u: change(upload, '...(session.pendingAttachments ?? []), ...(session.queue ?? []).flatMap(item => item.attachments ?? []), ...session.turns.flatMap(turn => turn.attachments ?? [])', '...session.turns.flatMap(turn => turn.attachments ?? []), ...(session.pendingAttachments ?? []), ...(session.queue ?? []).flatMap(item => item.attachments ?? [])') }],
  ['lowercase_session', { f: change(find, 'sessions.get(sessionId)', 'sessions.get(sessionId.toLowerCase())') }],
  ['skip_upload_normalization', { f: change(find, 'uploadId.toLowerCase()', 'uploadId') }],
  ['collapse_nulls', { f: change(find, 'if (!session) return null;', 'if (!session) return { attachmentId: null };') }],
  ['scan_zero_uuid', { f: change(find, 'if (uploadId === VISIBILITY_PROBE_UPLOAD) return { attachmentId: null };', '') }],
];
for (const [name, edit] of mutants) {
  const mutant = compile(edit);
  const killers = fixed.filter(c => evaluate(mutant, c) !== evaluate(oracle, c)).map(c => c.label);
  assert.ok(killers.length, `surviving mutant: ${name}`);
  console.log(`mutant ${name}: ${killers.join(', ')}`);
}

const cases = [...fixed, ...Array.from({ length: Number(countArg) }, (_, i) => generated(i))];
const write = (filename, lines) => writeFileSync(join(work, filename), lines.join('\n') + '\n');
write('cases.txt', cases.map(fixture));
write('expected.txt', cases.map(c => evaluate(oracle, c)));
write('auxiliary.txt', cases.map(auxiliary));
write('labels.txt', cases.map(c => c.label));
console.log(`oracle: ${fixed.length} fixed + ${Number(countArg)} seeded (seed ${seedArg}), 3 source hashes`);
