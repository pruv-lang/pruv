import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { join } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

const args = process.argv.slice(2);
const copy = args.shift();
const seed = Number(args[0] ?? 1);
const random = Number(args[1] ?? 600);
assert.ok(copy && Number.isSafeInteger(seed) && Number.isSafeInteger(random) && random >= 0);
const source = 'src/desktop/remote-lifecycle.ts';
// LMAP-O: fixed snapshot of Lair 15d7f777, lines 17–47.
const pinned = [
  "export function remoteResolve(value: unknown): RemoteResolve {",
  "  const resolve = (value ?? {}) as { closeTerminals?: unknown; discardUnsaved?: unknown; endTemporary?: unknown };",
  "  return { closeTerminals: resolve.closeTerminals === true, discardUnsaved: resolve.discardUnsaved === true, endTemporary: resolve.endTemporary === true };",
  "}",
  "",
  "/** 막힘 거절(폰 약속 4.4 pc-blocked). 글은 사람이 읽을 요약, detail.blockers가 목록이다. */",
  "export function blockedRefusal(what: 'restart' | 'backup' | 'restore' | 'import', blockers: RemoteBlocker[]): Error {",
  "  // 문장은 그대로(E3). 전송 글의 목록 줄은 호스트 화면 언어로 그리고(list, 옛 화면용), 한국어·영어 목록을 따로 실어 받는 화면이 자기 언어로 고른다(listKo·listEn).",
  "  // detail.blockers 가 기계 목록이다.",
  "  const lineIn = (language: UiLanguage, item: RemoteBlocker): string => item.kind === 'active-work' ? wireText.in(language, 'wireRemote.blocked.activeWork', { count: item.count })",
  "    : item.kind === 'storage-error' ? wireText.in(language, 'wireRemote.blocked.storageError')",
  "      : item.kind === 'copy-saving' ? wireText.in(language, 'wireRemote.blocked.copySaving')",
  "        : item.kind === 'send-pending' ? wireText.in(language, 'wireRemote.blocked.sendPending')",
  "          : item.kind === 'busy-terminals' ? wireText.in(language, 'wireRemote.blocked.busyTerminals', { count: item.items.length })",
  "            : item.kind === 'temporary' ? wireText.in(language, 'wireRemote.blocked.temporary', { count: item.count })",
  "              : wireText.in(language, 'wireRemote.blocked.unsaved', { count: item.items.length });",
  "  const pieces = blockers.map((item): [WireText, string] => item.kind === 'active-work' ? [wire('wireRemote.blocked.activeWork', { count: item.count }), `진행 중이거나 승인 대기인 작업 ${item.count}개`]",
  "    : item.kind === 'storage-error' ? [wire('wireRemote.blocked.storageError'), '저장하지 못한 결과']",
  "      : item.kind === 'copy-saving' ? [wire('wireRemote.blocked.copySaving'), '사본 저장이나 백업 중']",
  "        : item.kind === 'send-pending' ? [wire('wireRemote.blocked.sendPending'), '연결한 컴퓨터의 Lair 창에서 보낸 요청의 접수 확인 중']",
  "          : item.kind === 'busy-terminals' ? [wire('wireRemote.blocked.busyTerminals', { count: item.items.length }), `프로그램이 도는 터미널 ${item.items.length}개`]",
  "            : item.kind === 'temporary' ? [wire('wireRemote.blocked.temporary', { count: item.count }), `임시 대화 ${item.count}개(다시 시작하면 사라져)`]",
  "              : [wire('wireRemote.blocked.unsaved', { count: item.items.length }), `연결한 컴퓨터의 Lair 창에 저장하지 않은 글 ${item.items.length}개`]);",
  "  const lines = pieces.map(([, sentence]) => sentence);",
  "  const list = pieces.map(([text, sentence]) => wireLocal(text, sentence)).join(', ');",
  "  const listKo = blockers.map(item => lineIn('ko', item)).join(', ');",
  "  const listEn = blockers.map(item => lineIn('en', item)).join(', ');",
  "  const key = what === 'restart' ? 'wireRemote.blocked.restart' : what === 'backup' ? 'wireRemote.blocked.backup' : what === 'restore' ? 'wireRemote.blocked.restore' : 'wireRemote.blocked.import';",
  "  const args = { list, listKo, listEn };",
  "  return doorRefusal('pc-blocked', wire(key, args), `연결한 컴퓨터를 ${what === 'restart' ? '다시 시작' : what === 'backup' ? '백업' : what === 'restore' ? '복원' : '가져오기'}할 수 없어. ${lines.join(', ')}.`, { blockers });",
  "}"
];

