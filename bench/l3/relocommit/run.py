#!/usr/bin/env python3
"""LMAP-TZ / LMAP-ZS runner: generated cases (boundaries + control characters + random) judged by Node on the exact Lair dc75b4738 source lines of
project-relocate/commit.ts (inside filter, settings conflict, archive picks, abandon tables, repo groups, repair output cut,
session id union, folder filter, rule-target remap, mapWorktree, recover); hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = 'dc75b4738'
COMMIT_TS = 'src/backend/project-relocate/commit.ts'
SCOPE_TS = 'src/backend/project-relocate/scope.ts'
MAP_TS = 'src/backend/project-relocate/map.ts'
PATHCMP = 'src/backend/path-compare.ts'
# Whole files copied as they are, by sha256.
WHOLE_SHA = {PATHCMP: '787d093891684bea64f7589641d86920e3f384c9360df696af20e477176d3632',
             MAP_TS: '1b57f2dba81dbe4781ef1b85bc40538bb8bee98947a8407d85df0144e84686ec'}

PREAMBLE = r'''import { samePath, withinPath as realWithinPath } from './src/backend/path-compare.ts';
import { createPathMap as realMap } from './src/backend/project-relocate/@MAP@.ts';
type WorktreeRecord = any; type RelocateJob = any; type PathMap = any;
class WireError extends Error { w: any; constructor(w: any, text?: string) { super(text ?? w.key); this.w = w; } }
const wire = (key: string, args?: any) => ({ key, args });
let have = new Set<string>();
let renames: string[] = [];
let renameFails = false;
const lstatSync = (p: string, _o?: any) => have.has(p) ? { isDirectory: () => true } : undefined;
const renameSync = (a: string, b: string) => { renames.push(a + '>' + b); if (renameFails) throw new Error('rename'); };
const bytes = (s: string) => Buffer.byteLength(s, 'utf8');
const asciiTrim = (x: string) => x.replace(/^[ \t\n\v\f\r]+|[ \t\n\v\f\r]+$/g, '');
// KD-5: the cut is in UTF-16 units but a character that would straddle it is dropped whole
const cutSpec = (x: string | undefined) => { if (x === undefined) return undefined; const units = [...x]; let n = 0; let end = 0; for (const ch of units) { if (n + ch.length > 500) break; n += ch.length; end += ch.length; } return x.slice(0, end); };
const KEYS: any = { 'wireWork.relocate.recovered': 'recovered', 'wireWork.rename.recoveredRenamed': 'recovered-renamed', 'wireWork.relocate.rollbackIncomplete': 'rollback-incomplete',
  'wireWork.rename.recoverLocate': 'recover-locate', 'wireWork.rename.recoverKept': 'recover-kept', 'wireWork.rename.recoverRolledBack': 'recover-rolled-back', 'wireWork.relocate.rolledBack': 'rolled-back' };
'''
WITHIN_TS = 'const withinPath = realWithinPath;\nconst createPathMap = realMap;\n'
WITHIN_SPEC = ("const withinPath = (a: string, b: string) => bytes(a) <= 1000000 && bytes(b) <= 1000000 && a.startsWith('/') && b.startsWith('/') && realWithinPath(a, b);\n"
               "const createPathMap = (f: string, t: string) => { const m = realMap(f, t); return (p: string) => (bytes(f) > 1000000 || bytes(t) > 1000000 || bytes(p) > 1000000) ? p : m(p); };\n")

# the wrappers: each holds the exact commit.ts lines named in @NAME@ (see RANGES)
WRAPPERS = r'''
export function insideBlock(deps: any, plan: any) {
  const { from, to } = plan;
  let release: any; let held: string[] = [];
  deps = { ...deps, holdAdmin: (p: string[]) => { held = p; return () => {}; } };
  @INSIDE@
  return { records, held };
}
export function mapBlock(from: string, to: string, records: any[]) {
  const map = createPathMap(from, to);
  return records.map(record => mapWorktree(record, map));
}
export function settingsBlock(from: string, to: string, keys: string[]) {
  const deps = { worktreeSettingsKeys: () => keys };
  const map = createPathMap(from, to);
  try { @SETTINGS@ } catch { return true; }
  return false;
}
export function firstBlock(first: any[]) {
  const plan = { projectId: 'p', planId: 'x' }; const from = '/a'; const to = '/b'; const renaming = false;
  const conflict = (): WireError => new WireError(wire('conflict'));
  try { @FIRSTCONFLICT@ } catch { return { conflict: true, keep: [] as number[] }; }
  @JOB@
  return { conflict: false, keep: job.archives.map((a: any) => Number(a.to.slice(1))) };
}
export function mergeBlock(jobFrom: string[], again0: any[]) {
  const job: any = { archives: jobFrom.map(f => ({ from: f, to: 'old', done: false })) };
  const pairs: any[] = []; const dataDir = 'd';
  const deps = { vault: { archiveMoves: (_p: any) => again0 } };
  const conflict = (): WireError => new WireError(wire('conflict'));
  const start = job.archives.length;
  try { @MERGE@ } catch { return { conflict: true, keep: [] as number[] }; }
  return { conflict: false, keep: job.archives.slice(start).map((a: any) => Number(a.to.slice(1))) };
}
export function repairBlock(from: string, to: string, records: any[], unmanaged: any[]) {
  const map = createPathMap(from, to);
  const plan = { unmanagedWorktrees: unmanaged };
  @REPOS@
  let repairRan = false;
  @UNMAN@
  @RAN@
  return { repos, repairRan };
}
export function repairOut(raw: string) {
  const result: any = { failed: { out: raw } };
  @OUT@
  return out;
}
export function sessionBlock(planIds: string[], records: any[]) {
  const plan = { sessionIds: planIds };
  @IDS@
  return [...ids];
}
export function folderBlock(from: string, folders: any[]) {
  const deps = { folders: new Map(folders.map((f: any, i: number) => ['k' + i, { path: f.path === null ? undefined : f.path, idx: i }])) };
  @FOLDERS@
  return folderOriginals.map((f: any) => f.idx);
}
export function ruleBlock(from: string, to: string, keys: string[]) {
  const map = createPathMap(from, to);
  const o: any = {}; keys.forEach((k, i) => { o[k] = i; });
  const deps = { ruleTargets: () => o };
  @RULES@
  if (nextTargets === undefined) return undefined;
  return { keys: Object.keys(nextTargets), sources: Object.values(nextTargets) as number[] };
}
export function abandonRun(c: any) {
  const dataDir = 'd'; const from = '/f'; const to = '/t'; const renaming = c.mode === 'rename';
  have = new Set([...(c.toPresent ? [to] : []), ...(c.fromPresent ? [from] : [])]); renames = []; renameFails = c.reverseFails;
  const job: any = { stage: c.stage, archives: [] };
  let removed = false;
  const rollbackArchives = (_job: any) => Array.from({ length: c.failures }, (_: unknown, i: number) => 'f' + i);
  const removeJob = (_d: string) => { removed = true; };
  @ABANDON_RENAME@
  @ABANDON@
  let thrown: any;
  try { if (renaming) abandonRename(new Error('orig')); else abandon(new Error('orig'), c.repairKept === true); } catch (x) { thrown = x; }
  const key = thrown?.w?.key;
  let label: string;
  if (renaming) {
    if (key === 'wireWork.rename.locateNeeded') label = 'locate-needed';
    else if (key === 'wireWork.rename.rollbackFailed') label = 'rename-rollback-failed';
    else if (key === 'wireWork.relocate.archiveRollbackFailed') label = (c.stage === 'linking' || c.stage === 'links') ? 'locate-kept' : 'rollback-kept';
    else label = thrown instanceof Error && !(thrown instanceof WireError) ? 'rethrow-clean' : 'unexpected';
  } else if (key === 'wireWork.relocate.archiveRollbackFailed') label = String(thrown.w.args.reason).includes('dbFailedRepairKept') ? 'rollback-failed-repair-kept' : 'rollback-failed';
  else label = key === 'wireWork.relocate.dbFailedRepairKept' ? 'repair-kept' : 'original';
  return { label, removed, renamed: renames.length > 0 };
}
export function recoverRun(c: any) {
  let removed = false; let label = ''; let rollbacks = 0;
  have = new Set(); renames = []; renameFails = c.reverseFails;
  const job: any = { projectId: 'p', from: '/f', to: '/t', stage: 'archive', archives: [], ...(c.rename ? { rename: true } : {}) };
  const deps: any = { dataDirectory: () => 'd', readProjectPath: () => '/p', notify: (_t: string, i18n: any) => { label = KEYS[i18n.key] ?? i18n.key; } };
  const readJob = (_d: string) => job;
  const removeJob = (_d: string) => { removed = true; };
  const recoveryAction = (..._a: any[]) => c.action;
  const renameRecoveryAction = (..._a: any[]) => c.action;
  const rollbackArchives = (_j: any) => { rollbacks++; return Array.from({ length: c.failures }, (_: unknown, i: number) => 'f' + i); };
  @RECOVER_RENAME@
  @RECOVER@
  recover();
  return { label, removed, renamed: renames.length > 0, rollbacks };
}
'''
TAIL = ''
# (name, first line, last line, sha256 prefix of those lines each ended by '\n') in commit.ts at COMMIT.
RANGES = [
    ('INSIDE', 100, 102, '93e90c12dc5d550c'),
    ('SETTINGS', 114, 117, 'e12782e6ec7f577b'),
    ('FIRSTCONFLICT', 112, 112, 'f7d9889bc3bb10b5'),
    ('JOB', 120, 121, '1a9d9a646a4e441f'),
    ('ABANDON_RENAME', 125, 141, '948f7832e8073bef'),
    ('ABANDON', 170, 179, '64c14da9193e1aed'),
    ('MERGE', 184, 189, 'f9455458a6ede409'),
    ('REPOS', 200, 207, '9782b6afeb8ebc2d'),
    ('UNMAN', 213, 213, 'e3a98f22cb14781b'),
    ('RAN', 214, 214, 'a866d7e964df9790'),
    ('OUT', 218, 218, '0978479e0110d2c0'),
    ('IDS', 226, 227, '67dd5f65bd214084'),
    ('FOLDERS', 229, 229, '76c50dd4b22448a0'),
    ('RULES', 230, 231, '352461ce66d658d5'),
    ('MAPWT', 68, 80, 'f00ba537f021d694'),
    ('MESSAGEOF', 61, 61, '4966c376bddc3fb5'),
    ('PRESENT', 63, 63, '1748111fc1e4faba'),
    ('RECOVER_RENAME', 293, 326, 'be072595622c3b21'),
    ('RECOVER', 329, 353, '199f2ed8dcf54392'),
]
LIVE_RANGE = ('LIVE', 99, 99, 'd4f89ecac5a4d16f')     # scope.ts liveWorktree
MAP_IMPORT = ('MAP_IMPORT', 5, 5, 'c93c29adf5dc5b5d')  # map.ts: the withinPath import

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(f):
    if args.lair_copy:
        raw = (Path(args.lair_copy) / f).read_bytes()
    else:
        raw = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, check=True).stdout
    if f in WHOLE_SHA:
        got = hashlib.sha256(raw).hexdigest()
        assert got == WHOLE_SHA[f], (f, 'changed', got)
    return raw.decode()


def ranged(lines, spec):
    name, first, last, want = spec
    text = '\n'.join(lines[first - 1:last])
    got = hashlib.sha256((text + '\n').encode()).hexdigest()
    assert got.startswith(want), (name, f'lines {first}-{last} changed', got[:16])
    return text


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    ts_imports = lambda text: re.sub(r"from '(\.{1,2}/[^']+?)(?<!\.ts)'", r"from '\1.ts'", text)
    for f in (PATHCMP, MAP_TS):
        p = dst / f
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(ts_imports(lair_text(f)))
    # spec variant of map.ts: its withinPath import line replaced by one that demands absolute paths (KD-1)
    lines = lair_text(MAP_TS).split('\n')
    ranged(lines, MAP_IMPORT)
    lines[MAP_IMPORT[1] - 1] = ("import { withinPath as realWithinPath } from '../path-compare.ts';\n"
                                "const withinPath = (a: string, b: string) => a.startsWith('/') && b.startsWith('/') && realWithinPath(a, b);")
    (dst / MAP_TS).parent.joinpath('map_spec.ts').write_text(ts_imports('\n'.join(lines)))
    commit = lair_text(COMMIT_TS).split('\n')
    parts = {spec[0]: ranged(commit, spec) for spec in RANGES}
    live = ranged(lair_text(SCOPE_TS).split('\n'), LIVE_RANGE).replace('export ', '', 1)
    wrappers = spec_wrappers = WRAPPERS
    # spec variant of the repair output line, in our own words: ASCII trim (KD-3) and the whole-character cut (KD-5)
    spec_out = "const failedOut = result.failed?.out; const out = (failedOut === undefined ? undefined : cutSpec(asciiTrim(failedOut))) ?? '';"
    for name, *_ in RANGES:
        if f'@{name}@' in WRAPPERS:
            assert WRAPPERS.count(f'@{name}@') == 1, name
            wrappers = wrappers.replace(f'@{name}@', parts[name])
            spec_wrappers = spec_wrappers.replace(f'@{name}@', spec_out if name == 'OUT' else parts[name])
    assert '@OUT@' in WRAPPERS
    shared = '\n'.join([live, parts['MAPWT'], parts['MESSAGEOF'], parts['PRESENT']]) + '\n'
    (dst / 'commit_ts.ts').write_text(PREAMBLE.replace('@MAP@', 'map') + WITHIN_TS + shared + wrappers)
    (dst / 'commit_spec.ts').write_text(PREAMBLE.replace('@MAP@', 'map_spec') + WITHIN_SPEC + shared + spec_wrappers)
    return dst


# ---------------------------------------------------------------- cases
ABS = ['/w', '/w/a', '/w/a/b', '/w/a/b/c', '/n', '/n/b', '/o', '/x/y', '/w2', '/', '/w/', '/w/./a', '/w/a/../b', '/n/b/w', '/é/x', '/w/é']
FROMS = ['/w', '/w', '/w', '/w/a', '/w/', '/', 'rel', '', '/w/./a']
TOS = ['/n', '/n', '/n/b', '/', '/n/', '/w/a', 'rel2', '/o']
STAGES = ['started', 'renamed', 'archive', 'linking', 'links', 'db']
ACTIONS = ['finished', 'rollback', 'rollback-rename', 'locate', 'keep']
IDS = ['a', 'b', 'c', 'é', '한', 'Z', '10', '9', 'a1', 'B', 's-1', 's-2']


def rel(*texts):
    return any(not t.startswith('/') for t in texts)


def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def optx(v):
    return '-' if v is None else hx(v)


def lx(xs):
    return ' '.join([str(len(xs))] + [hx(x) for x in xs])


def gen_record(r, f, t, pool):
    pick = lambda: r.choice(pool + [f, t])
    manifest = pick() if r.random() < 0.4 else None
    return {'sourceRoot': pick(), 'dir': pick(), 'prepRoot': pick() if r.random() < 0.4 else None, 'managedDir': pick() if r.random() < 0.4 else None,
            'removed': r.random() < 0.25, 'kind': r.choice(['worktree', 'worktree', 'copy']), 'sessionIds': r.sample(IDS, r.choice([0, 0, 1, 2, 4])),
            'manifest': manifest, 'backup': pick() if manifest is not None and r.random() < 0.5 else None, 'log': pick() if r.random() < 0.3 else None}


def rec_paths(rs):
    return [x for r in rs for x in (r['sourceRoot'], r['dir'], r['prepRoot'], r['managedDir'], r['manifest'], r['backup'], r['log']) if x is not None]


def gen_records(r, f, t, pool):
    return [gen_record(r, f, t, pool) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]


def gen_picked(r, n):
    return [i for i in range(n) if r.random() < 0.6]


def rcase(k, f, t, *paths, **extra):
    return {'k': k, 'rel': rel(f, t, *paths), **extra}


def gen_inside(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    rs = gen_records(r, f, t, ABS)
    return rcase('I', f, t, *rec_paths(rs), **{'from': f, 'to': t, 'records': rs})


def gen_map(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    rs = gen_records(r, f, t, ABS)
    return rcase('W', f, t, *rec_paths(rs), **{'from': f, 'to': t, 'records': rs, 'picked': gen_picked(r, len(rs))})


def gen_settings(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    keys = list(dict.fromkeys(r.choice(ABS + [f, t, '/n/a', '/n/a/b']) for _ in range(r.choice([0, 1, 2, 4, 6]))))
    return rcase('C', f, t, *keys, **{'from': f, 'to': t, 'keys': keys})


def gen_moves(r, n):
    dirs = ['/k/a', '/k/b', '/k/c', '/k/d']
    return [{'from': r.choice(dirs), 'exists': r.random() < 0.6, 'conflict': r.random() < 0.08} for _ in range(n)]


def gen_first(r):
    return {'k': 'F', 'rel': False, 'moves': gen_moves(r, r.choice([0, 1, 2, 4, 6]))}


def gen_merge(r):
    return {'k': 'M', 'rel': False, 'jobFrom': r.sample(['/k/a', '/k/b', '/k/c', '/k/d'], r.choice([0, 1, 2])), 'moves': gen_moves(r, r.choice([0, 1, 2, 4, 6]))}


def gen_groups(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    rs = gen_records(r, f, t, ABS)
    un = [{'root': r.choice(ABS + ['/n']), 'path': r.choice(ABS + [f])} for _ in range(r.choice([0, 0, 1, 2, 3]))]
    return rcase('G', f, t, *rec_paths(rs), *[x for u in un for x in (u['root'], u['path'])], **{'from': f, 'to': t, 'records': rs, 'picked': gen_picked(r, len(rs)), 'unmanaged': un})


OUT_POOL = ['', 'a', ' a ', '\n\tgit failed\n', 'x' * 499, 'x' * 500, 'x' * 501, 'x' * 600, '한' * 400, 'é' * 300, '😀' * 300, 'x' * 499 + '😀', 'x' * 498 + '😀',
            '  ' + 'y' * 498 + '  ', ' pad ', '﻿bom', ' em ', 'a ', 'tab\t' * 130, '\x0b\x0c\r\nz\r\n']


def gen_out(r):
    out = r.choice(OUT_POOL)
    if r.random() < 0.3:
        out = r.choice(OUT_POOL) + r.choice(['', ' ', 'x' * 100, '😀'])
    units = len(out.encode('utf-16-le')) // 2
    kd3 = out.strip(' \t\n\v\f\r') != out.strip(' \t\n\v\f\r\u00a0\ufeff\u2003\u2028')
    return {'k': 'O', 'rel': False, 'out': out, 'kd3': kd3, 'kd5': any(ord(ch) > 0xFFFF for ch in out) and units > 500}


def gen_union(r):
    rs = gen_records(r, '/w', '/n', ABS)
    return {'k': 'S', 'rel': False, 'planIds': r.sample(IDS, r.choice([0, 1, 3, 5])), 'records': rs, 'picked': gen_picked(r, len(rs))}


def gen_folders(r):
    f = r.choice(FROMS)
    fs = [{'path': r.choice(ABS + [f, 'rel', '']) if r.random() < 0.8 else None} for _ in range(r.choice([0, 1, 3, 6]))]
    return rcase('D', f, '/n', *[x['path'] for x in fs if x['path'] is not None], **{'from': f, 'folders': fs})


def gen_rules(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    keys = list(dict.fromkeys(r.choice(ABS + [f, t, '/n/a', '/n/a/b', '/w/a2']) for _ in range(r.choice([0, 1, 2, 4, 6]))))
    return rcase('K', f, t, *keys, **{'from': f, 'to': t, 'keys': keys})


# Fixed cases (GAPS LMAPWXWY-T1): characters the random generators rarely make, and empty lists.
ODD = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def fixed_cases():
    def rec(**kw):
        return {'sourceRoot': '/w', 'dir': '/w/d', 'prepRoot': None, 'managedDir': None, 'removed': False, 'kind': 'worktree',
                'sessionIds': [], 'manifest': None, 'backup': None, 'log': None, **kw}

    def with_records(k, f, t, rs, **extra):
        return rcase(k, f, t, *rec_paths(rs), **{'from': f, 'to': t, 'records': rs, **extra})

    def keyed(k, f, t, keys):
        return rcase(k, f, t, *keys, **{'from': f, 'to': t, 'keys': keys})

    def out_case(out):
        ascii_ws = ' \t\n\v\f\r'
        return {'k': 'O', 'rel': False, 'out': out, 'kd3': out.strip(ascii_ws) != out.strip(ascii_ws + '\u00a0\ufeff\u2003\u2028\u2029'), 'kd5': False}

    cases = [with_records('I', '/w', '/n', []), with_records('W', '/w', '/n', [], picked=[]),
             with_records('G', '/w', '/n', [], picked=[], unmanaged=[]), keyed('C', '/w', '/n', []), keyed('K', '/w', '/n', []),
             {'k': 'F', 'rel': False, 'moves': []}, {'k': 'M', 'rel': False, 'jobFrom': [], 'moves': []},
             {'k': 'S', 'rel': False, 'planIds': [], 'records': [], 'picked': []}, rcase('D', '/w', '/n', **{'from': '/w', 'folders': []}), out_case('')]
    # a relative `to` that keeps '..' segments above its start (norm_spans must not pop a kept '..')
    cases += [with_records('W', '/w', t, [rec()], picked=[0]) for t in ('../../x', '../..', 'a/../../..')]
    for ch in ODD:
        for put in (lambda s: ch + s, lambda s: s + ch):
            full = rec(sourceRoot=put('/w/a'), dir=put('/w/d'), prepRoot=put('/w/p'), managedDir=put('/w/m'), manifest=put('/w/mf'),
                       backup=put('/w/bk'), log=put('/w/log'), sessionIds=[put('a')])
            cases.append(with_records('I', '/w', '/n', [full]))
            cases.append(with_records('W', '/w', '/n', [full], picked=[0]))
            cases.append(with_records('W', put('/w'), '/n', [rec()], picked=[0]))
            cases.append(with_records('W', '/w', put('/n'), [rec()], picked=[0]))
            cases.append(with_records('G', '/w', '/n', [full], picked=[0], unmanaged=[]))
            cases.append(keyed('C', '/w', '/n', [put('/w/a'), put('/n/a'), '/n/a']))
            cases.append(keyed('K', '/w', '/n', [put('/w/a'), '/w/b']))
            cases.append({'k': 'S', 'rel': False, 'planIds': [put('a'), 'a'], 'records': [rec(sessionIds=[put('b'), put('a')])], 'picked': [0]})
            cases.append(out_case(put('git failed')))
    return cases


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    gens = [gen_inside] * 3 + [gen_map] * 3 + [gen_settings] * 3 + [gen_first, gen_merge, gen_merge] + [gen_groups] * 3 + [gen_out] * 2 + [gen_union, gen_folders, gen_rules, gen_rules]
    for _ in range(args.random):
        cases.append(r.choice(gens)(r))
    for stage in STAGES:     # the failure tables, exhaustively
        for tp in (False, True):
            for fp in (False, True):
                cases.append({'k': 'V', 'rel': False, 'stage': stage, 'toPresent': tp, 'fromPresent': fp})
                for failures in (0, 1, 3):
                    for ok in (False, True):
                        cases.append({'k': 'Y', 'rel': False, 'stage': stage, 'failures': failures, 'toPresent': tp, 'fromPresent': fp, 'reversedOk': ok})
    for failures in (0, 1, 3):
        for kept in (False, True):
            cases.append({'k': 'Z', 'rel': False, 'failures': failures, 'repairKept': kept})
    for rename in (False, True):
        for action in (ACTIONS if rename else ACTIONS[:2]):
            cases.append({'k': 'E', 'rel': False, 'rename': rename, 'action': action})
            for failures in (0, 1, 3):
                for ok in (False, True):
                    cases.append({'k': 'Q', 'rel': False, 'rename': rename, 'action': action, 'failures': failures, 'reversedOk': ok})
    # boundaries of the 1 MB bound (KD-4) and the output cut
    big = '/' + 'a' * 1000000
    rec = lambda **kw: {'sourceRoot': '/w', 'dir': '/w/d', 'prepRoot': None, 'managedDir': None, 'removed': False, 'kind': 'worktree', 'sessionIds': [], 'manifest': None, 'backup': None, 'log': None, **kw}
    cases.append({'k': 'I', 'rel': False, 'big': True, 'from': '/w', 'to': '/n', 'records': [rec(dir=big)]})
    cases.append({'k': 'W', 'rel': False, 'big': True, 'from': '/w', 'to': '/n', 'records': [rec(dir='/w' + 'a' * 1000000)], 'picked': [0]})
    cases.append({'k': 'W', 'rel': False, 'from': '/w', 'to': '/n', 'records': [rec(dir='/w/' + 'a' * 999997)], 'picked': [0]})
    cases.append({'k': 'C', 'rel': False, 'big': True, 'from': '/w', 'to': '/w/x', 'keys': ['/w/a', '/w/x/a', big]})
    cases.append({'k': 'K', 'rel': False, 'big': True, 'from': '/w', 'to': '/n', 'keys': ['/w' + 'a' * 1000000, '/w/b']})
    cases.append({'k': 'D', 'rel': False, 'big': True, 'from': '/w', 'folders': [{'path': '/w' + 'a' * 1000000}, {'path': '/w/a'}]})
    return cases + fixed_cases()


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def rec_tokens(rs):
    toks = [str(len(rs))]
    for x in rs:
        toks += [hx(x['sourceRoot']), hx(x['dir']), optx(x['prepRoot']), optx(x['managedDir']), b(x['removed']), '0' if x['kind'] == 'worktree' else '1',
                 lx(x['sessionIds']), optx(x['manifest']), optx(x['backup']), optx(x['log'])]
    return toks


def picked_tokens(p):
    return [str(len(p))] + [str(i) for i in p]


def move_tokens(ms):
    return [str(len(ms))] + [t for i, m in enumerate(ms) for t in (hx(m['from']), hx('t%d' % i), b(m['exists']), b(m['conflict']))]


def harness_line(cs):
    k = cs['k']
    if k in ('I', 'W', 'G', 'S'):
        if k == 'S':
            return ' '.join(['S', lx(cs['planIds'])] + rec_tokens(cs['records']) + picked_tokens(cs['picked']))
        head = [k, hx(cs['from']), hx(cs['to'])] + rec_tokens(cs['records'])
        if k == 'I':
            return ' '.join(head)
        head += picked_tokens(cs['picked'])
        if k == 'G':
            head += [str(len(cs['unmanaged']))] + [t for u in cs['unmanaged'] for t in (hx(u['root']), hx(u['path']))]
        return ' '.join(head)
    if k == 'C' or k == 'K':
        return ' '.join([k, hx(cs['from']), hx(cs['to']), lx(cs['keys'])])
    if k == 'F':
        return ' '.join(['F'] + move_tokens(cs['moves']))
    if k == 'M':
        return ' '.join(['M', lx(cs['jobFrom'])] + move_tokens(cs['moves']))
    if k == 'O':
        return ' '.join(['O', hx(cs['out'])])
    if k == 'D':
        return ' '.join(['D', hx(cs['from']), str(len(cs['folders']))] + [optx(f['path']) for f in cs['folders']])
    if k == 'V':
        return ' '.join(['V', str(STAGES.index(cs['stage'])), b(cs['toPresent']), b(cs['fromPresent'])])
    if k == 'Y':
        return ' '.join(['Y', str(STAGES.index(cs['stage'])), str(cs['failures']), b(cs['toPresent']), b(cs['fromPresent']), b(cs['reversedOk'])])
    if k == 'Z':
        return ' '.join(['Z', str(cs['failures']), b(cs['repairKept'])])
    if k == 'E':
        return ' '.join(['E', b(cs['rename']), str(ACTIONS.index(cs['action']))])
    if k == 'Q':
        return ' '.join(['Q', b(cs['rename']), str(ACTIONS.index(cs['action'])), str(cs['failures']), b(cs['reversedOk'])])
    raise ValueError(k)


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/relocommit.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


REMOVING = {'locate-needed', 'rethrow-clean'}


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    bad = [(cs, e) for cs, e in zip(cases, expect) if e.split('\t')[2] == 'UNEXPLAINED']
    assert not bad, f'ts != spec outside the KDs: {[(c["k"], e) for c, e in bad[:3]]}'
    for cs, e in zip(cases, expect):
        want, spec_row, kd = e.split('\t')
        cs['line'] = harness_line(cs)
        cs['want'] = spec_row
        cs['kd'] = kd
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:80], r[0][:80]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'inside_live_hold': ('if live(vec_get::<WtRec>(records, i)) {\n        hold = push_text', 'if true {\n        hold = push_text'),
    'inside_no_prep': ('|| within_opt(from, record.prep_root)', ''),
    'inside_no_managed': ('\n    || within_opt(from, record.managed_dir);', ';'),
    'map_backup_dropped': ('backup_dir: mapped_opt(from, to, record.backup_dir),', 'backup_dir: None,'),
    'map_log_dropped': ('log_file: mapped_opt(from, to, record.log_file)', 'log_file: None'),
    'settings_same_key': ('!string_eq(moved, vec_get::<String>(keys, k)) && has_text(keys, moved)', 'has_text(keys, moved)'),
    'first_all_moves': ('if vec_get::<Move>(moves, i).on_disk {', 'if true {'),
    'merge_no_job_dedup': ('has_text(job_from, vec_get::<Move>(again, i).from_dir) || kept_from(', 'kept_from('),
    'merge_no_kept_dedup': ('|| kept_from(again, keep, vec_get::<Move>(again, i).from_dir)', ''),
    'groups_all_kinds': ('&& vec_get::<WtRec>(records, i).kind == WtKind::Worktree {', '{'),
    'groups_dead_records': ('&& live(vec_get::<WtRec>(records, i)) &&', '&&'),
    'groups_unmanaged_unmapped': ('let dir: String = mapped(from, to, vec_get::<Unman>(unmanaged, u).path);', 'let dir: String = copy_text(vec_get::<Unman>(unmanaged, u).path);'),
    'groups_dedup_off': ('if holds_dir(owners, dirs, owner, dir) {\n    return;', 'if false {\n    return;'),
    'groups_owner_ignored': ('vec_get::<usize>(owners, i) == owner && string_eq(vec_get::<String>(dirs, i), dir)', 'string_eq(vec_get::<String>(dirs, i), dir)'),
    'groups_ran_always': ('repair_ran: len(dirs) > 0', 'repair_ran: true'),
    'out_cap_499': ('if units + width > 500 ||', 'if units + width > 499 ||'),
    'out_no_trim_end': ('while hi > lo && is_blank(byte(out, hi - 1))', 'while false && hi > lo && is_blank(byte(out, hi - 1))'),
    'out_astral_width': ('let mut width: usize = 2;', 'let mut width: usize = 1;'),
    'union_no_dedup': ('if set_insert::<ref str>(inout seen, vec_get::<String>(flat, n)) {', 'if true {'),
    'union_plan_dropped': ('flat = push_text(move flat, vec_get::<String>(plan_ids, p));', ''),
    'folders_all': ('return within_opt(from, row.path);', 'return true;'),
    'rule_first_wins': ('Some(p) => {\n        if p < len(sources) {\n          sources[p] = k;\n        }\n      },', 'Some(p) => {},'),
    'rule_always_changed': ('if !changed {\n    return Remap', 'if false {\n    return Remap'),
    'reverse_past_repair': ('return !past_repair(stage) && to_present && !from_present;', 'return to_present && !from_present;'),
    'abandon_locate_kept': ('if failures > 0 {\n      return Abandon::LocateKept;', 'if failures > 1 {\n      return Abandon::LocateKept;'),
    'abandon_reversed_default': ('let mut reversed: bool = from_present && !to_present;', 'let mut reversed: bool = false;'),
    'plain_remove_kept': ('return PlainOut { remove_job: false, thrown: Thrown::RollbackFailed };', 'return PlainOut { remove_job: true, thrown: Thrown::RollbackFailed };'),
    'steps_keep_rolls': ('if action == Recover::Finished || (rename && action == Recover::Keep) {', 'if action == Recover::Finished {'),
    'steps_reverse_all': ('reverse_rename: rename && action == Recover::RollbackRename', 'reverse_rename: rename'),
    'notice_reverse_failed': ('if rename && action == Recover::RollbackRename && !reversed_ok {', 'if false && rename && action == Recover::RollbackRename && !reversed_ok {'),
    'notice_locate': ('if rename && action == Recover::Locate {', 'if false && rename && action == Recover::Locate {'),
    'norm_pop_dotdot': ('if k > 0 && !is_dotdot(p, vec_get::<Span>(spans, k - 1).lo, vec_get::<Span>(spans, k - 1).hi) {', 'if k > 0 {'),
    'sep_posix_backslash': ('return b == 47 || (windows && b == 92);', 'return b == 47 || b == 92;'),
    'within_no_boundary': ('return n < len(p) && eq_range(p, 0, r, 0, n) && p[n] == 47;', 'return n < len(p) && eq_range(p, 0, r, 0, n);'),
    'mapped_cap': ('if len(from) > 1000000 || len(to) > 1000000 || len(path) > 1000000 {', 'if false {'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        hits = len(diffs(exe, 'pruv', cases))
        print(f'mutant {name}: {"detected (%d cases)" % hits if hits else "SURVIVED"}', flush=True)
        failed |= hits == 0
    return failed


# Pruv helpers with no hand fn: the hand Rust writes the same step with a std method or closure.
PRUV_ONLY = {
    'copy_text': 'String clone', 'has_text': 'slice contains (LMAPYQ-G1)', 'push_text': 'Vec push with the length bound',
    'kept_from': 'iterator any', 'holds_dir': 'iterator any', 'byte_len': 'str len as usize', 'byte': 'as_bytes()[i]',
    'add_ids': 'set extend', 'folder_within': 'Option closure', 'find_text': 'iterator position',
}


def structure():
    """Every fn (pub and private) and type of hand/relocommit.rs and root.pruv, in order, with parameter and field /
    variant names."""
    def shapes(file):
        src = re.sub(r'//[^\n]*', '', (HERE / file).read_text())
        found = []
        for m in re.finditer(r'^(?:pub )?(?:fn (\w+)\(([^)]*)\)|(struct|enum) (\w+)\s*\{([^}]*)})', src, re.M):
            fn, params, kind, name, body = m.groups()
            if fn:
                found.append(('fn', fn, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
            else:
                found.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return found
    h, p = shapes('hand/relocommit.rs'), shapes('root.pruv')
    # The hand `push_spans` takes `mut out` and appends to it; Pruv takes `take base` and moves it into a local `out`.
    h = [(k, n, ['base' if n == 'push_spans' and a == 'out' else a for a in ps]) for k, n, ps in h]
    extra = [x[1] for x in p if x[1] in PRUV_ONLY]
    p = [x for x in p if x[1] not in PRUV_ONLY]
    hn, pn = [x[1] for x in h], [x[1] for x in p]
    only_h, only_p = [n for n in hn if n not in pn], [n for n in pn if n not in hn]
    shape = [(a, b2) for a in h for b2 in p if a[1] == b2[1] and a != b2]
    order = [n for n in hn if n in pn] != [n for n in pn if n in hn]
    count = len(only_h) + len(only_p) + len(shape) + int(order)
    print(f'structure: hand {len(h)} / pruv {len(p)} fns and types, differences = {count} (plus {len(extra)} listed Pruv-only helpers)')
    if count:
        print('  only hand', only_h, '\n  only pruv', only_p, '\n  order differs', order)
        for a, b2 in shape[:8]:
            print('  hand', a, '\n  pruv', b2)
    return count != 0


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    r = random.Random(7)

    def recs(n, ids):
        return [{'sourceRoot': f'/w/p{k % 40}', 'dir': f'/w/p{k % 40}/d{k}', 'prepRoot': f'/w/p{k % 40}/prep' if k % 3 == 0 else None,
                 'managedDir': f'/w/p{k % 40}/m{k}' if k % 4 == 0 else None, 'removed': k % 5 == 0, 'kind': 'worktree' if k % 3 else 'copy',
                 'sessionIds': [ids[(k * 7 + j) % len(ids)] for j in range(3)], 'manifest': f'/w/p{k % 40}/mf{k}' if k % 3 == 0 else None,
                 'backup': f'/w/p{k % 40}/bk{k}' if k % 6 == 0 else None, 'log': f'/w/p{k % 40}/log{k}' if k % 2 == 0 else None} for k in range(n)]

    cells = []
    for tag, n, reps in (('M', 100, 400), ('L', 1000, 10)):
        ids = [f'{r.randrange(10 ** 8):08d}-s{k}' for k in range(n * 2)]
        rs = recs(n, ids)
        picked = list(range(0, n, 2))
        cells.append((f'inside_{tag}', {'k': 'I', 'from': '/w', 'to': '/n', 'records': rs}, reps))
        cells.append((f'map_{tag}', {'k': 'W', 'from': '/w', 'to': '/n', 'records': rs, 'picked': picked}, reps))
        cells.append((f'groups_{tag}', {'k': 'G', 'from': '/w', 'to': '/n', 'records': rs, 'picked': picked,
                                        'unmanaged': [{'root': f'/w/p{k % 40}', 'path': f'/w/p{k % 40}/u{k}'} for k in range(n // 4)]}, reps))
        cells.append((f'union_{tag}', {'k': 'S', 'planIds': ids[:n // 2], 'records': rs, 'picked': picked}, max(reps // 4, 4)))
    keys = [f'/w/p{k % 40}/k{k}' for k in range(200)] + ['/n/p1/k1', '/n/p2/k2']
    cells.append(('settings_M', {'k': 'C', 'from': '/w', 'to': '/n', 'keys': keys}, 4))
    cells.append(('rules_M', {'k': 'K', 'from': '/w', 'to': '/n', 'keys': keys}, 4))
    cells.append(('folders_M', {'k': 'D', 'from': '/w', 'folders': [{'path': f'/w/p{k % 40}/f{k}' if k % 3 else None} for k in range(500)]}, 100))
    mv = [{'from': f'/k/d{k}', 'exists': k % 2 == 0, 'conflict': False} for k in range(500)]
    cells.append(('first_M', {'k': 'F', 'moves': mv}, 2000))
    cells.append(('merge_M', {'k': 'M', 'jobFrom': [f'/k/d{k}' for k in range(0, 500, 5)], 'moves': mv[:200]}, 200))
    # GAPFIX-11: L sizes of the Option<Vec<usize>> picks
    mvl = [{'from': f'/k/d{k}', 'exists': k % 2 == 0, 'conflict': False} for k in range(5000)]
    cells.append(('first_L', {'k': 'F', 'moves': mvl}, 200))
    cells.append(('merge_L', {'k': 'M', 'jobFrom': [f'/k/d{k}' for k in range(0, 2000, 5)], 'moves': mvl[:1000]}, 10))
    cells.append(('out_M', {'k': 'O', 'out': '  ' + 'é' * 1000 + '  '}, 20000))
    cells.append(('abandon_rename', {'k': 'Y', 'stage': 'archive', 'failures': 0, 'toPresent': True, 'fromPresent': False, 'reversedOk': True}, 200000))
    cells.append(('recover_notice', {'k': 'Q', 'rename': True, 'action': 'rollback-rename', 'failures': 0, 'reversedOk': True}, 200000))
    for name, cs, n in cells:
        cs['name'] = name
        cs['n'] = n
        cs['line'] = harness_line(cs)
    return cells


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))} KD {dict(Counter(c["kd"] for c in cases if c["kd"]))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:5], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
