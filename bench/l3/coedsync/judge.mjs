import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Runs the exact Lair lines (src/backend/coedit.ts commit / replacement / recheck / sweep, assembled into
// `class Coedit { .. }` and sha256-checked by run.py) with host stubs and prints the cases as JSON
// [{label, input, expected}]. Stubs: COEDIT_HISTORY_MAX (2000) and COEDIT_PEER_TIMEOUT_MS (45000) from
// shared/comments-types.ts:14,17; a ChangeSet that records `ChangeSet.of` (the port returns {from, to, insert} and
// the host builds the set); Date.now (per case); scopeRole answers per peer; deps.emit; run / deliverPeers / settle.
// Known differences: none in the judged domain (lone surrogates cannot reach a Rust str; clock values within ±2^53).
const [source, seedText, randomText] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';

const ChangeSet = { of: (spec, length) => ({ spec, length }) };
let clock = 0;
const FakeDate = { now: () => clock };
const javascript = stripTypeScriptTypes(readFileSync(source, 'utf8'), { mode: 'strip' });
const Coedit = new Function('ChangeSet', 'COEDIT_HISTORY_MAX', 'COEDIT_PEER_TIMEOUT_MS', 'Date', 'message',
  javascript + '\nreturn Coedit;')(ChangeSet, 2000, 45000, FakeDate, String);

const cases = [];
const add = (label, fields, expected) => cases.push({ label, input: fields.join('\t'), expected: String(expected) });

// commit: the window part. `changes` is a stub whose apply keeps the doc; the history array is real.
function commit(label, before, version, base) {
  const c = new Coedit({});
  const buf = { doc: 'd', aiText: 'x', history: new Array(before).fill(0), version, historyBase: base };
  c.commit(buf, { toJSON: () => [], apply: doc => doc }, 'client');
  const drop = before + 1 - buf.history.length;
  if (buf.aiText !== undefined) throw new Error('aiText kept');
  add(label, ['W', before + 1, version, base], `${buf.version},${drop},${buf.historyBase}`);
}

function replace(label, old, next) {
  const c = new Coedit({});
  const got = c.replacement({ doc: { toString: () => old } }, next);
  let expected = '~';
  if (got !== undefined) {
    const { from, to, insert } = got.spec;
    if (got.length !== old.length || old.slice(0, from) + insert + old.slice(to) !== next) throw new Error('bad change ' + label);
    expected = `${from},${to},${hex(insert)}`;
  }
  add(label, ['R', hex(old), hex(next)], expected);
}

// Peer token: kind (O/P), role digit (0 owner, 1 editor, 2 viewer), answer digit (0 gone, 1 stale, 2 editor, 3 viewer).
const ROLES = ['owner', 'editor', 'viewer'];
const ANSWERS = [undefined, 'stale', 'editor', 'viewer'];
async function recheck(label, tokens) {
  const emitted = [];
  const c = new Coedit({ emit: d => emitted.push(d) });
  const list = tokens.map((t, i) => ({ clientId: 'c' + i, audience: 'dev' + i,
    actor: { kind: t[0] === 'P' ? 'participant' : 'owner', key: 'k' + i, personId: 'p' + i }, role: ROLES[+t[1]], answer: +t[2] }));
  const asked = [];
  c.scopeRole = async actor => { const i = +actor.key.slice(1); asked.push(i); return ANSWERS[list[i].answer]; };
  const buf = { docId: 'doc', projectId: 'p1', peers: new Map(list.map(p => [p.clientId, p])) };
  const before = list.map(p => p.role);
  const stale = new Set();
  const changed = await c.recheck(buf, stale);
  const removed = list.map((p, i) => i).filter(i => !buf.peers.has('c' + i));
  const closed = emitted.map(d => {
    if (d.event.kind !== 'closed' || d.event.reason !== 'scope' || d.deviceIds.length !== 1) throw new Error('bad emit ' + label);
    return +d.deviceIds[0].slice(3);
  });
  if (closed.join() !== removed.join()) throw new Error('closed events differ from removals ' + label);
  const set = list.map((p, i) => i).filter(i => !removed.includes(i) && list[i].role !== before[i]).map(i => `${i}:${list[i].role}`);
  const show = v => (v.length ? v.join('+') : '-');
  add(label, ['K', tokens.length, ...tokens], `${show(removed)}|${show(set)}|${show([...stale].map(id => +id.slice(1)))}|${changed}`);
}

async function sweep(label, now, lasts) {
  const c = new Coedit({ log: () => {} });
  const buf = { peers: new Map(lasts.map((t, i) => ['c' + i, { clientId: 'c' + i, lastSeen: t }])) };
  const runs = [];
  let delivered = 0;
  c.byKey = new Map([['b', buf]]);
  c.run = (b, fn) => { const p = fn(); runs.push(p); return p; };
  c.deliverPeers = async () => { delivered++; };
  c.settle = async () => {};
  clock = now;
  c.sweep();
  await Promise.all(runs);
  const gone = lasts.map((t, i) => i).filter(i => !buf.peers.has('c' + i));
  if ((delivered > 0) !== (gone.length > 0)) throw new Error('changed flag ' + label);
  add(label, ['S', now, lasts.length, ...lasts], gone.length ? gone.join('+') : '-');
}

// Seeded generator (mulberry32).
let seed = Number(seedText) >>> 0;
const rand = () => { seed = (seed + 0x6d2b79f5) >>> 0; let t = seed; t = Math.imul(t ^ (t >>> 15), t | 1); t ^= t + Math.imul(t ^ (t >>> 7), t | 61); return ((t ^ (t >>> 14)) >>> 0) / 4294967296; };
const pick = arr => arr[Math.floor(rand() * arr.length)];
const int = n => Math.floor(rand() * n);

// Text pieces: ASCII, 2-byte, 3-byte, and astral characters, some sharing a high surrogate (U+1F600..U+1F60F share
// D83D; U+1F680 and U+1F400 have D83D too, U+1F400 / U+1F600 differ in code point bit 9; U+20000 / U+10000 do not), so split-pair prefix and suffix steps are reached.
const CHARS = ['a', 'b', 'c', ' ', '\n', 'é', 'ß', '한', '글', '€', '\u{1F600}', '\u{1F601}', '\u{1F60F}', '\u{1F680}', '\u{1F400}', '\u{20000}', '\u{10000}', '\u{10FFFF}', '\uFFFF'];
const text = n => Array.from({ length: n }, () => pick(CHARS)).join('');

const MAX = 9007199254740991;
for (const before of [0, 1, 5, 1998, 1999, 2000, 2001, 2005, 4000]) {
  for (const version of [0, 1, 1999, MAX - 1]) {
    for (const base of [0, 3, 2000, MAX - 5000]) commit(`commit ${before} ${version} ${base}`, before, version, base);
  }
}
for (let r = 0; r < Number(randomText) / 10; r++) commit(`commit random ${r}`, int(2100), int(1e9), int(1e9));

const fixed = [
  ['', ''], ['', 'a'], ['a', ''], ['abc', 'abc'], ['abc', 'abd'], ['abc', 'xbc'], ['abc', 'axc'], ['aaa', 'aa'], ['aa', 'aaa'],
  ['abab', 'ab'], ['ab', 'abab'], ['\u{1F600}', '\u{1F601}'], ['\u{1F600}', '\u{1F601}\u{1F600}'], ['\u{1F601}\u{1F600}', '\u{1F600}'],
  ['x\u{1F600}y', 'x\u{1F601}y'], ['x\u{1F600}y', 'x\u{20000}y'], ['\u{1F600}\u{1F600}', '\u{1F600}'], ['\u{1F600}', '\u{1F600}\u{1F600}'],
  ['\u{1F600}a\u{1F600}', '\u{1F600}\u{1F600}'], ['한글', '한국글'], ['é', 'e'], ['e', 'é'], ['\u{1F600}', '\u{1F680}'],
  ['\u{1F600}\u{1F601}', '\u{1F601}'], ['\u{1F601}', '\u{1F600}\u{1F601}'], ['a\u{1F600}', 'a\u{1F601}\u{1F600}'],
  ['\u{1F600}x', '\u{1F601}\u{1F600}x'], ['\uFFFF\u{10000}', '\u{10000}'], ['\u{10FFFF}', '\u{10FFFE}'], ['\u{1F400}', '\u{1F600}'], ['x\u{1F400}', 'x\u{1F600}\u{1F400}'],
];
fixed.forEach(([a, b], i) => replace(`replace fixed ${i}`, a, b));
for (let r = 0; r < Number(randomText); r++) {
  const old = text(int(12));
  let next;
  const mode = int(5);
  if (mode === 0) next = text(int(12));
  else if (mode === 1) next = old;
  else {
    const chars = Array.from(old);
    const at = int(chars.length + 1);
    const del = mode === 2 ? 0 : int(chars.length - at + 1);
    const ins = mode === 4 ? '' : text(1 + int(3));
    next = [...chars.slice(0, at), ins, ...chars.slice(at + del)].join('');
  }
  replace(`replace random ${r}`, old, next);
}

const pending = [];
const TOKENS = [];
for (const k of 'OP') for (const role of '012') for (const ans of '0123') TOKENS.push(k + role + ans);
pending.push(recheck('recheck empty', []));
for (const t of TOKENS) pending.push(recheck('recheck one ' + t, [t]));
for (let r = 0; r < Number(randomText) / 4; r++) {
  pending.push(recheck(`recheck random ${r}`, Array.from({ length: int(10) }, () => pick(TOKENS))));
}

const NOW = 1_700_000_000_000;
pending.push(sweep('sweep empty', NOW, []));
for (const d of [0, 1, 44_999, 45_000, 45_001, 90_000, -5]) pending.push(sweep(`sweep edge ${d}`, NOW, [NOW - d]));
pending.push(sweep('sweep extremes', MAX, [-MAX, MAX, MAX - 45_000, MAX - 45_001, 0]));
pending.push(sweep('sweep low now', -MAX, [-MAX, -MAX + 1, MAX]));
for (let r = 0; r < Number(randomText) / 4; r++) {
  const now = NOW + int(1e6);
  pending.push(sweep(`sweep random ${r}`, now, Array.from({ length: int(10) }, () => now - int(90_002) + 1)));
}

await Promise.all(pending);
process.stdout.write(JSON.stringify(cases));
