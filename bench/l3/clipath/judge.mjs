import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {posix} from 'node:path';
import {join} from 'node:path';

// Judge for bench/l3/clipath. The unix pieces are Lair lines of src/desktop/cli-install.ts (d0be5789), asserted by SHA-256
// over each line range and executed against fakes for fs, process and the callees the host passes. The Windows part is the
// PowerShell PATH_SCRIPT text (lines 124-186, asserted by hash): `psEdit` below is a line-by-line JS translation of it.
const [source, wirePath, seed, randomCount] = process.argv.slice(2);
const f = 'src/desktop/cli-install.ts';
const sourceLines = readFileSync(join(source, f), 'utf8').split('\n');
function excerpt(start, end, hash) {
  const text = sourceLines.slice(start - 1, end).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), hash, f + ':' + start + '-' + end);
  return text;
}

const code = [
  excerpt(60, 66, '007adc972d1225418207686e00c72959174b2318805019d93af4e5917ee3fb1c'),
  excerpt(69, 77, 'bfc581a644386236a90dfc9c6a4ec383bb1a063631b97f332384c21ee47948df'),
  excerpt(79, 82, 'a02bde1477fc875be4b8e994d91d6c2898d09ee26ba456fa06e0dff211d53d1a'),
  excerpt(84, 91, 'a9a6f3fa4d5a91cabe2693da9ecec267d3460b23a70f83411c095882c6848a52'),
  excerpt(93, 105, '0d6c34f6d799dccb4d5dfa3db80353fda9a5f0054d5bed0dc56628cde6cb4fad'),
  excerpt(107, 114, 'f627f98033d7c883e99ed88d013d315da54ce95329297b976567f22449d75a84'),
].join('\n');
excerpt(124, 186, '4f59e6af3834d5b1eb1a454c3881aab6eb2eda6e39fc91c7722fd236dafd8cb4');
const make = new Function('env', 'const {lstat, readlink, realpath, resolve, dirname, shellFile, localLink, delimiter, process, DEB_LINK, stat, mkdir, symlink, unlink, ov} = env;\n' +
  stripTypeScriptTypes(code) + '\n' +
  'if (ov.points) pointsAtShell = ov.points;\n' +
  'if (ov.link) linkKind = ov.link;\n' +
  'if (ov.onPath) localBinOnPath = ov.onPath;\n' +
  'if (ov.status) unixStatus = ov.status;\n' +
  'return {pointsAtShell, linkKind, localBinOnPath, unixStatus, unixInstall, unixUninstall};');
const none = async () => { throw new Error('unexpected call'); };
function oracle(env) {
  return make({lstat: none, readlink: none, realpath: none, resolve: posix.resolve, dirname: posix.dirname,
    shellFile: () => '/shell/lair', localLink: () => '/home/u/.local/bin/lair', delimiter: ':',
    process: {platform: 'linux', env: {}}, DEB_LINK: '/usr/bin/lair', stat: none, mkdir: none, symlink: none, unlink: none,
    ov: {}, ...env});
}

const rows = [];
const counts = {link_kind: 0, resolve_posix: 0, points_at: 0, on_path: 0, unix_status: 0, install_decide: 0,
  uninstall_decide: 0, path_edit_code: 0, path_edit_text: 0};
let kd = 0;
const hex = s => 'x' + Buffer.from(s).toString('hex');
function row(group, tag, ...fields) {
  counts[group]++;
  rows.push([tag, ...fields].join(' '));
}
const b = v => +v;
const pending = [];

// ---- link_kind: lines 69-77 with lstat / pointsAtShell fakes
const kindCodes = {ours: 0, missing: 1, other: 2};
function linkCase(missing, symlink, ours) {
  const lstat = async () => {
    if (missing) { const e = new Error('x'); e.code = 'ENOENT'; throw e; }
    return {isSymbolicLink: () => symlink};
  };
  const o = oracle({lstat, ov: {points: async () => ours}});
  pending.push(o.linkKind('/l').then(r => ['link_kind', 'L', b(missing), b(symlink), b(ours), kindCodes[r]]));
}

