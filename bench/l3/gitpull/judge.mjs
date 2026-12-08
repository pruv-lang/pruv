// LMAP-UZ judge: Lair src/backend/git-changes.ts at eaaf5fab3 (pull, pushTarget gates, writeIndex, stageAll stale pick, stageFile,
// unstageFile, revertFile), exact line cuts run as Lair with fake host results (the git codes / outputs and file facts are the scenario).
// Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>". The spec lane is the same Lair cuts with the one change named.
// Known differences:
//   KD-N `Number(text.trim())` in pull: the port reads ASCII digits only, below 10^15 (empty is 0, as Number('')); Lair also takes
//        other JS number forms (`+5`, `-0`, `1e3`, `0x1f`, `3.0`, `Infinity` fails isInteger) and larger integers.
// stripUserInfo of the shown push URLs stays on the host (UH port): both lanes get already-stripped URLs (identity stub).
import { execFileSync } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { parseArgs } from 'node:util';

const {values, positionals: [source]} = parseArgs({
  allowPositionals: true,
  options: {seed: {type: 'string', default: '1'}, random: {type: 'string', default: '3000'}, 'print-cuts': {type: 'boolean'}},
});
const GC = 'src/backend/git-changes.ts', PIN = 'eaaf5fab3';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(GC).split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
const endOf = start => { let i = start; while (lines[i - 1] !== '  }') i++; return i; };
expect(860, 'private async pull('); expect(876, 'const count = Number('); expect(901, 'private async pushTarget(');
expect(911, 'target.urls.map(stripUserInfo)'); expect(912, 'urls.some((url, index)'); expect(1090, 'private async writeIndex(');
expect(1128, 'private async stageAll('); expect(1136, 'Object.entries(versions'); expect(1141, '    }');
expect(1206, 'private async stageFile('); expect(1224, 'private async unstageFile('); expect(1235, 'private async revertFile(');
const PULL = [860, endOf(860)], PUSH = [901, 912], INDEX = [1090, endOf(1090)], ALL = [1128, 1141],
  STAGE = [1206, endOf(1206)], UNSTAGE = [1224, endOf(1224)], REVERT = [1235, endOf(1235)];
const CUTS = [PULL, PUSH, INDEX, ALL, STAGE, UNSTAGE, REVERT];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [GC, cut(a, b)])));
  process.exit(0);
}

// ---- host stubs ----
class WireError extends Error { constructor(key) { super('wire'); this.key = typeof key === 'string' ? key : key.key; this.args = key?.args; } }
const wire = (key, args) => (args ? {key, args} : key);
class Problem extends Error { constructor(keys) { super('problem'); this.keys = keys; } }
const gitProblem = (result, action, keys) => new Problem(keys);
const gitFailure = code => ({gitFailure: {code}});
const PROBLEM = new Proxy({}, {get: (_, key) => key});
const NOT_REPO = 'not repo';
const AsyncFunction = Object.getPrototypeOf(async function () {}).constructor;
const FREE = ['WireError', 'wire', 'NOT_REPO', 'gitFailure', 'gitProblem', 'PROBLEM', 'runGit', 'upstreamOf', 'Number', 'stripUserInfo',
  'readWork', 'fileVersion', 'lstat', 'join', 'realpath', 'dirname', 'decode', 'encodeLike', 'TEXT_LIMIT'];
const classOf = ([a, b], tail = '') => {
  const code = stripTypeScriptTypes(`class C {\n${cut(a, b)}${tail}\n}`);
  if (process.env.DBG) console.error(code);
  return new Function(...FREE, `${code}\nreturn C;`);
};
const makePull = classOf(PULL), makePush = classOf(PUSH, '\n    return { go: true };\n  }'), makeIndex = classOf(INDEX),
  makeAll = classOf(ALL, '\n    return { go: true };\n  }'), makeStage = classOf(STAGE), makeUnstage = classOf(UNSTAGE), makeRevert = classOf(REVERT);
