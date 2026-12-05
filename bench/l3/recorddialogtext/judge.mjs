import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { registerHooks } from 'node:module';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, stage, seed, random] = process.argv.slice(2);
const source = name => readFileSync(resolve(copy, name), 'utf8');
const records = source('src/desktop/records-text.ts');
const core = source('src/shared/i18n/core.ts');
const dictionary = source('src/shared/i18n/desktop-system.ts');
const hash = contents => createHash('sha256').update(contents).digest('hex');
assert.equal(hash(records), 'decfbadaa6a60a875c068f35207173078829274a5ed51fa5fd6c34460f60b688');
assert.equal(hash(core), '4a3ca7186aa24736b9b23e7d59488e3da4d24d86f5a9c13962cc0dc87690afe4');
assert.equal(hash(dictionary.split('\n').filter(line => line.includes("'desktopSystem.records.")).join('\n')),
  '5d0ee042eca890510731e00da5fb9dee3b4205c67a1ca9b4e09faca174c5fa77');

const url = name => pathToFileURL(resolve(stage, name)).href;
writeFileSync(resolve(stage, 'core.ts'), core);
writeFileSync(resolve(stage, 'desktop-system.ts'), dictionary);
writeFileSync(resolve(stage, 'wire.ts'), 'export const wireLocal = (text, fallback) => text?.local ?? fallback;\n');
writeFileSync(resolve(stage, 'records-text.ts'), records
  .replace(/^import type .*;\n/m, '')
  .replaceAll('../shared/i18n/', './')
  .replace(/(from '\.\/[^']+)'/g, "$1.ts'"));
registerHooks({
  resolve(specifier, context, next) {
    return next(specifier === './core' && context.parentURL === url('desktop-system.ts')
      ? './core.ts' : specifier, context);
  },
});
const { t: translate } = await import(url('desktop-system.ts'));
const { setUiLanguage, uiLocale } = await import(url('core.ts'));
const lair = await import(url('records-text.ts'));
const t = (key, params) => translate('desktopSystem.records.' + key, params);
const wireLocal = (text, fallback) => text?.local ?? fallback;
const num = number => number.toLocaleString(uiLocale());
const size = bytes => bytes < 1048576
  ? Math.max(1, Math.round(bytes / 1024)) + 'KB'
  : (bytes / 1048576).toFixed(1) + 'MB';

const hex = value => Buffer.from(String(value), 'utf8').toString('hex') || '-';
const ref = index => '\u0000' + index + '\u0000';
function encode(value) {
  if (Array.isArray(value)) return 'v' + value.map(hex).join(',');
  if (typeof value === 'boolean') return value ? '1' : '0';
  if (typeof value === 'number') return String(value);
  if (/^\u0000\d+\u0000$/.test(value)) return "$" + value.slice(1, -1);
  return value.split(/\u0000(\d+)\u0000/).map((word, i) => i % 2 ? '$' + word : hex(word)).join(':');
}
function fixture(label) {
  const steps = [];
  return {
    call(name, ...args) {
      const output = ref(steps.length);
      steps.push([name, ...args.map(encode)].join(' '));
      return output;
    },
    finish(outputs, expected) {
      assert.equal(outputs.length, expected.length);
      const refs = outputs.map(value => '$' + value.split('\u0000')[1]);
      return { label, input: [...steps, 'out ' + refs.join(' ')].join('|'), expected: expected.map(hex).join(' ') };
    },
  };
}
function split(key, params) {
  const parts = t(key, { ...params, list: '\u0001' }).split('\u0001');
  assert.equal(parts.length, 2, key);
  return parts;
}
function names(call, list) {
  return call('names_list', list, ...split('namesMore', { n: list.length - 5 }));
}
function filed(call, folders, prefix) {
  const { filed, created, merged } = folders;
  const createdList = names(call, created);
  const mergedList = names(call, merged);
  return call('filed_part', filed, t(prefix + 'Filed', { count: filed }),
    created.length, t(prefix + 'Created', { list: createdList }),
    merged.length, t(prefix + 'Merged', { list: mergedList }));
}

function backupCase(label, backup) {
  const { call, finish } = fixture(label);
  const expected = lair.backupMessage(backup);
  const type = call('backup_type', backup.ok);
  const title = call('backup_title', backup.ok, t('backupDone'), t('backupMismatch'));
  const integrity = call('integrity_text', backup.integrity, t('integrityOk'));
  const match = call('match_text', backup.matchesSource, t('yes'), t('no'));
  const found = call('backup_found', backup.attachmentCopies, backup.attachmentsMissing);
  const [head, tail] = split('excluded', {});
  const detail = call('backup_message', backup.path, t('backupCounts', { ...backup, size: size(backup.bytes) }),
    t('backupChecks', { integrity, match, found, total: backup.attachmentCopies }),
    head, backup.excluded.map((name, i) => wireLocal(backup.excludedI18n?.[i], name)), tail, t('backupOpenHint'));
  return finish([type, title, detail], [expected.type === 'info' ? 0 : 1, expected.message, expected.detail]);
}
function restoreCase(label, backup, current) {
  const { call, finish } = fixture(label);
  const archive = backup.hasArchive === undefined ? 0 : backup.hasArchive ? 2 : 1;
  const detail = call('restore_question', backup.path, t('restoreBackupInfo', {
    ...backup, at: new Date(backup.createdAt).toLocaleString(uiLocale()), size: size(backup.bytes),
  }), t('restoreCurrent', { count: current }), backup.missingAttachments,
  t('restoreMissing', { count: backup.missingAttachments }), t('restoreChanges'), archive,
  t('restoreArchiveNone'), t('restoreArchiveIncluded'), t('restoreKept'), t('restoreProcedure'));
  return finish([detail], [lair.restoreQuestion(backup, current)]);
}
function previewCases(label, preview) {
  const { removed, unreadable, folders, attachments, favorites, fresh, already } = preview;
  const total = preview.conversations;
  const nothing = fixture(label + ' nothing');
  const detail = nothing.call('import_nothing_detail', t('importNothing', { total, already }), removed,
    t('importNothingRemoved', { count: removed }), unreadable.length,
    t('importNothingUnreadable', { count: unreadable.length }));
  const question = fixture(label);
  const { call } = question;
  const files = call('unreadable_files', unreadable.map(item => item.file));
  const filedPart = filed(call, folders, 'preview');
  const rest = call('rest_count', fresh, folders.filed);
  const { uploads, found } = attachments;
  const hasFound = found !== null;
  const code = call('attach_code', uploads === null, hasFound, found ?? 0, attachments.total);
  const actualFound = call('attach_found', hasFound, found ?? 0);
  const lost = call('attach_lost', hasFound, found ?? 0, attachments.total);
  const state = call('attach_text', code, t('attachNoFolder'), t('attachAll', { uploads }),
    t('attachSome', { found: actualFound, lost, uploads }));
  const message = call('import_question', preview.folder,
    t('previewCounts', { total, messages: num(preview.messages), fresh, already }),
    removed, t('previewRemoved', { count: removed }), unreadable.length,
    t('previewUnreadable', { count: unreadable.length, files }),
    t('previewFolders', { filed: filedPart, rest, favorites }),
    attachments.total, t('previewAttachments', { total: attachments.total, state }),
    t('importIncludes'), t('importExcludes'), t('importSourceKept'));
  const expectedCode = uploads === null ? 0 : found === attachments.total ? 1 : 2;
  return [
    nothing.finish([detail], [lair.importNothingDetail(preview)]),
    question.finish([code, actualFound, lost, message],
      [expectedCode, found ?? 0, attachments.total - (found ?? 0), lair.importQuestion(preview)]),
  ];
}
function resultCase(label, result) {
  const { call, finish } = fixture(label);
  const { removed, folders, favorites, folderName, skipped, failed } = result;
  const filedPart = filed(call, folders, 'result');
  const rest = call('rest_count', result.imported, folders.filed);
  const [head, tail] = split('resultFailed', { count: failed.length });
  const detail = call('import_result_detail',
    t('resultCounts', { turns: num(result.turns), steers: num(result.steers), skipped }),
    removed, t('resultRemoved', { count: removed }),
    t('resultFolders', { filed: filedPart, rest, folderName, favorites }),
    t('resultAttachments', { copies: result.attachmentCopies, notes: result.attachmentNotes,
      notices: num(result.notices), hidden: result.hiddenInputs, events: num(result.toolEvents) }),
    head, failed.map(item => item.file), failed.map(item => wireLocal(item.reasonI18n, item.reason)), tail);
  return finish([detail], [lair.importResultDetail(result)]);
}

let state = Number(seed) >>> 0;
function rand(bound) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return Math.floor(state / 4294967296 * bound);
}
const words = ['', 'alpha', '한국어', '😀', 'comma, (x)', 'line\nbreak', '字😀e\u0301'];
const list = (count, boundary) => Array.from({ length: count }, (_, i) =>
  boundary ? words[i % words.length] : words[rand(words.length)]);
