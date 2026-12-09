// LMAP-VW judge: Lair src/remote/phone-events.ts at ef6c8adb0 (dedupeWatchIds, wantsText1, textFor), exact line cuts run as
// Lair with host stubs. Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is the same cuts
// (no known differences: every row must agree).
// Host scope (both lanes alike): the watch list's element types (the packet carries `typeof id === 'string'` and the text, ""
// for any other value), the EventConn record (the packet carries structured, contract as an integer and more.browser as a
// boolean) and the stored item texts; the host reads the picked text itself (the port returns which one).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join as pathJoin } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const PE = 'src/remote/phone-events.ts', PIN = 'ef6c8adb0';
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const files = Object.fromEntries([PE].map(f => [f, read(f).split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(PE, 36, 'function dedupeWatchIds(list: unknown[]): string[] | null {'); expect(PE, 43, '}');
expect(PE, 134, 'function wantsText1(conn: EventConn, type: string): boolean {'); expect(PE, 136, '}');
expect(PE, 139, 'function textFor(conn: EventConn, type: string, item:'); expect(PE, 145, '}');
const CUTS = [[PE, 36, 43], [PE, 134, 136], [PE, 139, 145]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n');
const EXPORTS = 'return {dedupeWatchIds, textFor};';
const lane = c => new Function(`${stripTypeScriptTypes(c)}\n${EXPORTS}`)();
const LAIR = lane(code), SPEC = lane(code);

// ---- packet / answer tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (typeof v === 'string' ? T(v) : '-');
const listText = v => (v === null ? 'N' : `L ${v.length}${v.map(s => ' ' + T(s)).join('')}`);

// ---- random inputs (xorshift, seeded) ----
let st = BigInt(Number(values.seed) * 2654435761 + 1) & 0xffffffffffffffffn;
const rnd = () => { st ^= (st << 13n) & 0xffffffffffffffffn; st ^= st >> 7n; st ^= (st << 17n) & 0xffffffffffffffffn; return Number(st % 1000003n) / 1000003; };
const int = n => Math.floor(rnd() * n);
const pick = list => list[int(list.length)];
const CH = ['a', 'b', '1', '-', ' ', '가', '😀', 'é', '\u0000'];
const word = n => { let s = ''; for (let i = 0; i < n; i++) s += pick(CH); return s; };

function dedupeCase(list) {
  const spec = listText(SPEC.dedupeWatchIds(list)), lair = listText(LAIR.dedupeWatchIds(list));
  const fields = [String(list.length), ...list.map(id => `${B(typeof id === 'string')} ${T(typeof id === 'string' ? id : '')}`)];
  return {spec, lair, tag: '-', packet: `dd ${fields.join(' ')}`};
}
function textCase(conn, kind, item) {
  const c = {structured: conn.structured, contract: conn.contract, more: {browser: conn.browser}};
  const spec = T(SPEC.textFor(c, kind, item)), lair = T(LAIR.textFor(c, kind, item));
  const fields = [B(conn.structured), String(conn.contract), B(conn.browser), T(kind), T(item.text), OT(item.text1), OT(item.textB), OT(item.textB1)];
  return {spec, lair, tag: '-', packet: `tf ${fields.join(' ')}`};
}
const IDS = ['s1', 's2', 's3', 'S1', 's1 ', '가', '😀', 'a\u0000b'];
const OTHER = [1, 0, null, undefined, true, false, {}, ['s1'], NaN];
const randomList = () => Array.from({length: int(9)}, () => (rnd() < 0.93 ? (rnd() < 0.05 ? '' : pick(IDS)) : pick(OTHER)));
const KINDS = ['attention.changed', 'settings.changed', 'turn.updated', '', 'attention.changed ', 'Attention.changed', 'attention.change'];
const optText = () => (rnd() < 0.45 ? undefined : pick(['', 'one', '😀 two', word(int(5))]));
const randomItem = () => {
  const item = {text: pick(['', 'base', word(int(6))])};
  for (const k of ['text1', 'textB', 'textB1']) { const v = optText(); if (v !== undefined) item[k] = v; }
  return item;
};

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// fixed boundaries first
for (const list of [[], ['s1'], [''], ['s1', ''], ['', 's1'], ['s1', 's1'], ['s1', 's2', 's1', 's3', 's2'], ['s1', 1], [1, 's1'], [null], [undefined],
  ['s1', 'S1', 's1 '], ['a\u0000b', 'a\u0000b', 'a'], ['😀', '😀'], [{}, 's1'], ['s2', 's1', 's2', 's1'], Array.from({length: 40}, (_, i) => 'w' + (i % 7))])
  emit(dedupeCase(list));
for (const kind of KINDS) for (const structured of [false, true]) for (const browser of [false, true]) for (const contract of [-1, 0, 1, 2, 3])
  for (const mask of [0, 1, 2, 3, 4, 5, 6, 7]) {
    const item = {text: 'base'};
    if (mask & 1) item.text1 = mask & 4 ? '' : 'one';
    if (mask & 2) item.textB = 'bee';
    if (mask & 4) item.textB1 = mask & 1 ? 'bee1' : '';
    emit(textCase({structured, contract, browser}, kind, item));
  }
for (let i = 0, total = Number(values.random); i < total; i++) {
  if (rnd() < 0.5) emit(dedupeCase(randomList()));
  else emit(textCase({structured: rnd() < 0.5, contract: pick([0, 1, 2, 3, -5, 1000]), browser: rnd() < 0.5}, pick(KINDS), randomItem()));
}
process.stdout.write(rows.join('\n') + '\n');
