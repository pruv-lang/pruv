import assert from 'node:assert/strict';
import {createHash} from 'node:crypto';
import {readFileSync, writeFileSync} from 'node:fs';
import {stripTypeScriptTypes} from 'node:module';
import {join, posix} from 'node:path';

// Judge for bench/l3/ruleinput. The Lair pieces (src/backend/candidate-rule.ts lines 14 and 16-58, folder-requests.ts lines 19-29 and
// 32-43, commit 54e1878a) are asserted by SHA-256 and executed against fakes for fs, within, sensitivePath, WireError and i18n,
// so Electron / node imports of the files are never loaded. Writes <outdir>/rule.txt and <outdir>/folder.txt.
const [source, outdir, seed, randomCount] = process.argv.slice(2);
function excerpt(file, start, end, hash) {
  const text = readFileSync(join(source, 'src/backend', file), 'utf8').split('\n').slice(start - 1, end).join('\n');
  assert.equal(createHash('sha256').update(text).digest('hex'), hash, file + ':' + start + '-' + end);
  return text;
}
const hex = s => 'x' + Buffer.from(s).toString('hex');
const b = v => +v;
const counts = {};
const files = {rule: [], folder: []};
function row(piece, group, tag, ...fields) {
  counts[group] = (counts[group] ?? 0) + 1;
  files[piece].push([tag, ...fields].join(' '));
}

// ---------------- candidate-rule: createCandidateRuleWriter (14 and 16-58)
const ruleCode = excerpt('candidate-rule.ts', 14, 14, '8bb3e9df04841453cfad668f9f7877b59425cc47fb6b76e22442135776db6ece') + '\n' + excerpt('candidate-rule.ts', 16, 58, 'a2e2dbdd3913a1cdda87980ed59943dbd5ea62846d718be10ab58b4aae4a61e6')
  .replace('export function', 'function');
const makeRule = new Function('env', 'const {join, constants, access, within, wire, wireOf} = env;\n' +
  stripTypeScriptTypes(ruleCode) + '\nreturn createCandidateRuleWriter;');
