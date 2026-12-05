import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, seed = '1', random = '600'] = process.argv.slice(2);
const pinned = [
  [
    39,
    [
      "export function isWireText(value: unknown): value is WireText {",
      "  if (!value || typeof value !== 'object' || Array.isArray(value)) return false;",
      "  const { key, args } = value as { key?: unknown; args?: unknown };",
      "  if (typeof key !== 'string' || !key || key.length > 200) return false;",
      "  if (args === undefined) return true;",
      "  if (!args || typeof args !== 'object' || Array.isArray(args)) return false;",
      "  return Object.values(args).every(item => typeof item === 'string' || (typeof item === 'number' && Number.isFinite(item)));",
      "}"
    ]
  ],
  [
    52,
    [
      "export const LEGACY_ARGS: Readonly<Record<string, Readonly<Record<string, string>>>> = {",
      "  'wireRemote.blocked.restart': { listKo: 'list', listEn: 'list' },",
      "  'wireRemote.blocked.backup': { listKo: 'list', listEn: 'list' },",
      "  'wireRemote.blocked.restore': { listKo: 'list', listEn: 'list' },",
      "  'wireRemote.blocked.import': { listKo: 'list', listEn: 'list' },",
      "  'wireWork.held.nextStartFailed': { reasonEn: 'reason' },",
      "  'wireWork.policy.reason.accountBlocked': { blockedEn: 'blocked' },",
      "  'wireWork.sync.failed': { reasonEn: 'reason' },",
      "  'wireEngine.detail.accountUnknown': { reasonEn: 'reason' },",
      "  'wireEngine.detail.agyLoginUnknown': { reasonEn: 'reason' },",
      "  'wireWork.change.copyRemoveRecordFailed': { detailEn: 'detail' },",
      "  'wireWork.change.discardRecordFailed': { detailEn: 'detail' },",
      "  'wireWork.change.scheduleSaveFailed': { detailEn: 'detail' },",
      "  'wireRequests.service.compareNotRecorded': { reasonEn: 'reason' },",
      "  'wireWork.held.folderWaitStartFailed': { reasonEn: 'reason' },",
      "  'wireDoor.web.providerConnectFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.undoOutside': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.undoCommand': { reasonEn: 'reason', detailEn: 'detail' },",
      "  'wireWork.worktree.err.createFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.compareFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.removeFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.branchListFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.statusReadFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.branchCreateFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.branchSwitchFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.branchRenameFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.mergeBaseNotFound': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.baseDiffReadFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.fileReadFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.plannedReadFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.incomingReadFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.sourceSameNameFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.cleanedBranchFailed': { reasonEn: 'reason' },",
      "  'wireWork.deleg.prepare.worktreeFailed': { detailEn: 'detail' },",
      "  'wireWork.deleg.prepare.filesFailed': { detailEn: 'detail' },",
      "  'wireRequests.service.restoreSkipped': { listEn: 'list' },",
      "  'wireWork.worktree.err.undoHeadMoved': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.undoLeftover': { reasonEn: 'reason' },",
      "  'wireWork.worktree.err.undoUnverified': { reasonEn: 'reason', detailEn: 'detail' },",
      "  'wireWork.worktree.err.manifestSaveFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.note.includeFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.copy.reasonCopyFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.copy.msgStopped': { reasonEn: 'reason' },",
      "  'wireWork.worktree.copy.msgStoppedBackup': { reasonEn: 'reason' },",
      "  'wireRecords.restore.result.interruptedStuck': { reasonEn: 'reason' },",
      "  'wireRecords.restore.result.failedStuck': { reasonEn: 'reason' },",
      "  'wireRecords.restore.result.failedRolledBack': { reasonEn: 'reason' },",
      "  'wireEngine.detail.versionFailed': { reasonEn: 'reason' },",
      "  'wireEngine.detail.grokPrepareApp': { reasonEn: 'reason' },",
      "  'wireEngine.detail.grokPrepareAccount': { reasonEn: 'reason' },",
      "  'wireEngine.detail.grokLoginUnknown': { reasonEn: 'reason' },",
      "  'wireEngine.notice.grokNoAppTools': { reasonEn: 'reason' },",
      "  'wireWork.deleg.item.snapshotUnreadable': { detailEn: 'detail' },",
      "  'wireEngine.detail.readyWho': { headEn: 'head' },",
      "  'wireEngine.detail.readyNoLogin': { headEn: 'head' },",
      "  'wireEngine.detail.readyApiKey': { headEn: 'head' },",
      "  'wireEngine.detail.readyOther': { headEn: 'head' },",
      "  'wireEngine.detail.loginSignedOut': { headEn: 'head' },",
      "  'wireEngine.detail.codexDamaged': { headEn: 'head' },",
      "  'wireEngine.detail.codexUnsupportedFile': { headEn: 'head' },",
      "  'wireEngine.detail.usageLimit': { headEn: 'head' },",
      "  'wireEngine.detail.usageLimitUntil': { headEn: 'head' },",
      "  'wireEngine.detail.modelsUnknownReason': { headEn: 'head', reasonEn: 'reason' },",
      "  'wireEngine.detail.accountUnknownReason': { headEn: 'head', reasonEn: 'reason' },",
      "  'wireEngine.detail.codexAccountCheckFailedReason': { headEn: 'head', reasonEn: 'reason' },",
      "  'wireRecords.sync.keyNotKept': { reasonEn: 'reason' },",
      "  'wireEngine.mcp.connectFailed': { reasonEn: 'reason' },",
      "  'wireRequests.service.storageIncomplete': { reasonEn: 'reason' },",
      "  'wireWork.unused.storageFailed': { detailEn: 'detail' },",
      "  'wireExtra.import.storageError': { errorEn: 'error' },",
      "  'wireWork.undo.storageFailed': { detailEn: 'detail' },",
      "  'wireWork.worktree.err.recordSaveFailed': { reasonEn: 'reason' },",
      "  'wireWork.worktree.note.setupRecordFailed': { reasonEn: 'reason' },",
      "  'wireWork.notice.worktreePrepNotSaved': { reasonEn: 'reason' },",
      "  'wireWork.notice.branchDraftNotFilled': { reasonEn: 'reason' },",
      "  'wireWork.notice.scheduleCleanFailed': { reasonEn: 'reason' },",
      "  'wireWork.schedule.endFailed': { reasonEn: 'reason' },",
      "  'wireRecords.backup.upgradeFailed': { reasonEn: 'reason' },",
      "  'wireWork.deleg.prepare.failed': { detailEn: 'detail' },",
      "  'wireWork.rules.projectFolder': { detailEn: 'detail' },",
      "  'wireWork.notice.memoryAutoSaveFailed': { reasonEn: 'reason' },",
      "  'wireWork.notice.memoryAutoSaveResumeFailed': { reasonEn: 'reason' },",
      "  'wireGithub.create.readFail': { reasonEn: 'reason' },",
      "  'wireWork.held.engineNotReady': { problemEn: 'problem' },",
      "  'wireWork.appAction.approvalBody': { actionEn: 'action' },",
      "  'wireWork.attention.appAction': { actionEn: 'action' },",
      "  // B-1036 이전에 저장한 계획 줄은 제목·단계 이름 한 칸뿐이라 영어 칸도 그 값을 쓴다.",
      "  'wireWork.appAction.planLineAll': { titleEn: 'title', namesEn: 'names' },",
      "  'wireWork.appAction.planLineAllSkipped': { titleEn: 'title', namesEn: 'names' },",
      "  'wireWork.appAction.planLineUser': { titleEn: 'title' },",
      "  'wireWork.appAction.planLineAborted': { titleEn: 'title' },",
      "  'wireWork.appAction.planLineStopped': { titleEn: 'title' },",
      "};"
    ]
  ],
  [
    149,
    [
      "function argsOf(value: WireText): Record<string, string | number> {",
      "  const params = value.args ?? {};",
      "  const legacy = Object.prototype.hasOwnProperty.call(LEGACY_ARGS, value.key) ? LEGACY_ARGS[value.key] : undefined;",
      "  if (!legacy) return params;",
      "  const filled = { ...params };",
      "  for (const [name, old] of Object.entries(legacy)) {",
      "    if (!Object.prototype.hasOwnProperty.call(filled, name) && Object.prototype.hasOwnProperty.call(params, old)) filled[name] = params[old];",
      "  }",
      "  return filled;",
      "}"
    ]
  ],
  [
    161,
    [
      "function render(language: UiLanguage, value: unknown): string | undefined {",
      "  if (!isWireText(value) || !t.has(value.key)) return undefined;",
      "  const table = (language === 'en' ? en : ko) as Readonly<Record<string, string>>;",
      "  const template = Object.prototype.hasOwnProperty.call(table, value.key) ? table[value.key] : (ko as Readonly<Record<string, string>>)[value.key];",
      "  if (typeof template !== 'string') return undefined;",
      "  const params = argsOf(value);",
      "  let complete = true;",
      "  const text = template.replace(/\\{([^{}]+)\\}/g, (_whole, name: string) => {",
      "    if (!Object.prototype.hasOwnProperty.call(params, name)) { complete = false; return ''; }",
      "    return String(params[name]);",
      "  });",
      "  return complete ? text : undefined;",
      "}",
      "",
      "/** 고정 한국어 글. 기존 문장이 없는 새 글의 문장 칸에만 쓴다(E3). 주 프로세스 언어와 상관없다."
    ]
  ],
  [
    177,
    [
      "export function wireKo(value: WireText): string {",
      "  return render('ko', value) ?? value.key;",
      "}",
      ""
    ]
  ],
  [
    182,
    [
      "export function wireLocal(value: unknown, fallback: string, language: UiLanguage = uiLanguage()): string {",
      "  return render(language, value) ?? fallback;",
      "}",
      "",
      "/** 키 + 인자를 실은 오류. message 는 기존 문장 그대로(E3), 없으면 고정 한국어. code 는 기계 판정용(E1). */"
    ]
  ]
];

