import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { spawnSync, execFileSync } from 'node:child_process';
import { stripTypeScriptTypes } from 'node:module';
import { resolve } from 'node:path';

const [copy, seed, randomCount, exe, lane] = process.argv.slice(2);
const path = 'src/renderer/file-menu.ts';
const pin = '6fc47362c';
const sha = '1701aa5c3c7dfff876ff2a25d60931c26860703602786877445fca12f96def3d';
const source = copy === '-'
  ? execFileSync('git', ['-C', process.env.LAIR_REPO ?? '/Users/spica4345/Projects/lair', 'show', pin + ':' + path])
  : readFileSync(resolve(copy, path));
if (createHash('sha256').update(source).digest('hex') !== sha) throw new Error('Lair source hash mismatch');

const ts = source.toString('utf8').replace(/^import .*$/gm, '').replace(/^export /gm, '');
const js = stripTypeScriptTypes(ts);
const state = { mac: false, web: false, blocked: false, guest: false, now: 0, editors: [], last: null, action: null };
const run = action => () => { state.action = action; };
const labels = new Map();
for (const [group, names] of [
  ['Open', { 'common.open': 'Preview', openDefault: 'OpenDefault', openWith: 'OpenWith', reveal: 'Reveal', terminal: 'Terminal' }],
  ['Copy', { attach: 'Attach', copyPath: 'CopyPath', copyRelative: 'CopyRelative', copyName: 'CopyName', gotoMessage: 'Jump' }],
  ['Edit', { 'common.rename…': 'Rename', trash: 'Trash' }],
]) {
  for (const [name, item] of Object.entries(names)) {
    labels.set(name.startsWith('common.') ? name : 'contextMenu.files.' + name, [group, item]);
  }
}
const deps = {
  state, isWebClient: () => state.web, editorBlocked: () => state.blocked,
  remoteGuestWindow: () => state.guest, menuText: key => key, commonText: key => key,
  where: text => text,
  revealItem: () => ({ label: 'contextMenu.files.reveal', run: run('Reveal') }),
  terminalItem: cwd => ({ label: 'contextMenu.files.terminal', cwd }),
  copyText: value => { state.action = value === 'relative' ? 'CopyRelative' : 'CopyPath'; },
  openWith: run('OpenDefault'), revealFile: run('Reveal'), pickEditor: () => {},
  editorLabel: editor => editor.name, CHOOSE_EDITOR_ID: 'choose', EDITOR_KEY: 'editor',
  localStorage: { getItem: () => state.last, setItem: (_, value) => { state.last = value; } },
  window: { lair: { editors: async () => state.editors } },
  Date: { now: () => state.now },
};
const api = new Function(...Object.keys(deps),
  js.replace(/\bMAC_KEYS\b/g, 'state.mac') +
  '\nreturn { FILE_KEYS, keyIdOf, keyLabel, onFileRowKey, fileMenuGroups, terminalFolder, primeEditors, memoEditors };'
)(...Object.values(deps));

const bits = [false, true];
const keyIds = Object.keys(api.FILE_KEYS);
const keyName = key => key[0].toUpperCase() + key.slice(1);
const bit = (mask, index) => !!(mask & (1 << index));
const enc = value => 'x' + Buffer.from(value, 'utf8').toString('hex');
const opt = value => value == null ? '-' : enc(value);
const paths = ['', '/', '/a', 'alone', 'C:\\', 'C:\\a', 'C:/a', 'a/b/', 'a\\b/c', 'a/b\\c', '/한글/😀',
  '🦀', '\\', '\\name', 'prefix:/name', 'trailing\\', 'a//b', 'a\u0000/b', 'a:b', '\\\\srv\\share'];
const cases = [];
const add = (tag, fields, want) =>
  cases.push({ tag, input: [tag, ...fields].map(v => typeof v === 'boolean' ? +v : v).join(' '), want });
const rowTarget = {};
const child = {};
function event(code, mask, onRow = true, ime = 0, delegated = false) {
  return {
    code, metaKey: bit(mask, 0), ctrlKey: bit(mask, 1), altKey: bit(mask, 2), shiftKey: bit(mask, 3),
    isComposing: ime === 1, keyCode: ime === 2 ? 229 : 0,
    target: onRow ? rowTarget : child,
    currentTarget: delegated ? child : rowTarget,
    eaten: false,
    preventDefault() { this.eaten = true; },
  };
}

for (const mac of bits) for (const web of bits) {
  Object.assign(state, { mac, web });
  for (const [index, key] of keyIds.entries()) {
    const def = api.FILE_KEYS[key];
    const code = (mac ? def.macCode : undefined) ?? def.code;
    add('L', [index, mac, web], opt(api.keyLabel(key)));
    for (const variant of new Set([code, def.code, def.macCode ?? def.code, code.toLowerCase(), code + ' ', '', 'Unknown'])) {
      for (let mask = 0; mask < 16; mask++) {
        const found = api.keyIdOf(event(variant, mask));
        add('K', [enc(variant), mask, mac, web], found ? keyName(found) : '-');
      }
    }
    const expectedMods = mac ? def.mac : def.other;
    const mods = ['meta', 'ctrl', 'alt', 'shift'].reduce((mask, name, i) => mask + (+!!expectedMods[name] << i), 0);
    for (let mask = 0; mask < 32; mask++) for (const onRow of bits) for (const ime of [0, 1, 2]) {
      const act = (index, key) => ({ run: run(key), block: bit(mask, index) ? undefined : 'blocked' });
      const spec = { rename: act(0, 'Rename'), trash: act(1, 'Trash'),
        open: bit(mask, 2) ? { path: 'a', folder: '/' } : undefined,
        abs: bit(mask, 3) ? '/a' : '', rel: bit(mask, 4) ? 'relative' : '' };
      const delegated = bit(mask, 0);
      const e = event(code, mods, onRow, ime, delegated);
      state.action = null;
      api.onFileRowKey(e, mask === 0 && mac ? null : spec, delegated ? rowTarget : undefined);
      if (state.action && !e.eaten) throw new Error('oracle ran without preventDefault');
      add('R', [enc(code), mods, mac, web, ime !== 0, onRow, mask],
        state.action ? 'Run:' + state.action : e.eaten ? 'Eat' : 'Ignore');
    }
  }
}