const buf = s => Buffer.from(s, 'utf8');
const ok = (stdout = '') => ({code: 0, stdout: buf(stdout), stderr: ''});
// KD-N: ASCII digits below 10^15 (any leading zeros), empty -> 0, else NaN
const specNumber = Object.assign(text => (/^[0-9]*$/.test(text) && Number(text) < 1e15 ? Number(text) : NaN), {isInteger: Number.isInteger});
const free = over => FREE.map(name => over[name] ?? {WireError, wire, NOT_REPO, gitFailure, gitProblem, PROBLEM, Number, stripUserInfo: s => s,
  join: (...parts) => parts.join('/'), dirname: p => p, realpath: async p => p, TEXT_LIMIT: 2 * 1024 * 1024}[name]);
const outcome = async f => {
  try { return await f(); } catch (e) {
    if (e instanceof Problem) return {problem: e.keys};
    if (e instanceof WireError) return {wire: e.key, args: e.args};
    throw e;
  }
};

// pull (860-897): output fail <code> | problem <step> | pulled <count> <head>
const pullRun = async (spec, c) => {
  let headReads = 0;
  const runGit = async (git, top, args) => {
    switch (args[0]) {
      case 'status': return ok(c.lines.join('\0'));
      case 'rev-parse':
        if (args.includes('MERGE_HEAD')) return {code: c.merging ? 0 : 1, stdout: buf(''), stderr: ''};
        return ok(headReads++ === 0 ? c.head : c.after);
      case 'rev-list': return {code: c.incCode, stdout: buf(c.incOut), stderr: ''};
      case 'merge-base': return {code: c.ancCode, stdout: buf(''), stderr: ''};
      case 'merge': return {code: c.mergeCode, stdout: buf(''), stderr: c.mergeErr};
      default: throw new Error('unexpected git ' + args[0]);
    }
  };
  const C = makePull(...free({runGit, upstreamOf: async () => (c.upstream === '' && c.noUpstream ? undefined : {oid: c.upstream, ref: 'origin/main'}),
    Number: spec ? specNumber : Number}));
  const x = new C();
  x.repo = async () => ({top: '/r', branch: c.attached ? 'main' : undefined, head: c.attached ? 'h' : undefined});
  x.repos = new Map();
  const r = await outcome(() => x.pull('git', '/r', {head: c.expHead, upstream: c.expUp}));
  if (r.gitFailure) return `fail ${r.gitFailure.code}`;
  if (r.problem) return `problem ${r.problem}`;
  if (r.pulled) return `pulled ${r.pulled.count} ${T(r.pulled.head)}`;
  throw new Error('unexpected pull ' + JSON.stringify(r));
};

// pushTarget gates (901-912): fail <code> | go
const pushRun = async (spec, c) => {
  let reads = 0;
  const runGit = async (git, top, args) => {
    if (args[0] === 'check-ref-format') return {code: c.namedCode, stdout: buf(c.namedOut), stderr: ''};
    if (args[0] === 'rev-parse') { reads++; return ok(c.head); }
    throw new Error('unexpected git ' + args[0]);
  };
  const C = makePush(...free({runGit}));
  const x = new C();
  x.repo = async () => ({top: '/r', branch: c.attached ? 'main' : undefined, head: c.attached ? 'h' : undefined});
  x.remoteNames = async () => c.names;
  x.remoteUrls = async () => c.urls;
  const r = await outcome(() => x.pushTarget('git', '/r', {remote: c.remote, branch: c.branch, oid: c.oid, urls: c.shown}));
  void reads;
  if (r.gitFailure) return `fail ${r.gitFailure.code}`;
  if (r.go) return 'go';
  throw new Error('unexpected push ' + JSON.stringify(r));
};

// writeIndex (1090-1108): missing | kind | filter | conflict | problem | same | update
const INDEX_KEYS = {'wireWork.git.hunkIndexMissing': 'missing', 'wireWork.git.hunkKind': 'kind', 'wireWork.git.hunkFilter': 'filter'};
const indexRun = async (spec, c) => {
  let updated = false;
  const runGit = async (git, top, args) => {
    if (args[0] === 'hash-object') return {code: c.hashCode, stdout: buf(c.hashOut), stderr: ''};
    if (args[0] === 'update-index') { updated = true; return ok(); }
    throw new Error('unexpected git ' + args[0]);
  };
  const C = makeIndex(...free({runGit, decode: () => true, encodeLike: () => buf('t')}));
  const x = new C();
  x.indexEntries = async () => c.entries.map(e => ({stage: e.stage, mode: e.mode, sha: e.sha}));
  x.attributes = async () => ({blocked: c.blocked});
  x.blob = async () => buf('b');
  const r = await outcome(() => x.writeIndex('git', {top: '/r'}, {path: 'p', abs: '/r/p'}, 'text', c.version));
  if (r.wire) return INDEX_KEYS[r.wire] ?? 'wire ' + r.wire;
  if (r.problem) return 'problem';
  if (r.saved?.conflict) return 'conflict';
  if (r.saved) return updated ? 'update' : 'same';
  throw new Error('unexpected index ' + JSON.stringify(r));
};