const lines = readFileSync(join(copy, 'src/shared/i18n/wire.ts'), 'utf8').split(/\r?\n/);
const pieces = pinned.map(([start, expected]) => expected.map((line, i) => {
  assert.equal(lines[start + i - 1], line, 'wire.ts:' + (start + i));
  return lines[start + i - 1];
}).join('\n'));

// The pinned ranges also include the opening comment lines at 175 and 186.
pieces[3] = pieces[3].split("\n").slice(0, 13).join("\n");
pieces[5] = pieces[5].split("\n").slice(0, 3).join("\n");
const ko = {};
const en = {};
const own = (object, key) => Object.prototype.hasOwnProperty.call(object, key);
const t = { has: key => own(ko, key) };
const uiLanguage = () => 'en';
const { isWireText, LEGACY_ARGS, argsOf, render, wireKo, wireLocal } =
  new Function("ko", "en", "t", "uiLanguage",
    stripTypeScriptTypes(pieces.join("\n").replace(/^export /gm, "")) +
    "\nreturn { isWireText, LEGACY_ARGS, argsOf, render, wireKo, wireLocal };"
  )(ko, en, t, uiLanguage);

const cases = [];
const hex = s => Buffer.from(s).toString('hex') || '-';
const list = (xs, encode = x => x) => [xs.length, ...xs.map(encode)].join(' ');
const obj = value => !!value && typeof value === 'object' && !Array.isArray(value);
const kind = value => typeof value === 'string' ? 0 : Number.isFinite(value) ? 1 : 2;
const add = (op, args, expected) => cases.push({ input: [op, ...args].join(' '), expected });
function validate(value) {
  const object = obj(value);
  const key = object ? value.key : undefined;
  const args = object ? value.args : undefined;
  add('valid', [+object, +(typeof key === 'string'), hex(typeof key === 'string' ? key : ''),
    args === undefined ? 0 : obj(args) ? 1 : 2,
    list(obj(args) ? Object.values(args).map(kind) : [])], String(+isWireText(value)));
}

