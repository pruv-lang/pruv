import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { spawnSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { posix, win32 } from 'node:path';

const [lair, seed, count, runner, lane] = process.argv.slice(2);

// The real src/desktop/editors.ts lines 1-174 at 33d3e35c run here with fake host pieces (existsSync, spawn, dialog,
// shell, electron app, i18n t). The pin keeps the judge on exactly that text.
const SOURCE_SHA = '67d9dd2d60c89a61b7e4c8beee4f291689b19100261c92596ae668bc06399bc2';
const sourceLines = readFileSync(posix.join(lair, 'src/desktop/editors.ts'), 'utf8').split('\n');
const head = sourceLines.slice(0, 174);
assert.equal(createHash('sha256').update(head.join('\n') + '\n').digest('hex'), SOURCE_SHA, 'editors.ts lines 1-174 changed');
assert.ok(head[24].includes("id: `jetbrains-${name.toLowerCase().replace(/\\s+/g, '-')}`"), 'jetbrains id line moved');
assert.ok(head[173] === '}' && head[153].startsWith('export async function openInEditor'), 'openInEditor moved');
const code = head.join('\n').replace(/^import .*$/gm, '').replace(/^export /gm, '');
const strip = text => stripTypeScriptTypes(text, { mode: 'strip' });

const ctx = { events: [], existing: new Set(), picked: null };
const proc = { platform: 'darwin', env: {} };
const dyn = () => (proc.platform === 'win32' ? win32 : posix);
const child = (onSpawn) => {
  const handlers = {};
  const c = { once(name, fn) { handlers[name] = fn; if (name === 'spawn' && onSpawn === 'spawn') fn(); if (name === 'close' && onSpawn === 'close') fn(0); return c; }, unref() {} };
  return c;
};
const fakes = {
  process: proc,
  execFile: (file, args, cb) => { ctx.events.push({ k: 'spawn', file, args }); cb(null); },
  spawn: (file, args, opts) => { ctx.events.push({ k: 'spawn', file, args }); return child(opts && opts.detached ? 'spawn' : 'close'); },
  existsSync: path => ctx.existing.has(path),
  homedir: () => (proc.platform === 'win32' ? 'C:\\Users\\u' : '/Users/u'),
  delimiter: ':',
  join: (...parts) => dyn().join(...parts),
  pathToFileURL: path => ({ href: 'file://' + path }),
  app: { getApplicationInfoForProtocol: async () => { ctx.events.push({ k: 'proto' }); return { path: '/Applications/Browser.app' }; } },
  BrowserWindow: { getFocusedWindow: () => null },
  dialog: { showOpenDialog: async () => { ctx.events.push({ k: 'dialog' }); return { canceled: true, filePaths: [] }; } },
  shell: {
    showItemInFolder: () => ctx.events.push({ k: 'reveal' }),
    openPath: async () => { ctx.events.push({ k: 'openPath' }); return ''; },
    openExternal: async () => { ctx.events.push({ k: 'external' }); },
  },
  BROWSER_EDITOR_ID: 'browser',
  CHOOSE_EDITOR_ID: 'choose',
  HTML_FILE_PATTERN: /\.html?$/i,
  t: key => key,
};
const names = Object.keys(fakes);
const L = new Function(...names, strip(code) + '\nreturn { openInEditor, listEditors, installed, MAC_EDITORS };')(...names.map(n => fakes[n]));

const cases = [];
function add(label, input, expected, decode = x => x) { cases.push({ label, input, expected, decode }); }
const hex = text => text === '' ? '-' : Buffer.from(text).toString('hex');
const row = (...values) => values.join('\t');
const flag = x => x ? 1 : 0;
const csv = list => list.length ? list.join(',') : '-';
const STYLE = { goto: 0, colon: 1, jetbrains: 2 };

let state = Number(seed) >>> 0 || 1;
const next = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state; };
const pick = list => list[next() % list.length];

function setup(platform, existing, env = {}) {
  proc.platform = platform;
  proc.env = env;
  ctx.existing = new Set(existing);
  ctx.events = [];
}

