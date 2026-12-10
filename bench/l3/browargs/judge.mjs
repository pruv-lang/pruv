import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, input] = process.argv.slice(2);
// path, first line, last line, sha256 of those lines joined with '\n'
const RANGES = [
  ['src/desktop/browser-app-actions.ts', 16, 87, '558a4adbddf2b2974ec3190b83c33d92d1fefd1020460aabe7cb1c1a50d85f83'],
  ['src/desktop/browser/remote-library.ts', 28, 28, 'e367517f2d706397fd673226e95ada33073c8caa2f5c03b98e8fb7dc5c4858a3'],
  ['src/desktop/browser/remote-library.ts', 35, 95, '9278264b7df21aad711947158319368b345f06dd2a3d08764b53e5f815e221a7'],
  ['src/shared/browser-origins.ts', 45, 45, '77aa1ee5cd7a97cc6443b9739ca42e03104e5aae8291df7bf0f9175134b2e405'],
  ['src/shared/preview-tab.ts', 289, 289, 'a9ee08c1b0932ec06aa2d2fd1d088a8fa3bc941928adace9e0293190654f3c2c'],
  ['src/shared/preview-tab.ts', 292, 292, 'b1b7c920c7fc3f70348d5544e5cfeda4631b6ab28c297832ef80bb913f63988c'],
  ['src/shared/preview-tab.ts', 300, 301, 'c4cf5ef747ad0a0a585f3eff24a6d319a82c90f42fb52d5fa9ca6abae2661a56'],
  ['src/desktop/browser/bookmarks.ts', 14, 15, 'b492f6f0afd3fc15867a06957b390c5edd3eb67a29c21d267891c196e1a6696e'],
];
const source = RANGES.map(([path, first, last, digest]) => {
  const text = readFileSync(join(lair, path), 'utf8').split('\n').slice(first - 1, last).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), digest, `${path}:${first}-${last}`);
  return text.replace(/^export /gm, '');
});
const [app, uuid, remoteFns, ...constants] = source;
const invalid = () => new Error('invalid');
const build = (body, names) =>
  new Function('invalid', 't', 'mark', stripTypeScriptTypes(body) + '\nreturn {' + names.join(',') + '};');
const appNames = ['strings', 'codeInput', 'profileFillInput', 'profileInput', 'importInput'];
const remoteNames = ['SESSION_ID', 'historyQueryOf', 'historyTargetOf', 'bookmarkActionOf'];
function load(appBody, remoteBody, mark) {
  return {
    ...build(constants.join('\n') + '\n' + appBody, appNames)(invalid, () => 'invalid', mark),
    ...build(constants.join('\n') + '\n' + uuid + '\n' + remoteBody, remoteNames)(invalid, () => 'invalid', mark),
  };
}

function annotate(body, edits) {
  for (const [before, after] of edits) {
    assert.equal(body.split(before).length, 2, before);
    body = body.replace(before, after);
  }
  return body;
}
const wrap = (expression, code) => [expression, `(mark(${code}), ${expression})`];
const check = (prefix, code) => [prefix, `if ((mark(${code}), true) && ${prefix.slice(4)}`];
const tracedApp = annotate(app, [
  check('if (!Array.isArray(value)', 1),
  wrap('!value.every((item): item is string => typeof item === \'string\')', 2),
  wrap("oneOf(value.source, ['text', 'tab', 'file'] as const)", 1),
  ...['text, 4096', 'tabId, 200', 'itemId, 200', 'username, 256', 'origin, 2048']
    .map((field, i) => wrap('bounded(value.' + field + ')', i + 2)),
  check("if (typeof section !== 'number'", 1),
  check('if (!Array.isArray(on)', 2),
  check('if (!values ||', 1),
  wrap('bounded(each, 1000)', 2),
  wrap('bounded(value.label, 400)', 3),
  wrap('bounded(value.id, 200)', 4),
  check("if (typeof value.rev !== 'number'", 5),
  wrap("oneOf(from.kind, ['browser', 'file'] as const)", 1),
  wrap('bounded(from.browserId, 2000)', 2),
  wrap('bounded(from.profileId, 2000)', 3),
  wrap('bounded(from.token, 200)', 4),
  wrap('flag(value.passwords)', 5),
  wrap('flag(value.cookies)', 6),
  wrap("oneOf(value.conflict, ['skip', 'overwrite'] as const)", 7),
  wrap('bounded(value.primaryPassword, 1024)', 8),
]);
const remoteMarked = annotate(remoteFns.replaceAll('const raw = object(item);', 'const raw = (mark(1), object(item));'), [
  check("if (typeof raw.viewer !== 'string'", 2),
  wrap('str(raw.query, 4096, true)', 3),
  wrap('query.who = oneOf(raw.who, PREVIEW_HISTORY_WHO)', 4),
  wrap('count(raw.offset)', 5),
  wrap('count(raw.limit)', 6),
  wrap('str(raw.id, 200, true)', 7),
  check('if (!Array.isArray(raw.ids)', 2),
  wrap('str(id, 200)', 3),
  wrap('oneOf(raw.range, PREVIEW_HISTORY_RANGES)', 4),
  ['who: oneOf(raw.who, PREVIEW_HISTORY_WHO)', 'who: (mark(5), oneOf(raw.who, PREVIEW_HISTORY_WHO))'],
  ['  if (raw.action === \'add\')', '  mark(2);\n  if (raw.action === \'add\')'],
]);
// Bookmark add and update use identical expressions, but both occurrences have the same field code.
const bookmarkMarked = remoteMarked
  .replaceAll('str(raw.url, BOOKMARK_URL_LIMIT)', '(mark(3), str(raw.url, BOOKMARK_URL_LIMIT))')
  .replaceAll('str(raw.title, BOOKMARK_TITLE_LIMIT, true)', '(mark(4), str(raw.title, BOOKMARK_TITLE_LIMIT, true))')
  .replaceAll('str(raw.id, 200)', '(mark(5), str(raw.id, 200))');

