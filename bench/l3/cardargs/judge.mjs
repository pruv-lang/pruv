// LMAP-VE judge: Lair src/backend/app-actions.ts at afb593333 (withoutDocRefs, captureCardDetails, splitCardLines,
// pathCardDetails, screenArgProblem and the clip / isRecord lines they call), exact line cuts run as Lair with host stubs.
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is the same cuts with the one change
// named below.
// Known differences:
//   KD-1  clip's `value.slice(0, max - 1)` cuts at a UTF-16 unit, so an astral char that straddles the cut leaves a lone high
//         surrogate (sent on as U+FFFD by the UTF-8 encoder); the port cuts at a char boundary and drops that char whole
//         (spec lane: the same cut at a char boundary).
// Pruv-lane domain (spec == lair, the hand lane is still compared; LMAPPLAN103-G1, no f64 in records on rs/llvm):
//   KD-2  a rect number the area line shows with |Math.round(v)| > 2^53 (Pruv takes the host-rounded i64).
//   KD-3  a minimum / maximum that is not an integer within 2^53 (NaN, Infinity, 2.5, 1e21; Pruv takes i64 bounds).
// Host scope (both lanes alike): tx texts, wire objects (stubbed to {key, args}), joinCardLines (identity: the host joins),
// isRecord reads (the packet carries each string field or '-'), the action name -> Action and strip -> Edge maps, the
// Object.entries order of args, the record specs, Buffer.byteLength(JSON.stringify(args without sessionId)) and
// BOARD_CLIP_MAX_MS minutes; the TooLong max and the Type name are read back from the spec by field.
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
const AA = 'src/backend/app-actions.ts', AW = 'src/shared/app-action-wire.ts', BV = 'src/shared/board-video.ts', PIN = 'afb593333';
const read = path => source
  ? readFileSync(pathJoin(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || pathJoin(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const files = Object.fromEntries([AA, AW, BV].map(f => [f, read(f).split('\n')]));
const cut = (f, a, b = a) => files[f].slice(a - 1, b).join('\n');
const expect = (f, n, text) => { if (!files[f][n - 1].includes(text)) throw new Error(`${f}:${n} is not ${text}`); };
expect(AA, 298, 'const clip = (value: string, max: number): string =>'); expect(AA, 299, 'const isRecord = (value: unknown)');
expect(AA, 493, 'export function withoutDocRefs(text: string): string {'); expect(AA, 495, '}');
expect(AA, 525, 'function captureCardDetails(args: Record<string, unknown>, record: boolean): CardParts {'); expect(AA, 547, '}');
expect(AA, 559, 'function splitCardLines('); expect(AA, 566, '}');
expect(AA, 572, 'function pathCardDetails(args: Record<string, unknown>, action: string)'); expect(AA, 624, '}');
expect(AA, 711, 'function screenArgProblem(entry: AppActionEntry, args: Record<string, unknown>'); expect(AA, 753, '}');
expect(AW, 26, "export const SCREEN_PREVIEW_ARG = 'preview';"); expect(AW, 90, 'export const SCREEN_COMMAND_ARGS_MAX_BYTES = 4096;');
expect(BV, 3, 'export const BOARD_CLIP_MAX_MS = 600_000;');
const CUTS = [[AA, 298, 299], [AA, 493, 495], [AA, 525, 547], [AA, 559, 566], [AA, 572, 624], [AA, 711, 753], [AW, 26], [AW, 90], [BV, 3]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([f, a, b]) => [f, cut(f, a, b)])));
  process.exit(0);
}