// KD-1: a line above 2^53 prints in exponent form in TS and is not in the Rust range, so it is not passed here.
async function observe(id, line, abs) {
  ctx.events = [];
  let error = null;
  try { await L.openInEditor(abs, id, line); } catch (e) { error = e.message; }
  const ev = ctx.events;
  if (error === 'desktop.editor.notFound') return { route: 5, args: [] };
  if (error === 'desktop.editor.browserHtmlOnly') return { route: 3, args: [] };
  assert.equal(error, null, `${id}: ${error}`);
  if (ev.length === 0) return { route: 0, args: [] };
  const first = ev[0];
  if (first.k === 'reveal') return { route: 1, args: [] };
  if (first.k === 'dialog') return { route: 2, args: [] };
  if (first.k === 'proto' || first.k === 'external') return { route: 3, args: [] };
  if (first.k === 'openPath') return { route: 4, args: [] };
  assert.equal(first.k, 'spawn');
  if (first.file === 'rundll32.exe') return { route: 2, args: [] };
  if (first.file === '/usr/bin/open') {
    assert.ok(first.args[0] === '-na' || first.args[0] === '-a');
    return { route: first.args[0] === '-na' ? 6 : 7, args: first.args };
  }
  if (first.args[0] === '-g') return { route: 8, args: first.args, file: first.file };
  return { route: first.args[0] === abs ? 10 : 9, args: first.args, file: first.file };
}

let observed = 0;
async function openCase(label, id, line, abs) {
  const route = await observe(id, line, abs);
  const rec = L.installed().find(item => item.id === id);
  const lineGiven = Boolean(line) && Number.isInteger(line);
  const input = row('O', hex(id), flag(rec), flag(rec?.exe), flag(rec?.app), STYLE[rec?.style] ?? 0,
    flag(lineGiven), lineGiven ? line : 0, hex(rec?.app ?? 'x'), hex(abs));
  observed++;
  add(label, input, `${route.route};${route.args.length ? route.args.map(hex).join(',') : '-'}`);
}

const lines = [undefined, 0, 1, 2, 42, 999999, 2 ** 31, 2 ** 53, -1, -3, 1.5, 0.5, NaN, Infinity];
const abses = ['/home/u/a.ts', '/home/u/my proj/a b.ts', '/h/한글/é.ts', '/h/c:1.ts', 'C:\\Users\\u\\a.ts', '/h/a.html', '/h/page.HTM', '/h/a:5', '/h/x.txt'];
const ids = ['reveal', 'choose', 'browser', 'default', 'Reveal', '', 'reveal ', 'vscode', 'cursor', 'windsurf', 'zed', 'sublime', 'jetbrains-webstorm', 'jetbrains-intellij-idea-ce', 'nope'];
const roots = ['/Applications', '/Users/u/Applications', '/Users/u/Applications/JetBrains Toolbox'];