// ---- resolve_posix: Node's posix.resolve (the host resolve) judged directly
function resolveCase(base, target) {
  row('resolve_posix', 'R', hex(base), hex(target), hex(posix.resolve(base, target)));
}

// ---- points_at: lines 60-66 with readlink / realpath fakes
function pointsCase(base, link, shell, realTarget, realShell, ok) {
  let calls = 0;
  const realpath = async () => {
    calls++;
    if (!ok) throw new Error('ENOENT');
    return calls === 1 ? realTarget : realShell;
  };
  const o = oracle({readlink: async () => link, realpath, dirname: () => base, shellFile: () => shell});
  pending.push(o.pointsAtShell('/x/lair').then(r => ['points_at', 'H', hex(base), hex(link), hex(shell), hex(realTarget),
    hex(realShell), b(ok), b(r)]));
}

// ---- on_path: line 81 with the process env and a cwd-based resolve
function pathCase(pathEnv, wanted, cwd) {
  const o = oracle({process: {platform: 'linux', env: {PATH: pathEnv}}, dirname: () => wanted, resolve: p => posix.resolve(cwd, p)});
  row('on_path', 'O', hex(pathEnv), hex(wanted), hex(cwd), b(o.localBinOnPath()));
}

// ---- unix_status: lines 84-91; state names map to codes state * 2 + onPath
const stateNames = ['installed', 'package', 'other', 'missing'];
function statusCase(kind, linux, deb, on) {
  const names = ['ours', 'missing', 'other'];
  const o = oracle({process: {platform: linux ? 'linux' : 'darwin', env: {}},
    ov: {link: async l => names[l === '/usr/bin/lair' ? deb : kind], onPath: () => on}});
  pending.push(o.unixStatus().then(r => {
    const state = stateNames.indexOf(r.state);
    assert.notEqual(state, -1, r.state);
    if (r.state === 'other') assert.equal(r.reason, 'other-owner');
    const onPath = r.state === 'other' ? false : r.onPath;
    return ['unix_status', 'S', kind, b(linux), deb, b(on), state * 2 + b(onPath)];
  }));
}

// ---- install / uninstall: lines 93-105 and 107-114
function installCase(state, failed, eexist) {
  const steps = [];
  const fail = async () => { const e = new Error('x'); e.code = eexist ? 'EEXIST' : 'EACCES'; throw e; };
  let statusCalls = 0;
  const o = oracle({
    stat: async () => { if (failed) await fail(); }, mkdir: async () => {}, symlink: async () => {},
    ov: {status: async () => (statusCalls++ === 0 ? {state: stateNames[state]} : {state: 'AFTER'})},
  });
  pending.push(o.unixInstall().then(r => {
    const out = r.state === 'AFTER' ? (r.reason === 'failed' ? 2 : 1) : (assert.equal(statusCalls, 1), 0);
    return ['install_decide', 'N', state, b(failed), b(eexist), out];
  }));
}
function uninstallCase(state, failed) {
  let statusCalls = 0;
  const o = oracle({unlink: async () => { if (failed) throw new Error('x'); },
    ov: {status: async () => (statusCalls++ === 0 ? {state: stateNames[state]} : {state: 'AFTER'})}});
  pending.push(o.unixUninstall().then(r => {
    const out = r.state === 'AFTER' ? (r.reason === 'failed' ? 2 : 1) : (assert.equal(statusCalls, 1), 0);
    return ['uninstall_decide', 'U', state, b(failed), out];
  }));
}

