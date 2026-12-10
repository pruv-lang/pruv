import assert from 'node:assert/strict';
import { readFileSync, writeFileSync } from 'node:fs';
import { isAbsolute } from 'node:path';
import { stripTypeScriptTypes } from 'node:module';

// Evaluates the judged Lair lines of dc75b4738 (cut and hash-checked by run.py into one JSON file) behind a small
// Valibot stand-in, runs every fixture through them and writes the wire for harness.rs plus the expected results.
const [piecesFile, wireFile, expectedFile, seed, randomCount] = process.argv.slice(2);
const pieces = Object.fromEntries(Object.entries(JSON.parse(readFileSync(piecesFile, 'utf8')))
  .map(([name, text]) => [name, text.replace(/^export /gm, '')]));

const object = value => value !== null && typeof value === 'object';
const string = value => typeof value === 'string';
const v = {
  object: fields => value => object(value) && Object.entries(fields).every(([key, test]) => test(value[key])),
  string: () => string,
  boolean: () => value => typeof value === 'boolean',
  pipe: (...tests) => value => tests.every(test => test(value)),
  regex: re => value => re.test(value),
  minLength: n => value => value.length >= n,
  maxLength: n => value => value.length <= n,
  literal: expected => value => value === expected,
  picklist: values => value => values.includes(value),
  custom: test => test,
  optional: test => value => value === undefined || test(value),
  nullable: test => value => value === null || test(value),
  is: (test, value) => test(value),
};
class WireError extends Error {
  constructor(key) { super(key); this.key = key; }
}
const wire = key => key;
function evaluate(names, result, bindings) {
  const source = names.map(name => pieces[name]).join('\n') + '\nreturn ' + result;
  // TS stripping expects a script rather than the body of a Function.
  const wrapped = '(function(' + Object.keys(bindings).join(',') + ') {\n' + source + '\n})';
  return (0, eval)(stripTypeScriptTypes(wrapped))(...Object.values(bindings));
}
const common = evaluate(
  ['identifier', 'regex', 'fileCap', 'fits', 'commonSchema', 'plain', 'attachments', 'panes',
    'risks', 'budgets', 'engines', 'colors', 'legacy', 'hex', 'tagCap', 'color'],
  '{validId, validModel, FILE_PATH_MAX, fits, idSchema, sessionSchema, plainObjectSchema, CONTROL_CHARS, ' +
  'ATTACHMENTS_PER_REQUEST, PANES_MAX, BROWSER_ACTION_RISKS, BUDGET_SIZES, ' +
  'ENGINE_IDS, CONVERSATION_TAG_NAME_MAX, normalizeConversationColor}', {v});
const bindings = { ...common, v, isAbsolute, WireError, wire };
const browserBindings = { ...bindings };
delete browserBindings.idSchema;
const readers = Object.assign({},
  evaluate(['multi'], 'MULTI_SEND_INPUTS', bindings),
  evaluate(['tags'], 'CONVERSATION_TAGS_INPUTS', bindings),
  evaluate(['summary'], 'REPLY_SUMMARY_INPUTS', bindings),
  evaluate(['browser'], 'BROWSER_ORIGINS_INPUTS', browserBindings));

