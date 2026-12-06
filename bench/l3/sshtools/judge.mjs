import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import path, { join } from 'node:path';

const [lair, seed, randomCount] = process.argv.slice(2);
// Exact Lair source lines (5f14b25b src/desktop/remote-routes/ssh-keys.ts), asserted line by line against the copy.
const excerpts = [
 [
  28,
  [
   "export async function findSshTool(name: SshToolName, options: SshToolEnv = {}): Promise<SshToolLookup> {",
   "  const platform = options.platform ?? process.platform;",
   "  const env = options.env ?? process.env;",
   "  const candidates: string[] = [];",
   "  if (platform === 'win32') {",
   "    const root = env.SystemRoot ?? 'C:\\\\Windows';",
   "    candidates.push(join(root, 'System32', 'OpenSSH', `${name}.exe`));",
   "    const extensions = (env.PATHEXT ?? '.COM;.EXE;.BAT;.CMD').split(';').filter(Boolean);",
   "    for (const dir of (env.PATH ?? env.Path ?? '').split(delimiter).filter(Boolean)) {",
   "      for (const ext of extensions) candidates.push(join(dir, `${name}${ext.toLowerCase()}`));",
   "    }",
   "  } else {",
   "    candidates.push(join('/usr/bin', name));",
   "    for (const dir of (env.PATH ?? '').split(delimiter).filter(Boolean)) candidates.push(join(dir, name));",
   "  }",
   "  for (const path of candidates) {",
   "    if (await isFile(path, platform !== 'win32')) return { found: true, path };",
   "  }"
  ]
 ],
 [
  49,
  [
   "export function sshDirectory(dataDirectory: string): string { return join(dataDirectory, 'remote', 'ssh'); }",
   "export function appKeyPath(dataDirectory: string): string { return join(sshDirectory(dataDirectory), 'id_ed25519'); }",
   "export function appKnownHostsPath(dataDirectory: string): string { return join(sshDirectory(dataDirectory), 'known_hosts'); }"
  ]
 ],
 [
  85,
  [
   "    const comment = `lair-${options.deviceName.replace(/[^A-Za-z0-9._-]+/g, '_').slice(0, 48) || 'device'}`;",
   "    if (!(await run(keygen, ['-t', 'ed25519', '-N', '', '-C', comment, '-f', keyPath], 30_000))) return { ok: false, code: 'failed' };"
  ]
 ],
 [
  110,
  [
   "  const pattern = options.port === 22 ? options.host : `[${options.host}]:${options.port}`;",
   "  const path = appKnownHostsPath(options.dataDirectory);",
   "  try {",
   "    await ensureDirectory(options.dataDirectory);",
   "    let existing = '';",
   "    try { existing = await readFile(path, 'utf8'); } catch { /* \ucc98\uc74c\uc774\uba74 \ube44\uc5b4 \uc788\ub2e4 */ }",
   "    const kept = existing.split(/\\r?\\n/).filter(text => text.trim() && !text.trim().split(/\\s+/)[0]?.split(',').includes(pattern));",
   "    kept.push(line);",
   "    const temp = `${path}.tmp`;",
   "    await writeFile(temp, `${kept.join('\\n')}\\n`, { mode: 0o600 });"
  ]
 ]
];
const text = readFileSync(join(lair, 'src/desktop/remote-routes/ssh-keys.ts'), 'utf8');
const pinned = text.split(/\r?\n/);
for (const [start, lines] of excerpts) lines.forEach((line, i) => assert.equal(pinned[start + i - 1], line, 'ssh-keys.ts:' + (start + i)));

// The real module with its imports replaced by fakes; nothing is reimplemented here.
const js = stripTypeScriptTypes(text.replace(/^import .*$/gm, '')).replace(/^export /gm, '') +
  '\nreturn { findSshTool, sshDirectory, appKeyPath, appKnownHostsPath, ensureAppKey, addKnownHost };';

