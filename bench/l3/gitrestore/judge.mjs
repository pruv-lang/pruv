import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join, posix, win32 } from 'node:path';
import { runInNewContext } from 'node:vm';

// Exact Lair 8bd72631 lines. Evaluate only these snippets.
const pinned = {
  "git-panel.ts": {
    "692": "function dirtyKinds(list: ChangesList): Map<string, 'M' | 'A' | 'D' | '!' | 'U'> {",
    "693": "  const rank = { '!': 5, U: 4, D: 3, A: 2, M: 1 } as const;",
    "694": "  const kinds = new Map<string, 'M' | 'A' | 'D' | '!' | 'U'>();",
    "695": "  for (const entry of list.entries) {",
    "696": "    const kind = entry.kind === 'conflict' ? '!' : entry.untracked ? 'U' : entry.kind === 'deleted' ? 'D' : entry.kind === 'added' ? 'A' : 'M';",
    "697": "    const before = kinds.get(entry.path);",
    "698": "    if (!before || rank[kind] > rank[before]) kinds.set(entry.path, kind);",
    "699": "  }",
    "700": "  return kinds;",
    "701": "}",
    "702": "",
    "703": "/** 커밋 안 한 변경의 상태별 칩(파일마다 한 번). 0 인 상태는 숨기고 전부 0 이면 카드를 두지 않는다. */",
    "704": "function dirtyCard(list: ChangesList): HTMLElement[] {",
    "705": "  const chips = node('div', 'git-chips');",
    "706": "  const kinds = dirtyKinds(list);",
    "707": "  const count = (mark: string) => Array.from(kinds.values()).filter(kind => kind === mark).length;",
    "708": "  const items: Array<[string, string, number]> = [",
    "709": "    ['M', gitText('git.status.kind.modified'), count('M')],",
    "710": "    ['A', gitText('git.status.kind.added'), count('A')],",
    "711": "    ['D', gitText('git.status.kind.deleted'), count('D')],",
    "712": "    ['!', gitText('git.status.kind.conflict'), count('!')],",
    "713": "    ['U', gitText('git.status.kind.untracked'), count('U')],",
    "714": "  ];",
    "715": "  for (const [mark, label, n] of items) {",
    "716": "    if (!n) continue;",
    "717": "    const chip = node('span', 'git-chip');",
    "718": "    chip.dataset.git = mark;",
    "719": "    chip.append(node('i', ''), document.createTextNode(`${label} `), node('b', '', String(n)));",
    "720": "    chips.append(chip);",
    "721": "  }",
    "722": "  if (!chips.childElementCount) return [];",
    "723": "  const card = node('div', 'git-card');",
    "724": "  const head = node('div', 'git-card-head');",
    "725": "  head.append(node('span', 'git-card-title', gitText('git.sum.dirty')), node('span', 'git-cnt', String(kinds.size)));",
    "726": "  card.append(head, chips);",
    "727": "  return [card];",
    "728": "}"
  },
  "file-restore.ts": {
    "101": "const REASON_ORDER: RestoreProtectReason[] = ['other-session', 'shared', 'later', 'mixed', 'unconfirmed', 'outside', 'changed', 'overlap', 'broken', 'branch-excluded', 'unknown'];",
    "102": "const REASON_NOTES: Record<RestoreProtectReason, string> = {",
    "103": "  outside: '그 뒤 사용자나 다른 도구가 바꿨어',",
    "104": "  'other-session': '다른 대화의 요청이 바꿨어',",
    "105": "  shared: '같은 폴더에서 다른 대화가 함께 돌아 어느 쪽 변경인지 가려내지 못했어',",
    "106": "  mixed: '명령 위임·터미널이 함께 바꿔 이 요청의 변경만 가려내지 못했어',",
    "107": "  unconfirmed: '결과를 알 수 없는 요청이 바꿨어',",
    "108": "  broken: '변경 기록이 끊겨 확인하지 못했어',",
    "109": "  changed: '지금 내용이 마지막 기록과 달라(그 뒤 바뀜)',",
    "110": "  overlap: '겹치는 다른 폴더 범위의 기록에서도 바뀌었어',",
    "111": "  unknown: '기록에 없는 변경이라 확인하지 못했어',",
    "112": "  later: '원래 요청 뒤의 요청이나 되돌리기가 바꿨어',",
    "113": "  'branch-excluded': '갈래 쪽에서 체크포인트 밖이 됐어',",
    "114": "};",
    "144": "function reasonNote(reason: RestoreProtectReason, title: string | undefined): string {",
    "145": "  if (reason === 'other-session') return `다른 대화(${title})의 요청이 바꿨어`;",
    "146": "  if (reason === 'shared' && title) return `같은 폴더에서 다른 대화(${title})가 함께 돌아 어느 쪽 변경인지 가려내지 못했어`;",
    "147": "  return REASON_NOTES[reason];",
    "148": "}",
    "151": "function reasonWire(reason: RestoreProtectReason, title: string | undefined, untitled: boolean): WireText {",
    "152": "  const named = title !== undefined && !untitled;",
    "153": "  if (reason === 'other-session') return named ? wire('wireWork.restore.protect.otherSessionNamed', { title }) : wire('wireWork.restore.protect.otherSession');",
    "154": "  if (reason === 'shared') return named ? wire('wireWork.restore.protect.sharedNamed', { title }) : wire('wireWork.restore.protect.shared');",
    "155": "  if (reason === 'branch-excluded') return wire('wireWork.restore.protect.branchExcluded');",
    "156": "  return wire(`wireWork.restore.protect.${reason}`);",
    "157": "}",
    "160": "function protectNote(reasons: Map<RestoreProtectReason, string | undefined>, untitled: Set<RestoreProtectReason>): { note: string; noteI18n: WireText } {",
    "161": "  const list = REASON_ORDER.filter(reason => reasons.has(reason));",
    "162": "  const note = list.map(reason => reasonNote(reason, reasons.get(reason))).join(' · ');",
    "163": "  if (list.length === 1) return { note, noteI18n: reasonWire(list[0], reasons.get(list[0]), untitled.has(list[0])) };",
    "164": "  const parts = list.map(reason => wireReason(new WireError(reasonWire(reason, reasons.get(reason), untitled.has(reason)), reasonNote(reason, reasons.get(reason)))));",
    "165": "  const args = { reason: parts.map(part => part.reason).join(' · '), reasonEn: parts.map(part => part.reasonEn).join(' · ') };",
    "166": "  return { note, noteI18n: wire('wireWork.command.errorCombined', args) };",
    "167": "}",
    "170": "export function excludedAt(record: CheckpointRecord, path: string): CheckpointExcludeReason | undefined {",
    "171": "  return record.excluded.find(item => item.path === path || (item.path.endsWith('/') && path.startsWith(item.path)))?.reason;",
    "172": "}",
    "188": "function safeParts(path: string): string[] | undefined {",
    "189": "  if (!path || path.length > 4096 || path.includes('\\0') || path.includes('\\\\') || path.startsWith('/') || isAbsolute(path)) return undefined;",
    "190": "  const parts = path.split('/');",
    "191": "  if (parts.some(part => !part || part === '.' || part === '..' || part.toLowerCase() === '.git')) return undefined;",
    "192": "  return parts;",
    "193": "}"
  }
};

