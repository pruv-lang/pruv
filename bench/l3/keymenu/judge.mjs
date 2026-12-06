import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { spawnSync } from 'node:child_process';

const [lair, perfWire, seedText, randomText, runner, lane] = process.argv.slice(2);
const pinned = {
  'src/renderer/keybindings.ts': '57e541124c833835b6f8cc53fc5c21fe9390fd38b718f2e2c6c87c11bb50cebf',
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

const excerpts = [
  [13, String.raw`const REGION_COMMANDS: ReadonlySet<CommandId> = new Set<CommandId>(['focus-next-region', 'focus-previous-region']);`],
  [62, String.raw`function buildTable(effective: Record<CommandId, string[]>): { found: Map<string, CommandId>; menu: Map<string, CommandId> } {
  const web = isWebClient();
  // 데스크톱은 지금 모드 메뉴에 든 명령의 대표 키(첫 키)를 앱 메뉴가 받으므로 두 번 돌지 않게 뺀다.
  const menuIds = web ? null : menuCommandIds(window.lair?.remote?.mode === 'remote' ? 'remote' : 'local');
  const found = new Map<string, CommandId>();
  const menu = new Map<string, CommandId>();
  for (const { id } of COMMAND_TABLE) {
    if (REGION_COMMANDS.has(id)) continue;
    if (web && !COMMAND_INFO[id].web) continue;
    // 이 창에서 쓸 수 없는 명령(다른 모드 메뉴에만 있는 것)은 키를 먹지 않게 표에 넣지 않는다.
    if (usableCheck && !usableCheck(id)) continue;
    effective[id].forEach((key, index) => {
      // 앱 메뉴는 menuTakesKey 인 대표 키에만 accelerator 를 달므로 그 키만 뺀다. F키 같은 대표 키는 화면이 받는다.
      // 키 소유가 화면인 명령(keyOwner)은 메뉴가 키를 등록하지 않으므로 화면이 받는다.
      if (index === 0 && menuIds?.has(id) && menuTakesKey(key) && COMMAND_INFO[id].keyOwner !== 'renderer') {
        // 메뉴 몫 첫 키는 따로 담아 둔다(메뉴가 닿지 않는 숫자패드 별칭·맥이 아닌 별도 창이 찾는다, B-648·B-650).
        const menuConcrete = concreteKey(key, MAC_KEYS);
        if (!menu.has(menuConcrete)) menu.set(menuConcrete, id);
        return;
      }
      if (web && webKeyClass(key, MAC_KEYS) === 'uncatchable') return;
      const concrete = concreteKey(key, MAC_KEYS);
      if (!found.has(concrete)) found.set(concrete, id);
    });
  }
  return { found, menu };
}`],
  [144, String.raw`export function commandsOnAccelerator(accelerator: string, same?: CommandId): CommandId[] {
  if (!table.size && !menuTable.size) effective();
  // 캡처 가속기의 Command·Cmd 는 앱 키 낱말 CmdOrCtrl 로(맥에서만), Super·Meta 는 앱 단축키로 만들 수 없다.
  const words = accelerator.split('+');
  if (words.some(word => /^(super|meta)$/i.test(word.trim()))) return [];
  const mapped = words.map(word => (MAC_KEYS && /^(command|cmd)$/i.test(word.trim()) ? 'CmdOrCtrl' : word)).join('+');
  const normal = normalizeKey(mapped);
  if (!normal) return [];
  const concrete = concreteKey(normal, MAC_KEYS);
  const found = new Set<CommandId>();
  const direct = table.get(concrete);
  if (direct) found.add(direct);
  const viaMenu = menuTable.get(concrete);
  if (viaMenu) found.add(viaMenu);
  if (same) found.delete(same);
  return [...found];
}`],
];

const commands = load('src/shared/commands.ts', shared, ['COMMAND_INFO', 'COMMAND_TABLE']);
const ts = load('src/logic/keybindings.ts', { ...shared, ...commands }, [
  'normalizeKey', 'concreteKey', 'menuTakesKey', 'webKeyClass',
]);
const renderer = readFileSync(join(lair, 'src/renderer/keybindings.ts'));
assert.equal(createHash('sha256').update(renderer).digest('hex'), pinned['src/renderer/keybindings.ts']);
const lines = renderer.toString('utf8').split('\n');
for (const [first, excerpt] of excerpts) {
  for (const [i, line] of excerpt.split('\n').entries()) {
    assert.equal(lines[first + i - 1], line, 'renderer line ' + (first + i));
  }
}
const script = stripTypeScriptTypes(excerpts.map(([, excerpt]) => excerpt).join('\n')).replace(/^export /gm, '');
function oracle(env) {
  const bindings = { ...ts, effective() {}, ...env };
  return new Function(...Object.keys(bindings), script + '\nreturn { buildTable, commandsOnAccelerator };')(
    ...Object.values(bindings));
}

const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const words = line => line === '' ? [] : line.split(' ').map(Number);
const list = (values, encode = x => x) => [values.length, ...values.map(encode)];
const wire = (...fields) => fields.flat().join(' ');
const cases = [];
const add = (line, expected, decode, kd) => cases.push({ line, expected, decode, kd });
function build(flags, offs, keys, web, mac, kd) {
  const line = wire('build', +web, +mac, list(flags), list(offs), list(keys, hex));
  let expected = [[], []];
  if (offs.length === flags.length + 1 &&
      offs.every((o, i) => o >= (offs[i - 1] ?? 0) && o <= keys.length)) {
    const ids = flags.map((f, i) => f & 1 ? 'focus-next-region' : 'c' + i);
    const info = Object.fromEntries(ids.map((id, i) => [id, {
      web: !!(flags[i] & 2), keyOwner: flags[i] & 16 ? 'renderer' : undefined,
    }]));
    const menuIds = new Set(ids.filter((_, i) => flags[i] & 8));
    const usable = new Set(ids.filter((_, i) => flags[i] & 4));
    let activeIndex;
    class IndexMap extends Map {
      set(key) { return super.set(key, activeIndex); }
    }
    const effective = Object.fromEntries(ids.map((id, i) => [id,
      keys.slice(offs[i], offs[i + 1]).map((_, k) => offs[i] + k).map(j => ({ j }))
    ]));
    for (const row of Object.values(effective)) {
      for (const [i, { j }] of row.entries()) {
        Object.defineProperty(row, i, { get() { activeIndex = j; return keys[j]; } });
      }
    }
    const {found, menu} = oracle({
      COMMAND_TABLE: ids.map(id => ({id})), COMMAND_INFO: info, Map: IndexMap,
      isWebClient: () => web, menuCommandIds: () => menuIds, window: {},
      usableCheck: id => usable.has(id), MAC_KEYS: mac,
    }).buildTable(effective);
    expected = [[...found.values()], [...menu.values()]];
  }
  if (kd) {
    assert.deepEqual(expected, kd.lair, kd.name);
    expected = kd.port;
  }
  add(line, expected, line => line.split('|').map(words), kd?.name);
  return line;
}

function accel(value, mac, kd) {
  let expected = null;
  const table = { size: 1, get(key) { expected = key; } };
  oracle({ table, menuTable: new Map(), MAC_KEYS: mac }).commandsOnAccelerator(value);
  if (kd) {
    assert.equal(expected, kd.lair, kd.name);
    expected = kd.port;
  }
  const line = wire('accel', +mac, hex(value));
  add(line, expected === null ? '~' : hex(expected), x => x, kd?.name);
  return line;
}

function lookup(concrete, tableKeys, direct, menuKeys, menu, same = -1) {
  const line = wire('lookup', hex(concrete), list(tableKeys, hex), list(direct),
    list(menuKeys, hex), list(menu), same);
  let expected = [];
  if (tableKeys.length === direct.length && menuKeys.length === menu.length) {
    const map = (keys, cmds) => new Map(keys.map((key, i) => [key, String(cmds[i])]));
    expected = oracle({
      table: map(tableKeys, direct), menuTable: map(menuKeys, menu), MAC_KEYS: false,
      normalizeKey: () => 'A', concreteKey: () => concrete,
    }).commandsOnAccelerator('A', same === -1 ? undefined : String(same)).map(Number);
  }
  add(line, expected, words);
  return line;
}

const pool = ['Ctrl+A', 'CmdOrCtrl+A', 'Ctrl+N', 'CmdOrCtrl+N', 'F1', 'F5', 'Ctrl+Q',
  'Shift+F10', 'Alt+Left', 'Ctrl+Tab', 'Shift+X', 'Alt+K', 'Ctrl+Shift+K', 'Ctrl+F24'];
for (const web of [false, true]) {
  for (const mac of [false, true]) {
    build([14, 14, 22, 7, 2, 4], [0, 2, 4, 6, 7, 8, 9],
      ['CmdOrCtrl+A', 'F1', 'CmdOrCtrl+A', 'F1', 'Ctrl+A', 'F5', 'F6', 'F2', 'F3'], web, mac);
    build([6, 6], [0, 2, 4], ['Ctrl+N', 'F1', 'F1', 'F5'], web, mac);
    build([], [0], [], web, mac);
    build([4 | 2], [0, 2], ['F1', 'F1'], web, mac);
    build([4], [1, 2], ['F1', 'F2', 'F3'], web, mac);
    for (const bad of [[], [0], [-1, 0], [1, 0], [0, 2]]) build([4], bad, ['F1'], web, mac);
    for (const value of ['', 'A', 'Meta', 'SuPeR+A', '+', 'Ctrl++A', 'Cmd+A', 'Command+A',
      'CommandOrControl+Shift+E', 'Cmd+É', 'Cmd+😀', 'command+meta', 'ſuper+A', 'Ctrl+A+']) accel(value, mac);
  }
}
const trimPoints = [9, 10, 11, 12, 13, 32, 0xa0, 0x1680,
  ...Array.from({length: 11}, (_, i) => 0x2000 + i), 0x2028, 0x2029, 0x202f, 0x205f, 0x3000, 0xfeff];
for (const cp of trimPoints) {
  const ws = String.fromCodePoint(cp);
  accel(ws + 'cMd' + ws + '+A', true);
  accel('Ctrl+' + ws + 'MeTa' + ws + '+A', false);
}
for (const ws of ['\u00a0', '\u2003', '\ufeff']) {
  accel('Ctrl+' + ws + 'A', false, { name: 'KD-1', lair: 'Ctrl+A', port: null });
}
accel('Ctrl+K', false, { name: 'KD-2', lair: 'Ctrl+K', port: null });
build([6], [0, 1], ['Cmd+Q'], true, true, { name: 'KD-3', lair: [[], []], port: [[0], []] });

lookup('A', ['A'], [0], ['A'], [1]);
lookup('A', ['A'], [0], ['A'], [0]);
lookup('A', ['A'], [0], ['A'], [1], 0);
lookup('A', ['A'], [0], ['A'], [1], 1);
lookup('A', ['B'], [0], ['A'], [1]);
lookup('', [''], [0], [], []);
lookup('A', ['A'], [-1], ['A'], [0]);
lookup('A', ['A'], [], [], []);
lookup('A', [], [], ['A'], []);

let state = (Number(seedText) >>> 0) || 1;
function random(n) {
  state ^= state << 13;
  state ^= state >>> 17;
  state ^= state << 5;
  return (state >>> 0) % n;
}
const pick = xs => xs[random(xs.length)];
const draw = (n, f) => Array.from({length: n}, f);
for (let i = 0; i < Number(randomText); i++) {
  const flags = draw(random(12), () => random(32));
  const offs = [0];
  const keys = [];
  for (const flag of flags) {
    keys.push(...draw(random(5), () => pick(pool)));
    offs.push(keys.length);
  }
  const mac = !!random(2);
  build(flags, offs, keys, !!random(2), mac);
  const parts = ['', 'Shift', 'Ctrl', 'Alt', 'cmd', ' command ', 'Meta', 'super', 'Ctrl+Alt'];
  accel(draw(random(4), () => pick(parts)).concat(pick(pool)).join('+'), mac);
  const table = [...new Set(draw(random(10), () => pick(pool)))];
  const menu = [...new Set(draw(random(10), () => pick(pool)))];
  lookup(pick(pool), table, table.map(() => random(8)), menu, menu.map(() => random(8)), random(9) - 1);
}

if (!runner) {
  const names = shared.KEYBINDING_KEYS;
  const primary = ['Ctrl+', 'CmdOrCtrl+', 'Ctrl+Alt+', 'CmdOrCtrl+Alt+',
    'Ctrl+Shift+', 'CmdOrCtrl+Shift+'];
  const secondary = ['', 'Alt+', 'Shift+', 'Alt+Shift+', 'Ctrl+CmdOrCtrl+', 'Ctrl+CmdOrCtrl+Alt+'];
  const buildCell = n => build(draw(n, () => 14), draw(n + 1, (_, i) => 2 * i),
    draw(2 * n, (_, i) => {
      const command = i >> 1;
      return (i % 2 ? secondary : primary)[Math.floor(command / names.length)] + names[command % names.length];
    }), false, true);
  const keys = draw(128, (_, i) => 'Ctrl+' + i);
  const cmds = keys.map((_, i) => i);
  const cells = [buildCell(128), buildCell(512), lookup('F1', keys, cmds, keys, cmds),
    lookup(keys[95], keys, cmds, keys, cmds), accel('Cmd+' + 'Shift+'.repeat(24) + 'E', true)];
  writeFileSync(perfWire, cells.join('\n') + '\n');
  console.log(cases.length - cells.length + ' cases, ' + cases.filter(c => c.kd).length + ' KD assertions, seed ' + seedText);
} else {
  const result = spawnSync(runner, [lane], {
    input: cases.map(c => c.line).join('\n') + '\n', encoding: 'utf8', maxBuffer: 64 << 20, timeout: 120_000,
  });
  if (result.error || result.status !== 0) {
    console.error(result.error ?? result.signal ?? result.status, result.stderr);
    process.exit(2);
  }
  const output = result.stdout.split('\n');
  assert.equal(output.pop(), '');
  assert.equal(output.length, cases.length);
  let mismatches = 0;
  for (const [i, test] of cases.entries()) {
    const actual = test.decode(output[i]);
    if (JSON.stringify(actual) === JSON.stringify(test.expected)) continue;
    if (++mismatches <= 8) console.error('case', i, test.kd ?? '', test.line, 'expected', test.expected, 'got', actual);
  }
  console.log((cases.length - mismatches) + '/' + cases.length + ' cases, ' +
    cases.filter(c => c.kd).length + ' KD assertions, ' + mismatches + ' mismatches');
  process.exitCode = Number(mismatches !== 0);
}
