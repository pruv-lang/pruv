import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const [copy, seed = '1', count = '100'] = process.argv.slice(2);
const identityLines = [
  "// 분할 칸 세트의 '같은 세트' 판정(B-862). 백엔드(importSets)와 화면(pane-sets.ts·pane-sets-sync.ts)이 같은 열쇠를 쓰도록 한 곳에 둔 순수 함수다.",
  "// 판정은 백엔드가 거래 안에서 원자적으로 하므로(여러 창이 동시에 올려도 두 벌이 안 생긴다) 화면과 백엔드가 이 정의를 함께 쓴다.",
  "import { t as panesText } from '../shared/i18n/panes';",
  "import { PANE_SET_NAME_MAX } from '../shared/pane-sets-policy';",
  "import type { PaneSetRecord } from '../shared/requests/pane-sets';",
  "",
  "interface ShapeLayout { tree: unknown; panes: Record<string, unknown> }",
  "",
  "/** 세트 이름 정리: 공백을 하나로 줄이고 앞뒤를 자르고 상한까지만 둔다. 문자열이 아니면 빈 글. */",
  "export function cleanSetName(value: unknown): string {",
  "  return typeof value === 'string' ? value.replace(/\\s+/g, ' ').trim().slice(0, PANE_SET_NAME_MAX) : '';",
  "}",
  "",
  "/** auto 칸이 없는 옛 저장: 이름이 사전의 ko·en 기본 이름과 정확히 같으면 그 번호. 번호 N 은 이름 끝의 숫자에서 읽고 문구는 사전 값(t.in)으로 만든다. */",
  "export function legacyAuto(name: string): number | undefined {",
  "  const digits = /(\\d+)$/.exec(name)?.[1];",
  "  const n = digits ? Number(digits) : 0;",
  "  if (!Number.isSafeInteger(n) || n < 1) return undefined;",
  "  return name === panesText.in('ko', 'panes.sets.defaultName', { n }) || name === panesText.in('en', 'panes.sets.defaultName', { n }) ? n : undefined;",
  "}",
  "",
  "/** 칸 트리와 칸마다 sessionId·terminal 을 키 순서와 무관한 글로 만든다(칸 번호가 달라도 모양이 같으면 같다). 모양이 깨졌으면 던진다. */",
  "function layoutShape(layout: ShapeLayout): string {",
  "  const node = (tree: unknown): string => {",
  "    const item = tree as { type?: unknown; dir?: unknown; sizeA?: unknown; a?: unknown; b?: unknown; paneId?: unknown } | null;",
  "    if (!item || typeof item !== 'object') throw new Error('tree');",
  "    if (item.type === 'split') return `[${String(item.dir)},${String(item.sizeA)},${node(item.a)},${node(item.b)}]`;",
  "    if (item.type !== 'leaf' || typeof item.paneId !== 'string') throw new Error('tree');",
  "    return JSON.stringify(layout.panes[item.paneId] ?? null, (_key, value: unknown) => value && typeof value === 'object' && !Array.isArray(value)",
  "      ? Object.fromEntries(Object.entries(value).sort(([a], [b]) => (a < b ? -1 : a > b ? 1 : 0)))",
  "      : value);",
  "  };",
  "  return node(layout.tree);",
  "}",
  "",
  "/**",
  " * 같은 세트로 볼 열쇠(번호가 달라도 같은 세트면 같은 글). 복제 세트·이름이 빈 세트·배치를 읽지 못하는 세트는 null(비교하지 않는다),",
  " * 기본 이름 세트(auto ≥ 1)는 이름과 배치 모양이 같을 때, 사람이 붙인 이름은 정리한 이름이 같을 때 같다(배치가 깨졌으면 이름이 있어도 null).",
  " */",
  "export function setIdentity(record: PaneSetRecord): string | null {",
  "  try {",
  "    if (typeof record.id !== 'string' || !record.id || record.copy) return null;",
  "    const name = cleanSetName(record.name);",
  "    const layout = record.layout as Partial<ShapeLayout> | null;",
  "    if (!name || !layout || typeof layout.panes !== 'object' || !layout.panes) return null;",
  "    const auto = typeof record.auto === 'number' && Number.isSafeInteger(record.auto) && record.auto >= 0 ? record.auto : legacyAuto(name) ?? 0;",
  "    const shape = layoutShape({ tree: layout.tree, panes: layout.panes });",
  "    return auto >= 1 ? `auto:${name}:${shape}` : `name:${name}`;",
  "  } catch { return null; }",
  "}"
];
const policyLines = [
  "// 다중대화창 세트의 한도(docs/notes/pane-sets-2026-11-05.md). 화면(src/renderer/pane-sets.ts)과 AI 화면 명령 표(screen-ai-commands.ts)가 같은 값을 쓰도록 한 곳에 둔다.",
  "/** 화면 저장소(localStorage)의 세트 목록 캐시 키(연결 창은 끝에 '@<호스트 번호>'가 붙는다, storage-scope.ts). 화면과 주 프로세스(옛 원본 꺼내기)가 같은 이름을 쓴다. */",
  "export const PANE_SETS_STORAGE_KEY = 'lair-next.paneSets.v1';",
  "export const PANE_SET_LAST_CHOSEN_KEY = 'lair-next.paneSets.lastChosen';",
  "/** 세트 수 상한(Cmd/Ctrl+1–9 와 맞춘다). */",
  "export const PANE_SETS_MAX = 9;",
  "/** 옛 자료·요청 한 번에 읽어 들이는 세트·번호 수 상한(세트 상한 9 보다 넉넉히, 깨진 큰 자료만 거른다). 백엔드 입력 검사와 화면의 옛 원문 읽기가 같이 쓴다. */",
  "export const PANE_SETS_IMPORT_MAX = 64;",
  "/** 세트 이름 최대 글자 수. */",
  "export const PANE_SET_NAME_MAX = 40;",
  "/** 백엔드에 저장하는 세트 레코드 하나의 JSON 크기 상한(글자 수). 넘는 세트는 저장하지 않고 요청 결과의 overflow 로 돌려준다(B-848). */",
  "export const PANE_SET_RECORD_MAX = 256 * 1024;"
];
const dictionary = {
  361: "  'panes.sets.defaultName': '세트 {n}',",
  816: "  'panes.sets.defaultName': 'Set {n}',",
};
function read(path) {
  return readFileSync(join(copy, 'src', path), 'utf8').split(/\r?\n/);
}
function pin(path, expected) {
  const actual = read(path);
  expected.forEach((line, i) => assert.equal(actual[i], line, `${path}:${i + 1}`));
  assert(actual.slice(expected.length).every(line => line === ''), path);
  return expected.join('\n');
}
const panes = read('shared/i18n/panes.ts');
for (const [line, content] of Object.entries(dictionary)) {
  assert.equal(panes[Number(line) - 1], content, `panes.ts:${line}`);
}
const ko = dictionary[361].split("'")[3];
const en = dictionary[816].split("'")[3];
const policy = pin('shared/pane-sets-policy.ts', policyLines);
const identity = pin('logic/pane-set-identity.ts', identityLines);
const ts = policy + '\n' +
  'const panesText = { in: (lang, _key, { n }) => (lang === "ko" ? ' +
  JSON.stringify(ko) + ' : ' + JSON.stringify(en) + ').replace("{n}", String(n)) };\n' +
  identity.split('\n').filter(line => !line.startsWith('import ')).join('\n') +
  '\nexport { layoutShape };';