function legacy(key, names) {
  const args = Object.fromEntries(names.map((name, i) => [name, i]));
  const filled = argsOf({ key, args });
  const row = own(LEGACY_ARGS, key) ? Object.keys(LEGACY_ARGS[key]) : null;
  const expected = row ? [1] : [0];
  row?.forEach((name, index) => {
    if (!own(args, name) && own(filled, name)) expected.push(index, filled[name]);
  });
  add('legacy', [hex(key), list(names, hex)], expected.join(' '));
}

function renders(key, template, args, language = 'en', translation = undefined) {
  delete ko[key];
  delete en[key];
  if (template !== undefined) Object.defineProperty(ko, key, { value: template, configurable: true });
  if (translation !== undefined) Object.defineProperty(en, key, { value: translation, configurable: true });
  const value = { key, args };
  const entries = Object.entries(args ?? {});
  const fallback = '받은 문장';
  for (const [op, lang, expected] of [
    ['render', language, render(language, value)], ['ko', 'ko', wireKo(value)],
    ['local', language, language === 'en' ? wireLocal(value, fallback) : wireLocal(value, fallback, language)],
  ]) {
    const chosen = lang === 'en' && own(en, key) ? en[key] : ko[key];
    const args = [+isWireText(value), +(t.has(key) && typeof chosen === 'string'),
      hex(key), hex(typeof chosen === 'string' ? chosen : ''),
      list(entries.map(([name]) => name), hex), list(entries.map(([, arg]) => String(arg)), hex)];
    if (op === 'local') args.push(hex(fallback));
    add(op, args, expected === undefined ? 'N' : 'S' + hex(expected));
  }
}

