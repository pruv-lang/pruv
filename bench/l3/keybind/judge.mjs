import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const [lair, perfWire, seedText, randomText, runner, lane] = process.argv.slice(2);
const pinned = {
  'src/shared/keybindings.ts': '377d6d29ff57b9d99a4f8b36c3540e92fff458d6a6c150335cd85f5e8c631a0a',
  'src/shared/commands.ts': 'd0b6009b71ae9a3f82177085ccee84f595c91451d94422a4edb33afb7720f2ca',
  'src/logic/keybindings.ts': 'd4b72362fe55b3598262ce99c54f6c60aecc44d975c8125255dcc826400daf00',
};
function load(path, imports, names) {
  const bytes = readFileSync(join(lair, path));
  assert.equal(createHash('sha256').update(bytes).digest('hex'), pinned[path], path + ' at 8bd72631');
  const source = bytes.toString('utf8').replace(/^import[\s\S]*?;\n/gm, '');
  const script = stripTypeScriptTypes(source).replace(/^export /gm, '');
  return new Function(...Object.keys(imports), script + '\nreturn {' + names.join(',') + '};')(...Object.values(imports));
}

const shared = load('src/shared/keybindings.ts', {}, [
  'CAPTURE_DEFAULT_KEYS', 'KEYBINDING_KEYS', 'KEYBINDING_MAX_PER_COMMAND', 'KEYBINDING_MODIFIERS',
  'KEY_PROTECTED', 'MODIFIER_ONLY_KEYS', 'KEY_PROTECTED_MAC', 'KEY_PROTECTED_OTHER',
  'WEB_BROWSER_KEYS', 'WEB_UNCATCHABLE', 'WEB_UNCATCHABLE_MAC',
  'LEADER_ALLOWED_CODE', 'LEADER_FIXED_CODES', 'LEADER_SET_COMMANDS', 'LEADER_SET_DEFAULTS',
]);
const commands = load('src/shared/commands.ts', shared, ['COMMAND_INFO', 'COMMAND_TABLE']);
const ts = load('src/logic/keybindings.ts', { ...shared, ...commands }, [
  'isModifierOnlyKey', 'parseKey', 'joinKey', 'normalizeKey', 'concreteKey',
  'menuTakesKey', 'sessionNavTypingKey', 'eventKeyName', 'keyFromEvent', 'numpadAliasKey',
  'inList', 'bindingIssue', 'webKeyClass', 'defaultKeys', 'effectiveKeys', 'cleanEntry',
  'sameKeys', 'overridesRecord', 'findConflict', 'overridesOf', 'isLeaderCommand',
  'parseLeaderToken', 'leaderTokenFromEvent', 'leaderTokenLabel', 'leaderKeys',
  'leaderCommandFor', 'leaderTokenIssue', 'validateLeader', 'sanitizeLeader',
  'withLeader', 'validateOverrides', 'sanitizeOverrides',
]);

const ids = commands.COMMAND_TABLE.map(({ id }) => id);
const leaders = shared.LEADER_SET_COMMANDS;
const keys = shared.KEYBINDING_KEYS;
const rejectCodes = [null, 'unknown-command', 'fixed', 'invalid-key', 'protected', 'conflict', 'too-many',
  'write-failed', 'leader-invalid', 'leader-conflict', 'leader-duplicate'];
const eventCodes = [...keys.slice(0, 26).map(k => 'Key'+k), ...keys.slice(26, 36).map(k => 'Digit'+k),
  ...Array(24).fill(null), null, 'Tab', ...Array(13).fill(null),
  ...'Minus Equal Comma Period Slash Semicolon Quote BracketLeft BracketRight Backslash Backquote'.split(' ')];