const original = load(app, remoteFns, () => {});
let field;
const traced = load(tracedApp, bookmarkMarked, n => { field = n; });
function verdict(api, op, target, on) {
  try {
    switch (op) {
      case 'uuid': return Number(api.SESSION_ID.test(target));
      case 'ids': api.historyTargetOf({ ids: target }); return 1;
      case 'fill': api.profileFillInput(target, on); break;
      default: api[op](target); break;
    }
    return 0;
  } catch (error) {
    if (error.message !== 'invalid') throw error;
    if (op === 'ids') return 0;
    return field;
  }
}

function tag(value) {
  if (value === undefined) return 0;
  if (typeof value === 'string') return 1;
  if (typeof value === 'boolean') return 2;
  if (Number.isInteger(value)) return 3;
  if (Array.isArray(value)) return 4;
  if (value !== null && typeof value === 'object') return 5;
  return 6;
}
function int(value) {
  if (!Number.isInteger(value)) return '0';
  const n = BigInt(value);
  if (n < -(2n ** 63n)) return String(-(2n ** 63n));
  if (n >= 2n ** 63n) return String(2n ** 63n - 1n);
  return String(n);
}
// Node's UTF-8 encoder replaces unpaired surrogates with U+FFFD, preserving their unit count.
const str = value => typeof value === 'string' ? Buffer.from(value).toString('hex') : '';
const tagged = value => [tag(value), str(value)];
const number = value => [tag(value), int(value)];
// A hole counts toward length but is skipped by the original every/map callback.
const seq = (values, pack, hole) => [
  values.length, ...Array.from({ length: values.length }, (_, i) => i in values ? pack(values[i]) : hole).flat(),
];
const array = value => Array.isArray(value) ? value : [];

function wire(op, target, on) {
  const v = target ?? {};
  const fields = (...names) => names.flatMap(name => tagged(v[name]));
  switch (op) {
    case 'uuid': return [str(target)];
    case 'ids': return seq(array(target), str, '78');
    case 'strings': return [tag(target), ...seq(array(target), tag, 1)];
    case 'codeInput': return [str(v.source), ...fields('text', 'tabId', 'itemId', 'username', 'origin')];
    case 'fill': return [...number(target), tag(on), ...seq(array(on), number, [3, '0'])];
    case 'profileInput': {
      const values = tag(v.values) === 5 ? Object.values(v.values) : [];
      return [tag(v.values), ...seq(values, tag), ...seq(values, str), ...fields('label', 'id'), tag(v.rev)];
    }
    case 'importInput': {
      const src = v.source ?? {};
      return [str(src.kind), ...['browserId', 'profileId', 'token'].flatMap(k => tagged(src[k])),
        tag(v.passwords), tag(v.cookies), str(v.conflict), ...fields('primaryPassword')];
    }
    case 'historyQueryOf':
      return [tag(target), ...fields('viewer', 'query', 'who'), ...number(v.offset), ...number(v.limit), ...fields('id')];
    case 'historyTargetOf': return [tag(target), tag(v.ids), str(v.range), str(v.who), ...seq(array(v.ids), str, '78')];
    case 'bookmarkActionOf': return [tag(target), str(v.action), ...fields('id', 'title', 'url')];
    default: throw new Error(op);
  }
}
// The instrumented cuts report the first failing field by number; these are the error variants in that order.
const ERRORS = {
  strings: ['Shape', 'Item'],
  codeInput: ['Source', 'Text', 'TabId', 'ItemId', 'Username', 'Origin'],
  fill: ['Section', 'On'],
  profileInput: ['Values', 'Value', 'Label', 'Id', 'Rev'],
  importInput: ['SourceKind', 'BrowserId', 'ProfileId', 'Token', 'Passwords', 'Cookies', 'Conflict', 'PrimaryPassword'],
  historyQueryOf: ['Object', 'Viewer', 'Query', 'Who', 'Offset', 'Limit', 'Id'],
  historyTargetOf: ['Object', 'Ids', 'IdItem', 'Range', 'Who'],
  bookmarkActionOf: ['Object', 'Action', 'Url', 'Title', 'Id'],
};
function name(op, code) {
  if (op === 'uuid' || op === 'ids') return String(code);
  if (code === 0) return 'ok';
  const found = ERRORS[op][code - 1];
  assert.ok(found, `${op} code ${code}`);
  return found;
}
for (const [op, target, on, hole] of JSON.parse(readFileSync(input))) {
  if (hole !== undefined) {
    const values = op === "fill" ? on : op === "historyTargetOf" ? target.ids : target;
    delete values[hole];
  }
  field = -1;
  const got = verdict(traced, op, target, on);
  assert.notEqual(got, -1, op);
  field = -1;
  const exact = verdict(original, op, target, on);
  if (op === 'uuid' || op === 'ids') assert.equal(got, exact, op);
  else assert.equal(got === 0, exact === 0, op);
  console.log([name(op, got), op, ...wire(op, target, on)].join('\t'));
}