function load({ win, fs = {}, execFile = () => {} }) {
  const flavor = win ? path.win32 : path.posix;
  const none = async () => undefined;
  const process = { platform: win ? 'win32' : 'linux', env: {} };
  return new Function('execFile', 'chmod', 'access', 'mkdir', 'readFile', 'rename', 'stat', 'writeFile', 'constants',
    'delimiter', 'join', 'buildKnownHostsLine', 'isValidSshHost', 'isValidSshPort', 'parseSshPublicKey',
    'CAPABILITY_INSTALL_TIMEOUT_MS', 'process', js)(
    execFile, none, none, fs.mkdir ?? none, fs.readFile ?? none, fs.rename ?? none, fs.stat ?? none, fs.writeFile ?? none,
    { X_OK: 1 }, win ? ';' : ':', flavor.join, fs.buildLine ?? (() => 'L'), () => true, () => true, () => null, 1, process);
}

const isSep = (c, win) => c === '/' || (win && c === '\\');
const isUnc = first => isSep(first[0], true) && isSep(first[1], true) && first.length > 2 && !isSep(first[2], true);

const hex = t => Buffer.from(t).toString('hex') || '-';
const cases = [];
function add(label, args, expected) { cases.push({ label, input: [label, ...args].join(' '), expected: [expected] }); }
const showPath = (p, win) => win && p.startsWith('\\\\') ? '-' : hex(p);
const stats = { unc: 0 };

// ---- tool candidates: the real findSshTool with a stat that always fails records the candidate order.
async function candidates(name, win, env) {
  const seen = [];
  const mod = load({ win, fs: { stat: async p => { seen.push(p); throw new Error('no'); } } });
  const found = await mod.findSshTool(name, { platform: win ? 'win32' : 'linux', env });
  assert.deepEqual(found, { found: false, code: 'missing' });
  return seen;
}
const NAMES = ['ssh', 'ssh-keygen', 'ssh-keyscan'];
async function candCase(nameIndex, win, env, delim = win ? ';' : ':') {
  const name = typeof nameIndex === 'number' ? NAMES[nameIndex] : nameIndex.name;
  const seen = await candidates(name, win, env);
  const root = env.SystemRoot ?? 'C:\\Windows';
  const exts = env.PATHEXT ?? '.COM;.EXE;.BAT;.CMD';
  const pathEnv = win ? env.PATH ?? env.Path ?? '' : env.PATH ?? '';
  const flavor = win ? path.win32 : path.posix;
  for (const dir of pathEnv.split(delim).filter(Boolean)) if (win) checkUnc(dir);
  if (win) checkUnc(root);
  // The default delimiter of the fake module is the platform one; other delimiters are checked through the same loop.
  let observed = seen;
  if (delim !== (win ? ';' : ':')) {
    observed = [];
    const mod = new Function('execFile', 'chmod', 'access', 'mkdir', 'readFile', 'rename', 'stat', 'writeFile', 'constants',
      'delimiter', 'join', 'buildKnownHostsLine', 'isValidSshHost', 'isValidSshPort', 'parseSshPublicKey',
      'CAPABILITY_INSTALL_TIMEOUT_MS', 'process', js)(
      () => {}, async () => {}, async () => {}, async () => {}, async () => {}, async () => {}, async p => { observed.push(p); throw new Error('no'); },
      async () => {}, { X_OK: 1 }, delim, flavor.join, () => 'L', () => true, () => true, () => null, 1, { platform: 'x', env: {} });
    await mod.findSshTool(name, { platform: win ? 'win32' : 'linux', env });
  }
  const shown = observed.map(p => { if (win && p.startsWith('\\\\')) stats.unc++; return showPath(p, win); }).join(',');
  add('cand', [hex(name), +win, hex(root), hex(exts), hex(pathEnv), delim.charCodeAt(0)], shown);
}
function checkUnc(first) {
  assert.equal(isUnc(first), path.win32.join(first, 'ssh').startsWith('\\\\'), 'UNC predicate for ' + JSON.stringify(first));
}

// ---- app paths
function appCase(which, win, dir) {
  const mod = load({ win });
  const real = which === 0 ? mod.sshDirectory(dir) : which === 1 ? mod.appKeyPath(dir) : mod.appKnownHostsPath(dir);
  if (win && dir) checkUnc(dir);
  add('app', [which, +win, hex(dir)], showPath(real, win));
}