assert.equal(keys.length, 86);
assert.equal(eventCodes.length, 86);
const leadersText = token => (token >= 86 ? 'Shift+' : '') + eventCodes[token % 86];
const normalizedText = code => ts.joinKey(
  new Set(shared.KEYBINDING_MODIFIERS.filter((_, i) => (code / 86 >> 0) & [8, 1, 2, 4][i])), keys[code % 86],
);
const quit = ids.indexOf('quit');
const back = ids.indexOf('session-back');
const forward = ids.indexOf('session-forward');
const cmd = id => ids.indexOf(id);
const lid = id => leaders.indexOf(id);
const options = (mac, web = false) => ({ mac, web });
const opts = [options(false), options(true), options(false, true), options(true, true)];
const event = (key, code, flags) => ({
  key, code, ctrlKey: !!(flags & 1), metaKey: !!(flags & 2), altKey: !!(flags & 4),
  shiftKey: !!(flags & 8), altGraph: !!(flags & 16),
});

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const unhex = word => word === '~' ? null : word === '-' ? '' : Buffer.from(word, 'hex').toString('utf8');
const words = line => line === '' ? [] : line.split(' ').map(Number);
const pair = line => {
  const [key, concrete] = line.split(' ').map(unhex);
  return key === null && concrete === null ? null : { key, concrete };
};
const num = Number;
const yes = line => Number(line) === 1;
const flag = n => Number(n);
const list = (xs, encode = num) => [xs.length, ...xs.map(encode)];
const wire = (op, ...fields) => [op, ...fields.flat()].join(' ');
function flatten(lists) {
  const values = [];
  const ends = [0];
  for (const row of lists) {
    values.push(...row);
    ends.push(values.length);
  }
  return { values, ends };
}
function facts(platform) {
  const bindings = commands.COMMAND_TABLE.map(({ bind }) => bind);
  const base = flatten(bindings.map(bind => !bind ? [] : Array.isArray(bind.default)
    ? bind.default : bind.default[platform.mac ? 'mac' : 'other']));
  const web = flatten(bindings.map(bind => bind?.web ?? []));
  const fixed = bindings.map(bind => !!bind?.fixed);
  const modes = bindings.map(bind => bind?.web === null ? 1 : bind?.web === undefined ? 0 : 2);
  const columns = [flag(platform.mac), flag(platform.web), quit, list(fixed, flag), list(base.values, hex),
    list(base.ends), list(modes), list(web.values, hex), list(web.ends)];
  assert.ok(Math.max(ids.length, base.values.length, web.values.length) <= 1000);
  return { columns, keys: [...base.values, ...web.values], platform };
}

function overrideInput(record) {
  const entries = Object.entries(record ?? {});
  const rows = flatten(entries.map(([, values]) => Array.isArray(values) ? values.filter(k => typeof k === 'string') : []));
  const valueStatus = entries.map(([, values]) => !Array.isArray(values) ? 1
    : values.some(k => typeof k !== 'string') ? 2 : 0);
  return {
    keys: rows.values,
    columns: [flag(record !== null), list(entries.map(([id]) => cmd(id))), list(valueStatus), list(rows.values, hex), list(rows.ends)],
  };
}

function leaderInput(raw) {
  const status = raw == null ? 0 : typeof raw !== 'object' || Array.isArray(raw) ? 1 : 2;
  const entries = status === 2 ? Object.entries(raw) : [];
  const strings = entries.map(([, value]) => typeof value === 'string');
  const tokens = entries.map(([, value], i) => strings[i] ? value : '');
  return { tokens, columns: [status, list(entries.map(([name]) => lid(name))), list(strings, flag), list(tokens, hex)] };
}

function decodeKey(f, code) {
  if (code >= 0) return normalizedText(code);
  assert.ok(code <= -2 && -code - 2 < f.keys.length, 'default reference');
  return f.keys[-code - 2];
}
function decodeLeader(tokens) {
  assert.equal(tokens.length, leaders.length);
  return Object.fromEntries(leaders.flatMap((id, i) => tokens[i] < 0 ? [] : [[id, leadersText(tokens[i])]]));
}
function decodeReject(fields, overrides, leader) {
  const [issue, who, key, other, isLeader] = fields;
  const names = isLeader ? leaders : ids;
  const answer = { ok: false, code: rejectCodes[issue] };
  const decodedKey = key < 0 ? undefined : issue === 5 ? normalizedText(key)
    : issue === 10 ? leadersText(key) : isLeader ? leader.tokens[key] : overrides.keys[key];
  if (isLeader && issue !== 10 && key >= 0) answer.key = decodedKey;
  if (who >= 0) answer.command = names[who];
  if (issue === 5 && other >= 0) answer.conflictWith = names[other];
  if ((!isLeader || issue === 10) && key >= 0) answer.key = decodedKey;
  if (issue !== 5 && other >= 0) answer.conflictWith = names[other];
  return answer;
}
function decodeOverride(line, f, input, leader, sanitize) {
  const result = words(line);
  if (result[0] !== 0) return decodeReject(result, input, leader);
  const overrides = {};
  let at = 2;
  for (let i = 0; i < result[1]; i++) {
    const id = ids[result[at++]];
    const count = result[at++];
    overrides[id] = result.slice(at, at + count).map(code => decodeKey(f, code));
    at += count;
  }
  const value = { v: 1, overrides };
  const changed = decodeLeader(result.slice(at));
  if (Object.keys(changed).length) value.leader = changed;
  return sanitize ? value : { ok: true, value };
}