const [directory, seed, random] = process.argv.slice(2);
function source(name) {
    const actual = readFileSync(join(directory, name), 'utf8').split(/\r?\n/);
    return Object.entries(pinned[name]).map(([number, line]) => {
        assert.equal(actual[Number(number) - 1], line, name + ':' + number);
        return line;
    }).join('\n');
}

function node(tag, className, text) {
    return {
        tag, className, text, dataset: {}, children: [],
        append(...children) { this.children.push(...children); },
        get childElementCount() { return this.children.length; },
    };
}
const wire = (key, args) => ({key, args});
class WireError {
    constructor(text) { this.text = text; }
}
function load(name, exports, stubs) {
    const text = source(name).replace(/^export /gm, '');
    return runInNewContext(stripTypeScriptTypes(text) + '\n({' + exports + '})', stubs);
}
const panel = load('git-panel.ts', 'dirtyKinds, dirtyCard', {
    node, gitText: key => key, document: {createTextNode: text => text},
});
function restoreOracle(isAbsolute) {
    return load('file-restore.ts', 'REASON_ORDER, reasonNote, reasonWire, protectNote, excludedAt, safeParts', {
        isAbsolute, wire, WireError, wireReason: (_error, note) => ({reason: note, reasonEn: note}),
    });
}
const restore = restoreOracle(posix.isAbsolute);
const windows = restoreOracle(win32.isAbsolute);
const reasons = ['other-session', 'shared', 'later', 'mixed', 'unconfirmed', 'outside',
    'changed', 'overlap', 'broken', 'branch-excluded', 'unknown'];