const shapes = [["multi-stage-add",["stageId"]],["multi-stage-remove",["stageId","attachmentId"]],["multi-stage-clear",["stageId"]],["multi-send",["stageId","text"]],["create-tag",["name","color","sessionId"]],["update-tag",["tagId","name","color"]],["delete-tag",["tagId"]],["set-session-tag",["sessionId","tagId"]],["reply-summary-list",["sessionId"]],["reply-summary-get",["sessionId","turnId"]],["reply-summary-run",["sessionId","turnId","scope","text","refresh"]],["reply-summary-delete",["sessionId","turnId","id"]],["reply-summary-settings",[]],["reply-summary-settings-set",[]],["allow-blocked",["folder","origin","scope","sessionId","turnId","attemptId"]],["risk-modes",["folder"]],["set-risk-mode",["folder","risk","mode"]],["list",["folder"]],["remove",["folder","origin"]],["remove-grant",["folder","origin","risk"]],["set-all",["folder","on"]]];
const id = i => 'abcdef00-1234-abcd-5678-' + i.toString(16).padStart(12, '0');
const target = i => ({ sessionId: id(i), requestId: id(100 + i) });
const many = n => Array.from({ length: n }, (_, i) => target(i));
const attach = n => Array.from({ length: n }, (_, i) => '/a/' + i);
const browser = (action, fields = {}) => ({ action, folder: '/x', ...fields });
const blocked = browser('allow-blocked', {
  origin: 'https://host', scope: 'project', sessionId: 's', turnId: 't', attemptId: 'a',
});
const fixtures = [];
const add = (kind, request, code) => fixtures.push({kind, request, code});
const bro = (action, fields, code) => add('browser-origins', browser(action, fields), code);
const send = (targets, code, fields = {}) => add('multi-send', { text: '', targets, ...fields }, code);
const stage = { stageId: id(0) };
const tag = { tagId: id(0) };
const session = { sessionId: id(1) };
const turn = { ...session, turnId: id(2) };
const origin = 'hTtPs://a';
const valid = [
  {...stage, paths: ['/x']}, {...stage, attachmentId: id(3)}, stage, {text: '', targets: many(1)},
  {name: '  😀한  ', color: '#ABCDEF'}, {...tag, name: null}, tag, {...session, tagId: null},
  session, turn, session, {...turn, id: id(3)}, {}, {models: {codex: 'a:b[1m]'}},
  blocked, {action: 'risk-modes'}, {action: 'set-risk-mode', risk: 'payment', mode: null},
  browser('list'), browser('remove', {origin}), browser('remove-grant', {origin, risk: 'upload'}),
  browser('set-all', {on: false}),
];
shapes.forEach(([kind, keys], index) => {
  const op = index < 14 ? kind : 'browser-origins';
  add(op, valid[index], 0);
  if (index < 14) add(op, null, kind === 'reply-summary-settings' ? 0 : 1);
  for (const field of keys) {
    for (const value of [undefined, null, 4, true, false, {}, [], '', 'bad']) {
      add(op, {...valid[index], [field]: value});
    }
  }
});
for (const n of [0, 1, 15, 16, 17]) {
  send(many(n), n === 0 || n > 16 ? 9 : 0);
  add('multi-stage-add', {...stage, paths: attach(n)}, n === 0 || n > 16 ? 6 : 0);
}
send({}, 8);
send([null], 10);
send([{...target(0), sessionId: 'bad'}], 11);
send([{...target(0), requestId: 'bad'}], 12);
for (const budgetSize of [1, 2, 4, 8, 'unlimited', '1', 0, -1, 1.5, 2 ** 53, 16, null, true, {}, []]) {
  send([{...target(0), budgetSize}], common.BUDGET_SIZES.includes(budgetSize) ? 0 : 13);
}
send([{...target(0), terminal: false}], 14);
send([{...target(0), terminal: true}], 0);
send([target(0), {...target(1), sessionId: id(0)}], 15);
send([target(0), {...target(1), requestId: id(100)}], 16);
send([target(0), target(0)], 15);
send([target(0), target(0), {...target(1), terminal: false}], 14);
send([target(0), {...target(0), sessionId: id(0).toUpperCase(), requestId: id(100).toUpperCase()}], 0);
send({}, 4, {text: 55});
send({}, 2, {stageId: 'bad', text: 55});
add('multi-stage-add', {...stage, paths: 'x'}, 5);
for (const path of ['relative', '/a\0b', '/a\n', '/한😀', 'C:\\path', null]) {
  const absolute = string(path) && isAbsolute(path);
  add('multi-stage-add', {...stage, paths: ['/valid', path]}, absolute ? 0 : 7);
  bro('list', {folder: path}, absolute ? 0 : 33);
}
const pad = (n, char) => char.repeat(Math.floor(n / char.length)) + 'x'.repeat(n % char.length);
for (const char of ['a', '한', '😀']) {
  for (const n of [4095, 4096, 4097]) {
    const path = '/' + pad(n - 1, char);
    add('multi-stage-add', {...stage, paths: [path]}, n <= 4096 ? 0 : 7);
    bro('list', {folder: path}, n <= 4096 ? 0 : 33);
  }
  for (const n of [0, 1, 23, 24, 25]) {
    add('create-tag', {name: '　' + pad(n, char) + '\uFEFF', color: 'blue'}, n === 0 || n > 24 ? 20 : 0);
  }
  for (const n of [299, 300, 301]) bro('remove', {origin: 'https://' + pad(n - 8, char)}, n > 300 ? 34 : 0);
  for (const n of [0, 1, 199, 200, 201]) {
    for (const [field, code] of [['sessionId',36], ['turnId',37], ['attemptId',38]]) {
      add('browser-origins', {...blocked, [field]: pad(n, char)}, n === 0 || n > 200 ? code : 0);
    }
  }
}
for (const cp of [9,10,11,12,13,32,0x85,0xa0,0x1680,0x180e,
  ...Array.from({length:11}, (_, i) => 0x2000+i),0x200b,0x2028,0x2029,
  0x202f,0x205f,0x3000,0xfeff,0x7f,0x9f,0]) {
  const char = String.fromCodePoint(cp);
  add('create-tag', {name: char + 'a' + char, color: 'sand'}, common.CONTROL_CHARS.test(char) ? 20 : 0);
  bro('remove', {origin: 'http://a' + char}, /\s/u.test(char) ? 34 : 0);
}
for (const host of ['', 'a', 'a/b', 'a@b', 'a?b', 'a#b', 'a\\b', '[::1]:123', ':', '☎', '\ud800']) {
  bro('remove', {origin: 'http://' + host});
}
for (const value of ['http://a', 'https://a', 'HTTPS://a', 'http:/a', 'ftp://a', 'ſttps://a', 'http://a\n']) {
  bro('remove', {origin: value});
}
for (const risk of [...common.BROWSER_ACTION_RISKS, 'bad', '', null]) {
  for (const mode of ['ask', 'site', 'allow', null, undefined, 'bad']) {
    bro('set-risk-mode', {risk, mode});
    add('browser-origins', {action:'set-risk-mode', risk, mode});
  }
}
add('browser-origins', {action:'bogus', folder:'/x'}, 44);
add('browser-origins', null, 1);
add('browser-origins', {...blocked, scope: 'all'}, 35);
bro('set-risk-mode', {risk: 'bad', mode: 'bad'}, 39);
bro('set-risk-mode', {risk: 'payment', mode: 'bad'}, 40);
bro('set-all', {on: 'false'}, 42);
for (const name of ['a' + ' '.repeat(22) + 'b', 'a' + ' '.repeat(23) + 'b', ' x' + ' '.repeat(100),
  '\ud800', '\udc00a', '  \ud800😀  ']) add('create-tag', {name, color:'blue'});