const cases = [];
function add(line, oracle, decode, kd) {
  cases.push({ line, expected: kd ? kd.expected : oracle, decode, kd: kd?.name });
  if (kd) assert.notDeepEqual(oracle, kd.expected, kd.name + ' must differ from pinned TypeScript');
}
function keyCase(text, platforms = [false, true]) {
  add(wire('normalize', hex(text)), ts.normalizeKey(text), unhex);
  add(wire('menu', hex(text)), ts.menuTakesKey(text), yes);
  for (const mac of platforms) {
    add(wire('concrete', hex(text), flag(mac)), ts.concreteKey(text, mac), unhex);
    add(wire('web', hex(text), flag(mac)), ts.webKeyClass(text, mac), line => [null, 'uncatchable', 'browser'][num(line)]);
    for (const id of ['quit', 'find-next']) {
      add(wire('issue', hex(text), flag(mac), cmd(id), quit), ts.bindingIssue(text, { mac, command: id }),
        line => rejectCodes[num(line)]);
    }
  }
}

for (const text of ['', ' ', '+', 'Ctrl++A', '+A', 'Alt+', 'ctrl+foo', 'Ctrl+A+B', 'Ctrl+\0A', 'Ctrl+é',
  'Ctrl+😀', 'f0', 'f01', 'F25', 'f99', 'F1\n', 'ctrl+F24', 'Shift+F10', ' alt +  F4 ', 'Alt+Alt+Esc',
  'Ctrl+Ctrl+a', 'commandorcontrol+ control +k', 'commandorctrl+return', 'cmdorcontrol+del', 'option+ins',
  'Ctrl+PgUp', 'Ctrl+PgDn', 'Ctrl+ArrowLeft', 'Ctrl+ArrowRight', 'Ctrl+ArrowDown', 'Ctrl+ArrowUp',
  '\tctrl\v+\f f1\r\n', '\\', ' Cmd+Q ', 'Cmd+Unknown']) keyCase(text);
for (const key of keys) {
  for (const prefix of ['', 'Shift+', 'CmdOrCtrl+', 'Ctrl+', 'Alt+', 'CmdOrCtrl+Ctrl+Alt+Shift+']) keyCase(prefix + key);
}
for (const table of ['KEY_PROTECTED', 'KEY_PROTECTED_MAC', 'KEY_PROTECTED_OTHER', 'WEB_BROWSER_KEYS', 'WEB_UNCATCHABLE',
  'WEB_UNCATCHABLE_MAC']) for (const item of shared[table]) keyCase(item);

const kdCases = [
  ['KD-1 ASCII trim', '\u00a0Ctrl+\u2003F1\uFEFF', null],
  ['KD-2 ASCII case folding', 'Ctrl+\u212A', null],
];
for (const [name, text, expected] of kdCases) {
  add(wire('normalize', hex(text)), ts.normalizeKey(text), unhex, { name, expected });
  add(wire('concrete', hex(text), 1), ts.concreteKey(text, true), unhex, { name, expected: text });
}
for (const [text, expected] of [['Cmd+Q', null], ['Shift+Cmd+B', null]]) {
  add(wire('web', hex(text), 1), ts.webKeyClass(text, true), line => [null, 'uncatchable', 'browser'][num(line)],
    { name: 'KD-3 unparsed concrete text', expected });
}

for (const text of [...shared.MODIFIER_ONLY_KEYS, 'ctrl', 'control', 'a', 'Constructor', '']) {
  add(wire('modifier', hex(text)), ts.isModifierOnlyKey(text), yes);
}
for (const mac of [false, true]) for (const id of ['session-back', 'session-forward', 'find-next']) {
  for (const pressed of ['Alt+Left', 'Alt+Right', 'alt+left', 'Alt+ArrowRight', 'Alt+Shift+Right', '']) {
    add(wire('nav', cmd(id), back, forward, hex(pressed), flag(mac)), ts.sessionNavTypingKey(id, pressed, mac), yes);
  }
}