// ---- key comment: the -C argument ssh-keygen is run with.
async function keyCase(device) {
  let comment;
  const mod = load({
    win: false,
    fs: { stat: async () => { throw new Error('no'); } },
    execFile: (_file, args, _opts, done) => { comment = args[args.indexOf('-C') + 1]; done(null); },
  });
  const result = await mod.ensureAppKey({ dataDirectory: '/d', deviceName: device, sshKeygenPath: '/k/ssh-keygen' });
  assert.deepEqual(result, { ok: true, created: true, keyPath: '/d/remote/ssh/id_ed25519' });
  add('key', [hex(device)], hex(comment));
}

// ---- known_hosts pattern: which of two probe lines the real addKnownHost drops.
async function runKnown(host, port, existing, line = 'L') {
  let written = null;
  const mod = load({
    win: false,
    fs: {
      readFile: async () => existing,
      writeFile: async (_p, content) => { written = content; },
      buildLine: () => line,
    },
  });
  const result = await mod.addKnownHost({ dataDirectory: '/d', host, port, hostKey: 'k' });
  assert.deepEqual(result, { ok: true });
  return written;
}
async function patternCase(host, port) {
  const plain = `${host} k`;
  const bracket = `[${host}]:${port} k`;
  const out = await runKnown(host, port, `${plain}\n${bracket}\n`, 'L');
  const expected = out === `${bracket}\nL\n` ? host : out === `${plain}\nL\n` ? `[${host}]:${port}` : null;
  assert.ok(expected !== null, 'probe ' + JSON.stringify(out));
  add('pat', [hex(host), port], hex(expected));
}
async function knownCase(existing, pattern, line = 'L') {
  const out = await runKnown(pattern, 22, existing, line);
  add('kh', [hex(existing), hex(pattern), hex(line)], hex(out));
}

// ---- fixed cases
const WIN_PATH = 'C:\\Windows\\System32;C:\\Tools;;D:\\bin\\';
await candCase(0, false, { PATH: '/usr/local/bin:/usr/bin::/opt/x/:/a/../b:.:..:rel' });
await candCase(1, false, { PATH: '' });
await candCase(2, false, {});
await candCase(0, false, { PATH: ':::' });
await candCase(0, false, { PATH: '//a//b///c/' });
await candCase(0, true, { SystemRoot: 'C:\\Windows', PATHEXT: '.COM;.EXE;.BAT;.CMD', PATH: WIN_PATH });
await candCase(1, true, {});
await candCase(2, true, { Path: 'C:\\X;C:\\Y' });
await candCase(0, true, { PATH: 'C:\\X', Path: 'C:\\Y' });
await candCase(0, true, { PATH: '', Path: 'C:\\Y' });
await candCase(0, true, { SystemRoot: '', PATH: 'a' });
await candCase(0, true, { SystemRoot: '\\\\server\\share\\win', PATH: 'C:\\x' });
await candCase(0, true, { SystemRoot: '\\\\\\x', PATH: '\\\\srv\\sh;\\\\;\\\\\\;\\\\\\\\x;//srv/sh;/\\srv\\sh;\\a' });
await candCase({ name: '\\' }, true, { SystemRoot: '\\', PATHEXT: '.exe;.cmd', PATH: '\\;/;\\\\' });
await candCase({ name: '\\' }, true, { SystemRoot: '\\', PATHEXT: '/;\\;//', PATH: '\\;/;//;\\\\' });
await candCase({ name: '/' }, true, { SystemRoot: '/', PATH: '\\;/;//;a' });
await candCase({ name: '/' }, false, { PATH: '/;//;a' });
await candCase({ name: '.' }, true, { SystemRoot: '..', PATH: '.;..;C:' });
await candCase(0, true, { PATHEXT: '', PATH: 'C:\\x' });
await candCase(0, true, { PATHEXT: ';;;', PATH: 'C:\\x' });
await candCase(0, true, { PATHEXT: '.exe;;.Cmd;.PS1;.\u00e9X;.\ud55c', PATH: 'C:\\x;D:' });
await candCase(0, true, { PATHEXT: '.EXE', PATH: 'a:b;x\\y:;x\\y:\\z;c:foo;..\\c:;a\\b' });
await candCase(1, true, { PATH: 'C:;C:.;C:..;C:\\..;\\..;..;.;\\;/' });
await candCase(0, true, { PATH: 'C:\\a;b', PATHEXT: '.EXE;.CMD' }, ':');
await candCase(0, false, { PATH: '/a;b:/c' }, ';');
for (const w of [false, true]) {
  for (const d of ['/data', 'C:\\data', '', 'rel/dir', '\\\\srv\\share\\d', '\\\\srv', '\\\\', '\\\\\\x', '/', '\\', 'C:', 'C:foo', 'C:\\', 'a:b', 'a\\b:', '..', '../x',
    '/a/../..', 'C:\\a\\..\\..', '.\\x', 'x/./y/../z', '\u00e9/\ud55c', ' ', '.', '...', 'a..', '..a', '//x//y//', 'a:\\b', 'x\\y:z']) {
    for (const which of [0, 1, 2]) appCase(which, w, d);
  }
}
for (const d of ['', 'a', 'lair', 'dev ice', 'Mac\u00e9\ud55c', 'x'.repeat(48), 'x'.repeat(49), 'x'.repeat(60), `${'a'.repeat(47)}!`, `${'a'.repeat(47)}!!!`,
  `${'a'.repeat(46)}\ud83d\udc08z`, `${'a'.repeat(48)}!`, '!!!', '   ', '.-_', 'a b', 'a  b', 'a\tb', 'a\nb', '\ud83d\udc08', '\ud83d\udc08\ud83d\udc08', 'a\u00e9b', '\u00e9a',
  'a/b\\c:d', '..', '-', '_', '0'.repeat(48) + '$', '$'.repeat(100)]) await keyCase(d);