const lines = readFileSync(join(copy, source), 'utf8').split(/\r?\n/);
pinned.forEach((line, i) => assert.equal(lines[16 + i], line, source + ':' + (17 + i)));
const wire = (key, args) => ({ key, args });
const oracle = new Function('wireText', 'wire', 'wireLocal', 'doorRefusal',
  stripTypeScriptTypes(pinned.join('\n').replace(/^export /gm, '')) +
  '\nreturn { remoteResolve, blockedRefusal };',
) ({ in: (_language, key, args) => JSON.stringify(wire(key, args)) },
  wire, (_text, sentence) => sentence,
  (_reason, text, sentence) => ({ text, sentence }));

const kinds = ['active-work', 'storage-error', 'copy-saving', 'send-pending',
  'busy-terminals', 'temporary', 'unsaved'];
const operation = ['restart', 'backup', 'restore', 'import'];
const keys = ['activeWork', 'storageError', 'copySaving', 'sendPending',
  'busyTerminals', 'temporary', 'unsaved'];
const prefix = 'wireRemote.blocked.';
const flags = ['closeTerminals', 'discardUnsaved', 'endTemporary'];
const cases = [];
const add = (op, args, expected) => cases.push({
  input: [op, ...args].join(' '), expected: String(expected),
});
const vector = values => values.length ? values.join(',') : '-';
const item = (kind, count, length) => ({ kind: kinds[kind] ?? 'unknown', count, items: Array(length) });
const what = code => operation[code] ?? 'unknown';

function resolve(bits, value) {
  const result = oracle.remoteResolve(value);
  add('resolve_flags', bits, flags.reduce((packed, flag, i) => packed + Number(result[flag]) * 2 ** i, 0));
}

function blocker(kind, count, length, effective) {
  const result = oracle.blockedRefusal('restart', [item(kind, count, length)]);
  const [line] = result.text.args.listKo.split(', ').map(JSON.parse);
  const key = keys.findIndex(name => line.key === prefix + name);
  assert.ok(key >= 0);
  add('blocker_key', [kind], key);
  add('blocker_count', [kind, count, length], line.args?.count ?? 0);
  const row = oracle.blockedRefusal('restart', [item(kind, effective, 0)]);
  // For item-length kinds reuse the actual array length as the effective count.
  // For count kinds use a separate value so the two sources can differ.
  const sentence = (key === 4 || key === 6) ? result.text.args.list : row.text.args.list;
  add('blocker_sentence', [kind, (key === 4 || key === 6) ? length : effective], sentence);
}

function blocked(code, rows) {
  const result = oracle.blockedRefusal(what(code), rows.map(([kind, count]) => {
    // Both effective-count sources get the same value in this projection.
    return item(kind, count, count);
  }));
  const key = operation.findIndex(name => result.text.key === prefix + name);
  assert.ok(key >= 0);
  add('what_key', [code], key);
  add('blocked_sentence', [code, vector(rows.map(([kind]) => kind)),
    vector(rows.map(([, count]) => count))], result.sentence);
}

for (let mask = 0; mask < 64; mask++) {
  const bits = Array.from({ length: 6 }, (_, bit) => (mask >>> bit) & 1);
  const value = Object.fromEntries(flags.flatMap((flag, i) =>
    bits[2 * i] ? [[flag, Boolean(bits[2 * i + 1])]] : []));
  resolve(bits, value);
}
for (const value of [null, undefined, 0, '한글']) resolve([0, 0, 0, 0, 0, 0], value);
for (const value of [1, 'true', null, {}, [], undefined]) {
  resolve([1, 0, 1, 1, 1, 0], {
    closeTerminals: value, discardUnsaved: true, endTemporary: value,
  });
}
const kindCodes = [-Number.MAX_SAFE_INTEGER, -1, 0, 1, 2, 3, 4, 5, 6, 7, Number.MAX_SAFE_INTEGER];
for (const kind of kindCodes) {
  blocker(kind, 0, 0, 0);
  blocker(kind, 17, 9, 10);
  blocker(kind, Number.MAX_SAFE_INTEGER, 100, Number.MAX_SAFE_INTEGER);
}
for (const code of [-Number.MAX_SAFE_INTEGER, -1, 0, 1, 2, 3, 4, Number.MAX_SAFE_INTEGER]) {
  blocked(code, []);
  blocked(code, [[0, 1]]);
  blocked(code, kindCodes.map((kind, i) => [kind, i]));
}
blocked(0, Array.from({ length: 256 }, (_, i) => [i % 7, i % 11]));

let state = seed >>> 0;
function next(limit) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor((state / 2 ** 32) * limit);
}
for (let i = 0; i < random; i++) {
  blocker(kindCodes[next(kindCodes.length)], next(1_000_000), next(64), next(1_000_000));
  blocked(next(8) - 2, Array.from({ length: next(20) }, () => [next(11) - 2, next(32)]));
}

process.stdout.write(JSON.stringify(cases));
console.error(`LMAP-O: pinned ${pinned.length} lines at 15d7f777, seed ${seed}, ${random} random rounds`);