function eventCase(key, code, flags, mac, includeName = false) {
  const e = event(key, code, flags);
  if (includeName) add(wire('eventName', hex(key), hex(code)), ts.eventKeyName(e), n => keys[num(n)] ?? null);
  add(wire('event', hex(key), hex(code), flags, flag(mac)), ts.keyFromEvent(e, mac), pair);
  add(wire('numpad', hex(key), hex(code), flags, flag(mac)), ts.numpadAliasKey(e, mac), pair);
}

const eventInputs = [
  ['b', 'KeyZ'], ['한', 'KeyS'], ['Shift', 'KeyW'], ['CapsLock', 'KeyA'], ['a', 'Digit3'],
  ['@', 'Digit2'], ['3', ''], ['3', 'Numpad3'], ['3', 'Unknown'], ['+', 'NumpadAdd'],
  ['-', 'NumpadSubtract'], ['a', 'NumpadSubtract'], ['Enter', 'NumpadEnter'], [' ', ''],
  ['ArrowLeft', ''], ['Up', ''], ['Backspace', ''], ['F25', 'F24'], ['F24', 'F25'],
  ['F01', 'F0'], ['', 'F1'], ['F1', ''], ['f1', ''], ['ctrl', 'Keyf'], ['ß', ''],
];
for (const [key, code] of eventInputs) {
  for (const mac of [false, true]) for (let flags = 0; flags < 32; flags++) eventCase(key, code, flags, mac, flags === 0 && !mac);
}
for (const code of [...eventCodes.filter(Boolean), 'Space', 'Tab', 'Enter', 'NumpadEnter', 'Backspace',
  'Delete', 'Insert', 'Home', 'End', 'PageUp', 'PageDown', 'ArrowUp', 'ArrowDown', 'ArrowLeft', 'ArrowRight', 'Escape']) {
  eventCase('', code, 0, false, true);
}
for (const [key, code, op, fn] of [
  ['', 'constructor', 'event', ts.keyFromEvent],
  ['toString', '', 'event', ts.keyFromEvent],
  ['a', 'constructor', 'numpad', ts.numpadAliasKey],
  ['', '__proto__', 'event', ts.keyFromEvent],
]) {
  add(wire(op, hex(key), hex(code), 0, 0), fn(event(key, code, 0), false), pair,
    { name: 'KD-4 object prototype lookup', expected: null });
}