// ---- host stubs ----
const wire = (key, args) => (args === undefined ? {key} : {key, args});
const tx = (language, ko, en) => (language === 'ko' ? ko : en);
const joinCardLines = lines => lines;
const FREE = {wire, tx, joinCardLines};
const code = CUTS.map(([f, a, b]) => cut(f, a, b)).join('\n').replace(/^export /gm, '');
const CLIP_CUT = 'value.slice(0, Math.max(0, max - 1))';
if (code.split(CLIP_CUT).length !== 2) throw new Error('clip cut changed');
const specCode = code.replace(CLIP_CUT, 'cutUnits(value, Math.max(0, max - 1))');
const cutUnits = (t, max) => { let units = 0, out = ''; for (const ch of t) { units += ch.length; if (units > max) break; out += ch; } return out; };
const EXPORTS = 'return {withoutDocRefs, captureCardDetails, splitCardLines, pathCardDetails, screenArgProblem};';
const lane = c => new Function('cutUnits', ...Object.keys(FREE), `${stripTypeScriptTypes(c)}\n${EXPORTS}`)(cutUnits, ...Object.values(FREE));
const LAIR = lane(code), SPEC = lane(specCode);

// ---- packet / answer tokens ----
const T = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const B = v => (v ? '1' : '0');
const OT = v => (typeof v === 'string' ? T(v) : '-');
const isRecord = v => v !== null && typeof v === 'object' && !Array.isArray(v);
const bits = v => { const b = Buffer.alloc(8); b.writeDoubleBE(v); return 'h' + b.toString('hex'); };
const I64_MAX = 2n ** 63n - 1n, I64_MIN = -(2n ** 63n);
const sat = f => { const n = BigInt(f); return String(n > I64_MAX ? I64_MAX : n < I64_MIN ? I64_MIN : n); };
const floorSat = v => (v === Infinity ? String(I64_MAX) : v === -Infinity ? String(I64_MIN) : sat(Math.floor(v)));
const LIMIT = 2 ** 53;
const TY = v => (v === 'string' ? 'Str' : v === 'number' ? 'Num' : v === 'boolean' ? 'Bool' : v === 'object' ? 'Obj' : 'Other');

// ---- lane runs -> answer text ----
const refsRun = (L, c) => T(L.withoutDocRefs(c.text));
// line k starts at the part after the k-th '\n' part: the start of line k-1 plus its length plus 1
const splitRun = (L, c) => {
  const starts = [];
  let at = 0;
  for (const line of L.splitCardLines(c.parts)) { starts.push(at); at += line.length + 1; }
  return starts.join(' ');
};

const CAPW = {captureWindow: 'Window', captureAreaDisplay: 'AreaDisplay', captureAreaPrimary: 'AreaPrimary', captureWholeDisplay: 'WholeDisplay',
  captureWholePrimary: 'WholePrimary'};
function capRun(L, c) {
  const [line, ...rest] = L.captureCardDetails(c.args, c.record);
  let rec = '0';
  if (rest.length) {
    if (rest.length !== 2 || rest[0] !== '\n' || rest[1].key !== 'wireWork.appActionCard.captureRecordLimit' || rest[1].args.minutes !== 10)
      throw new Error('bad record tail ' + JSON.stringify(rest));
    rec = '1';
  }
  const k = line.key.replace('wireWork.appActionCard.', '');
  const a = line.args ?? {};
  const strip = /^captureStrip(Top|Bottom|Left|Right)(Display|Primary)$/.exec(k);
  if (strip) return `Strip${strip[2]} ${strip[1]} ${T(a.display ?? '')} ${T('')} ${T('')} ${T('')} ${T('')} ${rec}`;
  const key = CAPW[k];
  if (!key) throw new Error('unmapped capture key ' + k);
  const id = key === 'Window' ? a.id : a.display ?? '';
  return `${key} - ${T(id)} ${T(a.x ?? '')} ${T(a.y ?? '')} ${T(a.width ?? '')} ${T(a.height ?? '')} ${rec}`;
}

const PATHK = {pathBackupFolder: ['BackupFolder', 'path'], pathSaveTo: ['SaveTo', 'path'], pathPicture: ['Picture', 'path'],
  pathImportFolder: ['ImportFolder', 'path'], pathUploadsFolder: ['UploadsFolder', 'path'], pathBrowserTab: ['BrowserTab', 'tab'],
  pathAccountClear: ['AccountClear', 'id'], pathSecretClear: ['SecretClear', 'name']};