function dialogs(label, variant, boundary) {
  const n = max => rand(max);
  const names = list(boundary ? [0, 1, 3, 4, 5, 6, 9][variant % 7] : n(13), boundary);
  const fails = names.map((file, i) => ({ file, reason: 'fallback)' + i,
    reasonI18n: i % 2 ? { local: '현지화😀 ' + i } : undefined }));
  const blank = boundary && variant === 0;
  const path = blank ? '' : '/기록/😀 ' + variant;
  const removed = boundary ? (variant === 13 ? -1 : variant % 2 * 2) : n(4);
  const bytes = boundary ? [0, 511, 1024, 1048575, 1048576, 2097152][variant % 6] : n(3000000);
  const copies = boundary ? variant : n(8);
  const missing = boundary ? variant % 2 : n(copies + 1);
  const backup = { path, bytes, ok: variant % 2 === 0, integrity: variant % 3 === 0 ? 'ok' : blank ? '' : '오류😀',
    matchesSource: variant % 3 !== 0, sessions: copies, drafts: missing, folders: 0, files: copies,
    attachmentCopies: copies, attachmentsMissing: missing, excluded: names,
    excludedI18n: [undefined, { local: '번역😀' }] };
  const attachments = [
    { uploads: null, found: null, total: 0 }, { uploads: null, found: null, total: 3 },
    { uploads: path, found: 3, total: 3 }, { uploads: path, found: 1, total: 3 },
    { uploads: path, found: null, total: 3 }, { uploads: '', found: null, total: 0 },
    { uploads: path, found: 0, total: 3 },
  ][variant % 7];
  const folders = { created: variant === 12 ? [] : names,
    merged: variant === 12 || variant % 3 !== 0 ? [...names].reverse() : [],
    filed: blank || variant % 7 === 1 ? 0 : variant % 3 + 1 };
  const preview = { folder: path, conversations: 8010, messages: 12503, fresh: 5, already: 2, removed,
    unreadable: fails, folders, favorites: 1, attachments };
  const result = { folderName: path, imported: 6, turns: 23000, steers: 1100, skipped: 2,
    removed, failed: fails, folders, favorites: 1, attachmentCopies: copies, attachmentNotes: missing,
    toolEvents: 1400, hiddenInputs: 4, notices: 1500 };
  return [backupCase(label + ' backup', backup), restoreCase(label + ' restore', {
    ...backup, createdAt: '2024-09-10T12:34:56Z', missingAttachments: missing,
    hasArchive: [undefined, false, true][Math.floor(variant / 2) % 3],
  }, copies), ...previewCases(label + ' preview', preview), resultCase(label + ' result', result)];
}
const cases = [];
for (const lang of ['ko', 'en']) {
  setUiLanguage(lang);
  for (let i = 0; i < 14; i++) cases.push(...dialogs(lang + ' boundary ' + i, i, true));
  for (let i = 0; i < Number(random); i++) cases.push(...dialogs(lang + ' random ' + i, rand(1000), false));
}
const numeric = fixture('numeric bounds and empty labels');
const max = 2 ** 53;
const values = [
  numeric.call('rest_count', max, 0), numeric.call('rest_count', 0, max),
  numeric.call('attach_lost', true, max, 0), numeric.call('attach_lost', false, max, max),
  numeric.call('backup_found', max, 0), numeric.call('backup_found', 0, max),
  numeric.call('backup_title', false, 'other', ''),
  numeric.call('match_text', true, '', 'other'),
  numeric.call('integrity_text', '', 'other'),
  numeric.call('attach_text', 1, 'other', '', 'other'),
];
cases.push(numeric.finish(values, [max, -max, -max, max, max, -max, '', '', '', '']));
console.log(JSON.stringify(cases));