// stageAll stale pick (1128-1141, stage = true): conflict | stale <path> | go
const allRun = async (spec, c) => {
  const versions = Object.fromEntries(c.pairs.map(([p, v]) => [p, v]));
  const current = new Map(c.pairs.map(([p], i) => [p, c.current[i]]));
  const runGit = async (git, top, args) => {
    if (args[0] === 'diff') return ok(c.conflicts ? 'x\0' : '');
    throw new Error('unexpected git ' + args[0]);
  };
  const C = makeAll(...free({runGit, readWork: async abs => ({bytes: current.get(abs) === '' ? undefined : buf(current.get(abs))}),
    fileVersion: bytes => bytes.toString('utf8')}));
  const x = new C();
  x.repo = async () => ({top: '/r', folderRel: ''});
  x.target = (repo, folder, path) => ({path, abs: path});
  const r = await outcome(() => x.stageAll('git', '/r', true, versions));
  if (r.wire === 'wireWork.git.stageAllConflict') return 'conflict';
  if (r.wire === 'wireWork.git.stageAllStale') return `stale ${T(r.args.path)}`;
  if (r.go) return 'go';
  throw new Error('unexpected stageAll ' + JSON.stringify(r));
};

// stageFile (1206-1222): conflict | stale | add <paths>
const stageRun = async (spec, c) => {
  let added;
  const runGit = async (git, top, args) => {
    if (args[0] === 'add') { added = args.slice(args.indexOf('--') + 1); return ok(); }
    throw new Error('unexpected git ' + args[0]);
  };
  const C = makeStage(...free({runGit, readWork: async () => ({bytes: c.current === '' ? undefined : buf(c.current)}), fileVersion: b => b.toString('utf8'),
    lstat: async () => { if (!c.oldOnDisk) throw new Error('ENOENT'); return {}; }}));
  const x = new C();
  x.indexEntries = async (git, repo, path) => (path === c.path ? c.entries : (c.oldIndexed ? [{stage: 0, mode: '100644', sha: 's'}] : []));
  x.renamedFrom = async () => c.old;
  x.list = async () => [];
  const r = await outcome(() => x.stageFile('git', {top: '/r'}, '/r', {path: c.path, abs: '/r/' + c.path}, c.version));
  if (r.wire === 'wireWork.git.stageConflict') return 'conflict';
  if (r.wire === 'wireWork.git.stageStale') return 'stale';
  if (r.list) return `add ${added.map(T).join(' ')}`;
  throw new Error('unexpected stage ' + JSON.stringify(r));
};

// unstageFile (1224-1232): reset <paths> | rm <paths>
const unstageRun = async (spec, c) => {
  let cmd;
  const runGit = async (git, top, args) => { cmd = [args[0], ...args.slice(args.indexOf('--') + 1)]; return ok(); };
  const C = makeUnstage(...free({runGit}));
  const x = new C();
  x.renamedFrom = async () => c.old;
  x.list = async () => [];
  await x.unstageFile('git', {top: '/r', head: c.hasHead ? 'h' : undefined}, '/r', {path: c.path, abs: '/r/' + c.path});
  return `${cmd[0]} ${cmd.slice(1).map(T).join(' ')}`;
};