function pathRun(L, c) {
  const lines = L.pathCardDetails(c.args, c.action);
  if (lines === undefined) return '0';
  return [String(lines.length), ...lines.map(([head, ...rest]) => {
    const k = head.key.replace('wireWork.appActionCard.', '');
    if (k === 'pathSourceHead') {
      const labels = [];
      for (let i = 0; i < rest.length; i += 4) {
        if (i > 0 && rest[i - 1] !== ', ') throw new Error('bad label join');
        const label = /^wireWork\.appActionCard\.label\.(\w+)$/.exec(rest[i].key)[1];
        if (rest[i + 1] !== ' ' || typeof rest[i + 2] !== 'string') throw new Error('bad label part');
        labels.push(`${label[0].toUpperCase()}${label.slice(1)} ${T(rest[i + 2])}`);
      }
      if ((rest.length + 1) % 4 !== 0) throw new Error('bad label count');
      return [`SourceHead ${T('')} ${labels.length}`, ...labels].join(' ');
    }
    if (rest.length || !PATHK[k]) throw new Error('bad path line ' + JSON.stringify(head));
    return `${PATHK[k][0]} ${T(head.args[PATHK[k][1]])} 0`;
  })].join(' ');
}

const WHY = {reservedField: 'Reserved', requiredField: 'Required', screenUnknownField: 'Unknown', fieldTypeNumber: 'TypeNumber', fieldType: 'Type',
  fieldTooLong: 'TooLong', fieldValue: 'Value', argsTooLarge: 'TooLarge'};
function screenRun(L, c) {
  const r = L.screenArgProblem({params: {properties: c.properties, ...(c.required === undefined ? {} : {required: c.required})}}, c.args, 'en');
  if (r === undefined) return 'ok';
  const why = WHY[r.i18n.key.replace('wireWork.appAction.', '')];
  if (!why) throw new Error('unmapped problem ' + r.i18n.key);
  return `${why} ${T(r.i18n.args?.field ?? '')} ${T(why === 'Value' ? r.i18n.args.allowed : '')}`;
}

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = xs => xs[Math.floor(rnd() * xs.length)];
const chance = p => rnd() < p;
const many = (n, f) => Array.from({length: n}, f);
const ASTRAL = ['😀', '𝄞'];
const CH = ['a', 'b', ' ', '가', 'é', '\t', '\n', '　', ' ', '﻿', ' ', '\u0085', '᠎', '😀', 'Z'];
const text = (n = pick([0, 1, 3, 8, 20])) => many(n, () => pick(CH)).join('');
// a string of `n` UTF-16 units ending in `tail`
const edge = (n, tail = pick(['', '', ...ASTRAL])) => 'a'.repeat(Math.max(0, n - tail.length)) + tail;

const make = (kind, c, packet, run, tagOf = () => '-') => {
  const spec = run(SPEC, c), lair = run(LAIR, c);
  // a row can carry KD-1 (spec != Lair) and a Pruv-domain tag together: 'KD-1,KD-2'
  const tag = [...(spec !== lair ? ['KD-1'] : []), ...(tagOf() === '-' ? [] : [tagOf()])].join(',') || '-';
  return {spec, lair, tag, packet: `${kind} ${packet}`};
};

// doc refs
const REF_PIECES = ['a', 'b', ' ', '  ', '\t', '\n', '　', ' ', '﻿', '(', '（', ')', '）', 'docs/', 'docs', '같은 문서', '같은문서', '😀', '가',
  'Docs/', '( docs/', '（같은 문서 ', 'x)', ' (docs/a)', '）', ' ', '᠎', '\u0085', 'see', '.'];
const refsCase = (t = many(Math.floor(rnd() * 14), () => pick(REF_PIECES)).join('')) => make('refs', {text: t}, T(t), refsRun);