// ---- path edit: the PATH_SCRIPT text (lines 124-186) as JS. Norm uses the ASCII rule (KD-3); netNorm is the .NET rule.
const ws = ch => ch === ' ' || (ch >= '\t' && ch <= '\r');
const netWs = ch => ws(ch) || '\u0085\u00a0\u1680\u2028\u2029\u202f\u205f\u3000'.includes(ch) || (ch >= '\u2000' && ch <= '\u200a');
function trimBoth(s, hit) { let a = 0, e = s.length; while (a < e && hit(s[a])) a++; while (e > a && hit(s[e - 1])) e--; return s.slice(a, e); }
function trimEnd(s, hit) { let e = s.length; while (e > 0 && hit(s[e - 1])) e--; return s.slice(0, e); }
const asciiLower = s => s.replace(/[A-Z]/g, c => c.toLowerCase());
const norm = s => asciiLower(trimEnd(trimBoth(trimBoth(s, ws), c => c === '"'), c => c === '\\'));
const netNorm = s => trimEnd(trimBoth(trimBoth(s, netWs), c => c === '"'), c => c === '\\').toLowerCase();
// kind 0 String, 1 ExpandString, 2 other; mode 0 read, 1 add, 2 remove. Returns {code, text, deleted}.
function psEdit(rawIn, kind, bin, mode, expand, normalize) {
  let raw = rawIn;
  const write = mode !== 0;
  if (kind === 2) {                                   // $usable false
    if (write) return {code: 8, text: ''};            // throw 'Path value kind is not String or ExpandString'
    raw = '';
  }
  const items = raw !== '' ? raw.split(';') : [];
  const expandKind = kind === 1;
  const binNorm = normalize(bin);
  const keep = [];
  let has = false, changed = false, text = '', del = false;
  for (const item of items) {
    let match = false;
    if (item !== '') {
      if (normalize(item) === binNorm) match = true;
      else if (expandKind && normalize(expand(item)) === binNorm) match = true;
    }
    if (match) has = true; else keep.push(item);
  }
  if (mode === 1 && !has) {
    text = raw === '' ? bin : raw + ';' + bin;
    has = true; changed = true;
  } else if (mode === 2 && has) {
    const next = keep.join(';');
    if (next === '') del = true; else text = next;
    has = false; changed = true;
  }
  return {code: b(has) + 2 * b(changed) + 4 * b(del), text};
}
const vars = {'%LAIRBIN%': 'C:\\Lair\\bin', '%EMPTY%': '', '%UP%': ' "C:\\LAIR\\BIN\\\\" ', '%TWO%': 'a;b'};
const expandOf = s => s.replace(/%[A-Z]+%/g, m => (m in vars ? vars[m] : m));
function editCase(raw, kind, bin, mode) {
  const expand = kind === 1 && raw !== '' ? raw.split(';').map(expandOf).join('\0') : '';
  const r = psEdit(raw, kind, bin, mode, expandOf, norm);
  const net = psEdit(raw, kind, bin, mode, expandOf, netNorm);
  if (net.code !== r.code || net.text !== r.text) kd++;
  const fields = [hex(raw), kind, hex(bin), mode, hex(expand)];
  row('path_edit_code', 'C', ...fields, r.code);
  row('path_edit_text', 'Q', ...fields, hex(r.code === 3 || r.code === 2 ? r.text : ''));
  // the written text always parses back to the edit result
  if (r.code === 3 && norm(bin) !== '' && !bin.includes(';')) assert.equal(psEdit(r.text, kind, bin, 0, expandOf, norm).code, 1);
  return r;
}

// ---- fixed cases
for (const m of [false, true]) for (const s of [false, true]) for (const o of [false, true]) linkCase(m, s, o);

const bases = ['/', '/a', '/a/b', '/usr/local/bin', '/a/b/', '//a//b', '/a/./b', '/a/../b', '/..', '/../..', '/a/b/c/d/e',
  '/home/한/é', '/😀', '/a b', '/.hidden', '/a/..b', '/...', '/Applications/Lair.app/Contents/Resources/bin'];