// revertFile (1235-1250): conflict | tracked | gone | trash | checkout
const revertRun = async (spec, c) => {
  let checkout = false;
  const runGit = async (git, top, args) => {
    if (args[0] === 'ls-files') return ok(c.tracked ? 'a\0' : '');
    if (args[0] === 'checkout') { checkout = true; return ok(); }
    throw new Error('unexpected git ' + args[0]);
  };
  const C = makeRevert(...free({runGit, lstat: async () => { if (!c.onDisk) throw new Error('ENOENT'); return {dev: 1, ino: 2}; }}));
  const x = new C();
  x.indexEntries = async () => c.entries;
  x.checkParent = async () => {};
  x.list = async () => [];
  const r = await outcome(() => x.revertFile('git', {top: '/r'}, '/r', {path: 'p', abs: '/r/p'}));
  if (r.wire === 'wireWork.git.revertConflict') return 'conflict';
  if (r.wire === 'wireWork.git.revertTrackedInside') return 'tracked';
  if (r.trash) return 'trash';
  if (r.list) return checkout ? 'checkout' : 'gone';
  throw new Error('unexpected revert ' + JSON.stringify(r));
};

// ---- packet tokens ----
function T(s) { return 'x' + Buffer.from(s, 'utf8').toString('hex'); }
const B = v => (v ? '1' : '0');
const OT = v => (v === undefined ? '-' : T(v));
const list = xs => [String(xs.length), ...xs.map(T)].join(' ');
const ent = es => [String(es.length), ...es.map(e => `${e.stage} ${T(e.mode)} ${T(e.sha)}`)].join(' ');

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = xs => xs[Math.floor(rnd() * xs.length)];
const chance = p => rnd() < p;
const int = n => Math.floor(rnd() * n);
const many = (n, f) => Array.from({length: n}, f);
const hexString = n => many(n, () => '0123456789abcdef'[int(16)]).join('');
const SPACE = [' ', '\n', '\t', '\r\n', '\v', '\f', ' ', ' ', '﻿', '　', ' ', ' ', ' ', '\u0085', '​'];
const pad = s => (chance(0.3) ? pick(SPACE) : '') + s + (chance(0.5) ? pick(SPACE) : '');

const statusLine = () => pick([
  '1 .M N... 100644 100644 100644 a b p', '2 R. N... 100644 100644 100644 a b R100 n', 'u UU N... 1 2 3 4 a b c p', '# branch.oid x', '? untracked',
  '! ignored', '1', 'u', '1x', 'u_', ' 1 ', '3 x', 'U x', '12 x', '2', '', 'uu x', '1\t', 'ü x',
]);
const hashOf = () => pick([hexString(40), hexString(64), hexString(40)]);
const COUNT = ['0', '1', '7', '42', '00', '007', '', ' ', '999999999999999', '1000000000000000', '0000000000000000003', '99999999999999',
  '+5', '-0', '-3', '1e3', '0x1f', '3.0', '3.5', 'Infinity', 'abc', '1 2', '٣', '12abc', ' 12 ', '1_000'];
const ERR_PARTS = ['error: The following untracked working tree files would be overwritten by merge:', 'UNTRACKED WORKING TREE FILES WOULD BE OVERWRITTEN',
  'error: Your local changes to the following files would be overwritten by merge:', 'fatal: Not possible to fast-forward, aborting.', 'hint: Diverging branches',
  'fatal: Exiting because of an unmerged file.', 'CONFLICT (content)', 'fatal: refusing', 'untracked working tree files would be', 'local changes to the following',
  'not possible to fast forward', 'divergin', 'unmerge', 'conflic', 'ﬀ', 'K', '한글', 'merge: abc - not something we can merge', ''];

async function make(kind, c, text) {
  const run = {pull: pullRun, push: pushRun, index: indexRun, all: allRun, stage: stageRun, unstage: unstageRun, revert: revertRun}[kind];
  const spec = await run(true, c), lair = await run(false, c);
  let tag = '-';
  if (spec !== lair) {
    if (kind === 'pull') tag = 'KD-N';
    else throw new Error(`unexplained difference ${kind}: ${spec} / ${lair}`);
  }
  return {spec, lair, tag, packet: `${kind} ${text}`};
}