// card line split
const PART = () => pick(['\n', '\n', 'a', '', ' \n', '\n\n', {key: 'k'}, {key: '\n'}, 'x']);
const splitCase = (parts = many(Math.floor(rnd() * 8), PART)) =>
  make('split', {parts}, [String(parts.length), ...parts.map(p => (typeof p === 'string' ? `0 ${T(p)}` : `1 ${T(p.key)}`))].join(' '), splitRun);

// capture card
const NUMS = [0, 1, 1.5, 2.5, -2.5, -0.5, -0, 0.49999999999999994, 123.456, -7.5, 1e20, 4503599627370497, NaN, Infinity, -Infinity, '3', null, undefined,
  2 ** 53, 2 ** 53 + 2, -(2 ** 53) - 2, 1e21, -1e21, 1e300, 1.5e-7, 640, 1080];
const IDS = [undefined, '', 'w1', 5, null, edge(80), edge(81), edge(80, '😀') + 'z', 'win-0123456789'];
const EDGES = {top: 'Top', bottom: 'Bottom', left: 'Left', right: 'Right'};
function capCase(target = pick([undefined, 'x', null,
  {kind: pick(['window', 'area', 'area', 'other', undefined, 'whole']), windowId: pick(IDS), displayId: pick(IDS),
    strip: pick([undefined, undefined, 'top', 'bottom', 'left', 'right', 'x', 'toString', 5]),
    rect: pick([undefined, 'r', null, {x: pick(NUMS), y: pick(NUMS), width: pick(NUMS), height: pick(NUMS)}, {x: 1, y: 2, width: 3, height: 4}])}]),
record = chance(0.3)) {
  const t = isRecord(target) ? target : {};
  const kind = t.kind === 'window' ? 'Window' : t.kind === 'area' ? 'Area' : 'Whole';
  const edgeName = typeof t.strip === 'string' && Object.hasOwn(EDGES, t.strip) ? EDGES[t.strip] : '-';
  const rect = isRecord(t.rect) ? t.rect : {};
  let off = false;
  const nums = ['x', 'y', 'width', 'height'].map(f => {
    const v = rect[f];
    if (typeof v !== 'number') return '- -';
    if (!Number.isFinite(v)) return `${bits(v)} -`;
    const r = Math.round(v);
    if (Math.abs(r) > LIMIT) { off ||= kind === 'Area' && edgeName === '-'; return `${bits(v)} K`; }
    return `${bits(v)} ${sat(r)}`;
  });
  return make('cap', {args: {target}, record}, [kind, OT(t.windowId), OT(t.displayId), edgeName, ...nums, B(record)].join(' '), capRun,
    () => (off ? 'KD-2' : '-'));
}

// path card
const ACTIONS = {'app.save-capture': 'SaveCapture', 'app.save-file-copy': 'SaveFileCopy', 'app.save-version-copy': 'SaveVersionCopy',
  'app.export-session': 'ExportSession', 'app.note-export': 'NoteExport', 'app.delegation-export': 'DelegationExport',
  'app.save-diagnostics': 'SaveDiagnostics', 'app.board-add-image': 'BoardAddImage', 'app.provider-key-clear': 'ProviderKeyClear',
  'app.mcp-secret-clear': 'McpSecretClear', 'app.browser-print': 'BrowserPrint', 'app.browser-pdf': 'BrowserPdf', 'app.records-backup': 'RecordsBackup',
  'app.records-import-inspect': 'RecordsImportInspect', 'app.records-import': 'RecordsImport'};
const ARG_FIELDS = ['destination', 'path', 'folder', 'uploads', 'tabId', 'accountId', 'key', 'captureId', 'turnId', 'versionId', 'sessionId', 'id',
  'delegationId'];