add('create-tag', {name: '', color:'bad', sessionId:'bad'}, 18);
add('create-tag', {name: '', color:'blue', sessionId:'bad'}, 19);
add('create-tag', {name: true, color:'bad'}, 17);
add('update-tag', tag, 22);
add('update-tag', {...tag, name:null}, 0);
add('update-tag', {...tag, name:'\n', color:'bad'}, 18);
add('set-session-tag', session, 21);
add('set-session-tag', {...session, tagId:null}, 0);
for (const scope of [undefined, 'reply', 'selection', null, 'bad']) {
  for (const text of [undefined, '', 'x', false, null]) {
    for (const refresh of [undefined, false, true, 0]) add('reply-summary-run', {...session, scope, text, refresh});
  }
}
add('reply-summary-run', {...session, scope:'selection'}, 27);
add('reply-summary-run', {...session, text:'x'}, 28);
add('reply-summary-run', {...session, scope:'bad', text:false, refresh:0}, 24);
add('reply-summary-run', {...session, scope:'selection', text:false, refresh:0}, 25);
add('reply-summary-run', {...session, scope:'selection', refresh:0}, 26);
add('reply-summary-settings-set', {models: []}, 30);
add('reply-summary-settings-set', {models: {}}, 0);
add('reply-summary-settings-set', {models: {bogus: ''}}, 31);
add('reply-summary-settings-set', {models: {codex: 1, bogus: 'a'}}, 32);
for (const model of ['x'.repeat(127), 'x'.repeat(128), 'x'.repeat(129), 'a:b[1m]/_-.,', 'A:b[1m]/_-.',
  '-', '[x]', 'é', 'a한', 'x\n', 'x😀', '', null]) {
  for (const engine of common.ENGINE_IDS) add('reply-summary-settings-set', {models: {[engine]: model}});
}