async function pullCase() {
  const head = hashOf(), up = hashOf();
  const c = {
    attached: chance(0.92), upstream: chance(0.08) ? '' : up, noUpstream: chance(0.5),
    lines: many(pick([0, 0, 1, 3, 8]), statusLine).filter(() => chance(0.7)), merging: chance(0.05),
    head: chance(0.05) ? pick(['', ' ', head + 'x']) : pad(head), expHead: chance(0.04) ? hashOf() : head, expUp: chance(0.04) ? hashOf() : up,
    incCode: pick([0, 0, 0, 0, 0, 0, 1, 128]), incOut: chance(0.65) ? pad(String(int(400))) : pad(pick(COUNT)), ancCode: pick([0, 0, 0, 1, 1, 128, -1]), mergeCode: pick([0, 0, 1, 128]),
    mergeErr: many(1 + int(3), () => pick(ERR_PARTS)).join(pick(['\n', ' ', ''])), after: chance(0.3) ? pick(['', ' ', '\n']) : pad(hashOf()),
  };
  if (c.upstream === '') c.expUp = chance(0.5) ? '' : c.expUp;
  if (chance(0.6)) c.lines = c.lines.filter(l => !/^(u |[12] )/.test(l));
  const text = [B(c.attached), T(c.upstream), list(c.lines), B(c.merging), T(c.head), T(c.expHead), T(c.expUp), c.incCode, T(c.incOut), c.ancCode,
    c.mergeCode, T(c.mergeErr), T(c.after)].join(' ');
  return make('pull', c, text);
}
const NAMES = ['origin', 'upstream', '-x', 'fork', '', 'Origin', 'origin '];
async function pushCase() {
  const names = many(int(4), () => pick(NAMES));
  const remote = chance(0.75) && names.length ? pick(names) : pick(NAMES);
  const branch = pick(['main', 'feat/x', 'a b', '한글', '']);
  const oid = hashOf();
  const urls = many(int(3), () => pick(['https://h/r.git', 'git@h:r.git', 'ssh://h/r', '']));
  const shown = chance(0.75) ? [...urls] : many(int(3), () => pick(['https://h/r.git', 'git@h:r.git', 'ssh://h/r', '']));
  const c = {attached: chance(0.92), remote, names, namedCode: pick([0, 0, 0, 0, 1, 128]), namedOut: chance(0.85) ? pad(branch) : pick(['', 'other', branch + 'x']),
    branch, head: chance(0.85) ? pad(oid) : pick(['', hashOf()]), oid, urls, shown};
  const text = [B(c.attached), T(remote), list(names), c.namedCode, T(c.namedOut), T(branch), T(c.head), T(oid), list(urls), list(shown)].join(' ');
  return make('push', c, text);
}
const MODES = ['100644', '100755', '120000', '160000', '100644 ', '10064', '1006444', '100664', ''];
const entry = () => ({stage: pick([0, 0, 0, 1, 2, 3]), mode: pick(MODES), sha: hashOf()});
async function indexCase() {
  const n = pick([0, 1, 1, 1, 1, 2, 3]);
  const entries = many(n, entry);
  if (n === 1 && chance(0.6)) { entries[0].stage = 0; entries[0].mode = pick(['100644', '100755']); }
  const version = chance(0.75) && n ? entries[0].sha : hashOf();
  const hashOut = chance(0.3) && n ? pad(entries[0].sha) : pick([pad(hashOf()), hexString(39), hexString(65), hexString(40).toUpperCase(), hexString(39) + 'g', '', pad(hexString(64))]);
  const c = {entries, blocked: chance(0.15), version, hashCode: pick([0, 0, 0, 0, 1]), hashOut};
  return make('index', c, [ent(entries), B(c.blocked), T(version), c.hashCode, T(hashOut)].join(' '));
}
const PATHS = ['a.txt', 'dir/b.md', '12', '3', 'x y', '한글.txt', '😀', '0', '-1', '1.5', 'constructor', '__proto__x'];
async function allCase() {
  const keys = [...new Set(many(int(6), () => pick(PATHS)))];
  const versions = Object.fromEntries(keys.map(k => [k, pick(['', hexString(8), 'v1', 'v2'])]));
  const pairs = Object.entries(versions);
  const current = pairs.map(([, v]) => (chance(0.8) ? v : pick(['', 'v1', 'v2', hexString(8)])));
  const c = {pairs, current, conflicts: chance(0.1)};
  return make('all', c, [B(c.conflicts), list(pairs.map(p => p[0])), list(pairs.map(p => p[1])), list(current)].join(' '));
}
async function stageCase() {
  const path = pick(PATHS), old = pick([undefined, undefined, '', 'old/a.txt', '한글/old', 'old name']);
  const entries = many(pick([0, 1, 1, 2]), entry);
  if (chance(0.6)) entries.forEach(e => { e.stage = 0; });
  const version = pick([undefined, '', 'v1', hexString(8)]);
  const current = chance(0.6) && version !== undefined ? version : pick(['', 'v1', 'v2']);
  const c = {path, old, entries, version, current, oldIndexed: chance(0.6), oldOnDisk: chance(0.4)};
  return make('stage', c, [T(path), ent(entries), OT(version), T(current), OT(old), B(c.oldIndexed), B(c.oldOnDisk)].join(' '));
}
async function unstageCase() {
  const c = {path: pick(PATHS), old: pick([undefined, '', 'old/a.txt', '😀']), hasHead: chance(0.7)};
  return make('unstage', c, [T(c.path), OT(c.old), B(c.hasHead)].join(' '));
}
async function revertCase() {
  const entries = many(pick([0, 0, 1, 1, 2]), entry);
  if (chance(0.5)) entries.forEach(e => { e.stage = 0; });
  const c = {entries, tracked: chance(0.3), onDisk: chance(0.6)};
  return make('revert', c, [ent(entries), B(c.tracked), B(c.onDisk)].join(' '));
}