function leaderCase(raw) {
  const input = leaderInput(raw);
  add(wire('leaderValidate', ...input.columns), ts.validateLeader(raw), line => {
    const fields = words(line);
    return fields.length === 5 ? decodeReject(fields, null, input) : { ok: true, leader: decodeLeader(fields) };
  });
  add(wire('leaderSanitize', ...input.columns), ts.sanitizeLeader(raw), line => decodeLeader(words(line)));
}
const leaderBoundaries = [
  undefined, null, [], 1, 'KeyW', {}, { bad: 'KeyO' }, { 'pane-sets': 1 }, { 'pane-sets': '' },
  { 'pane-sets': 'Shift+KeyH' }, { 'pane-sets': 'KeyW' }, { 'pane-sets': 'KeyT' },
  { 'pane-set-new': 'KeyO', 'pane-sets': 'KeyO' },
  { 'pane-sets': 'KeyO', 'pane-set-new': 'KeyW', 'pane-set-last': 'KeyO' },
  { 'pane-sets': 'KeyT', 'pane-set-new': 'KeyW' },
  { 'pane-set-prev': 'Shift+BracketLeft', 'pane-set-move-left': 'BracketLeft' },
  { 'pane-set-next': 'KeyI', 'pane-set-prev': 'Shift+KeyI' },
  { 'pane-sets': 'ArrowLeft', unknown: 'KeyO' }, { unknown: 'KeyO', 'pane-sets': 'ArrowLeft' },
];
for (const raw of leaderBoundaries) leaderCase(raw);
for (const token of ['', 'Shift+', 'Shift+Shift+KeyA', 'keyW', 'Keyw', 'KeyW\n', 'ArrowUp', 'Numpad1',
  'F1', 'Enter', ...eventCodes.filter(Boolean), ...eventCodes.filter(Boolean).map(c => 'Shift+'+c)]) {
  const parsed = ts.parseLeaderToken(token);
  add(wire('parseLeader', hex(token)), parsed, line => {
    const code = num(line);
    return code < 0 ? null : { code: eventCodes[code % 86], shift: code >= 86 };
  });
  add(wire('leaderLabel', hex(token)), ts.leaderTokenLabel(token), unhex);
  add(wire('leaderIssue', hex(token), 1), ts.leaderTokenIssue(token).code ?? null, line => rejectCodes[num(line)]);
  for (const id of leaders) {
    add(wire('leaderKey', lid(id), hex(token)), ts.leaderKeys({ leader: { [id]: token } })[id], unhex);
  }
}
add(wire('leaderIssue', hex('KeyW'), 0), ts.leaderTokenIssue(5).code, line => rejectCodes[num(line)]);
for (const id of [...leaders, 'toString', 'constructor', '', 'command-palette']) {
  add(wire('leaderCommand', lid(id)), ts.isLeaderCommand(id), yes);
}
for (const code of [...eventCodes.filter(Boolean), 'ArrowDown', 'keyA', 'KeyQ\n', '']) {
  for (const flags of [0, 1, 2, 4, 8, 9, 16, 24]) {
    add(wire('leaderEvent', hex(code), flags), ts.leaderTokenFromEvent(event('', code, flags)), unhex);
  }
}
for (const code of [...eventCodes.filter(Boolean), 'Unknown', '']) {
  for (const shift of [false, true]) for (const map of [
    shared.LEADER_SET_DEFAULTS,
    { ...shared.LEADER_SET_DEFAULTS, 'pane-sets': 'KeyO', 'pane-set-last': 'Shift+KeyW' },
    { ...shared.LEADER_SET_DEFAULTS, 'pane-sets': 'Unknown', 'pane-set-last': 'Shift+Unknown' },
    { ...shared.LEADER_SET_DEFAULTS, 'pane-sets': 'KeyW', 'pane-set-last': 'KeyW' },
  ]) {
    add(wire('leaderFor', list(leaders.map(id => map[id]), hex), hex(code), flag(shift)),
      ts.leaderCommandFor(map, code, shift), line => leaders[num(line)] ?? null);
  }
}
for (let tok = 0; tok < 172; tok++) {
  if (eventCodes[tok % 86] === null) continue;
  add(wire('leaderText', tok), leadersText(tok), unhex);
}
for (let code = 0; code < 1376; code++) {
  add(wire('normalText', code), normalizedText(code), unhex);
}