assert.deepEqual(Array.from(restore.REASON_ORDER), reasons);
const kinds = ['added', 'deleted', 'modified', 'conflict'];
const marks = ['M', 'A', 'D', '!', 'U'];

const hex = text => Buffer.from(text).toString('hex') || '-';
const list = items => items.join(',') || '-';
const texts = items => [items.length, ...items.map(hex)].join(' ');
const cases = [];
function add(input, expected, normalized = expected) {
    const row = {input, expected};
    if (normalized !== expected) Object.assign(row, {normalized, known: 'KD-1'});
    cases.push(row);
}

function dirty(rows) {
    const input = {entries: rows.map(([path, kind, flag]) => ({path, kind: kinds[kind], untracked: flag}))};
    const byPath = panel.dirtyKinds(input);
    const [card] = panel.dirtyCard(input);
    const counts = Array(6).fill(0);
    const chips = (card?.children[1].children ?? []).map(chip => {
        const index = marks.indexOf(chip.dataset.git);
        assert(index >= 0);
        counts[index] = Number(chip.children[2].text);
        return index;
    });
    counts[5] = card ? Number(card.children[0].children[1].text) : 0;
    assert.equal(counts[5], byPath.size);
    add(['dirty', texts(rows.map(row => row[0])), list(rows.map(row => row[1])),
        list(rows.map(row => Number(row[2])))].join(' '), list(counts) + ':' + list(chips));
}

function reasonTitle(title) { return title === undefined ? 'ignored payload' : title; }
function reason(code, title, untitled) {
    const key = reasons[code];
    const realWire = restore.reasonWire(key, title, untitled);
    const note = restore.reasonNote(key, title);
    const spec = code === 0 && title === undefined ? '다른 대화()의 요청이 바꿨어' : note;
    const wireResult = realWire.key + ':' + (realWire.args ? hex(realWire.args.title) : '~');
    add(['reason', code, hex(reasonTitle(title)), Number(title !== undefined), Number(untitled)].join(' '),
        hex(note) + ':' + wireResult, hex(spec) + ':' + wireResult);
}
function protect(rows) {
    const map = new Map(rows.map(([code, title]) => [reasons[code], title]));
    const untitled = new Set(rows.filter(row => row[2]).map(row => reasons[row[0]]));
    const order = restore.REASON_ORDER.filter(key => map.has(key));
    const note = restore.protectNote(map, untitled).note;
    if (map.has('other-session') && map.get('other-session') === undefined) {
        assert(note.startsWith('다른 대화(undefined)의 요청이 바꿨어'));
    }
    const result = list(order.map(key => reasons.indexOf(key))) + ':';
    const spec = map.has('other-session') && map.get('other-session') === undefined
        ? note.replace(/^다른 대화\(undefined\)의 요청이 바꿨어/, '다른 대화()의 요청이 바꿨어')
        : note;
    add(['protect', list(rows.map(row => row[0])), texts(rows.map(row => reasonTitle(row[1]))),
        list(rows.map(row => Number(row[1] !== undefined))), list(rows.map(row => Number(row[2])))].join(' '),
        result + hex(note), result + hex(spec));
}
function excluded(paths, path) {
    const result = restore.excludedAt({excluded: paths.map((path, index) => ({path, reason: index}))}, path);
    add(['excluded', texts(paths), hex(path)].join(' '), String(result ?? -1));
}
function safe(path, win) {
    const flag = win && win32.isAbsolute(path);
    const result = (win ? windows : restore).safeParts(path) !== undefined;
    add(['safe', hex(path), Number(flag)].join(' '), String(Number(result)));
}