const rows = [];
const emit = c => rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
// fixed boundaries first: every incoming count text, every merge stderr part alone, every revert / unstage fact combination
const H = hexString(40), U = hexString(40);
const pullBase = {attached: true, upstream: U, noUpstream: true, lines: [], merging: false, head: H, expHead: H, expUp: U, incCode: 0, incOut: '3', ancCode: 0,
  mergeCode: 1, mergeErr: '', after: ''};
const pullText = c => [B(c.attached), T(c.upstream), list(c.lines), B(c.merging), T(c.head), T(c.expHead), T(c.expUp), c.incCode, T(c.incOut), c.ancCode,
  c.mergeCode, T(c.mergeErr), T(c.after)].join(' ');
for (const incOut of COUNT) for (const incCode of [0, 1]) { const c = {...pullBase, incOut, incCode, mergeCode: 0, after: pad(U)}; emit(await make('pull', c, pullText(c))); }
for (const mergeErr of ERR_PARTS) { const c = {...pullBase, mergeErr}; emit(await make('pull', c, pullText(c))); }
for (const ancCode of [0, 1, 2, -1, 128]) { const c = {...pullBase, ancCode}; emit(await make('pull', c, pullText(c))); }
for (const line of ['u x', '1 x', '2 x', 'u', '1', 'ux', '# x']) { const c = {...pullBase, lines: ['# a', line, '1 y'].slice(chance(0.5) ? 1 : 0)}; emit(await make('pull', c, pullText(c))); }
for (const sp of SPACE) { const c = {...pullBase, head: sp + H + sp, mergeCode: 0, after: sp}; emit(await make('pull', c, pullText(c))); }
for (const n of [0, 1, 2]) for (const tracked of [true, false]) for (const onDisk of [true, false]) for (const stage of [0, 1]) {
  const c = {entries: many(n, () => ({stage, mode: '100644', sha: H})), tracked, onDisk};
  emit(await make('revert', c, [ent(c.entries), B(tracked), B(onDisk)].join(' ')));
}
for (const old of [undefined, '', 'o']) for (const hasHead of [true, false]) {
  const c = {path: 'p', old, hasHead};
  emit(await make('unstage', c, [T('p'), OT(old), B(hasHead)].join(' ')));
}
for (const old of [undefined, '', 'o']) for (const oldIndexed of [true, false]) for (const oldOnDisk of [true, false]) {
  const c = {path: 'p', old, entries: [], version: undefined, current: '', oldIndexed, oldOnDisk};
  emit(await make('stage', c, [T('p'), ent([]), OT(undefined), T(''), OT(old), B(oldIndexed), B(oldOnDisk)].join(' ')));
}
const kinds = [[0.40, pullCase], [0.52, pushCase], [0.66, indexCase], [0.74, allCase], [0.86, stageCase], [0.92, unstageCase], [1.01, revertCase]];
for (let i = 0, total = Number(values.random); i < total; i++) {
  const r = rnd();
  emit(await kinds.find(([p]) => r < p)[1]());
}
process.stdout.write(rows.join('\n') + '\n');