// macOS: every editor with the app present or absent, the cli present or absent, every line shape.
for (const entry of L.MAC_EDITORS) {
  for (const root of roots) {
    for (const cli of entry.cli ? [false, true] : [false]) {
      const appPath = `${root}/${entry.apps[0]}`;
      setup('darwin', [appPath, ...(cli ? [`${appPath}/${entry.cli}`] : [])]);
      for (const line of [undefined, 1, 42, 0, -2, 1.5]) await openCase(`mac ${entry.id} ${root} cli=${cli} line=${line}`, entry.id, line, '/home/u/my proj/a b.ts');
    }
  }
  setup('darwin', []);
  await openCase(`mac ${entry.id} absent`, entry.id, 3, '/home/u/a.ts');
}
// the id ladder and the special ids on every platform
for (const platform of ['darwin', 'win32', 'linux']) {
  for (const withEditor of [false, true]) {
    if (platform === 'darwin') setup(platform, withEditor ? ['/Applications/Visual Studio Code.app', '/Applications/Visual Studio Code.app/Contents/Resources/app/bin/code'] : []);
    else if (platform === 'win32') setup(platform, withEditor ? ['Programs\\Microsoft VS Code\\Code.exe'] : [], { LOCALAPPDATA: '' });
    else { proc.platform = platform; proc.env = { PATH: '/bin:/usr/bin' }; ctx.existing = new Set(withEditor ? ['/usr/bin/code'] : []); }
    for (const id of ids) for (const abs of abses) await openCase(`ladder ${platform} ${withEditor} ${id} ${abs}`, id, pick(lines), abs);
  }
}
// windows and linux editors: first existing path pick and the style x line routes
const winLocal = 'C:\\Users\\u\\AppData\\Local';
for (const [id, bits] of [['vscode', 2], ['cursor', 1], ['windsurf', 1], ['zed', 1], ['sublime', 1]]) {
  for (let mask = 0; mask < (1 << bits); mask++) {
    for (const program of [undefined, 'D:\\Programs']) {
      const programDir = program ?? 'C:\\Program Files';
      const paths = {
        vscode: [`${winLocal}\\Programs\\Microsoft VS Code\\Code.exe`, `${programDir}\\Microsoft VS Code\\Code.exe`],
        cursor: [`${winLocal}\\Programs\\cursor\\Cursor.exe`], windsurf: [`${winLocal}\\Programs\\Windsurf\\Windsurf.exe`],
        zed: [`${winLocal}\\Programs\\Zed\\Zed.exe`], sublime: [`${programDir}\\Sublime Text\\subl.exe`],
      }[id];
      setup('win32', paths.filter((_, k) => mask & (1 << k)), { LOCALAPPDATA: winLocal, ...(program ? { ProgramFiles: program } : {}) });
      for (const line of [undefined, 7, 0]) await openCase(`win ${id} mask=${mask} ${program} line=${line}`, id, line, 'C:\\Users\\u\\my proj\\a.ts');
      // first_existing fixture: the index of the path that was spawned
      const seen = await observe(id, undefined, 'C:\\x.ts');
      const flags = paths.map(p => flag(ctx.existing.has(p)));
      assert.equal(seen.route === 5, mask === 0);
      add(`win first ${id} ${mask}`, row('F', csv(flags)), seen.route === 5 ? -1 : paths.findIndex(p => p === seen.file), Number);
    }
  }
}
// linux: the first existing PATH folder wins; empty folders are dropped before the walk.
for (let n = 0; n < 160; n++) {
  const folders = Array.from({ length: next() % 6 }, () => pick(['/usr/bin', '/bin', '', '/opt/x', '/usr/local/bin', '/usr/bin']));
  const list = folders.filter(Boolean);
  const exist = list.map(f => `${f}/code`).filter(() => next() % 3 === 0);
  proc.platform = 'linux'; proc.env = { PATH: folders.join(':') }; ctx.existing = new Set(exist);
  const seen = await observe('vscode', undefined, '/h/x.ts');
  const flags = list.map(f => flag(ctx.existing.has(`${f}/code`)));
  const expected = seen.route === 5 ? -1 : list.findIndex(f => `${f}/code` === seen.file);
  assert.equal(seen.route === 5, !flags.includes(1));
  add(`linux first ${n}`, row('F', csv(flags)), expected, Number);
  if (n < 40) for (const line of [undefined, 9]) await openCase(`linux vscode ${n} line=${line}`, 'vscode', line, '/h/my x.ts');
}
// the mac line flag: real macEditors().line for each style with the cli present or absent
for (const entry of L.MAC_EDITORS) {
  for (const cli of entry.cli ? [false, true] : [false]) {
    const appPath = `/Applications/${entry.apps[0]}`;
    setup('darwin', [appPath, ...(cli ? [`${appPath}/${entry.cli}`] : [])]);
    const rec = L.listEditors().find(item => item.id === entry.id);
    add(`line flag ${entry.id} cli=${cli}`, row('M', STYLE[entry.style], flag(cli)), flag(rec.line), Number);
  }
}
// not reachable by the real table (a jetbrains entry has no cli): the formula `jetbrains || cli exists`
add('line flag jetbrains cli (formula)', row('M', 2, 1), 1, Number);
add('line flag colon no cli (formula)', row('M', 1, 0), 0, Number);

