import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, seed = '1', random = '500'] = process.argv.slice(2);
const path = 'src/renderer/voice-chat.ts';
const pin = JSON.parse(readFileSync(pinPath, 'utf8'))[path];
const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
for (const [range, lines] of Object.entries(pin)) {
  const [first, last] = range.split(':').map(Number);
  assert.equal(lines.length, last - first + 1);
  lines.forEach((line, i) => assert.equal(actual[first + i - 1], line, path + ':' + (first + i)));
}
const host = {};
const oracle = runInNewContext(stripTypeScriptTypes([
  '(() => {',
  'let phase, muted, held, bound, missingTimer; const generation = 0;',
  'const paneOfBound = () => host.session, paneSession = pane => pane;',
  'const voiceCardWaiting = () => host.card;',
  'const voiceListenState = () => host.speaking ? "speaking" : "idle";',
  'const stopReading = () => host.out = "StopReading";',
  'const openMic = () => { if (host.out === "NoChange") host.out = "OpenMic"; };',
  'const finishVoiceUtterance = () => host.out = "FinishUtterance";',
  'const mute = () => host.out = held ? "HoldAndMute" : "Mute";',
  'const finishWatch = () => { delete bound.watch; delete bound.requestId; };',
  'const failNotice = () => host.out = "Fail";',
  'const startReading = () => host.out = "Read";',
  'const readingState = () => host.reading;',
  'const cancelVoiceListening = () => {}, noticeText = () => "", afterReading = () => {};',
  'const readNotice = () => { host.out = "Notice"; return "unavailable"; };',
  'const scheduleRender = () => {};',
  'const window = {clearTimeout(){}, setTimeout(_, ms){ host.out = "Missing:" + (ms - 50); return 1; }};',
  'const Date = {now: () => host.elapsed};',
  ...['38:38', '51:61', '241:250', '363:379', '451:492'].map(range => pin[range].join('\n')),
  'return {repeated, autoBlock, tap, micState, advanceWatch, reset(p, m, b) { phase = p; muted = m; bound = b; held = false; }};',
  '})()',
].join('\n')), { host });

const cases = [];
const hex = s => 's' + Buffer.from(s).toString('hex');
function add(op, args, expected, perf = false, kd = false) {
  cases.push({ op, input: [op, ...args].join('\t'), expected: String(expected), perf, kd });
}

// Independent threshold specification for astral cases, with a scalar counterfactual.
function repeatSpec(text, width) {
  const keys = text.split(/[.?!。？！]/u).map(part => part.replace(/[\s,]/gu, ''));
  return keys.some((key, i) => width(key) >= 4 && keys.slice(0, i).filter(other => other === key).length >= 3);
}
function repeated(s, op = 'repeated_m', perf = false, kd = false) {
  const out = oracle.repeated(s);
  if (kd) {
    const utf16 = repeatSpec(s, key => Buffer.byteLength(key, 'utf16le') / 2);
    assert.equal(out, utf16);
    assert.notEqual(utf16, repeatSpec(s, key => Array.from(key).length));
  }
  add(op, [hex(s)], Number(out), perf, kd);
}
function auto(s, complete, card, attach, perf = false) {
  Object.assign(host, { card, session: { pendingAttachments: attach ? [{}] : [] } });
  const tags = { incomplete: 'Incomplete', repeated: 'Repeated', cardHeld: 'CardHeld', attachHeld: 'AttachHeld' };
  const result = oracle.autoBlock(s, complete);
  add('auto_block', [Number(complete), hex(s), Number(card), Number(attach)],
      result === null ? 'None' : tags[result.split('.').at(-1)], perf);
}

const phases = ['off', 'listening', 'holding', 'sending', 'reading'];
for (const phase of phases) {
  for (const muted of [false, true]) {
    oracle.reset(phase, muted);
    const state = oracle.micState();
    add('mic_state', [phase, Number(muted)], state, true);
    for (const speaking of [false, true]) {
      Object.assign(host, { speaking, out: 'NoChange' });
      oracle.reset(phase, muted);
      const handled = oracle.tap();
      assert.equal(handled, host.out !== 'NoChange');
      add('tap_step', [phase, Number(muted), Number(speaking)], handled ? host.out : 'Ignore', true);
    }
  }
}

const terminal = ['completed', 'failed', 'interrupted', 'unknown'];
function watch({ active = true, status = 'active', queued = false, reading = false, elapsed = 0,
  unknownSteer = false, approvals = [], noticed = [], route = 'direct', keep = false, perf = false }) {
  const requestId = 'req';
  const selected = status === 'absent' ? undefined : {
    id: route === 'direct' ? requestId : 'turn',
    merged: route === 'merged' ? [{ id: requestId }] : [],
    steers: route === 'steer' ? [{ id: requestId, status: unknownSteer ? 'unknown' : 'accepted' }] : [],
    approvals: approvals.map(([id, pending]) => ({ id, status: pending ? 'pending' : 'done' })),
    status,
  };
  const bound = { requestId: active ? requestId : '', since: 0,
    watch: keep ? selected.id : 'stale', noticed: new Set(noticed) };
  const decoy = { id: keep ? 'other' : 'stale', merged: keep ? [{ id: requestId }] : [], status: 'completed' };
  Object.assign(host, { elapsed, reading, out: 'NoChange',
    session: { turns: selected ? [decoy, selected] : [decoy], queue: queued ? [{ id: requestId }] : [] } });
  oracle.reset('listening', false, bound);
  oracle.advanceWatch();
  let out = host.out;
  const fallback = selected ? selected.id + ':waiting' : '';
  if (out === 'Notice') {
    const fresh = [...bound.noticed].find(id => !noticed.includes(id));
    const index = approvals.findIndex(([id, pending]) => pending && id === fresh);
    if (index < 0) assert.equal(fresh, fallback);
    out = index < 0 ? 'NoticeWaiting' : 'Notice:' + index;
  }
  if (out === 'NoChange' && active && !selected && queued) out = 'Wait';
  add('watch_step', [
    Number(active), status, Number(queued), Number(reading), elapsed,
    Number(route === 'steer' && unknownSteer), Number(noticed.includes(fallback)), approvals.length,
    ...approvals.flatMap(([id, pending]) => [hex(id), Number(pending)]), ...noticed.map(hex),
  ], out, perf);
}