const targets = ['', '.', '..', '../x', '../../..', '../../../../x', 'x', 'x/', './x', 'x//y', '/abs', '/abs/../..', '/', '//',
  'a/b/../../..', 'x/./y/../z', '...', '.hidden', '..a', 'a..', '한/..', 'é/x', '😀', '../..', '../../lair', 'lair', '../bin/lair',
  '/Applications/Lair.app/Contents/Resources/bin/lair', '/a/b/../c/./d//', './/.', './..', 'a/', 'a//', '/a/..', '/../a'];
for (const base of bases) for (const target of targets) resolveCase(base, target);

for (const [base, link, shell] of [
  ['/home/u/.local/bin', '/shell/lair', '/shell/lair'], ['/home/u/.local/bin', '../../../shell/lair', '/shell/lair'],
  ['/home/u/.local/bin', '../../../shell/./lair', '/shell/lair'], ['/home/u/.local/bin', 'lair2', '/shell/lair'],
  ['/home/u/.local/bin', '/shell/lair/', '/shell/lair'], ['/home/u/.local/bin', '/shell//lair', '/shell/lair'],
  ['/', '..', '/'], ['/', '', '/'], ['/a', '', '/a'], ['/a', '.', '/a/'], ['/a', 'b', ''], ['/home/한', '../한/lair', '/home/한/lair'],
]) {
  for (const [rt, rs, ok] of [['', '', false], ['/r/x', '/r/x', true], ['/r/x', '/r/y', true], ['/r/x', '/r/x', false], ['', '', true]]) {
    pointsCase(base, link, shell, rt, rs, ok);
  }
}

const wantedBin = '/home/u/.local/bin';
for (const [pathEnv, cwd] of [
  ['', '/'], [':', '/'], ['::', '/home/u'], ['/usr/bin:/home/u/.local/bin', '/'], ['/usr/bin:/home/u/.local/bin/', '/'],
  ['/home/u/.local/bin', '/'], ['/usr/bin', '/'], ['.local/bin', '/home/u'], ['.local/bin:', '/home/u'], ['./.local/bin', '/home/u'],
  ['../u/.local/bin', '/home/u'], ['bin', '/home/u/.local'], ['/home/u/.local/bin/.', '/'], ['/home//u/.local/bin', '/'],
  ['/home/u/.local/bin2', '/'], ['/home/u/.local', '/'], [':/home/u/.local/bin:', '/'], ['/a:/b:/c:/home/u/.local/bin', '/'],
  ['한:/home/u/.local/bin', '/'], ['/home/u/.local/BIN', '/'], [' /home/u/.local/bin', '/'], ['/home/u/.local/bin ', '/'],
  ['/home/u/.local/bin/../bin', '/'], ['~/.local/bin', '/home/u'],
]) {
  pathCase(pathEnv, wantedBin, cwd);
  pathCase(pathEnv, '/', cwd);
  pathCase(pathEnv, '/home/u', cwd);
}

for (const kind of [0, 1, 2]) for (const linux of [false, true]) for (const deb of [0, 1, 2]) for (const on of [false, true])
  statusCase(kind, linux, deb, on);
for (const state of [0, 1, 2, 3]) for (const failed of [false, true]) {
  for (const eexist of [false, true]) installCase(state, failed, eexist);
  uninstallCase(state, failed);
}

const bin = 'C:\\Lair\\resources\\bin';
const entries = ['', 'C:\\Windows', bin, bin + '\\', bin.toUpperCase(), '"' + bin + '"', ' ' + bin + ' ', '\t' + bin, bin + '\\\\\\',
  '"' + bin + '\\"', '"' + bin + '"\\', '%LAIRBIN%', '%UP%', '%EMPTY%', '%TWO%', ' ', '"', '\\', '""', 'C:\\Lair\\resources\\bin2',
  'c:\\lair\\RESOURCES\\Bin', 'C:\\한\\bin', 'É:\\bin', '\u00a0' + bin, bin + '\u3000', bin + '\r\n', 'C:\\Lair\\resources', '%PATH%'];