dirty([]);
for (let kind = 0; kind < 4; kind++) {
    for (const untracked of [false, true]) {
        dirty([['한😀', kind, untracked]]);
        for (let other = 0; other < 4; other++) {
            for (const flag of [false, true]) dirty([['dup', kind, untracked], ['dup', other, flag]]);
        }
    }
}
dirty([['a', 2, false], ['b', 0, false], ['c', 1, false], ['d', 3, false], ['e', 0, true]]);
protect([]);
for (let code = 0; code < reasons.length; code++) {
    for (const title of [undefined, '', '제목 😀|']) {
        for (const untitled of [false, true]) {
            reason(code, title, untitled);
            protect([[code, title, untitled]]);
        }
    }
}
protect(reasons.map((_, code) => [code, '대화 ' + code, code % 2 === 0]).reverse());
excluded([], '');
excluded([''], '');
excluded(['', 'x', 'x/', 'x/y'], 'x/y');
excluded(['x/y', 'x/', 'x/y'], 'x/y');
excluded(['x/', 'x/y'], 'x');
excluded(['x/'], 'x/');
excluded(['한/'], '한/😀');
for (const path of ['', 'a', '.', '..', '.git', '.GIT', 'a/.GiT/b', 'a/.gİt', 'a/.gitx',
    'a//b', 'a/', '/a', '//a', 'x\\y', 'a\0b', 'C:/x', 'C:x', '\\\\host\\share',
    'a'.repeat(4096), 'a'.repeat(4097), '한'.repeat(4096), '한'.repeat(4097),
    '😀'.repeat(2048), '😀'.repeat(2048) + 'a', '😀'.repeat(2047) + '/한',
    '😀'.repeat(2047) + '/한a']) {
    safe(path, false);
    safe(path, true);
}

let state = Number(seed) >>> 0;
function pick(n) {
    state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
    return (state >>> 8) % n;
}
const pieces = ['a', 'b', '.', '..', '.GIT', '한', '😀', '', 'C:', 'z\\q', 'é', 'e\u0301'];
function pathSample() {
    return Array.from({length: 1 + pick(5)}, () => pieces[pick(pieces.length)]).join('/');
}
for (let i = 0; i < Number(random); i++) {
    const paths = Array.from({length: 1 + pick(8)}, pathSample);
    dirty(Array.from({length: pick(24)}, () => [paths[pick(paths.length)], pick(4), pick(2) === 1]));
    const order = reasons.map((_, code) => code);
    for (let j = order.length - 1; j > 0; j--) {
        const k = pick(j + 1);
        [order[j], order[k]] = [order[k], order[j]];
    }
    protect(order.slice(0, pick(12)).map(code => [code, [undefined, '', pathSample()][pick(3)], pick(2) === 1]));
    const base = paths[pick(paths.length)];
    const item = pick(2) ? base : base + '/';
    paths.splice(pick(paths.length + 1), 0, item);
    excluded(paths, [base, base + '/하위', pathSample()][pick(3)]);
    safe(pathSample(), pick(2) === 1);
}

process.stdout.write(JSON.stringify(cases));
