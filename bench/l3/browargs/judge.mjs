import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, input] = process.argv.slice(2);
const cuts = JSON.parse(readFileSync(new URL('./oracle.json', import.meta.url)));
const source = cuts.map(({ path, first, lines }) => {
  const actual = readFileSync(join(lair, path), 'utf8').split('\n');
  lines.forEach((line, i) => assert.equal(actual[first + i - 1], line, `${path}:${first + i}`));
  return lines.join('\n').replace(/^export /gm, '');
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
  values.length, ...Array.from({ length: values.length }, (_, i) => i in values ? pack(values[i]) : hole),
];
const array = value => Array.isArray(value) ? value : [];

function wire(op, target, on) {
  const v = target ?? {};
  const fields = (...names) => names.flatMap(name => tagged(v[name]));
  switch (op) {
    case 'uuid': return [str(target)];
    case 'ids': return seq(array(target), str, "78");
    case 'strings': return [tag(target), ...seq(array(target), tag, 1)];
    case 'codeInput': return [str(v.source), ...fields('text', 'tabId', 'itemId', 'username', 'origin')];
    case 'fill': return [...number(target), tag(on), ...seq(array(on), intOrInvalid, 0)];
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
    case 'historyTargetOf': return [tag(target), tag(v.ids), ...seq(array(v.ids), str, "78"), str(v.range), str(v.who)];
    case 'bookmarkActionOf': return [tag(target), str(v.action), ...fields('id', 'title', 'url')];
    default: throw new Error(op);
  }
}
const intOrInvalid = v => Number.isInteger(v) ? int(v) : '-1';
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
  console.log([got, op, ...wire(op, target, on)].join('\t'));
}