// Fixed cases (GAPS LMAPWXWY-T1): inputs the generators rarely make. Lair decides every expected result.
const fixedStart = fixtures.length;
const c0 = Array.from({length: 32}, (_, i) => String.fromCharCode(i));
const idShapes = [id(10), id(10).slice(0, 35), id(10) + 'a', id(10).toUpperCase(), ...c0.map(c => id(10).slice(0, 35) + c), ''];
const idFields = [[0, 'stageId'], [1, 'stageId'], [1, 'attachmentId'], [2, 'stageId'], [3, 'stageId'], [4, 'sessionId'],
  [5, 'tagId'], [6, 'tagId'], [7, 'sessionId'], [7, 'tagId'], [8, 'sessionId'], [9, 'sessionId'], [9, 'turnId'],
  [10, 'sessionId'], [10, 'turnId'], [11, 'sessionId'], [11, 'turnId'], [11, 'id'], [14, 'sessionId'], [14, 'turnId'],
  [14, 'attemptId']];
const opOf = index => index < 14 ? shapes[index][0] : 'browser-origins';
for (const [index, field] of idFields) for (const value of idShapes) add(opOf(index), {...valid[index], [field]: value});
for (const value of idShapes) for (const field of ['sessionId', 'requestId']) send([{...target(0), [field]: value}]);
const names = [...['a', 'é', '前', '😀'].flatMap(ch => [24, 25].map(n => pad(n, ch))), ' ', '   ', '\u00a0\ufeff\u2028',
  '', ...['\u00a0', '\ufeff', '\u2028'].flatMap(w => [w + 'a', 'a' + w, w + 'a' + w]), ...c0, ...c0.map(c => 'a' + c + 'b')];
for (const name of names) {
  add('create-tag', {name, color: 'blue'});
  add('update-tag', {...tag, name});
}
for (const text of ['', ...c0]) {
  send(many(1), undefined, {text});
  add('reply-summary-run', {...session, scope: 'selection', text});
  add('reply-summary-run', {...session, scope: text});
  add('create-tag', {name: 'a', color: text});
  bro('remove', {origin: 'https://a' + text});
  bro('list', {folder: '/a' + text});
  add('reply-summary-settings-set', {models: {codex: 'a' + text}});
}
for (const n of [300, 301]) bro('remove', {origin: 'https://' + 'a'.repeat(n - 8)});
for (const origin_ of ['https://h?', 'https://h#', 'https://h@', 'https://h\\', 'https://h/', 'HTTP://h', 'ftp://h']) {
  bro('remove', {origin: origin_});
}
for (const n of [0, 1, 16, 17]) {
  add('multi-stage-add', {...stage, paths: attach(n)});
  send(many(n));
}
for (const path of ['relative', '/' + 'p'.repeat(4095), '/' + 'p'.repeat(4096), '']) add('multi-stage-add', {...stage, paths: [path]});
for (const [first, second] of [[0, 1], [0, 15], [14, 15]]) {
  for (const field of ['sessionId', 'requestId']) {
    const list = many(16);
    list[second] = {...list[second], [field]: list[first][field]};
    send(list);
  }
}
for (const budgetSize of [1, 2, 4, 8, 'unlimited', 3, '1', 1.5, undefined]) send([{...target(0), budgetSize}]);
for (const terminal of [true, false, undefined, 'true']) send([{...target(0), terminal}]);
for (const models of [{}, ...common.ENGINE_IDS.map(e => ({[e]: 'm'})), {Codex: 'm'}, {codex: 'm'.repeat(128)},
  {codex: 'm'.repeat(129)}, {codex: 'm\u00e9'}, {codex: '\u524d'}]) add('reply-summary-settings-set', {models});
const whole = {folder: '/x', origin: 'https://host', scope: 'once', sessionId: 's', turnId: 't', attemptId: 'a',
  risk: 'send', mode: 'ask', on: true};
const broken = {folder: 'relative', origin: 'bad', scope: 'bad', sessionId: '', turnId: '', attemptId: '', risk: 'bad',
  mode: 'bad', on: 'yes'};
for (const action of shapes.slice(14).map(([name]) => name)) {
  add('browser-origins', {action, ...whole});
  add('browser-origins', {action, ...broken});
  add('browser-origins', {action, ...whole, folder: undefined});
  add('browser-origins', {action, ...whole, folder: 'relative'});
  for (const [field, value] of Object.entries(broken)) add('browser-origins', {action, ...whole, [field]: value});
}
const fixedCount = fixtures.length - fixedStart;