for (const value of [null, [], false, 'text', {}, { key: 3 }, { key: '' }]) validate(value);
for (const ch of ['a', 'é', '한', '😀']) {
  for (const units of [199, 200, 201, 202]) {
    const key = ch.repeat(Math.floor(units / ch.length)) + 'x'.repeat(units % ch.length);
    validate({ key });
    validate({ key, args: { x: 1 } });
  }
}
for (const args of [undefined, {}, [], null, 1, { a: NaN }, { a: Infinity }, { a: -Infinity },
  { a: '한', b: -0, c: 1e100 }, { a: true }, { a: '' }, { a: 'yes', b: null }, new Date(0),
  Object.create({ inherited: NaN }), Object.fromEntries([['__proto__', NaN], ['toString', 'ok']])]) {
  validate({ key: 'x', args });
}

for (const [key, row] of Object.entries(LEGACY_ARGS)) {
  const pairs = Object.entries(row);
  legacy(key, []);
  legacy(key, [...new Set(pairs.map(([, old]) => old))].reverse());
  for (const [name, old] of pairs) {
    for (const names of [[], [old], [name], [old, name]]) {
      legacy(key, ['noise', ...names]);
      renders(key, '{' + name + '}', Object.fromEntries(names.map((n, i) => [n, '값' + i])));
    }
  }
}
for (const key of ['', 'missing', '__proto__', 'toString', 'constructor']) legacy(key, ['list', key]);
for (const template of ['', '리터럴', '{}', '{{a}', '{a', '}{a}}', '{x{a}b}', '{a}{a}', '{{}}',
  'é{한😀}끝 {a}', '{a}{missing}', '{missing}{a}', '{__proto__}/{toString}', '{a\nb}', '{a\0b}']) {
  renders('x', template, Object.fromEntries([
    ['a', '{do not expand}'], ['한😀', 'é'], ['__proto__', 5], ['toString', -0], ['a\nb', ''], ['a\0b', 'nul'],
  ]));
}
for (const key of ['', '__proto__', 'toString']) {
  renders(key, undefined, {});
  renders(key, '{' + key + '}', Object.fromEntries([[key, '직접']]));
  renders(key, '{' + key + '}', {});
}
renders('x', '한국어 {a}', { a: 1e-7 }, 'en', 'English {a}');
renders('x', '한국어 {a}', { a: 1e21 }, 'ko', 'English {a}');
renders('x', '한국어', {}, 'en', 7);
renders('x', 7, {}, 'en', 'English');
renders('x', 'template', { a: Infinity });
renders('x', 'template', { a: -Infinity });
renders('x', 'template', { a: NaN });

let state = Number(seed) >>> 0;
const next = n => {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
};
const keys = [...Object.keys(LEGACY_ARGS), '__proto__', 'toString', '일반😀'];
const chunks = ['{', '}', 'a', '한', '😀', '{a}', '{한}', '{}', '\n', '{{a}', '{toString}'];
for (let i = 0; i < Number(random); i++) {
  const key = keys[next(keys.length)];
  const candidates = own(LEGACY_ARGS, key) ? Object.entries(LEGACY_ARGS[key]).flat() : [];
  const names = [...new Set([...candidates, 'a', '한', '😀', 'toString', '__proto__'])].filter(() => next(2));
  const args = Object.fromEntries(names.map(name => [name, ['é😀', 1e20, -0, NaN, ''][next(5)]]));
  const template = Array.from({length: next(36)}, () => chunks[next(chunks.length)]).join('');
  validate({ key, args });
  legacy(key, names);
  renders(key, template, args, next(2) ? 'ko' : 'en',
    next(2) ? '{a} / {한} / {{😀}' : undefined);
}
console.log(JSON.stringify(cases));