// state: per-name {exists, problem}; inside / writable / conflict; the replace callback is run on `before`.
async function runRule({exists, problem, inside = true, writable = true, conflict = false, before = '', text = 'x'}) {
  const names = ['AGENTS.md', 'CLAUDE.md'];
  let appended = null, written = null;
  const make = makeRule({join: posix.join, constants: {W_OK: 2}, wire: k => k, wireOf: () => undefined,
    access: async () => { if (!writable) throw new Error('EACCES'); },
    within: () => inside});
  const writer = make({
    checkedProject: p => p,
    files: {
      readRuleTarget: async path => {
        const i = names.findIndex(n => path.endsWith('/' + n));
        assert.notEqual(i, -1);
        if (!exists[i]) return {exists: false};
        if (problem[i]) return {exists: true, problem: 'p' + i, problemI18n: undefined};
        return {exists: true, realPath: '/real/' + names[i], version: 'v'};
      },
      replaceRuleFile: async (real, version, cb) => {
        written = real;
        const bytes = Buffer.from(before, 'utf8');
        const out = cb(before, bytes);
        assert.ok(out.subarray(0, bytes.length).equals(bytes));
        appended = out.subarray(bytes.length).toString('utf8');
        return {conflict};
      },
    },
  });
  const r = await writer.appendRule('/proj', text);
  if (process.env.DBG && !r.ok) console.error(r.error);
  return {r, appended, written};
}
const pending = [];
function scanCase(e0, e1, p0, p1) {
  pending.push(runRule({exists: [e0, e1], problem: [p0, p1]}).then(({r, written}) => {
    let code;
    if (r.ok) code = r.file === undefined ? -1 : ['AGENTS.md', 'CLAUDE.md'].indexOf(r.file);
    else { assert.equal(r.code, 'invalid'); code = -2 - Number(r.error.slice(1)); }
    if (r.ok && r.file) assert.equal(written, '/real/' + r.file);
    row('rule', 'rule_scan_pick', 'K', [e0, e1].join(','), [p0, p1].join(','), code);
  }));
}
function writeCase(inside, writable, conflict) {
  pending.push(runRule({exists: [1, 0], problem: [0, 0], inside, writable, conflict}).then(({r}) => {
    let code = 0;
    if (!r.ok) code = r.code === 'stale' ? 3 : r.errorI18n === 'wireWork.rules.lockOutsideProject' ? 1 : (assert.equal(r.errorI18n, 'wireWork.edit.noWrite'), 2);
    row('rule', 'rule_write_verdict', 'W', b(inside), b(writable), b(conflict), code);
  }));
}
function appendCase(before, text) {
  pending.push(runRule({exists: [1, 0], problem: [0, 0], before, text}).then(({appended}) => {
    row('rule', 'rule_append_text', 'A', hex(before), hex('- ' + text), hex(appended));
    if (before === '') {
      assert.ok(appended.endsWith('\n'));
      row('rule', 'rule_line', 'P', hex(text), hex(appended.slice(0, -1)));
    }
  }));
}
for (const e0 of [0, 1]) for (const e1 of [0, 1]) for (const p0 of [0, 1]) for (const p1 of [0, 1]) scanCase(e0, e1, p0, p1);
for (const inside of [false, true]) for (const writable of [false, true]) for (const conflict of [false, true]) writeCase(inside, writable, conflict);
const befores = ['', '\n', 'a', 'a\n', 'a\r\n', 'a\r', 'a\r\nb', 'a\nb\r\n', '\r\n', 'x\r', '\r', '\r\r\n', '\n\r', 'é', '한\n', '한', '😀\r\n',
  'a\r\nb\nc', 'a\nb\r', '\r\n\r\n', '# rules\n\n- one\n', '# rules\r\n\r\n- one', '\n\n', 'a\n\r', ' ', '\t\n', '\r\n ', 'abc\r\n\r'];
const lines = ['x', '', ' ', '한 é 😀', 'line\nwith newline', 'a\r\nb', '- already', 'x'.repeat(300)];
for (const before of befores) for (const text of lines) appendCase(before, text);
appendCase('x'.repeat(40000) + '\n', 'm');
appendCase('x'.repeat(40000), 'm');
appendCase('a'.repeat(1 << 20) + '\r\n', 'l');
appendCase('a'.repeat((1 << 20) - 3) + '\r\nb', 'l');
appendCase('\r\n' + 'a'.repeat(1 << 20), 'l');

// ---------------- folder-requests: listFolderRequest (19-29) and locatePath (32-43)
const listCode = excerpt('folder-requests.ts', 19, 29, '6a018c02b3850d606924f3dba90e9bb9d132f69c7b5f5482cf60d563450116cf')
  .replace('export async function', 'async function');
const locCode = excerpt('folder-requests.ts', 32, 43, '8e42fb71bdb1c087c9252434c4a0e3e0eee44c0cea7079fecd3d0df84c19e59a')
  .replace('export async function', 'async function');
class WireError extends Error { constructor(key, msg) { super(msg ?? key); this.key = key; } }
const makeFolder = new Function('env', 'const {isAbsolute, WireError, wire, refuseSearchName, SEARCH_NAME_MAX, sensitivePath, SENSITIVE_MESSAGE, within, listFolder, realpath, lstat} = env;\n' +
  stripTypeScriptTypes(listCode) + '\n' + stripTypeScriptTypes(locCode) + '\nreturn {listFolderRequest, locatePath};');
const errCodes = {'wireRequests.service.appClosing': 1, 'wireRequests.service.rootInvalid': 2, 'wireRequests.service.pathInvalid': 3,
  'search': 4, 'wireRequests.service.openFilePathInvalid': 2, 'wireWork.fileNote.sensitiveOpen': 3, 'wireWork.file.link': 4,
  'wireWork.file.notFile': 5};