for (const s of ['', 'abcd', 'abcd.abcd.abcd.', 'abcd.abcd.abcd.abcd',
  'abc.abc.abc.abc.', 'a,bcd? a bcd！ abcd。 abcd？', 'abcd,abcd,abcd,abcd',
  'abcd!abcd!abcd!abcd!', 'abcd。abcd。abcd。abcd。',
  'abcd？abcd？abcd？abcd？', 'abcd！abcd！abcd！abcd！', 'abcd?abcd?abcd?abcd?',
  '가나다라.가나다라.가나다라.가나다라.', 'abcd.abcd.abcd.abce',
  'a\u0085bcd.abcd.abcd.abcd', '😀a.😀a.😀a.😀a.',
]) repeated(s);
for (const space of ['\t', '\n', '\v', '\f', '\r', ' ', '\u00a0', '\u1680',
  ...Array.from({ length: 11 }, (_, i) => String.fromCharCode(0x2000 + i)),
  '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff']) {
  repeated('ab' + space + 'cd.abcd.abcd.abcd');
}
repeated('😀😀.😀😀.😀😀.😀😀', 'repeated_m', false, true);
repeated('😀ab.😀ab.😀ab.😀ab', 'repeated_m', false, true);
repeated('😀'.repeat(4000), 'repeated_l');
for (const s of ['', 'abcd.abcd.abcd.abcd', '짧은 문장. 짧은 문장?']) {
  for (const complete of [false, true]) for (const card of [false, true]) for (const attach of [false, true]) {
    auto(s, complete, card, attach, true);
  }
}
for (const elapsed of [-86400000, -1, 0, 9999, 10000, 10001, 86400000]) {
  for (const queued of [false, true]) watch({ status: 'absent', elapsed, queued, perf: elapsed === 9999 });
}
watch({ active: false, status: 'completed' });
for (const status of terminal) {
  watch({ status, reading: true, approvals: [['x', true]] });
  watch({ status, route: 'steer', unknownSteer: true });
}
watch({ status: 'completed', route: 'merged' });
watch({ route: 'merged', keep: true, approvals: [['kept', true]] });
watch({ status: 'waiting-approval' });
watch({ status: 'waiting-approval', noticed: ['req:waiting'] });
watch({ status: 'waiting-approval', approvals: [['x', true]], noticed: ['x'] });
watch({ status: 'waiting-approval', approvals: [['x', false]] });
watch({ status: 'waiting-approval', approvals: [['req:waiting', true]] });
watch({ status: 'waiting-approval', reading: true });
watch({ approvals: [['x', false], ['y', true], ['z', true]] });
watch({ approvals: [['x', true], ['y', true], ['z', true]], noticed: ['x'] });
watch({ approvals: [['x', true]], reading: true });
watch({ approvals: [['', true], ['x', true]] });
watch({ approvals: [['', true], ['x', true]], noticed: [''] });
for (const n of [0, 1, 16, 32, 64]) {
  const approvals = Array.from({ length: n }, (_, i) => ['id' + i, true]);
  watch({ approvals, noticed: approvals.slice(0, Math.max(0, n - 1)).map(([id]) => id), perf: true });
  watch({ approvals, noticed: approvals.map(([id]) => id), perf: true });
}

let state = Number(seed) >>> 0;
const next = n => ((state = (Math.imul(1664525, state) + 1013904223) >>> 0) >>> 8) % n;
const pick = xs => xs[next(xs.length)];
const statuses = ['absent', 'active', 'waiting-approval', ...terminal];
const chunks = ['abcd', '다섯글자', '😀ab', 'abc', 'a,b c d', 'a\u2003bcd', '', 'x\u0085yz'];
const marks = ['.', '?', '!', '。', '？', '！', ',', ' ', ''];
for (let i = 0; i < Number(random); ++i) {
  const s = Array.from({ length: next(40) }, () => pick(chunks) + pick(marks)).join('');
  repeated(s);
  auto(s, !!next(2), !!next(2), !!next(2));
  const ids = ['', 'x', 'y', 'z', '한글', '😀', 'req:waiting', 'turn:waiting'];
  watch({ active: next(8) !== 0, status: pick(statuses), queued: !!next(2), reading: !!next(2),
    elapsed: next(30001) - 10000, unknownSteer: next(5) === 0, route: pick(['direct', 'merged', 'steer']),
    approvals: Array.from({ length: next(65) }, () => [pick(ids), !!next(2)]),
    noticed: Array.from({ length: next(9) }, () => pick(ids)),
  });
}
for (const [op, length] of [['repeated_m', 400], ['repeated_l', 4000]]) {
  for (const n of [0, length >> 2, length >> 1, length]) {
    const unique = Array.from({ length: Math.ceil(n / 10) }, (_, i) => '문장漢字' + String(i).padStart(5, '0') + '。').join('');
    repeated(unique.slice(0, n), op, true);
    const tail = n ? '한글😀abcd。 '.repeat(4) : '';
    const prefix = unique.slice(0, Math.max(0, n - tail.length));
    repeated(prefix.slice(0, prefix.lastIndexOf('。') + 1) + tail, op, true);
  }
}
console.log(JSON.stringify(cases));