for (const [h, p] of [['example.com', 22], ['example.com', 2222], ['example.com', 0], ['example.com', 65535], ['10.0.0.1', 22], ['::1', 22], ['::1', 2222], ['h', 1], ['\ud55c.kr', 22],
  ['h', -5], ['h', 100000]]) await patternCase(h, p);

const PAT = 'example.com';
const SP = ['\n', '\r\n', '\r\r\n', '\n\n', '\r\n\r\n'];
await knownCase('', PAT);
await knownCase('\n', PAT);
await knownCase('\r', PAT);
await knownCase('\r\n', PAT);
await knownCase(`${PAT} k`, PAT);
await knownCase(`${PAT} k\n`, PAT);
await knownCase(`${PAT} k\r\n`, PAT);
await knownCase(`other k\n${PAT} k\nthird k`, PAT);
await knownCase(`other k\r\n${PAT} k\r\nthird k\r\n`, PAT);
await knownCase(`a,${PAT},b k\n,${PAT} k\n${PAT}, k\nx${PAT} k\n${PAT}x k\n`, PAT);
await knownCase(`${PAT},${PAT} k\n  \t${PAT} k\n\u00a0${PAT} k\n\ufeff${PAT}\u3000k\n${PAT}\u2028k\n`, PAT);
await knownCase(`\u2028\u2029\u202f\u205f\u1680\u2000\u200a\u200b\u0085\u180e\n\u200b${PAT} k\n\u0085${PAT} k\n`, PAT);
await knownCase(`${PAT}\u200bk\n\u180e${PAT} k\n${PAT}\u0085 k\n`, PAT);
await knownCase('# comment\n|1|abc|def ssh-ed25519 AAAA\n\n   \n\t\n', PAT);
await knownCase(`${PAT}\n[${PAT}]:2222 k\n`, PAT);
await knownCase(`[${PAT}]:2222 k\n[${PAT}]:2222,${PAT} k\n`, `[${PAT}]:2222`);
await knownCase('a\rb c\n\rx y\n\r\r\n', PAT);
await knownCase('x'.repeat(5000) + ' k\n' + `${PAT} k`, PAT);
await knownCase(`${PAT} k\n`.repeat(50) + 'z k\n', PAT);
await knownCase('a b\n', '');
await knownCase('a, b\n,a b\nc k\n', '');
await knownCase('a,b k\nab k\n', 'a,b');
await knownCase(`${PAT} \u00e9\u00a0k\n\u00e9 k\n`, '\u00e9');
await knownCase('\u00c2\u00a0x y\n\u00e2\u0080 y\n', 'x');
await knownCase(`${PAT} k`, PAT, 'ssh-ed25519 AAAA 한');
await knownCase(`other k\r`, PAT);
await knownCase(`${PAT} k\r`, PAT);
await knownCase(`other k\nlast k\r`, PAT);
await knownCase(`\u2029${PAT} k\n${PAT}\u2029k\n\u2029\n`, PAT);