let state = Number(seed) >>> 0;
function pick(values) {
  state = (Math.imul(1664525, state) + 1013904223) >>> 0;
  return values[(state >>> 8) % values.length];
}
for (let i = 0; i < Number(randomCount); i++) {
  const index = pick(shapes.map((_, i) => i));
  const [kind, fields] = shapes[index];
  const request = {...valid[index]};
  if (fields.length) request[pick(fields)] = pick([undefined, null, true, 1, {}, [], '한', '😀', id(i), '/a', origin, 'x\n']);
  if (kind === 'multi-send') request.targets = pick([[], [null], many(1), many(16), many(17), [target(i), target(i)]]);
  if (kind === 'multi-stage-add') request.paths = pick([[], [null], ['/한'], attach(16), attach(17)]);
  if (kind === 'reply-summary-settings-set') request.models = pick([{}, [], {codex:'x'}, {grok:'😀'}, {unknown:'a'}]);
  add(index < 14 ? kind : 'browser-origins', request);
}

const hex = value => Buffer.from(string(value) ? value : '', 'utf8').toString('hex') || '-';
const enc = (value, field) => {
  if (value === undefined) return 0;
  if (value === null) return 2;
  if (field === 'color' && common.normalizeConversationColor(value) !== undefined) return 5;
  if (field === 'folder' && string(value) && isAbsolute(value)) return 6;
  if (field === 'budgetSize' && Number.isSafeInteger(value)) return 7;
  if (string(value)) return 1;
  if (value === true) return 3;
  if (value === false) return 4;
  return 8;
};
function payload(kind, request) {
  const r = request ?? {};
  const index = kind === 'browser-origins'
    ? shapes.findIndex(([name], i) => i >= 14 && name === r.action)
    : shapes.findIndex(([name]) => name === kind);
  const keys = shapes[index]?.[1] ?? [];
  const fields = Array.from({length:6}, (_, i) => keys[i]);
  const values = fields.map(key => key === undefined ? undefined : r[key]);
  const out = [index + 1, Number(object(request)), ...values.map(hex),
    ...values.map((value, i) => enc(value, fields[i]))];
  if (kind === 'multi-stage-add') {
    const paths = Array.isArray(r.paths) ? r.paths : [];
    out.push(Number(Array.isArray(r.paths)), paths.length);
    for (const path of paths) out.push(hex(path), enc(path, 'folder'));
  }
  if (kind === 'multi-send') {
    const targets = Array.isArray(r.targets) ? r.targets : [];
    out.push(Number(Array.isArray(r.targets)), targets.length);
    for (const item of targets) {
      out.push(hex(item?.sessionId), hex(item?.requestId), hex(item?.budgetSize),
        Number(object(item)), enc(item?.sessionId), enc(item?.requestId), enc(item?.budgetSize, 'budgetSize'),
        Number.isSafeInteger(item?.budgetSize) ? item.budgetSize : 0, enc(item?.terminal));
    }
  }
  if (kind === 'reply-summary-settings-set') {
    const plain = common.plainObjectSchema(r.models);
    const entries = plain ? Object.entries(r.models) : [];
    out.push(Number(plain), entries.length);
    for (const [key, value] of entries) out.push(hex(key), hex(value), enc(value));
  }
  return out.join(' ');
}
// The one output change of dc75b4738: the browser-origins reader no longer reads these three actions.
const removed = new Set(['risk-modes', 'set-risk-mode', 'set-all']);
let removedCount = 0;
const expected = fixtures.map(({kind, request, code}) => {
  const gone = kind === 'browser-origins' && removed.has(request?.action);
  let result;
  let raw;
  try {
    result = readers[kind](request);
    raw = result === undefined ? -1 : 0;
  } catch (error) {
    if (!(error instanceof WireError)) throw error;
    raw = { 'wireWork.request.tagName':20, 'wireWork.request.tagChange':22 }[error.key];
    assert.notEqual(raw, undefined);
  }
  if (gone) {
    assert.equal(raw, -1, JSON.stringify(request));
    removedCount += 1;
    return [kind, 44, '-'];
  }
  if (code !== undefined) assert.equal(raw === -1 ? (code > 0 && code !== 20 && code !== 22) : raw === code, true,
    JSON.stringify({kind, request, code, raw}));
  return [kind, code ?? raw, string(result?.name) ? hex(result.name) : '-'];
});
writeFileSync(wireFile, fixtures.map(({kind, request}) => payload(kind, request)).join('\n') + '\n');
writeFileSync(expectedFile, JSON.stringify(expected));
console.log(`fixtures ${fixtures.length}: fixed ${fixedCount}, removed-action (now unsupported) ${removedCount}`);