const platforms = opts.map(facts);
for (const f of platforms) {
  const owners = new Map();
  for (const id of ids) for (const key of ts.defaultKeys(id, f.platform)) {
    const code = ts.concreteKey(key, f.platform.mac);
    assert.ok(!owners.has(code) || owners.get(code) === id, "default owner uniqueness: " + code);
    owners.set(code, id);
  }
}
function overridesCase(raw, f) {
  const input = overrideInput(ts.overridesRecord(raw));
  const leader = leaderInput(raw != null && typeof raw === 'object' ? raw.leader : undefined);
  const fields = [...f.columns, ...input.columns, ...leader.columns];
  add(wire('validate', ...fields), ts.validateOverrides(raw, f.platform), line => decodeOverride(line, f, input, leader, false));
  add(wire('sanitize', ...fields), ts.sanitizeOverrides(raw, f.platform), line => decodeOverride(line, f, input, leader, true));
}
const record = (overrides, leader) => ({ v: 1, overrides, leader });
const boundaries = [
  null, [], {}, { v: 2, overrides: {}, leader: { 'pane-sets': 'KeyO' } },
  record(null), record([]), record({}),
  record({ "go-home": [...Array(1024).fill("CmdOrCtrl+C"), "F1"] }), record({ nope: ['Ctrl+P'] }),
  record({ constructor: [] }), record({ 'focus-next-region': null }), record({ 'focus-next-region': [1,1,1] }),
  record({ 'go-home': null }), record({ 'go-home': [1, 'Ctrl+C', 3] }), record({ 'go-home': ['Ctrl+C', 'Ctrl+X', 'F1'] }),
  record({ 'go-home': ['Ctrl+V', 'F1', 'F2'] }), record({ 'go-home': ['Ctrl+C'] }),
  record({ 'go-home': ['CmdOrCtrl+C'] }), record({ 'go-home': ['CmdOrCtrl+C', 1] }),
  record({ 'go-home': [] }), record({ 'go-home': [' cmdorcontrol + SHIFT+h '] }),
  record({ 'file-library-workspace': [' shift+ alt+1 '] }),
  record({ 'go-home': ['Alt+A', 'Alt+A', 'Alt+A'] }), record({ 'go-home': ['CmdOrCtrl+F1', 'Ctrl+F1'] }),
  record({ 'go-home': ['F6', 'F1'] }), record({ 'go-home': ['F1', 'Shift+F6'] }),
  record({ 'go-home': ['F1'], 'find-next': [' F1 '] }),
  record({ 'find-next': [' F1 '], 'go-home': ['F1'] }),
  record({ 'go-home': ['F6'], 'find-next': ['CmdOrCtrl+Shift+H'] }),
  record({ 'go-home': ['CmdOrCtrl+N'], 'quick-open': ['CmdOrCtrl+Shift+]'] }),
  record({ 'go-home': ['CmdOrCtrl+Q'] }), record({ quit: ['CmdOrCtrl+Q'] }),
  record({ 'go-home': ['Alt+Tab'] }), record({ 'go-home': ['Shift+F10'] }), record({ 'go-home': ['q'] }),
  record({ 'previous-tab': ['Ctrl+Shift+Tab', 'CmdOrCtrl+Shift+['] }),
  record({}, { 'pane-sets': 'KeyT' }), record({}, { 'pane-sets': 'KeyW' }),
  record({ 'go-home': ['F6'] }, { 'pane-sets': 'KeyT' }),
  record({ 'go-home': ['F1'] }, { 'pane-sets': 'KeyO' }),
];
for (const f of platforms) {
  const override = Object.fromEntries(ids.filter((_, i) => i % 2 === 0).map((id, i) => [id, i % 2 ? ['not normalized'] : []]));
  const input = overrideInput(override);
  const effective = ts.effectiveKeys(record(override), f.platform);
  for (const id of ids) {
    const base = ts.defaultKeys(id, f.platform);
    add(wire('default', ...f.columns, cmd(id)), base, line => words(line).map(code => decodeKey(f, code)));
    add(wire('effective', ...f.columns, ...input.columns, cmd(id)), effective[id],
      line => words(line).map(code => code < 0 ? decodeKey(f, code) : input.keys[code]));
  }
  for (const value of boundaries) overridesCase(value, f);
  for (const entry of [{}, { 'go-home': ['F6'] }, { 'go-home': ['F1'] }, { 'go-home': ['F1'], 'find-next': ['F1'] },
    { 'go-home': ['CmdOrCtrl+N'] }, { 'focus-next-region': [], 'go-home': ['F6'] },
    { 'go-home': ['CmdOrCtrl+F1'], 'find-next': ['Ctrl+F1'] }]) {
    const override = overrideInput(entry);
    add(wire('conflict', ...f.columns, ...override.columns), ts.findConflict(new Map(Object.entries(entry)), f.platform),
      line => {
        if (line === '') return null;
        const [command, conflictWith, key] = words(line);
        return { command: ids[command], conflictWith: ids[conflictWith], key: normalizedText(key) };
      });
  }
}

let state = (num(seedText) >>> 0) || 1;
function random(n) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % n;
}
const pick = values => values[random(values.length)];
const prefixes = ['', 'Shift+', 'CmdOrCtrl+', 'Ctrl+', 'Alt+', 'CmdOrCtrl+Ctrl+', 'Ctrl+Alt+', 'Ctrl+Alt+Shift+',
  'shift+ control +', '\toption +  ', 'ctrl++', 'meta+', 'alt+alt+'];
