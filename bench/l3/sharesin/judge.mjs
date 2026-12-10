import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Judge of bench/l3/sharesin: runs the Lair readers of dc75b4738 (cut by run.py, which checks each range by
// line number and sha256) over a minimal Valibot stand-in and compares them with the harness replies.
// Judged Lair names: SHARES_INPUTS (src/backend/inputs/shares.ts), PANE_SETS_INPUTS, paneSetCopySchema
// (src/backend/inputs/pane-sets.ts), TRANSFER_INPUTS (src/backend/inputs/transfer.ts); FILE_PATH_MAX, fits,
// idSchema, plainObjectSchema (src/backend/inputs/common.ts); identifier (src/backend/requests/common.ts);
// src/backend/input-limits.ts and src/shared/input-limits.ts (text limits); ShareExpiryDays, SHARE_DEFAULT_EXPIRY,
// SHARE_ID_PATTERN (src/shared/share-format.ts); PANE_SETS_MAX, PANE_SETS_IMPORT_MAX
// (src/shared/pane-sets-policy.ts); idSchema, FOLDER_ENTRIES_MAX (src/backend/transfer/schema.ts).

const object = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const number = value => typeof value === 'number' && !Number.isNaN(value);
const v = {
  object: entries => value => object(value) && Object.entries(entries).every(([key, test]) => test(value[key])),
  array: test => value => {
    if (!Array.isArray(value)) return false;
    for (let i = 0; i < value.length; i++) if (!test(value[i])) return false;
    return true;
  },
  variant: (key, choices) => value => object(value) && key in value && choices.some(test => test(value)),
  union: choices => value => choices.some(test => test(value)),
  string: () => string,
  boolean: () => value => typeof value === 'boolean',
  number: () => number,
  finite: () => Number.isFinite,
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: pattern => value => pattern.test(value),
  literal: expected => value => value === expected,
  picklist: choices => value => choices.includes(value),
  custom: test => test,
  optional: test => value => value === undefined || test(value),
  minLength: cap => value => value.length >= cap,
  maxLength: cap => value => value.length <= cap,
  is: (test, value) => test(value),
};

function oracle(p) {
  const typescript = [
    p.identifier, p.auditLimit, p.pathLimit, p.shareFormat, p.shareId, p.paneMax, p.paneImportMax,
    p.auditText, p.fileCap, p.fits, p.idSchema, p.plain, p.filePath, p.shares, p.panes,
    'const transfers = (() => {', p.transferId, p.folderEntries, p.transfer, 'return TRANSFER_INPUTS; })();',
    'return { ...SHARES_INPUTS, ...PANE_SETS_INPUTS, ...transfers, paneSetCopySchema, AUDIT_ID_TEXT };',
  ].join('\n').replace(/^export /gm, '');
  return new Function('v', stripTypeScriptTypes("function read(v) {\n" + typescript + "\n}") + "\nreturn read(v);")(v);
}

const text = value => string(value) ? value : '';
const present = value => value !== undefined;
const dense = value => Array.isArray(value) ? Array.from(value) : [];
const visited = value => {
  const out = [];
  if (Array.isArray(value)) value.forEach(item => out.push(item));
  return out;
};
// The wire: facts the harness turns into the typed arguments. flat() writes its items without a length.
class Flat { constructor(items) { this.items = items; } }
const flat = (...items) => new Flat(items);
const tag = (value, ...tests) => {
  if (!present(value)) return 0;
  const hit = tests.findIndex(test => test(value));
  return hit < 0 ? tests.length + 1 : hit + 1;
};
const field = value => flat(tag(value, string), text(value));
const opt = value => flat(string(value), text(value));
const shape = value => tag(value, x => !Array.isArray(x), Array.isArray);
const yes = value => tag(value, x => x === true);
const bool = value => tag(value, x => typeof x === 'boolean');
const plain = value => object(value) && !Array.isArray(value);
const kindOf = value => tag(value, string, number, plain);
const baseOf = value => number(value) ? 0 : string(value) ? 1 : 2;
const copy = value => flat(tag(value, object), baseOf(value?.base), number(value?.depth));
const days = value => flat(tag(value, number), Number.isSafeInteger(value) ? value : 0, Number.isSafeInteger(value));
const strings = value => [shape(value), dense(value).map(text)];
const records = value => [shape(value), dense(value).map(r => flat(object(r), opt(r?.id), kindOf(r?.name),
  kindOf(r?.layout), kindOf(r?.auto), copy(r?.copy)))];
const selectionKinds = ['notes', 'boards', 'folder', 'sessions', 'skills', 'mcp', 'pane-sets'];
const picks = ['create', 'copy', 'skip', 'overwrite', 'append'];
const lengthOf = value => Array.isArray(value) ? value.length : 0;

function fields(kind, value) {
  const r = value ?? {};
  const obj = object(value);
  switch (kind) {
    case 'share-preview':
      return [obj, field(r.sessionId), shape(r.turnIds), visited(r.turnIds).map(text), lengthOf(r.turnIds),
        shape(r.files), visited(r.files).map(f => flat(object(f), opt(f?.turnId), opt(f?.path), yes(f?.now))),
        lengthOf(r.files)];
    case 'share-create': return [obj, field(r.draftId), days(r.expiryDays), bool(r.mask), yes(r.confirmRaw), text(r.byDevice)];
    case 'share-list': return [obj, field(r.sessionId)];
    case 'share-revoke': return [obj, field(r.id), text(r.byDevice)];
    case 'audit-id-ok': return [text(value)];
    case 'pane-copy': return [copy(value)];
    case 'pane-sets-read': return [];
    case 'pane-sets-save': return [obj, ...records(r.upsert), ...strings(r.removed), ...strings(r.order),
      tag(r.revision, Number.isFinite)];
    case 'pane-sets-import': return [obj, ...records(r.sets)];
    case 'transfer-export': {
      const s = r.selection ?? {};
      const named = object(r.selection) && string(s.kind);
      const which = named ? s.kind : '';
      const items = which === 'boards' ? s.cardIds : which === 'folder' ? s.include : which === 'skills' ? s.folders : s.ids;
      return [obj, flat(named, which), s.ids === 'all', ...strings(items),
        field(which === 'boards' ? s.boardId : s.path), bool(s.git), field(s.exportId), bool(s.withChildren)];
    }
    case 'transfer-inspect': return [obj, field(r.packageId), field(r.target)];
    case 'transfer-discard': return [obj, field(r.packageId), opt(r.side)];
    case 'transfer-export-cancel': return [obj, field(r.exportId)];
    case 'transfer-undo': return [obj, field(r.undoId)];
    case 'transfer-skill-candidates': return [obj, field(r.query)];
    case 'transfer-apply': return [obj, field(r.packageId), shape(r.choices),
      dense(r.choices).map(c => flat(object(c), opt(c?.key), opt(c?.choice))), yes(r.confirmed),
      field(r.boardTarget), field(r.projectTarget), field(r.target)];
    default: throw new Error(kind);
  }
}

const uuid = 'aBCdef00-0000-0000-0000-000000000000';
const expiry = { draftId: '_Draft-0', expiryDays: 7, mask: false, byDevice: 'host:1.x' };
const file = { turnId: uuid, path: 'relative\0path', now: true };
const preview = { sessionId: uuid, turnIds: [uuid, uuid], files: [file] };
const record = { id: '번호', name: '', layout: {}, auto: 0, copy: { base: '', depth: 2 } };
const apply = { packageId: 'pack_1', choices: [{key: '', choice: 'append'}], confirmed: true, projectTarget: 'none' };
const good = {
  'share-preview': preview, 'share-create': expiry, 'share-list': {sessionId: uuid},
  'share-revoke': {id: '_'.repeat(22), byDevice: 'host.2'}, 'pane-sets-read': {},
  'pane-sets-save': {upsert: [record], removed: ['removed'], order: ['order'], revision: 1},
  'pane-sets-import': {sets: [record]}, 'transfer-export': {selection: {kind: 'notes', ids: 'all'}},
  'transfer-inspect': {packageId: 'pack', target: './relative'}, 'transfer-discard': {packageId: 'pack', side: 'in'},
  'transfer-export-cancel': {exportId: 'id'}, 'transfer-undo': {undoId: 'id'},
  'transfer-skill-candidates': {query: ''}, 'transfer-apply': apply,
};

function cases(seed, randomCount) {
  const result = [];
  const add = (kind, value, verdict) => result.push([kind, value, verdict]);
  const patch = (kind, key, values) => values.forEach(value => add(kind, {...good[kind], [key]: value}));
  const around = cap => [cap - 1, cap, cap + 1];
  const repeats = (cap, item) => around(cap).map(n => Array(n).fill(item));
  const unicode = n => '😀'.repeat(Math.floor(n / 2)) + '한'.repeat(n % 2);
  const textsAt = cap => around(cap).flatMap(n => ['x'.repeat(n), unicode(n), '\ud800'.repeat(n)]);
  for (const [kind, value] of Object.entries(good)) {
    add(kind, value, 0);
    for (const invalid of [undefined, null, 7, 'x', true, []]) add(kind, invalid);
    for (const key of Object.keys(value)) patch(kind, key, [undefined, null, 12, {}, [], false, 'bad']);
  }

  for (const n of [7, 8, 9, ...around(64)]) patch('share-create', 'draftId', ['_'.repeat(n)]);
  patch('share-create', 'expiryDays', [1, 6, 7, 8, 29, 30, 31, '7', 7.1, Infinity, NaN]);
  patch('share-create', 'confirmRaw', [true, false]);
  patch('share-create', 'byDevice', ['', '.', ':', '!', '가', ...textsAt(120)]);
  patch('share-revoke', 'id', [...around(22).map(n => '-'.repeat(n)), 'á'.repeat(22), '0'.repeat(22) + '\n']);
  for (const id of ['', 'x', ...textsAt(120), 'a:b.-_', 'not valid', null]) add('audit-id-ok', id);
  patch('share-preview', 'turnIds', [...repeats(100, uuid), [uuid, 'bad'], Array(100), Array(101), [undefined]]);
  patch('share-preview', 'files', [...repeats(20, file), Array(20), Array(21), [undefined], [null]]);
  for (const path of ['', ...textsAt(4096)]) patch('share-preview', 'files', [[{...file, path}]]);
  for (const now of [undefined, true, false, 1]) patch('share-preview', 'files', [[{...file, now}]]);
  add('share-preview', {...preview, turnIds: ['bad'], files: null}, 4);
  add('share-preview', {...preview, files: [{turnId: 'bad', path: '', now: false}]}, 7);
  add('share-preview', {...preview, files: [{...file, path: '', now: false}]}, 8);

  for (const b of [undefined, null, [], {}, '', 3.5, Infinity, NaN, false]) {
    add('pane-copy', {base: b, depth: 0});
    add('pane-copy', {base: 0, depth: b});
    patch('pane-sets-import', 'sets', [[{...record, auto: b}], [{...record, layout: b}]]);
    patch('pane-sets-save', 'revision', [b]);
  }
  for (const id of ['', ...textsAt(200)]) {
    patch('pane-sets-import', 'sets', [[{...record, id}]]);
    patch('pane-sets-save', 'removed', [[id]]);
    patch('pane-sets-save', 'order', [[id]]);
  }
  patch('pane-sets-import', 'sets', [...repeats(64, record), Array(1), [null], [{...record, copy: null}]]);
  patch('pane-sets-save', 'upsert', repeats(64, record));
  for (const key of ['removed', 'order']) patch('pane-sets-save', key, [...repeats(64, 'id'), Array(1)]);
  add('pane-sets-save', {upsert: [{...record, copy: {base: null, depth: null}}], removed: 0}, 9);
  add('pane-sets-save', {removed: null, order: null}, 12);

  for (const [kind, key, cap, item, required] of [
    ['notes', 'ids', 10000, 'id', false], ['boards', 'cardIds', 10000, 'id', false],
    ['folder', 'include', 10000, 'file', false], ['sessions', 'ids', 10000, 'id', true],
    ['skills', 'folders', 64, 'path', true], ['mcp', 'ids', 32, 'id', true], ['pane-sets', 'ids', 9, 'id', true],
  ]) {
    const extra = kind === 'folder' ? {path: 'x', git: false} : kind === 'boards' ? {boardId: 'board'} : {};
    for (const items of [undefined, null, [], [item], [''], Array(1), ...repeats(cap, item)]) {
      const verdict = items?.length === 0 && !required ? 0 : undefined;
      add('transfer-export', {selection: {kind, ...extra, [key]: items}}, verdict);
    }
  }
  for (const id of ['', '-', ...textsAt(200), 'some_id-a', 'a/b', 'a\n']) {
    patch('transfer-inspect', 'packageId', [id]);
    patch('transfer-apply', 'boardTarget', [id]);
    patch('transfer-apply', 'projectTarget', [id]);
  }
  for (const path of ['', ...textsAt(8192), '..', '\0', false]) {
    patch('transfer-inspect', 'target', [path]);
    patch('transfer-skill-candidates', 'query', [path]);
    patch('transfer-apply', 'target', [path]);
    add('transfer-export', {selection: {kind: 'folder', path, git: true}});
    add('transfer-export', {selection: {kind: 'skills', folders: [path]}});
  }
  for (const include of ['', ...textsAt(1024)]) {
    add('transfer-export', {selection: {kind: 'folder', path: 'x', include: [include], git: false}});
  }
  for (const withChildren of [undefined, true, false, 1]) {
    add('transfer-export', {selection: {kind: 'sessions', ids: ['id'], withChildren}});
  }
  for (const exportId of [undefined, 'id', 'bad/id']) {
    add('transfer-export', {selection: {kind: 'folder', path: 'x', git: true, exportId}});
  }
  patch('transfer-discard', 'side', ['in', 'out', 'OUT']);
  patch('transfer-apply', 'choices', [...repeats(500000, {key: '', choice: 'skip'}), Array(1), [null]]);
  for (const key of ['', ...textsAt(500), 1]) patch('transfer-apply', 'choices', [[{key, choice: 'create'}]]);
  for (const choice of [...picks, 'bad', 1]) patch('transfer-apply', 'choices', [[{key: 'x', choice}]]);
  add('transfer-apply', {...apply, choices: [{key: null, choice: null}], confirmed: false}, 5);
  add('transfer-apply', {...apply, choices: [{key: '', choice: null}], confirmed: false}, 6);
  add('transfer-apply', {...apply, confirmed: false, target: false}, 8);

  // Fixed cases: inputs the generators above and below rarely or never make.
  const before = result.length;
  const select = selection => add('transfer-export', {selection});
  for (let code = 0; code < 32; code++) {
    const c = String.fromCharCode(code);
    patch('share-preview', 'sessionId', [uuid.slice(0, 35) + c, c + uuid.slice(1)]);
    patch('share-preview', 'turnIds', [[uuid.slice(0, 35) + c]]);
    patch('share-preview', 'files', [[{...file, turnId: uuid.slice(0, 35) + c}], [{...file, path: 'p' + c}]]);
    patch('share-list', 'sessionId', [uuid.slice(0, 35) + c]);
    patch('share-create', 'draftId', ['_Draft-0' + c]);
    patch('share-create', 'byDevice', ['host' + c]);
    patch('share-revoke', 'id', ['_'.repeat(21) + c]);
    add('audit-id-ok', 'host' + c);
    patch('pane-sets-import', 'sets', [[{...record, id: 'a' + c}], [{...record, name: c}]]);
    patch('pane-sets-save', 'removed', [[c]]);
    patch('pane-sets-save', 'order', [[c]]);
    for (const [kind, key] of [['transfer-inspect', 'packageId'], ['transfer-discard', 'packageId'],
      ['transfer-export-cancel', 'exportId'], ['transfer-undo', 'undoId'], ['transfer-apply', 'packageId'],
      ['transfer-apply', 'boardTarget'], ['transfer-apply', 'projectTarget']]) patch(kind, key, ['pack' + c]);
    patch('transfer-inspect', 'target', ['p' + c]);
    patch('transfer-apply', 'target', [c]);
    patch('transfer-skill-candidates', 'query', [c]);
    patch('transfer-discard', 'side', ['in' + c, c]);
    patch('transfer-apply', 'choices', [[{key: c, choice: 'create'}], [{key: 'x', choice: 'append' + c}]]);
    select({kind: 'notes' + c, ids: 'all'});
    select({kind: 'boards', boardId: 'b' + c});
    select({kind: 'folder', path: 'x', include: [c], git: true, exportId: 'e' + c});
    select({kind: 'sessions', ids: ['s' + c]});
    select({kind: 'skills', folders: [c]});
    select({kind: 'mcp', ids: ['m' + c]});
    select({kind: 'pane-sets', ids: ['p' + c]});
  }
  for (const id of [uuid.toUpperCase(), uuid.toLowerCase(), 'G' + uuid.slice(1), '']) {
    patch('share-preview', 'sessionId', [id]);
    patch('share-preview', 'turnIds', [[id]]);
    patch('share-list', 'sessionId', [id]);
  }
  for (const n of [7, 8, 64, 65]) patch('share-create', 'draftId', ['A'.repeat(n)]);
  for (const n of [21, 22, 23]) patch('share-revoke', 'id', ['Z'.repeat(n)]);
  for (const n of [1, 200, 201]) patch('pane-sets-import', 'sets', [[{...record, id: 'A'.repeat(n)}]]);
  for (const id of ['A', 'A'.repeat(200), 'A'.repeat(201), 'a.b', 'a/b']) {
    patch('transfer-inspect', 'packageId', [id]);
    patch('transfer-discard', 'packageId', [id]);
    patch('transfer-export-cancel', 'exportId', [id]);
    patch('transfer-undo', 'undoId', [id]);
    patch('transfer-apply', 'packageId', [id]);
  }
  for (const n of [0, 1, 100, 101]) patch('share-preview', 'turnIds', [Array(n).fill(uuid), Array(n)]);
  for (const n of [0, 1, 20, 21]) patch('share-preview', 'files', [Array(n).fill(file), Array(n)]);
  patch('share-preview', 'turnIds', [[, uuid], [uuid, , 'bad']]);
  patch('share-preview', 'files', [[, file], [file, , {...file, path: ''}]]);
  patch('share-create', 'expiryDays', [1, 7, 30, 0, 31, 7.0, '7', NaN, -1, 2 ** 53]);
  for (const n of [0, 1, 64, 65]) {
    patch('pane-sets-import', 'sets', [Array(n).fill(record)]);
    patch('pane-sets-save', 'upsert', [Array(n).fill(record)]);
    patch('pane-sets-save', 'removed', [Array(n).fill('id')]);
    patch('pane-sets-save', 'order', [Array(n).fill('id')]);
  }
  add('pane-sets-save', {});
  add('pane-sets-save', {upsert: [], removed: [], order: []});
  for (const n of [9, 10]) select({kind: 'pane-sets', ids: Array(n).fill('id')});
  for (const base of [1, 'x', null, {}, undefined]) {
    for (const depth of [1, true, false, undefined]) {
      add('pane-copy', {base, depth});
      patch('pane-sets-import', 'sets', [[{...record, copy: {base, depth}}]]);
    }
  }
  for (const choices of [[], [{key: 'k', choice: 'skip'}]]) patch('transfer-apply', 'choices', [choices]);
  for (const choice of [...picks, 'Create', '', 'appen', 'appendx']) patch('transfer-apply', 'choices', [[{key: 'k', choice}]]);
  for (const key of ['a'.repeat(500), 'a'.repeat(501), 'é'.repeat(500), 'é'.repeat(501), '😀'.repeat(250), '😀'.repeat(250) + 'a']) {
    patch('transfer-apply', 'choices', [[{key, choice: 'copy'}]]);
  }
  for (const path of ['a'.repeat(8192), 'a'.repeat(8193), 'é'.repeat(8192), '😀'.repeat(4096) + 'a']) {
    patch('transfer-inspect', 'target', [path]);
    patch('transfer-apply', 'target', [path]);
    patch('transfer-skill-candidates', 'query', [path]);
    select({kind: 'folder', path, git: true});
    select({kind: 'skills', folders: [path]});
  }
  for (const query of [undefined, '', 'a'.repeat(1024), 'a'.repeat(1025), 7]) patch('transfer-skill-candidates', 'query', [query]);
  for (const kind of [...selectionKinds, 'Notes', 'pane-set', '', 7, undefined]) {
    select({kind, ids: ['id'], boardId: 'b', path: 'x', git: true, folders: ['f']});
  }
  const fixed = result.length - before;

  const random = max => {
    seed ^= seed << 13;
    seed ^= seed >>> 17;
    seed ^= seed << 5;
    return (seed >>> 0) % max;
  };
  const kinds = Object.keys(good);
  for (let i = 0; i < randomCount; i++) {
    const kind = kinds[random(kinds.length)];
    const value = {...good[kind]};
    const keys = Object.keys(value);
    for (const key of keys) {
      if (random(3) !== 0) continue;
      const pool = [undefined, null, true, 1.5, [], {}, '😀', '\udfff', uuid, value[key]];
      value[key] = pool[random(pool.length)];
    }
    add(kind, value);
  }
  result.fixed = fixed;
  return result;
}

const [pieces, fixture, ...outputs] = process.argv.slice(2);
const {seed, random} = JSON.parse(readFileSync(fixture, 'utf8'));
const suite = cases(seed, random);
const ref = oracle(JSON.parse(readFileSync(pieces, 'utf8')));
if (outputs[0] === '--wire') {
  // UTF-8 replaces each unpaired surrogate with one U+FFFD, preserving unit counts
  // and ASCII-only rejection. The original JS string stays in the oracle.
  const encode = value => value instanceof Flat ? value.items.map(encode).join(' ')
    : Array.isArray(value) ? [value.length, ...value.map(encode)].join(' ')
    : string(value) ? Buffer.from(value).toString('hex') || '-' : String(Number(value));
  writeFileSync(outputs[1], suite.map(([kind, value]) =>
    [kind, ...fields(kind, value).map(encode)].join(' ')).join('\n') + '\n');
  console.log(suite.length + ' ' + suite.fixed);
} else {
  const wants = suite.map(([kind, value, exact]) => {
    if (kind === 'audit-id-ok') return [ref.AUDIT_ID_TEXT.test(text(value)), exact, undefined];
    if (kind === 'pane-copy') return [v.is(ref.paneSetCopySchema, value), exact, undefined];
    const result = ref[kind](value);
    const audit = ['share-create', 'share-revoke'].includes(kind)
      ? result?.byDevice !== undefined : undefined;
    return [result !== undefined, exact, audit];
  });
  console.log(JSON.stringify(outputs.map(path => {
    const lines = readFileSync(path, 'utf8').trimEnd().split('\n');
    assert.equal(lines.length, suite.length);
    let differences = 0;
    const examples = [];
    for (const [i, line] of lines.entries()) {
      const got = JSON.parse(line);
      const [accept, exact, audit] = wants[i];
      const kind = suite[i][0];
      const valid = kind === 'audit-id-ok' ? got === accept
        : (audit === undefined ? got === 0 : Array.isArray(got) && got[0] === 0) === accept
          && (exact === undefined || (audit === undefined ? got : got[0]) === exact)
          && (audit === undefined || got[1] === audit);
      if (!valid) {
        differences++;
        if (examples.length < 8) examples.push({i, kind, accept, exact, audit, got});
      }
    }
    return {differences, examples};
  })));
}