// ---- random cases
let state = Number(seed) >>> 0;
const roll = n => { state = (Math.imul(state, 1664525) + 1013904223) >>> 0; return Math.floor(state * n / 2 ** 32); };
const pick = values => values[roll(values.length)];
const SEGS = ['a', 'b', 'x', '..', '.', '', 'ssh', 'C:', 'c:', 'x:y', 'z:', '\u00e9', '\ud55c', '\ud83d\udc08', 'dir name', ' ', 'a.b', '...', '..a', 'a..', 'Program Files', 'srv', 'share'];
const WSEP = ['\\', '/', '\\\\', '//', '\\/', '/\\'];
const PSEP = ['/', '//', '///'];
function randPath(win) {
  const seps = win ? WSEP : PSEP;
  let out = '';
  const lead = roll(win ? 9 : 4);
  if (win) {
    if (lead === 0) out = pick(['C:', 'c:', 'Z:']) + pick(['', '\\', '/']);
    else if (lead === 1) out = pick(seps) + pick(seps) + pick(['srv', 'x', '', '.', '?']);
    else if (lead === 2) out = pick(['\\', '/', '\\\\\\', '///']);
    else if (lead === 3) out = pick(['a:', 'x:y', '..']);
  } else if (lead === 0) out = pick(seps);
  const n = roll(6);
  for (let i = 0; i < n; i++) out += pick(SEGS) + (i + 1 < n || roll(3) === 0 ? pick(seps) : '');
  return out;
}
function randExts() {
  return Array.from({ length: roll(5) }, () => pick(['.EXE', '.exe', '.Cmd', '.COM', '.BAT', '', '.PS1', '.\u00e9x', '.\ud55c', '.Z', 'EXE', '.a.B', '.ABCDEFG'])).join(roll(8) === 0 ? ';;' : ';');
}
const wordsFor = ['ssh', 'ssh-keygen', 'ssh-keyscan'];
const piece = () => pick(['a', 'Z', '9', '.', '_', '-', ' ', '!', '\u00e9', '\ud83d\udc08', '\ud55c', 'abcdefghijklmnop', '/', ':', '\t']);
for (let i = 0; i < Number(randomCount); i++) {
  const win = roll(2) === 0;
  const dirs = Array.from({ length: roll(5) }, () => randPath(win));
  const env = {};
  if (roll(4)) env[pick(['PATH', 'PATH', 'Path'])] = dirs.join(win ? ';' : ':');
  if (win && roll(3)) env.SystemRoot = randPath(true);
  if (win && roll(2)) env.PATHEXT = randExts();
  await candCase(roll(3), win, env);
  appCase(roll(3), roll(2) === 0, randPath(roll(2) === 0));
  await keyCase(Array.from({ length: roll(70) }, piece).join(''));
  await patternCase(pick(['example.com', 'h', '10.0.0.1', '::1', '\ud55c', 'a.b.c']), pick([22, 22, 1 + roll(65535), roll(5), -roll(3)]));
  const pat = pick([PAT, PAT, 'h', '[h]:2222', 'a,b', '']);
  const blanks = ['', '', ' ', '\t', '\u00a0', '\u3000', '\ufeff'];
  const lineFor = () => {
    const ws = pick(blanks);
    return pick([
      `${ws}${pat} ssh-ed25519 AAAA`, `other${roll(3)} key`, `a,${pat},b key`, `${pat}, key`, `,${pat} key`, `x${pat} key`, `${pat}x key`,
      `${ws}${pat}${pick(['\u00a0', '\u2028', '\u3000', '\t', '\ufeff', '\u200b'])}key`, '# comment', '', '   ', '\t', pat, `|1|abc|def key`,
      `${pat},${pat} key`, `${ws}${ws}`, `${pick(blanks)}k ${pat}`,
    ]);
  };
  let file = '';
  for (let k = roll(6); k > 0; k--) file += lineFor() + pick(SP);
  if (roll(2)) file += lineFor();
  await knownCase(file, pat);
}
assert.ok(stats.unc > 0, 'UNC slots occurred');
process.stdout.write(JSON.stringify(cases));
