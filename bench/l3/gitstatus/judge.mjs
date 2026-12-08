// LMAP-US judge: Lair src/backend/git-changes.ts at f332d96f1 (statusEntries, list cut / picks, commit outside check, push / fetch remote picks,
// readBadge line, remote branch names, renamePairs, indexEntries / headEntry / attributes, read kind), exact line cuts run as Lair with fake host
// results (git output text is the scenario). Output rows: spec<TAB>lair<TAB>packet, packet = "<tag> <kind> <fields>".
// Known differences (the spec lane is the same Lair cuts with the one change named):
//   KD2 remote branch names sort by UTF-16 units in Lair, by bytes in the port (U+E000..U+FFFF next to astral characters).
//   KD3 counts above 10^15 saturate at 10^15 (Lair keeps the float).
//   KD4 only ASCII white space is trimmed (JS trim also strips Unicode spaces).
//   KD5 `rel` of a path outside `folderRel/` is "" (Lair slices garbage; the host contract is that every path is under the folder).
//   KD6 malformed status records are skipped (Lair throws on a short `1` / `2` / `u` record, or keeps a one-letter XY).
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
const GC = 'src/backend/git-changes.ts', PIN = 'f332d96f1';
const read = path => source
  ? readFileSync(join(source, path), 'utf8')
  : execFileSync('git', ['-C', process.env.LAIR_REPO || join(homedir(), 'Projects/lair'), 'show', `${PIN}:${path}`],
    {encoding: 'utf8', stdio: ['ignore', 'pipe', 'pipe'], maxBuffer: 1 << 26});
const lines = read(GC).split('\n');
const cut = (a, b = a) => lines.slice(a - 1, b).join('\n');
const CUTS = [[335, 346], [502, 546], [569, 570], [587, 587], [590, 590], [592, 592], [606, 606], [610, 610], [624, 625], [627, 627], [651, 651], [657, 657],
  [829, 829], [831, 831], [833, 833], [835, 837], [739, 751], [779, 779], [790, 794], [936, 949], [1001, 1010], [1012, 1021], [1024, 1032], [1052, 1053], [1057, 1059]];