const text = v => typeof v === 'string';
const absOf = v => (text(v) && posix.isAbsolute(v) ? 1 : 0);
function folderEnv(o) {
  const calls = {within: 0};
  const env = {
    isAbsolute: posix.isAbsolute, WireError, wire: k => k, SEARCH_NAME_MAX: 200,
    refuseSearchName: () => { throw new WireError('search'); },
    sensitivePath: o.sensitive ?? (() => false), SENSITIVE_MESSAGE: 'sens',
    within: () => { calls.within++; return !!o.within; },
    listFolder: async (root, path) => ({path: o.listed ?? '/listed', root}),
    realpath: async v => o.real ?? v,
    lstat: async v => ({isSymbolicLink: () => (v === o.given ? !!o.linkGiven : !!o.linkReal), isFile: () => !!o.isFile}),
  };
  return {...makeFolder(env), calls};
}
async function expectCode(promise) {
  try { await promise; return 0; } catch (e) { assert.ok(e instanceof WireError, String(e)); return errCodes[e.key]; }
}
function deps(o) {
  const base = o.base === 'null' ? null : o.base === 'undef' ? undefined : '/base';
  return {closing: !!o.closing, dataDir: '/data', base, outsideProject: () => (o.project ? {path: 'p'} : undefined)};
}
function listCase(closing, root, path, query) {
  const pathGiven = path !== undefined, queryGiven = query !== undefined;
  const o = {closing};
  const f = folderEnv(o);
  const request = {root, ...(pathGiven ? {path} : {}), ...(queryGiven ? {query} : {})};
  pending.push(expectCode(f.listFolderRequest(request, deps(o))).then(code => {
    row('folder', 'list_input_verdict', 'LI', b(closing), b(text(root)), absOf(root), hex(text(root) ? root : ''),
      b(pathGiven), b(text(path)), absOf(path), hex(text(path) ? path : ''), b(queryGiven), b(text(query)), hex(text(query) ? query : ''), code);
  }));
}
function locateCase(closing, value, sr, sg, lg, lr, isf) {
  const o = {closing, sensitive: v => (v === 'REAL' ? !!sr : !!sg), given: value, real: 'REAL', linkGiven: lg, linkReal: lr, isFile: isf};
  // sensitive() sees the real path then the given path: the fake tells them apart by value.
  const f = folderEnv({...o, sensitive: v => (v === 'REAL' ? !!sr : v === value ? !!sg : false)});
  pending.push(expectCode(f.locatePath(value, deps(o))).then(code => {
    row('folder', 'locate_verdict', 'LO', b(closing), b(text(value)), absOf(value), hex(text(value) ? value : ''),
      b(sr), b(sg), b(lg), b(lr), b(isf), code);
  }));
}
function insideCase(base, within, project) {
  const o = {base, within, project, listed: '/l/x', real: '/l/x', isFile: true, given: '/l/x'};
  const f = folderEnv(o);
  const d = deps(o);
  pending.push(f.listFolderRequest({root: '/r'}, d).then(async listing => {
    const code = listing.outside ? 0 : 1;
    assert.equal(f.calls.within, base === 'base' ? 1 : 0);
    const g = folderEnv(o);
    const located = await g.locatePath('/l/x', d);
    assert.equal(located.outside ? 0 : 1, code);
    row('folder', 'inside_verdict', 'IN', b(base === 'base'), b(within), b(project), code);
  }));
}
for (const base of ['null', 'undef', 'base']) for (const within of [false, true]) for (const project of [false, true]) insideCase(base, within, project);