const keyPool = [...keys, 'f01', 'F25', 'F1F', 'KeyA', '', 'é', 'Esc', 'Return', 'pgup', 'arrowDown'];
const namedEvent = [...eventCodes.filter(Boolean), 'ArrowDown', 'Escape', 'NumpadAdd', 'NumpadSubtract', 'F2', 'F24', 'F25', ''];
for (let i = 0; i < num(randomText); i++) {
  const f = pick(platforms);
  const raw = pick(prefixes) + pick(keyPool);
  keyCase(raw, [f.platform.mac]);
  eventCase(pick([...keyPool, '한', 'Meta', 'Shift', '+']), pick(namedEvent), random(32), f.platform.mac, true);
  const changed = {};
  for (let j = random(9); j > 0; j--) {
    const id = pick([...ids, 'missing']);
    const value = Array.from({ length: random(5) }, () => pick([raw, 'F1', 'F6', 'Ctrl+K', 'CmdOrCtrl+C',
      pick(prefixes) + pick(keyPool), 1]));
    changed[id] = random(15) === 0 ? 0 : value;
  }
  const leader = {};
  for (let j = random(5); j > 0; j--) {
    leader[pick([...leaders, 'missing'])] = pick([pick(namedEvent), 'Shift+' + pick(namedEvent), '', 0]);
  }
  leaderCase(leader);
  overridesCase(record(changed, leader), f);
  const valid = {};
  const candidateKeys = ['F1', 'F6', 'Shift+F6', 'Alt+F2', 'CmdOrCtrl+F1', 'Ctrl+F1',
    'CmdOrCtrl+N', 'CmdOrCtrl+Shift+H', 'Alt+Shift+1', 'Alt+Left', 'CmdOrCtrl+G', 'CmdOrCtrl+K'];
  for (let j = 1 + random(7); j > 0; j--) {
    const id = pick(ids.filter(name => !commands.COMMAND_INFO[name].bind?.fixed));
    valid[id] = Array.from({ length: random(3) }, () => pick(candidateKeys.filter(key =>
      ts.bindingIssue(key, { mac: f.platform.mac, command: id }) === null)));
  }
  overridesCase(record(valid, leader), f);
}

if (!runner) {
  const f = platforms[0];
  const available = Array.from({ length: 1376 }, (_, i) => normalizedText(i)).filter(key =>
    ts.bindingIssue(key, {mac: false, command: 'go-home'}) === null && !key.includes('CmdOrCtrl'));
  assert.ok(available.length >= 2 * ids.length);
  const changes = Object.fromEntries(ids.map((id, i) => [id, available.slice(2*i, 2*i+2)]));
  const input = overrideInput(changes);
  const emptyLeader = leaderInput(undefined);
  writeFileSync(perfWire, [
    wire('normalize', hex(' shift + commandorcontrol + PAGEdown ')),
    wire('event', hex('@'), hex('Digit2'), 11, 1),
    wire('validate', ...f.columns, ...input.columns, ...emptyLeader.columns),
    wire('sanitize', ...f.columns, ...input.columns, ...emptyLeader.columns),
    wire('conflict', ...f.columns, ...input.columns),
  ].join('\n') + '\n');
  const kd = cases.filter(c => c.kd).length;
  console.log(cases.length + ' cases, ' + kd + ' KD assertions, ' + ids.length + ' Lair commands, seed ' + seedText);
} else {
  const result = spawnSync(runner, [lane], {
    input: cases.map(c => c.line).join('\n') + '\n', encoding: 'utf8', maxBuffer: 64 << 20, timeout: 120_000,
  });
  if (result.error || result.status !== 0) {
    console.error(result.error ?? result.signal ?? result.status, result.stderr);
    process.exit(2);
  }
  const lines = result.stdout.split('\n');
  assert.equal(lines.pop(), '');
  assert.equal(lines.length, cases.length, 'runner result count');
  let mismatches = 0;
  for (const [i, test] of cases.entries()) {
    let actual;
    try {
      actual = test.decode(lines[i]);
      if (JSON.stringify(actual) === JSON.stringify(test.expected)) continue;
    } catch (err) {
      actual = String(err);
    }
    mismatches++;
    if (mismatches <= 8) {
      console.error('case', i, test.kd ?? '', test.line.slice(0, 120), 'expected', JSON.stringify(test.expected),
        'got', JSON.stringify(actual), 'wire output', lines[i]);
    }
  }
  const kd = cases.filter(c => c.kd).length;
  console.log(cases.length + ' cases, ' + kd + ' KD assertions, ' + mismatches + ' mismatches');
  process.exitCode = Number(mismatches !== 0);
}