function menu(mask, abs, name, mac, web, blocked) {
  Object.assign(state, { mac, web, blocked, guest: bit(mask, 0) });
  const action = (has, block) => bit(mask, has) ? { run() {}, block: bit(mask, block) ? 'blocked' : '' } : undefined;
  const spec = {
    name, abs: bit(mask, 4) ? abs : undefined, dir: bit(mask, 3),
    rel: bit(mask, 5) ? 'relative' : '', preview: action(0, 1),
    open: bit(mask, 2) ? { path: 'a', folder: '/' } : undefined,
    attach: action(6, 7), jump: bit(mask, 8) ? () => {} : undefined,
    rename: action(9, 10), trash: action(11, 12), keys: bit(mask, 13),
  };
  const seen = new Set();
  const rows = api.fileMenuGroups(spec).flatMap(group => {
    if (!group.length) throw new Error('unexpected empty oracle group');
    const groupName = labels.get(group[0].label)[0];
    if (seen.has(groupName)) throw new Error('repeated oracle group');
    seen.add(groupName);
    return group.map(row => {
      const [expectedGroup, item] = labels.get(row.label);
      if (groupName !== expectedGroup) throw new Error('unexpected oracle group membership');
      return [groupName, item, opt(row.shortcut), +!!row.disabled].join(':');
    });
  });
  add('M', [mask, enc(abs), enc(name), mac, web, blocked], rows.join(' '));
}
for (let mask = 0; mask < 1 << 14; mask++) {
  menu(mask, paths[(mask * 17 + (mask >>> 7)) % paths.length], bit(mask ^ (mask >>> 5), 0) ? '' : '한글',
    bit(mask ^ (mask >>> 7), 1), bit(mask ^ (mask >>> 7), 2), bit(mask ^ (mask >>> 7), 3));
}
for (const mask of [0, 4, 0x3fff, 0x2004, 0x2010, 0x2001, 0x2a00]) {
  for (const abs of paths) for (const name of ['', '한글']) for (const mac of bits)
    for (const web of bits) for (const blocked of bits) menu(mask, abs, name, mac, web, blocked);
}
for (const path of paths) for (const hasAbs of bits) for (const dir of bits) {
  add('T', [hasAbs, enc(path), dir], opt(api.terminalFolder({ abs: hasAbs ? path : undefined, dir })));
}

let rng = Number(seed) >>> 0;
function rand(n) {
  rng = (Math.imul(rng, 1664525) + 1013904223) >>> 0;
  return (rng >>> 8) % n;
}
const ids = ['', 'default', 'reveal', 'code', 'vim', '편집기', '😀'];
async function editors(list, last) {
  state.now += 300001;
  state.editors = list;
  state.last = last;
  api.primeEditors();
  // Flush both the memo update and the loading flag's finally callback.
  await new Promise(resolve => setImmediate(resolve));
  const fields = editor => [enc(editor.id), enc(editor.name), +editor.line];
  const out = api.memoEditors();
  if (!out) throw new Error('editor memo was not primed');
  add('E', [last !== null, enc(last ?? ''), list.length, ...list.flatMap(fields)],
    out.map(editor => fields(editor).join(':')).join(' '));
}
for (const last of [null, ...ids, 'missing']) for (const n of [0, 1, 2, 20, 21, 128, 2000]) {
  await editors(Array.from({ length: n }, (_, i) => ({ id: ids[i % ids.length], name: '편집기 ' + i, line: !!(i % 2) })), last);
}
for (let i = 0; i < Number(randomCount); i++) {
  const list = Array.from({ length: rand(80) }, (_, j) => ({ id: ids[rand(ids.length)], name: 'name ' + j, line: !!rand(2) }));
  await editors(list, rand(4) ? ids[rand(ids.length)] : null);
}

const counts = Object.fromEntries(['K', 'L', 'R', 'M', 'T', 'E'].map(tag => [tag, cases.filter(c => c.tag === tag).length]));
if (!exe) {
  console.log(JSON.stringify({ total: cases.length, ...counts }));
} else {
  const proc = spawnSync(exe, [lane], {
    input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 64 * 1024 * 1024,
  });
  if (proc.error || proc.status !== 0) {
    console.error(proc.error ?? proc.stderr);
    process.exit(2);
  }
  const lines = proc.stdout.replace(/\r?\n$/, '').split(/\r?\n/);
  if (lines.length !== cases.length) {
    console.error('Incorrect answer count', lines.length, cases.length);
    process.exit(2);
  }
  let failed = 0;
  for (const [index, { input, want }] of cases.entries()) {
    if (lines[index] !== want) {
      if (failed === 0) console.log(JSON.stringify({ input: input.slice(0, 240), want: want.slice(0, 240), got: lines[index].slice(0, 240) }));
      failed++;
    }
  }
  console.log(cases.length - failed + '/' + cases.length + ' passed');
  process.exitCode = failed ? 1 : 0;
}