const oracle = await import('data:text/javascript,' + encodeURIComponent(stripTypeScriptTypes(ts)));

const cases = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const MAX = Number.MAX_SAFE_INTEGER;
const spaces = [...'\x09\x0a\x0b\x0c\x0d \u00a0\u1680\u2000\u2001\u2002\u2003\u2004\u2005\u2006\u2007\u2008\u2009\u200a\u2028\u2029\u202f\u205f\u3000\ufeff'];
let fixed = false;
const add = (input, expected, kd = '') => cases.push({input, expected, kd, fixed});
const half = s => /[\uD800-\uDBFF]$/.test(s);
function clean(s) {
  const value = oracle.cleanSetName(s);
  add('clean ' + hex(s), hex(half(value) ? value.slice(0, -1) : value), half(value) ? 'KD-1' : '');
}
function legacy(s) {
  add('legacy ' + hex(s), String(oracle.legacyAuto(s) ?? 'none'));
}

const leaf = (paneId = 'a') => ({type: 'leaf', paneId});
const split = (a, b, dir = 'col', sizeA = 0.5) => ({type: 'split', a, b, dir, sizeA});
const defaultPanes = { a: {z: 1, a: [{y: 2, b: 3}], '2': 'two', '10': 'ten'} };
const record = (name, tree, auto, overrides = {}) =>
  ({ id: 'id', name, auto, layout: {tree, panes: defaultPanes}, ...overrides });