const A = n => 'a'.repeat(n);
const E = '😀', H = '한', M = 'é';
// absolute values around the 32768-unit cap with 1-, 2-, 3- and 4-byte characters (4-byte characters are 2 units)
const bigValues = [
  '/' + A(32767), '/' + A(32768), '/' + A(32769), '/' + M.repeat(16383) + 'a', '/' + M.repeat(16383) + 'aa', '/' + M.repeat(32767),
  '/' + M.repeat(32768), '/' + H.repeat(32767), '/' + H.repeat(32768), '/' + E.repeat(16383) + 'a', '/' + E.repeat(16383) + 'aa',
  '/' + E.repeat(16384), '/' + E.repeat(16383), '/' + E.repeat(16382) + 'ab' + H, '/' + E.repeat(8000) + H.repeat(8000) + M.repeat(8000) + A(300),
];
const smallValues = ['/a', '/', '', 'rel', './x', '/home/한/é/😀', '/a b', 'C:\\x', '//x', '/a/../b', 5, null, undefined];
const queries = [undefined, '', 'q', A(199), A(200), A(201), E.repeat(100), E.repeat(101), E.repeat(99) + 'a', E.repeat(99) + 'aa',
  M.repeat(200), M.repeat(201), H.repeat(200), H.repeat(201), '한' + A(199), 7, null, {}, '😀'.repeat(100) + 'a', A(200) + E];
for (const closing of [false, true]) {
  for (const root of [...smallValues.slice(0, 11), ...bigValues]) for (const path of [undefined, '/p', 'rel', 4, A(32768), '/' + A(32768), '/' + E.repeat(16384), '/' + E.repeat(16383)]) {
    listCase(closing, root, path, undefined);
  }
  for (const root of ['/a', 'rel', 3, '/' + A(32768)]) for (const query of queries) listCase(closing, root, '/p', query);
  for (const path of [...smallValues.slice(0, 12), ...bigValues]) listCase(closing, '/r', path, 'q');
  for (const path of ['/p', 'x', 9, '/' + A(32769)]) for (const query of queries) listCase(closing, '/r', path, query);
}
for (const closing of [false, true]) {
  for (const value of [...smallValues.slice(0, 12), ...bigValues]) {
    for (const sr of [0, 1]) for (const sg of [0, 1]) for (const lg of [0, 1]) for (const lr of [0, 1]) for (const isf of [0, 1]) {
      if (typeof value === 'string' && value.length > 100 && (sr + sg + lg + lr + isf) % 2) continue; // keep the wire small
      locateCase(closing, value, sr, sg, lg, lr, isf);
    }
  }
}

// ---------------- random
let state = Number(seed) >>> 0;
function random(n) {
  state = (Math.imul(state, 1664525) + 1013904223) >>> 0;
  return (state >>> 8) % n;
}
const pick = xs => xs[random(xs.length)];
const pieces = ['a', '\r', '\n', '\r\n', 'é', '한', '😀', 'x y', '- ', '#'];
const rtext = () => Array.from({length: random(8)}, () => pick(pieces)).join('');
const unitsOf = s => s.length;
for (let i = 0; i < Number(randomCount); i++) {
  appendCase(rtext(), rtext());
  if (i % 4 === 0) scanCase(random(2), random(2), random(2), random(2));
  const chars = ['a', 'é', '한', '😀'];
  const len = () => pick([0, 1, 5, 100, 199, 200, 201, 1000]);
  const rv = () => (random(10) === 0 ? 5 : (random(5) === 0 ? '' : '/' ) + Array.from({length: len()}, () => pick(chars)).join(''));
  listCase(!random(8), rv(), random(3) === 0 ? undefined : rv(), random(3) === 0 ? undefined : rv());
  if (i % 2 === 0) locateCase(!random(8), rv(), random(2), random(2), random(2), random(2), random(2));
  if (i % 50 === 0) {
    const n = 16000 + random(1000);
    const v = '/' + Array.from({length: n}, () => pick(chars)).join('');
    assert.ok(unitsOf(v) > 0);
    listCase(false, v, undefined, undefined);
    locateCase(false, v, 0, 0, 0, 0, 1);
  }
}
Promise.all(pending).then(() => {
  writeFileSync(join(outdir, 'rule.txt'), files.rule.join('\n') + '\n');
  writeFileSync(join(outdir, 'folder.txt'), files.folder.join('\n') + '\n');
  console.log(Object.entries(counts).map(([k, n]) => k + '=' + n).join(' '), 'seed=' + seed);
});