const bins = [bin, 'C:\\a', '', ' ', '"', '\\', 'c:\\LAIR\\resources\\BIN\\', ' "C:\\Lair\\resources\\bin" ', 'É:\\bin', 'C:\\한\\bin',
  'C:\\Lair\\bin', 'X'];
for (const mode of [0, 1, 2]) for (const kind of [0, 1, 2]) {
  for (const bn of bins) {
    editCase('', kind, bn, mode);
    editCase(';', kind, bn, mode);
    editCase(';;', kind, bn, mode);
    editCase(bn, kind, bn, mode);
    editCase(bn + ';', kind, bn, mode);
    editCase(';' + bn, kind, bn, mode);
    editCase('A;' + bn + ';B', kind, bn, mode);
    editCase('A;;B', kind, bn, mode);
    editCase('A', kind, bn, mode);
    editCase('A;', kind, bn, mode);
    editCase(bn + ';' + bn, kind, bn, mode);
    editCase(bn + ';;' + bn, kind, bn, mode);
  }
  for (const e of entries) {
    editCase(e, kind, bin, mode);
    editCase('A;' + e, kind, bin, mode);
    editCase(e + ';A;', kind, bin, mode);
    editCase('A;' + e + ';B;' + e, kind, bin, mode);
  }
}
const longPath = Array.from({length: 200}, (_, i) => 'C:\\Program Files\\Tool' + i).join(';');
for (const mode of [0, 1, 2]) {
  editCase(longPath + ';' + bin, 1, bin, mode);
  editCase(longPath, 1, bin, mode);
  editCase(bin + ';' + longPath, 0, bin, mode);
}

// ---- random
let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = xs => xs[random(xs.length)];
const segs = ['a', 'b', '.', '..', '', '...', 'é', '한', '😀', 'lair', 'bin', 'x y', '.hidden', '..a'];
const pathText = () => Array.from({length: random(7)}, () => pick(segs)).join('/');
const absPath = () => '/' + pathText();
const pathPieces = ['C:\\Lair\\bin', 'c:\\lair\\BIN\\', '"C:\\Lair\\bin"', ' C:\\Lair\\bin ', 'D:\\x', '%LAIRBIN%', '%UP%', '%EMPTY%',
  '', ' ', 'é', '"', '\\', 'C:\\한', 'x;y', '\u00a0', 'C:\\Lair\\bin\u3000'];
for (let i = 0; i < Number(randomCount); i++) {
  resolveCase(absPath() || '/', pick([pathText(), absPath(), '', '..', pathText() + '/..']));
  if (i % 2 === 0) pointsCase(absPath(), pick([pathText(), absPath()]), absPath(), absPath(), random(2) ? absPath() : '/q', !!random(2));
  if (i % 3 === 0) {
    const entries = Array.from({length: random(6)}, () => pick([pathText(), absPath(), '', wantedBin, wantedBin + '/', '.local/bin']));
    pathCase(entries.join(':'), pick([wantedBin, absPath(), '/']), pick(['/', '/home/u', absPath() || '/']));
  }
  const raw = Array.from({length: random(6)}, () => pick(pathPieces)).join(random(8) ? ';' : ';;');
  const bn = pick([bin, 'C:\\Lair\\bin', ' "c:\\lair\\BIN\\" ', 'D:\\x', '']);
  editCase(raw, random(3), bn, random(3));
}
Promise.all(pending).then(list => {
  for (const [group, ...fields] of list) row(group, ...fields);
  writeFileSync(wirePath, rows.join('\n') + '\n');
  console.log(Object.entries(counts).map(([key, n]) => key + '=' + n).join(' '), 'KD projections=' + kd, 'seed=' + seed);
});