const stringify = value => JSON.stringify(value, (_key, item) =>
  item && typeof item === 'object' && !Array.isArray(item)
    ? Object.fromEntries(Object.entries(item).sort(([a], [b]) => a < b ? -1 : a > b ? 1 : 0))
    : item);

function flatten(layout) {
  const columns = [[], [], [], [], [], []];
  const ok = !!layout && typeof layout.panes === 'object' && !!layout.panes;
  if (!ok) return { columns, ok, root: 0 };
  const stack = [[layout.tree, -1, 0]];
  while (stack.length) {
    const [node, parent, side] = stack.pop();
    const i = columns[0].length;
    if (parent >= 0) columns[side][parent] = i;
    const isSplit = node?.type === 'split';
    const isLeaf = node?.type === 'leaf' && typeof node.paneId === 'string';
    const row = [isSplit ? 1 : isLeaf ? 2 : 0, 0, 0,
      isSplit ? String(node.dir) : '', isSplit ? String(node.sizeA) : '',
      isLeaf ? stringify(layout.panes[node.paneId] ?? null) : ''];
    row.forEach((value, col) => columns[col].push(value));
    if (isSplit) stack.push([node.b, i, 2], [node.a, i, 1]);
  }
  return { columns, ok, root: 0 };
}

function encode(r, { columns, root, ok }) {
  const id = typeof r.id === 'string' ? r.id : '';
  const name = typeof r.name === 'string' ? r.name : '';
  // the host passes `auto` only for a safe integer >= 0
  const auto = Number.isSafeInteger(r.auto) && r.auto >= 0 ? String(r.auto + 0) : 'none';
  return ['identity', hex(id), Number(!!r.copy), hex(name), Number(ok), auto, root,
    ...columns.flatMap((col, i) => [col.length, ...col.map(i < 3 ? String : hex)])].join(' ');
}

function specShape({columns: [kind, left, right, dir, size, leafText], root}) {
  const tokens = [];
  const stack = [root];
  while (stack.length) {
    const item = stack.pop();
    if (typeof item === 'string') tokens.push(item);
    else if (kind[item] === 2) tokens.push(leafText[item]);
    else if (kind[item] === 1) stack.push(']', right[item], ',', left[item], `[${dir[item]},${size[item]},`);
    else throw new Error('tree');
  }
  return tokens.join('');
}

function identityCase(r, deep = false) {
  const flat = flatten(r.layout);
  const raw = oracle.setIdentity(r);
  const name = oracle.cleanSetName(r.name);
  let expected = raw;
  let kd = '';
  if (half(name) && raw !== null) {
    const n = Number.isSafeInteger(r.auto) && r.auto >= 0 ? r.auto : oracle.legacyAuto(name) ?? 0;
    const fixed = name.slice(0, -1);
    expected = n ? `auto:${fixed}:${specShape(flat)}` : `name:${fixed}`;
    kd = 'KD-1';
  }
  if (deep) {
    expected = `auto:${name}:${specShape(flat)}`;
    try {
      assert.equal(oracle.layoutShape(r.layout), specShape(flat));
      assert.equal(raw, expected);
    } catch (error) {
      if (!(error instanceof RangeError) || !/stack/i.test(error.message)) throw error;
      assert.equal(raw, null);
      kd = 'KD-2';
    }
  }
  add(encode(r, flat), expected === null ? 'none' : hex(expected), kd);
}

add('constants', [hex(oracle.PANE_SETS_STORAGE_KEY), hex(oracle.PANE_SET_LAST_CHOSEN_KEY), oracle.PANE_SETS_MAX,
  oracle.PANE_SETS_IMPORT_MAX, oracle.PANE_SET_NAME_MAX, oracle.PANE_SET_RECORD_MAX,
  hex(ko), hex(en)].join(' '));
for (const s of ['', 'x', ' ', '\0', '\u0085', ...spaces.flatMap(s => [s, s + 'a' + s + 'b' + s]),
  'a'.repeat(38) + '😀', 'a'.repeat(39) + '😀', 'a'.repeat(39) + ' 😀',
  'a'.repeat(40) + '😀', 'a'.repeat(39) + ' ', '세트\t 1']) clean(s);