const TARGET_FIELDS = ['workspacePath', 'resultPath', 'generatedPath', 'replyImage', 'replyPath', 'sourceId', 'attachmentId', 'sessionId'];
const VALS = [undefined, undefined, '', 'x', '/Users/me/a b/c.png', 5, null, edge(120), edge(121), edge(300), edge(301), edge(300, '😀') + 'z', text()];
function pathCase(action = pick([...Object.keys(ACTIONS), 'app.other', '', 'toString']), args = (() => {
  const a = {};
  for (const f of ARG_FIELDS) if (chance(0.5)) a[f] = pick(VALS);
  if (chance(0.7)) a.target = chance(0.9) ? Object.fromEntries(TARGET_FIELDS.filter(() => chance(0.5)).map(f => [f, pick(VALS)])) : pick(['t', null, []]);
  return a;
})()) {
  const t = isRecord(args.target) ? args.target : {};
  const fields = [...ARG_FIELDS.map(f => OT(args[f])), ...TARGET_FIELDS.map(f => OT(t[f]))];
  return make('path', {args, action}, [Object.hasOwn(ACTIONS, action) ? ACTIONS[action] : 'Other', ...fields].join(' '), pathRun);
}

// screen args
const KEYS = ['a', 'b', 'query', 'mode', 'n', 'sessionId', 'x', '2', '1', edge(40), edge(41), edge(40, '😀') + 'q'];
const STRS = ['', 'a', 'ab', 'abc', '😀😀', 'x'.repeat(5000), 'mid', 'b', 'y', '가나다'];
const ARGV = () => pick([...STRS, 0, -0, 1, 2.5, -3.5, 10, 10.5, 11, -3, NaN, Infinity, -Infinity, 1e300, -1e300, true, false, null, {}, [], [1], undefined]);
const BOUND = () => (chance(0.97) ? pick([undefined, undefined, 0, 1, -3, 10, 3, -0, 'x', 2 ** 53]) : pick([2.5, NaN, Infinity, 1e21, -1.5]));
const SPEC_OF = () => (chance(0.08) ? pick([true, null, 'x', [], 3]) : {
  type: pick(['string', 'string', 'number', 'number', 'boolean', 'object', 'integer', undefined]),
  ...(chance(0.4) ? {maxLength: pick([0, 1, 2, 3, 2.5, -1, -0.5, NaN, Infinity, -Infinity, 'x', 4000])} : {}),
  ...(chance(0.35) ? {enum: pick([[], ['a', 'b'], ['x', 'y', 'z'], ['mid'], 'notarray', ['', '😀😀']])} : {}),
  ...(chance(0.4) ? {minimum: BOUND()} : {}), ...(chance(0.4) ? {maximum: BOUND()} : {}),
});
function screenCase(c = (() => {
  const properties = {};
  for (const k of KEYS) if (chance(0.45)) properties[k] = SPEC_OF();
  const args = {};
  for (const k of [...KEYS, 'zz', 'preview']) if (chance(k === 'preview' ? 0.05 : 0.3)) args[k] = ARGV();
  for (const k of Object.keys(properties)) if (chance(0.4) && args[k] === undefined) args[k] = ARGV();
  const required = pick([undefined, undefined, [], ['a'], ['a', 'b'], ['query', 'zz'], Object.keys(args).slice(0, 2)]);
  return {properties, args, required};
})()) {
  const {properties, args, required} = c;
  let off = false;
  const num = v => {
    if (typeof v !== 'number') return '- - 0';
    if (!Number.isFinite(v)) return `${bits(v)} - 0`;
    return `${bits(v)} ${floorSat(v)} ${B(v !== Math.floor(v))}`;
  };
  const bound = v => {
    if (typeof v !== 'number') return '- -';
    if (Number.isInteger(v) && Math.abs(v) <= LIMIT) return `${bits(v)} ${sat(v)}`;
    off = true;
    return `${bits(v)} K`;
  };
  const maxLen = v => (typeof v !== 'number' ? '- -' : `${bits(v)} ${Number.isNaN(v) ? '-' : floorSat(v)}`);
  const entries = Object.entries(args).filter(([, v]) => v !== undefined);
  const specs = Object.entries(properties).filter(([, s]) => isRecord(s));
  const {sessionId: _target, ...rest} = args;
  const fields = [B(args.preview !== undefined), String((required ?? []).length), ...(required ?? []).map(T),
    String(entries.length), ...entries.map(([k, v]) => `${T(k)} ${TY(typeof v)} ${OT(v)} ${num(v)}`),
    String(specs.length), ...specs.map(([k, s]) => {
      const choices = Array.isArray(s.enum) ? s.enum : undefined;
      return [T(k), TY(s.type), maxLen(s.maxLength), choices ? `1 ${choices.length} ${choices.map(T).join(' ')}`.trim() : '0 0',
        bound(s.minimum), bound(s.maximum)].join(' ');
    }),
    String(Buffer.byteLength(JSON.stringify(rest), 'utf8'))];
  return make('screen', c, fields.join(' '), screenRun, () => (off ? 'KD-3' : '-'));
}

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// fixed boundaries first
for (const t of ['', ' ', 'a (docs/x) b', 'a  (docs/x)  b', 'a (같은 문서 3장) b', 'a （같은 문서 3장） b', 'a (docs/x）b', 'a （docs/x) b', '(docs/x)',
  ' ( docs/x ) ', 'a (docs x) b', 'a (Docs/x) b', 'a (docs/x b', 'a (docs/x b (docs/y) c', '(같은문서 x)', 'x\n\ny', 'x\ny', 'x 　 y', 'a b',
  'a  b', '﻿a﻿', 'a (docs/(x)) b', 'a (docs/x)(docs/y) b', 'a  (docs/x)  b', 'a᠎᠎b', 'a\u0085\u0085b',
  'a ((docs/x) b', '😀 (docs/😀) 😀', 'a\t\t', '  \n  ', 'x (docs/a)y(docs/b', 'x(docs/a\n)y'])
  emit(refsCase(t));