if (values['print-cuts']) {
  console.log(JSON.stringify(CUTS.map(([a, b]) => [GC, cut(a, b)])));
  process.exit(0);
}
const expect = (n, text) => { if (!lines[n - 1].includes(text)) throw new Error(`line ${n} is not ${text}`); };
expect(335, 'function splitFields'); expect(502, 'private statusEntries'); expect(569, "const head = raw.toString"); expect(587, 'const remotes = remote.code');
expect(590, 'const shown = entries.slice(0, LIST_LIMIT)'); expect(592, 'const countable'); expect(606, "entry.group === 'unstaged' && entry.kind !== 'conflict'");
expect(610, 'dropped: entries.length - shown.length'); expect(624, 'if (repo.folderRel)'); expect(625, 'const outside = paths.filter'); expect(627, 'outside.slice(0, 5).join');
expect(651, 'remote = configured.stdout'); expect(657, 'const chosen'); expect(829, "upstream.remote !== '.'"); expect(831, 'push.remote &&'); expect(833, 'if (!targets.length)');
expect(835, 'names.length === 1'); expect(837, 'const usable'); expect(739, 'const current'); expect(751, 'return badge'); expect(779, 'const longest'); expect(790, 'const remoteBranches');
expect(794, '.slice(0, 2000)'); expect(936, 'private async renamePairs'); expect(1001, 'private async indexEntries'); expect(1012, 'private async headEntry'); expect(1024, 'private async attributes');
expect(1052, 'const conflict'); expect(1057, 'const kind'); expect(1059, "!stage0 ? 'deleted'");
const STAMP = /shown\.filter\((entry => .*?)\)\.map\(async/.exec(cut(606))[1];
const FIRST5 = "outside.slice(0, 5).join('\\n')";
if (!cut(627).includes(FIRST5)) throw new Error('line 627 first-five pick moved');
const SORT = '(a.name < b.name ? -1 : a.name > b.name ? 1 : 0)';
if (!cut(790, 794).includes(SORT)) throw new Error('remote branch sort moved');
const REL = 'path.slice(repo.folderRel.length + 1)';
if (!cut(502, 546).includes(REL)) throw new Error('rel moved');

// ---- the Lair functions, once as Lair and once as the spec (same lines, the named change) ----
const methods = [cut(502, 546), cut(936, 949), cut(1001, 1010), cut(1012, 1021), cut(1024, 1032)].join('\n').replace(/private async /g, 'async ').replace(/private /g, '');
function build(spec) {
  let body = cut(335, 346) + '\n';
  let m = methods;
  if (spec) m = m.replace(REL, 'relSpec(path, repo.folderRel)');
  body += `class Core {\n${m}\n}\n`;
  body += `const shownOf = (entries, LIST_LIMIT, COUNT_FILES) => { ${cut(590)}\n ${cut(592)}\n return { shown, countable }; };\n`;
  body += `const stampPick = ${STAMP};\n`;
  body += `const glanceOf = (raw, entries) => { ${cut(569, 570)} };\n`;
  body += `const remoteList = remote => { ${cut(587)} return remotes; };\n`;
  body += `const upstreamRemote = (configured, upstream) => { let remote; ${cut(651)} return remote; };\n`;
  body += `const outsideOf = (paths, repo) => { if (repo.folderRel) { ${cut(625)}\n if (outside.length) return { count: outside.length, first: ${FIRST5} }; } return { count: 0, first: '' }; };\n`;
  body += `const choose = remotes => { ${cut(657)} return chosen; };\n`;
  body += `const fetchPick = (upstream, push, names) => { const targets = []; ${cut(829)}\n ${cut(831)}\n ${cut(833)}\n ${cut(835, 837)}\n return usable; };\n`;
  body += `const badgeOf = async (result, folder, badgeUnpushed) => { ${cut(739, 751)} };\n`;
  let branches = cut(790, 794);
  if (spec) branches = branches.replace(SORT, 'byteLess(a.name, b.name)');
  body += `const branchesOf = (names, remoteRefs) => { ${cut(779)}\n ${branches}\n return remoteBranches; };\n`;
  body += `const readKind = (entries, group, work, head) => { ${cut(1052, 1053)}\n ${cut(1057, 1059)}\n return kind; };\n`;
  body += 'return { Core, shownOf, stampPick, glanceOf, remoteList, upstreamRemote, outsideOf, choose, fetchPick, badgeOf, branchesOf, readKind };';
  const code = stripTypeScriptTypes(`(function (Number, runGit, gitProblem, PROBLEM, relSpec, byteLess) {\n${body}\n})`);
  return new Function('return ' + code)();
}
const byteLess = (a, b) => Buffer.compare(Buffer.from(a), Buffer.from(b));
const relSpec = (path, folder) => (folder === '' ? path : path.startsWith(folder + '/') ? path.slice(folder.length + 1) : '');
const numSpec = v => Math.min(globalThis.Number(v), 1e15);
let stdout = Buffer.alloc(0);
const runGit = async () => ({code: 0, stdout});
const gitProblem = () => new Error('git problem');
const lairLane = build(false)(globalThis.Number, runGit, gitProblem, {}, relSpec, byteLess);
const specLane = build(true)(numSpec, runGit, gitProblem, {}, relSpec, byteLess);
const asciiTrim = function () { return this.replace(/^[ \t\n\v\f\r]+/, '').replace(/[ \t\n\v\f\r]+$/, ''); };
const nativeTrim = String.prototype.trim;
const withAsciiTrim = f => { String.prototype.trim = asciiTrim; try { return f(); } finally { String.prototype.trim = nativeTrim; } };

// ---- packet tokens and rendering ----
const hex = s => 'x' + Buffer.from(s, 'utf8').toString('hex');
const T = s => hex(s), O = s => (s === undefined || s === null ? '-' : hex(s)), B = v => (v ? '1' : '0');
const L = (list, f) => [String(list.length), ...list.map(f)].join(' ');
const big = n => (n === undefined ? '-' : BigInt(n).toString());
const MARKS = {U: 'untracked', A: 'added', D: 'deleted', M: 'modified', R: 'renamed', '!': 'conflict'};
const entryRow = e => ['e', T(e.path), T(e.rel), e.group, e.kind, MARKS[e.mark], B(e.untracked), B(!!e.submodule), O(e.oldPath), O(e.oldRel), O(e.stamp)].join(' ');

async function statusRun(lane, raw, folder, limit, trimmed, glanceRaw = raw) {
  const run = async () => {
    const core = new lane.Core();
    const {entries, track} = core.statusEntries(Buffer.from(raw, 'utf8'), {folderRel: folder});
    const {shown, countable} = lane.shownOf(entries, limit, 200);
    const glance = lane.glanceOf(Buffer.from(glanceRaw, 'utf8'), entries);
    const out = entries.map(entryRow);
    out.push(['t', O(track.upstream), big(track.ahead), big(track.behind)].join(' '));
    out.push(['g', O(glance.branch), glance.changed].join(' '));
    out.push(['c', shown.length, entries.length - shown.length].join(' '));
    shown.forEach((e, i) => out.push(['p', i, B(countable.includes(e)), B(lane.stampPick(e))].join(' ')));
    return out.join('\n');
  };
  return trimmed ? withAsciiTrim(run) : run();
}

// ---- random ----
let state = Number(values.seed) * 2654435761 >>> 0 || 1;
const rnd = () => { state ^= state << 13; state >>>= 0; state ^= state >>> 17; state ^= state << 5; state >>>= 0; return state / 4294967296; };
const pick = list => list[Math.floor(rnd() * list.length)];
const chance = p => rnd() < p;
const int = n => Math.floor(rnd() * n);
const many = (n, f) => Array.from({length: n}, f);
const hexString = n => many(n, () => '0123456789abcdef'[int(16)]).join('');

const FOLDERS = ['', '', 'sub', 'a b', 'ü', 'a/b', '한'];
const LEAVES = ['a.txt', 'b/c.txt', 'dir/', 'ü.txt', '한 글.md', '😀', 'x y', 'sp  ace', 'é/ø', '-dash', 'n l', 'q\nr', '.hidden', 'a', 'b', 'c/d/e'];
const inPath = folder => (folder ? folder + '/' : '') + pick(LEAVES);
const anyPath = folder => (folder && chance(0.08) ? pick(['other/x', folder, folder + 'x/y', 'zz']) : inPath(folder));
const XY = ['M.', '.M', 'MM', 'A.', '.A', 'D.', '.D', 'AM', 'AD', 'R.', 'RM', 'C.', 'CM', 'T.', '.T', 'MD', 'DD', 'UU', '..', '.R', 'MR', 'RR'];
const hash = () => hexString(40);

function statusRecords(folder, extreme) {
  const records = [];
  const kd = new Set();
  const n = int(extreme ? 14 : 8);
  if (chance(0.7)) records.push('# branch.oid ' + hash());
  if (chance(0.6)) records.push('# branch.head ' + pick(['main', '(detached)', 'feat/ü', 'a b', 'x\ny', 'x y', '', 'x\r']));
  if (chance(0.5)) records.push('# branch.upstream ' + pick(['origin/main', 'origin/ü', 'a b', 'x\ry', 'x ', '', 'o\nx']));
  if (chance(0.5)) {
    const abs = pick(['+3 -4', '+0 -0', '+12 -0', '+3 -', '+ -4', '+3  -4', '+3 -4x', '+a -4', '3 -4', '+99999999999999999999 -2', '+1 -99999999999999999999', '+007 -008', '+3 x4', '+3 +4']);
    records.push('# branch.ab ' + abs);
    if (/\d{16}/.test(abs)) kd.add('KD3');
  }
  if (chance(0.15)) records.push('# other line');
  for (let i = 0; i < n; i++) {
    const path = anyPath(folder);
    if (folder && !path.startsWith(folder + '/')) kd.add('KD5');
    const r = rnd();
    if (r < 0.2) records.push('? ' + path);
    else if (r < 0.55) records.push(`1 ${pick(XY)} ${pick(['N...', 'S.M.', 'SCMU'])} 100644 100644 100644 ${hash()} ${hash()} ${path}`);
    else if (r < 0.75) {
      const old = chance(0.15) ? '' : anyPath(folder);
      if (folder && old && !old.startsWith(folder + '/')) kd.add('KD5');
      records.push(`2 ${pick(XY)} ${pick(['N...', 'S...'])} 100644 100644 100644 ${hash()} ${hash()} ${pick(['R100', 'C75', 'R', 'C', 'X1', 'Rx', ''])} ${path}`, old);
    } else if (r < 0.85) records.push(`u ${pick(['UU', 'AA', 'DU'])} N... 100644 100644 100644 100644 ${hash()} ${hash()} ${hash()} ${path}`);
    else if (r < 0.93) records.push('');
    else records.push(pick(['! ignored', 'x', 'zz yy']));
  }
  return {records, kd};
}
const MALFORMED = [['1 M. N... 100644'], ['1 M. N... 100644 100644 100644 ' + 'a'.repeat(40) + ' ' + 'b'.repeat(40)], ['1 M N... 100644 100644 100644 ' + 'a'.repeat(40) + ' ' + 'b'.repeat(40) + ' p'],
  ['1 ', ''], ['2 R. N... 100644 100644 100644 ' + 'a'.repeat(40) + ' ' + 'b'.repeat(40) + ' R100', 'old'], ['2 R N... 100644 100644 100644 ' + 'a'.repeat(40) + ' ' + 'b'.repeat(40) + ' R100 p', 'old'],
  ['u UU N... 100644 100644 100644 100644 ' + 'a'.repeat(40)], ['2 R.'], ['1']];

async function statusCase() {
  if (chance(0.012)) {
    // more than 200 untracked entries: the line-count pick stops at 200
    const folder = pick(['', 'sub']);
    const recs = ['# branch.head main', ...many(210 + int(60), i => '? ' + (folder ? folder + '/' : '') + 'f' + i + (i % 7 === 0 ? '/' : ''))];
    const raw = recs.join('\0'), limit = pick([5000, 205, 500]);
    return finish(await statusRun(specLane, raw, folder, limit, true), await statusRun(lairLane, raw, folder, limit, false), [], `status ${T(raw)} ${T(folder)} ${limit}`);
  }
  const folder = pick(FOLDERS);
  const limit = pick([0, 1, 2, 3, 5, 500, 5000, 1 + int(12)]);
  const {records, kd} = statusRecords(folder, chance(0.15));
  let spec, lair, kds = [...kd];
  if (chance(0.12)) {
    // malformed record: the spec lane sees the list without it (the record and the record it would consume as old path)
    const bad = pick(MALFORMED);
    let at = int(records.length + 1);
    // a `2` header consumes the next record as its old path: the bad record must not land in that slot
    while (at > 0 && records[at - 1].startsWith('2 ')) at = int(records.length + 1) % at;
    const withBad = [...records.slice(0, at), ...bad, ...records.slice(at)];
    const without = [...records.slice(0, at), ...records.slice(at)];
    // a malformed `2` record consumes the next record as its old path in the port: drop that record too
    // the port's head scan reads every NUL record on its own: the consumed record still counts there
    const forGlance = [...without];
    if (bad[0].startsWith('2 ') && bad.length === 1 && at < records.length) without.splice(at, 1);
    const rawBad = withBad.join('\0'), rawGood = without.join('\0');
    spec = await statusRun(specLane, rawGood, folder, limit, true, forGlance.join('\0'));
    try { lair = await statusRun(lairLane, rawBad, folder, limit, false); } catch { lair = 'THROW'; }
    if (spec !== lair) kds.push('KD6');
    return finish(spec, lair, kds, `status ${T(rawBad)} ${T(folder)} ${limit}`);
  }
  const raw = records.join('\0') + (chance(0.5) ? '\0' : '');
  spec = await statusRun(specLane, raw, folder, limit, true);
  lair = await statusRun(lairLane, raw, folder, limit, false);
  return finish(spec, lair, kds, `status ${T(raw)} ${T(folder)} ${limit}`);
}

function finish(spec, lair, kds, packet) {
  const differ = spec !== lair;
  if (differ && !kds.length) throw new Error(`Unexplained spec/Lair difference\n${packet}\n--spec--\n${spec}\n--lair--\n${lair}`);
  return {spec, lair, tag: differ ? [...new Set(kds)].join('+') : '-', packet};
}

const PADS = ['', '', ' ', '\t', '\r', '  ', ' ', '　', '﻿', ' ', ' ', '\v'];
const REMOTES = ['origin', 'up', 'a', 'b/c', 'ü', '😀', 'origin2', 'o'];
async function namesCase() {
  const lns = many(int(5), () => pick(PADS) + (chance(0.15) ? '' : pick(REMOTES)) + pick(PADS));
  const raw = lns.join(chance(0.2) ? '\r\n' : '\n') + (chance(0.5) ? '\n' : '');
  const configured = pick(['', '', ' origin\n', ' x', '  ', 'r', '﻿']);
  const upstream = pick(['origin/main', ' up/x ', 'noslash', '', '/lead', 'ü/한', ' z/y', ' ', 'a/b/c']);
  const run = lane => {
    const remote = {code: 0, stdout: Buffer.from(raw, 'utf8')};
    const list = lane.remoteList(remote);
    const up = lane.upstreamRemote({stdout: Buffer.from(configured)}, {stdout: Buffer.from(upstream)});
    return list.map(x => 'n ' + T(x)).concat(['u ' + T(up)]).join('\n');
  };
  const spec = withAsciiTrim(() => run(specLane)), lair = run(lairLane);
  return finish(spec, lair, ['KD4'], `names ${T(raw)} ${T(configured)} ${T(upstream)}`);
}

const FOLDER_PATHS = ['a', 'a/b', 'a/', 'ab', 'ab/c', 'other', 'sub', 'sub/x', 'subx/y', 'sub/', '', 'ü', 'ü/x', 'üx'];
async function outsideCase() {
  const folder = pick(['', 'sub', 'a', 'ü', 'a b']);
  const paths = many(int(9), () => pick(FOLDER_PATHS.concat(['a b/c', 'sub//x'])));
  const out = lairLane.outsideOf(paths, {folderRel: folder});
  const spec = specLane.outsideOf(paths, {folderRel: folder});
  const text = r => 'o ' + r.count + '\n' + r.first.split('\n').map(T).join('\n');
  return finish(text(spec), text(out), [], `outside ${T(folder)} ${L(paths, T)}`);
}

async function pushCase() {
  const remotes = many(int(4), () => pick(['origin', 'up', 'a', 'Origin', 'origin2', 'x']));
  const render = lane => (remotes.length === 0 ? 'none' : (c => (c ? 'remote ' + T(c) : 'ambiguous'))(lane.choose(remotes)));
  return finish(render(specLane), render(lairLane), [], `push ${L(remotes, T)}`);
}

async function fetchCase() {
  const up = pick([undefined, undefined, '.', 'origin', 'x/y', '-bad', '']);
  const push = pick([undefined, undefined, '', 'origin', 'o2', '-p', up]);
  const names = many(int(4), () => pick(['origin', 'up', '-n', 'a']));
  const render = lane => 'f ' + lane.fetchPick(up === undefined ? undefined : {remote: up}, {remote: push}, names).map(T).join(' ');
  return finish(render(specLane), render(lairLane), [], `fetch ${O(up)} ${O(push)} ${L(names, T)}`);
}

async function badgeCase() {
  const lns = [];
  if (chance(0.2)) lns.push(pick(['', 'x', '# nope']));
  const f = [pick(['*', '*', '*', ' *', '**', '']), pick(['refs/heads/main', 'main', 'refs/heads/', '', 'refs/heads/ü', 'refs/heads/refs/heads/x']),
    pick(['', 'origin/main', 'u']), pick(['', 'gone', '[ahead 2]', '[ahead 2, behind 3]', '[behind 4]', 'x ahead 5 behind 6', 'ahead  7', 'ahead 99999999999999999999 behind 1', 'behind 0', '[gone]']),
    pick(['', 'refs/remotes/origin/x', 'refs/heads/y', 'refs/remotes/', 'refs/remote/x']), pick(['', 'gone', '[ahead 9]', 'ahead 3', '[behind 1]'])];
  const keep = pick([6, 6, 6, 5, 4, 3, 2, 1]);
  lns.push(f.slice(0, keep).join('\0'));
  if (chance(0.2)) lns.push(f.join('\0'));
  const raw = lns.join('\n');
  const render = async (lane, num) => {
    let asked;
    const b = await lane.badgeOf({stdout: Buffer.from(raw, 'utf8')}, '/w', async (_folder, branch, push) => { asked = {branch, push}; return undefined; });
    if (!('ahead' in b) && !('unpushed' in b) && !asked) {
      // no current branch line: ok without counts
      const none = !raw.split('\n').map(line => line.split('\0')).some(fields => fields[0] === '*');
      if (none) return 'none';
    }
    return ['b', B('ahead' in b), big(b.ahead ?? 0), big(b.behind ?? 0), B('unpushed' in b && !asked), big(asked ? 0 : b.unpushed ?? 0), B(!!asked), T(asked ? asked.branch : ''), B(!!asked && asked.push !== undefined), T(asked && asked.push !== undefined ? asked.push : '')].join(' ');
  };
  return finish(await render(specLane), await render(lairLane), ['KD3'], `badge ${T(raw)}`);
}

const NAMES16 = ['main', 'ü', 'feat/x', 'feat/y', 'a', 'a/b', '', '😀', 'x', '😀x', 'dev'];
async function branchesCase() {
  const names = many(int(5), () => pick(['origin', 'up', 'a', 'a/b', 'ü', '😀', 'o']));
  const nrefs = chance(0.05) ? 2001 + int(40) : int(8);
  const refs = many(nrefs, i => ({ref: (nrefs > 100 || chance(0.9)) ? 'refs/remotes/' + pick(names.concat(['origin', 'zz'])) + '/' + (nrefs > 100 ? 'b' + String(i % 2500).padStart(4, '0') : pick(NAMES16)) : pick(['origin/x', 'ü', 'x']),
    oid: hexString(chance(0.5) ? 40 : 64), symref: nrefs <= 100 && chance(0.15) ? 'refs/remotes/origin/main' : ''}));
  const render = (lane, tail) => 'r ' + lane.branchesOf(names, refs).map(r => `${T(r.name)} ${T(r.remote)} ${r.oid}`).join(' ');
  const spec = render(specLane), lair = render(lairLane);
  return finish(spec, lair, ['KD2'], `rbranches ${L(refs, r => `${T(r.ref)} ${T(r.oid)} ${T(r.symref)}`)} ${L(names, T)}`);
}

async function runText(lane, method, raw, ...args) {
  stdout = Buffer.from(raw, 'utf8');
  return new lane.Core()[method]('git', {top: '/w', folderRel: '', head: 'h'}, ...args);
}
const RW = ['R100', 'R', 'C75', 'C', 'M', 'A', 'R1x', 'x', ''];
const RP = ['a', 'b', 'c', 'ü', 'a b', '', 'd/e'];
async function renamesCase() {
  const recs = [];
  for (let i = int(5); i > 0; i--) {
    if (chance(0.7)) recs.push(pick(RW), pick(RP), pick(RP));
    else recs.push(pick(RP));
  }
  const raw = recs.join('\0');
  const render = async lane => [...(await runText(lane, 'renamePairs', raw))].map(([n, o]) => 'r ' + T(n) + ' ' + T(o)).join('\n');
  return finish(await render(specLane), await render(lairLane), [], `renames ${T(raw)}`);
}

const SHAS = () => chance(0.6) ? hexString(40) : pick([hexString(64), hexString(39), hexString(65), hexString(40).toUpperCase(), hexString(50)]);
const IPATHS = ['a', 'a b', 'ü', 'x\ny', 'd/e', ''];
async function indexCase() {
  const path = pick(IPATHS);
  const recs = many(int(5), () => [pick(['100644', '100644', '10064', '1006444', '0100644']), ' ', SHAS(), pick([' 0', ' 1', ' 2', ' 3', ' x', ' ', '0']), pick(['\t', '\t', ' ']),
    chance(0.7) ? path : pick(IPATHS)].join(''));
  const raw = recs.join('\0');
  const render = async lane => (await runText(lane, 'indexEntries', raw, path)).map(e => `i ${e.mode} ${e.sha} ${e.stage}`).join('\n');
  return finish(await render(specLane), await render(lairLane), [], `index ${T(raw)} ${T(path)}`);
}
async function headCase() {
  const path = pick(IPATHS);
  const recs = many(int(5), () => [pick(['100644', '040000', '12345', '1006444']), ' ', pick(['blob', 'tree', 'commit', 'b_1', '', 'bl-ob', 'Ab9', 'ü']), ' ', SHAS(), pick(['\t', '\t', ' ']),
    chance(0.7) ? path : pick(IPATHS)].join(''));
  const raw = recs.join('\0');
  const render = async lane => { const h = await runText(lane, 'headEntry', raw, path); return h ? `h ${h.mode} ${h.sha}` : 'none'; };
  return finish(await render(specLane), await render(lairLane), [], `head ${T(raw)} ${T(path)}`);
}
async function attrsCase() {
  const parts = [];
  for (let i = int(7); i > 0; i--) parts.push('p', pick(['filter', 'ident', 'working-tree-encoding', 'diff', 'text', 'filter', 'diff']), pick(['', 'unspecified', 'unset', 'set', 'lfs', 'binary', 'unset']));
  if (chance(0.3)) parts.push(...pick([['p'], ['p', 'filter'], ['']]));
  const raw = parts.join('\0');
  const render = async lane => { const a = await runText(lane, 'attributes', raw, 'p'); return `a ${B(a.blocked)} ${B(a.binary)}`; };
  return finish(await render(specLane), await render(lairLane), [], `attrs ${T(raw)}`);
}
async function readkCase() {
  const stages = many(int(4), () => pick([0, 0, 1, 2, 3]));
  const unstaged = chance(0.5), work = chance(0.6), head = chance(0.6);
  const render = lane => lane.readKind(stages.map(stage => ({stage})), unstaged ? 'unstaged' : 'staged', unstaged ? {exists: work} : undefined, unstaged ? null : (head ? {mode: 'm'} : null));
  return finish('k ' + render(specLane), 'k ' + render(lairLane), [], `readk ${L(stages, String)} ${B(unstaged)} ${B(work)} ${B(head)}`);
}

const rows = [];
const total = Number(values.random);
const kinds = [[0.34, statusCase], [0.40, namesCase], [0.46, outsideCase], [0.52, pushCase], [0.58, fetchCase], [0.70, badgeCase], [0.78, branchesCase],
  [0.84, renamesCase], [0.89, indexCase], [0.94, headCase], [0.98, attrsCase], [1.01, readkCase]];
for (let i = 0; i < total; i++) {
  const r = rnd();
  const c = await kinds.find(([p]) => r < p)[1]();
  rows.push([JSON.stringify(c.spec), JSON.stringify(c.lair), `${c.tag} ${c.packet}`].join('\t'));
}
process.stdout.write(rows.join('\n') + '\n');