// JetBrains id: the 14 real names, then ASCII-only lowercase / whitespace folding. KD-2: TS also folds non-ASCII case and
// Unicode `\s` (NBSP, U+2003, U+3000); the spec is ASCII only and the TS result must differ for the marked fixtures.
const tsId = name => `jetbrains-${name.toLowerCase().replace(/\s+/g, '-')}`;
const specId = name => 'jetbrains-' + name.replace(/[A-Z]/g, c => c.toLowerCase()).replace(/[\t\n\v\f\r ]+/g, '-');
const idText = id => field => Buffer.from(field === '-' ? '' : field, 'hex').toString();
for (const entry of L.MAC_EDITORS.filter(item => item.style === 'jetbrains')) {
  assert.equal(specId(entry.name), entry.id);
  add('jetbrains real ' + entry.name, row('J', hex(entry.name)), entry.id, idText());
}
function nameCase(label, name, differs = false) {
  assert.ok(name.isWellFormed(), label);
  if (differs) assert.notEqual(tsId(name), specId(name), label);
  else assert.equal(tsId(name), specId(name), label);
  add(label, row('J', hex(name)), specId(name), idText());
}
for (const name of ['', ' ', '  ', 'a', 'A', 'Z', 'z', '@[`{', 'IntelliJ IDEA', ' lead', 'trail ', '\ttab\n\nnl\r\vA\f', 'a\u000b\u000cb', 'x-y  z', 'é', '中 文', '😀 Smile', 'ABC DEF  GHI', '  \t ', 'UPPER_lower 123',
  '\u001cx', '\u001fx', 'x\u0085y', 'a/b']) nameCase('name ' + JSON.stringify(name), name);
for (const name of ['a\u00a0b', 'a\u2003b', 'A\u3000B', 'É', 'a\u2028b', 'a\ufeffb', 'İ', 'Ⅷ x', 'ǅ']) nameCase('kd name ' + JSON.stringify(name), name, true);
const pool = ['a', 'b', 'Z', 'Q', 'x', ' ', ' ', '\t', '\n', '\r', '\v', '\f', '1', '9', '-', '.', '_', 'é', '中', '😀', '한', 'ß', '\u0301'];
for (let i = 0; i < Number(count) * 3; i++) {
  let name = '';
  for (let k = next() % 14; k > 0; k--) name += pick(pool);
  // ß and the combining accent keep TS equal; only NBSP-like chars and non-ASCII capitals differ, none are in this pool
  nameCase('random name/' + i, name);
}
{
  let big = '';
  while (big.length < 70000) big += pick(['Ab ', ' ', 'cD', '\t\t', 'é', 'X-Y ']);
  nameCase('long name', big);
}

// open route random mix
const macEntries = L.MAC_EDITORS;
for (let i = 0; i < Number(count) * 5; i++) {
  const entry = pick(macEntries);
  const root = pick(roots);
  const appPath = `${root}/${entry.apps[0]}`;
  setup('darwin', [...(next() % 5 ? [appPath] : []), ...(entry.cli && next() % 2 ? [`${appPath}/${entry.cli}`] : [])]);
  const id = next() % 7 ? entry.id : pick(ids);
  await openCase('random open/' + i, id, pick(lines), pick(abses));
}

if (!runner) {
  console.log(cases.length + ' fixtures generated from pinned Lair source');
} else {
  assert.ok(lane === 'hand' || lane === 'pruv');
  const run = spawnSync(runner, ['cases'], { input: cases.map(c => c.input).join('\n') + '\n', encoding: 'utf8', maxBuffer: 512 * 1024 * 1024 });
  if (run.error) throw run.error;
  if (run.status !== 0) throw Error(run.stderr || 'runner failed');
  const out = run.stdout.trimEnd().split('\n');
  assert.equal(out.length, cases.length);
  let differences = 0;
  for (const [i, fixture] of cases.entries()) {
    const fields = out[i].split('|');
    assert.equal(fields.length, 2);
    try {
      assert.deepStrictEqual(fixture.decode(fields[lane === 'hand' ? 0 : 1]), fixture.expected);
    } catch (e) {
      if (differences++ < 12) console.error(i, fixture.label, fields.map(f => f.slice(0, 80)), e.message.slice(0, 350));
    }
  }
  console.log(lane + ': ' + cases.length + ' fixtures, ' + differences + ' unexplained differences');
  process.exitCode = differences ? 1 : 0;
}