for (const prefix of ['Set ', '세트 ']) {
  for (const suffix of ['', '0', '01', '１', '١', '1\n', '1 ', '9007199254740991',
    '9007199254740992', '9'.repeat(400), ...'123456789']) legacy(prefix + suffix);
}
for (const name of ['', ' X ', 'Set 2', '세트 3', 'Set 01', 'a'.repeat(39) + '😀']) {
  for (const auto of [undefined, -1, 0, -0, 1, MAX, MAX + 1, 1.5, '2', NaN, Infinity]) {
    identityCase(record(name, split(leaf(), leaf('missing')), auto));
  }
}
for (const tree of [leaf(12), split(leaf(), null), split(undefined, leaf()), {type: 'unknown'}]) {
  identityCase(record('label', tree, 0));
  identityCase(record('Set 1', tree));
}
for (const override of [{id: ''}, {id: 3}, {copy: true}, {copy: 'yes'},
  {layout: null}, {layout: {panes: null, tree: leaf()}}, {name: 7}]) {
  identityCase(record('Set 5', leaf(), undefined, override));
}
// Wire-only invalid layouts and a valid nonzero root.
for (const fault of ['oob', 'backedge', 'self', 'child-oob', 'shifted']) {
  const r = record('Set 1', split(leaf(), leaf('missing')));
  const flat = flatten(r.layout);
  if (fault === 'oob') flat.root = 3;
  if (fault === 'backedge') { flat.root = 1; flat.columns[0][1] = 1; flat.columns[1][1] = 0; flat.columns[2][1] = 2; }
  if (fault === 'self') flat.columns[2][0] = 0;
  if (fault === 'child-oob') flat.columns[2][0] = 3;
  if (fault === 'shifted') flat.root = 2;
  add(encode(r, flat), fault === 'shifted' ? hex('auto:Set 1:null') : 'none');
}

// LMAPWXWY-T1: fixed inputs the random generator rarely makes. A lone surrogate is not UTF-8: host-side, not made here.
fixed = true;
const odd = [...Array.from({length: 32}, (_, k) => String.fromCharCode(k)), '"', '\\', '\u2028', '\u2029', '\ufeff', '\u00a0', '\u3000'];
for (const c of odd) {
  for (const s of [c, c + 'a', 'a' + c, 'a' + c + 'b']) clean(s);
  legacy('Set 1' + c);
  identityCase(record('a' + c + 'b', leaf(), 0));
  identityCase(record(c, leaf(), 1));
  identityCase(record('Set 1', leaf(), undefined, {id: c}));
  identityCase({id: 'id', name: 'Set 1', layout: {tree: leaf(), panes: {a: c}}});
  identityCase(record('Set 1', split(leaf(), leaf('missing'), c, c), 1));
}
// empty node list, a single broken node, flag-only records
add(encode(record('x', leaf(), 0), {columns: [[], [], [], [], [], []], ok: true, root: 0}), 'none');
identityCase(record('x', {type: 'unknown'}, 0));
identityCase(record('Set 1', leaf(), 1, {copy: true}));
identityCase(record('Set 1', leaf(), 1, {layout: null}));
for (const name of ['x', 'Set 1', 'Set 0', 'Set 01', '세트 9007199254740992', '세트 9007199254740991']) {
  legacy(name);
  for (const auto of [undefined, 0, MAX]) identityCase(record(name, split(leaf(), leaf('missing')), auto));
}
fixed = false;

let deep = leaf();
for (let i = 0; i < 10000; i++) deep = split(deep, leaf('missing'));
identityCase(record('Set 1', deep), true);

let state = Number(seed) >>> 0;
function pick(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 2 ** 32 * n);
}
const alphabet = [...spaces, '\u0085', '😀', '한', 'a', '1', '\0'];
function randomTree(depth, valid) {
  if (depth && pick(3)) return split(randomTree(depth - 1, valid), randomTree(depth - 1, valid),
    [null, 'row', 'col', undefined][pick(4)], [0, -0, 0.125, 1, undefined][pick(5)]);
  return [leaf(), leaf('no'), leaf(7), null, {type: 'other'}][pick(5)];
}
for (let i = 0; i < Number(count); i++) {
  const name = Array.from({length: pick(75)}, () => alphabet[pick(alphabet.length)]).join('');
  clean(name);
  legacy((pick(2) ? 'Set ' : '세트 ') + String(pick(2 ** 27)) + ['', '0', '\n', 'x'][pick(4)]);
  identityCase(record(pick(2) ? name : 'Set ' + (pick(99) + 1), randomTree(pick(6), i % 2 === 0),
    [undefined, -1, 0, 1, MAX, MAX + 1, 0.5][pick(7)]));
}
process.stdout.write(JSON.stringify(cases));