for (const parts of [[], ['\n'], ['a'], ['a', '\n', 'b'], ['\n', '\n'], [{key: '\n'}], ['a', '\n'], ['\n\n'], [' \n']]) emit(splitCase(parts));
for (const kind of ['window', 'area', 'other', undefined]) for (const strip of [undefined, 'top', 'bottom', 'left', 'right', 'up'])
  for (const displayId of [undefined, '', 'd1', edge(81)]) for (const record of [false, true])
    emit(capCase({kind, strip, displayId, windowId: pick(IDS), rect: {x: 1.5, y: -2.5, width: 640, height: NaN}}, record));
for (const n of [0, 0.5, -0.5, 2.5, -2.5, 0.49999999999999994, 1e20, 1e21, 2 ** 53, 2 ** 53 + 2, Infinity, NaN, '1', -0, 1.5e-7])
  emit(capCase({kind: 'area', rect: {x: n, y: n, width: n, height: n}}, false));
for (const action of [...Object.keys(ACTIONS), 'app.other', 'toString', '__proto__']) {
  const full = Object.fromEntries(ARG_FIELDS.map(f => [f, `${f}-v`]));
  full.target = Object.fromEntries(TARGET_FIELDS.map(f => [f, `t-${f}`]));
  emit(pathCase(action, full));
  emit(pathCase(action, {}));
  emit(pathCase(action, {...full, destination: '', folder: '', tabId: 5}));
  emit(pathCase(action, {folder: 'f', uploads: 'u', path: edge(301), captureId: edge(121), target: {workspacePath: '', resultPath: edge(120, '😀')}}));
}
const S = (type, extra = {}) => ({type, ...extra});
const screenFixed = [
  [{a: S('string')}, {a: 'x'}, undefined], [{a: S('string')}, {a: 'x', preview: 1}, ['zz']], [{a: S('string')}, {}, ['a']],
  [{a: S('string')}, {b: 'x'}, undefined], [{a: S('string')}, {[edge(41)]: 1}, undefined], [{a: S('string')}, {[edge(40)]: 1}, undefined],
  [{a: S('number')}, {a: 'x'}, undefined], [{a: S('number')}, {a: NaN}, undefined], [{a: S('string')}, {a: Infinity}, undefined],
  [{a: S('integer')}, {a: 1}, undefined], [{a: S('object')}, {a: null}, undefined], [{a: S('object')}, {a: []}, undefined],
  [{a: S('string', {maxLength: 2})}, {a: 'ab'}, undefined], [{a: S('string', {maxLength: 2})}, {a: 'abc'}, undefined],
  [{a: S('string', {maxLength: 2})}, {a: '😀'}, undefined], [{a: S('string', {maxLength: 2})}, {a: '😀a'}, undefined],
  [{a: S('string', {maxLength: 2.5})}, {a: 'abc'}, undefined], [{a: S('string', {maxLength: -0.5})}, {a: ''}, undefined],
  [{a: S('string', {maxLength: NaN})}, {a: 'abc'}, undefined], [{a: S('string', {maxLength: -Infinity})}, {a: ''}, undefined],
  [{a: S('string', {enum: ['x', 'y']})}, {a: 'x'}, undefined], [{a: S('string', {enum: ['x', 'y']})}, {a: 'z'}, undefined],
  [{a: S('string', {enum: []})}, {a: 'z'}, undefined], [{a: S('number', {enum: ['1']})}, {a: 1}, undefined],
  [{a: S('number', {minimum: 1, maximum: 10})}, {a: 10}, undefined], [{a: S('number', {minimum: 1, maximum: 10})}, {a: 10.5}, undefined],
  [{a: S('number', {minimum: 1, maximum: 10})}, {a: 0.5}, undefined], [{a: S('number', {minimum: 1, maximum: 10})}, {a: 1}, undefined],
  [{a: S('number', {minimum: 1})}, {a: 0}, undefined], [{a: S('number', {maximum: 1})}, {a: 2}, undefined],
  [{a: S('number', {minimum: -3})}, {a: -3.5}, undefined], [{a: S('number', {maximum: -3})}, {a: -2.5}, undefined],
  [{a: S('number', {maximum: -3})}, {a: -3}, undefined], [{a: S('number', {minimum: 0})}, {a: -0}, undefined],
  [{a: S('number', {minimum: 1})}, {a: -1e300}, undefined], [{a: S('number', {maximum: 1})}, {a: 1e300}, undefined],
  [{a: S('number', {minimum: 'x', maximum: 3})}, {a: 4}, undefined], [{a: S('number', {minimum: 2.5})}, {a: 2}, undefined],
  [{a: S('string')}, {a: 'x'.repeat(5000)}, undefined], [{a: S('string')}, {a: 'x'.repeat(4088)}, undefined],
  [{a: S('string')}, {a: 'x'.repeat(4089)}, undefined], [{a: S('string'), sessionId: S('string')}, {a: 'x'.repeat(4089), sessionId: 'y'.repeat(9000)}, undefined],
  [{a: S('string'), b: S('number')}, {b: 'x', a: 1}, undefined], [{'1': S('string'), b: S('string')}, {b: 1, '1': 2}, undefined],
  [{a: true}, {a: 1}, undefined], [{a: S('string', {enum: 'xy', maxLength: 0})}, {a: 'x'}, undefined],
  [{a: S('boolean', {enum: ['true']})}, {a: true}, undefined],
];
for (const [properties, args, required] of screenFixed) emit(screenCase({properties, args, required}));
const kinds = [[0.2, () => refsCase()], [0.28, () => splitCase()], [0.45, () => capCase()], [0.65, () => pathCase()], [1.01, () => screenCase()]];
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  emit(kinds.find(([p]) => r < p)[1]());
}
process.stdout.write(rows.join('\n') + '\n');
