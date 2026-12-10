#!/usr/bin/env python3
"""LMAP-TT / LMAP-ZQ runner (pin dc75b4738): generated cases (boundaries + random) judged by Node on the source blocks of
project-relocate/scope.ts, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; structure check;
smoke perf cells (relocate_scope M/L, count_within M, inside_paths M, target_verdict M) with allocs and peak heap.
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
FILES = {
    'scope': ('src/backend/project-relocate/scope.ts', None),
    'pathcmp': ('src/backend/path-compare.ts', None),
    'map': ('src/backend/project-relocate/map.ts', None),
}
PREAMBLE = '''import { resolve } from 'node:path';
import { withinPath as realWithinPath, samePath } from './src/backend/path-compare.ts';
import { createPathMap } from './src/backend/project-relocate/@MAP@.ts';
type Project = any; type Session = any; type WorktreeRecord = any; type RelocateScopeDeps = any; type RelocateScope = any;
type RelocateTargetContext = any; type RelocateCounts = any;
export class WireError extends Error { key: string; constructor(key: string, message: string) { super(message); this.key = key; } }
const wire = (key: string) => key;
let hook: any = {};
export const setHook = (h: any) => { hook = h; };
const projectFolder = (..._a: any[]) => '\\0placed';
const canonicalPath = (p: string) => hook.canonical(p);
const validateProjectFolders = (...a: any[]) => hook.folders(...a);
function directoryExists(_path: string): boolean { return true; }
'''
WITHIN_TS = 'const withinPath = realWithinPath;\n'
WITHIN_SPEC = ("const withinPath = (a: string, b: string) => a.startsWith('/') && b.startsWith('/') && realWithinPath(a, b);\n")
TAIL = '\nexport { validateRelocateTarget, countWithin, relocateScope, checkRelocateInside };\n'
# The judged blocks of scope.ts at COMMIT: (first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n'): validateRelocateTarget, countWithin, worktreeInside, liveWorktree, relocateScope, checkRelocateInside.
RANGES = [(30, 48, 'c57c58ec81d45388'), (83, 87, '8e548ef8a555064a'), (95, 96, 'b23c6d14f2c69e7e'),
          (99, 99, 'd4f89ecac5a4d16f'), (102, 140, 'c3083227ef34db47'), (262, 279, '9c607b03b3888dec')]
# whole-file sha256 prefixes (path-compare.ts and map.ts go into the lair copy whole)
FILE_SHA = {'scope': '530abf6c3a1f4d24', 'pathcmp': '787d093891684bea', 'map': '1b57f2dba81dbe47'}

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the three Lair files at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout


def pinned(key):
    text = lair_text(FILES[key][0])
    assert hashlib.sha256(text.encode()).hexdigest()[:16] == FILE_SHA[key], f'{FILES[key][0]} is not the file at {COMMIT}'
    return text


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    for key in ('pathcmp', 'map'):
        p = dst / FILES[key][0]
        p.parent.mkdir(parents=True, exist_ok=True)
        p.write_text(re.sub(r"from '(\.{1,2}/[^']+?)(?<!\.ts)'", r"from '\1.ts'", pinned(key)))
    lines = pinned('scope').split('\n')
    out = []
    for a, b, h in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (a, b)
        out.append(w.replace('export ', '', 1) + '\n')
    block = '\n'.join(out)
    assert hashlib.sha256(block.encode()).hexdigest() == BLOCK_SHA, 'judged blocks changed'
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} lines in {len(RANGES)} ranges of scope.ts and three whole files match {COMMIT}')
    mp = dst / FILES['map'][0]
    # spec map.ts: the same file, its withinPath demanding both sides absolute (KD-1)
    renamed = mp.read_text().replace('import { withinPath }', 'import { withinPath as realWithinPath }', 1)
    spec_map, n = re.subn(r'(?m)^(import \{ withinPath as realWithinPath \}.*)$', lambda m: m.group(1) + '\n' + WITHIN_SPEC.rstrip('\n'), renamed)
    assert n == 1
    (mp.parent / 'map_spec.ts').write_text(spec_map)
    (dst / 'scope_ts.ts').write_text(PREAMBLE.replace('@MAP@', 'map') + WITHIN_TS + block + TAIL)
    (dst / 'spec_scope.ts').write_text(PREAMBLE.replace('@MAP@', 'map_spec') + WITHIN_SPEC + block + TAIL)
    return dst


BLOCK_SHA = 'e3d69891f39fcf0f019c214421298d4b722030828ae9bfeae4bf90d0fb9359a7'

# ---------------------------------------------------------------- cases
NFC_E, NFD_E = 'é', 'é'
FROMS = ['/w', '/w', '/w', '/w/a', '/w/', '/', '/w/./a', '/w/a/..', '//w', '/w' + NFC_E, '/w' + NFD_E, 'rel', '']
TOS = ['/n', '/n', '/n/b', '/', '/n/', '/w/a', 'rel2', '', '/n/' + NFC_E]
SUFS = ['', '/', '/a', '/a/', '/a/b', '/./a', '/../a', '/a/..', '//a', '/' + NFC_E, '/' + NFD_E, 'x']
OTHERS = ['/o', '/o/a', '/wa', '/wa/b', 'w/a', 'a', '', '/n/a', '/n', '/n/b/c']


def path_for(r, f):
    if r.random() < 0.7:
        return (f + r.choice(SUFS)) if f else r.choice(SUFS)
    return r.choice(OTHERS)


def rel(*texts):
    return any(not t.startswith('/') for t in texts)


def gen_scope(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    pid = r.choice(['P1', 'P2'])
    nw = r.choice([0, 1, 2, 3, 5])
    wts = []
    for k in range(nw):
        wts.append({'id': f'wt{k}', 'sourceRoot': path_for(r, f), 'dir': path_for(r, f if r.random() < 0.5 else '/x'),
                    'prepRoot': path_for(r, f) if r.random() < 0.4 else None,
                    'managedDir': path_for(r, f) if r.random() < 0.4 else None,
                    'removed': r.random() < 0.25, 'kind': r.choice(['worktree', 'worktree', 'copy'])})
    if wts and r.random() < 0.3:  # a shared sourceRoot: the Git root dedup
        wts[-1]['sourceRoot'] = wts[0]['sourceRoot']
    ns = r.choice([0, 1, 2, 4, 6])
    ids = [r.choice(['s', 'S', 'a', 'b', '']) + str(r.randrange(100)) + r.choice(['', 'é', 'z']) for _ in range(ns)]
    ids = list(dict.fromkeys(ids))
    sess = []
    for sid in ids:
        sess.append({'id': sid, 'projectId': r.choice(['P1', 'P2', 'P3']), 'projectPath': path_for(r, r.choice([f, t])),
                     'worktreeId': r.choice([None, None] + [w['id'] for w in wts] + ['ghost']),
                     'delegations': [({'write': {'root': path_for(r, f)}} if r.random() < 0.7 else {}) for _ in range(r.choice([0, 0, 1, 2]))]})
    cs = {'k': 'S', 'from': f, 'to': t, 'projectId': pid, 'sessions': sess, 'worktrees': wts}
    cs['rel'] = rel(f, t, *[s['projectPath'] for s in sess], *[w[k] for w in wts for k in ('sourceRoot', 'dir') ],
                    *[w[k] for w in wts for k in ('prepRoot', 'managedDir') if w[k]], *[d['write']['root'] for s in sess for d in s['delegations'] if 'write' in d])
    return cs


def gen_inside(r):
    f, t = r.choice(FROMS), r.choice(TOS)
    ns = r.choice([0, 1, 2, 4])
    sess = [{'id': f'i{k}', 'projectPath': path_for(r, f)} for k in range(ns)]
    sids = [s['id'] for s in sess] + r.choice([[], ['ghost'], ['ghost', 'ghost2']])
    r.shuffle(sids)
    srcs = [{'mode': r.choice(['reference', 'reference', 'copy']), 'path': path_for(r, f)} for _ in range(r.choice([0, 1, 3]))]
    stored = [path_for(r, f) for _ in range(r.choice([0, 1, 2, 3]))]
    cs = {'k': 'I', 'from': f, 'to': t, 'projectId': 'P1', 'sessions': sess, 'sessionIds': sids, 'sources': srcs, 'stored': stored}
    cs['rel'] = rel(f, t, *[s['projectPath'] for s in sess], *[s['path'] for s in srcs], *stored)
    return cs


def gen_verdict(r):
    f = r.choice(['/w', '/w/a', '/', '/w/', '/x', 'rel'])
    path = r.choice(['/n', '/w', '/w/a', '/w/a/b', '/', '/x/y', '/n/../w', 'rel/z', '/o', '/w/b'])
    given = os.path.normpath('/' + path) if path.startswith('/') else os.path.normpath('/' + path)
    if r.random() < 0.8:
        real = given
    else:
        real = r.choice(['/real', given + '/', '/w', given.upper()])
    canonical = r.choice([real, real, '/w', '/o', '/w/a', f, '/n', '/w/a/c'])
    projects = [{'id': r.choice(['P1', 'P2', 'P3']), 'path': r.choice(['/w', '/o', '/n', canonical, '/w/a/c', '/q'])} for _ in range(r.choice([0, 1, 3, 5]))]
    cs = {'k': 'V', 'from': f, 'path': path, 'projectId': 'P1', 'real': real, 'canonical': canonical, 'projects': projects}
    cs['rel'] = rel(f, canonical)
    return cs


def gen_count(r):
    f = r.choice(FROMS)
    paths = [path_for(r, f) for _ in range(r.choice([0, 1, 3, 6]))]
    return {'k': 'C', 'from': f, 'paths': paths, 'rel': rel(f, *[p for p in paths if p])}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for _ in range(args.random):
        cases.append(r.choice([gen_scope, gen_scope, gen_inside, gen_inside, gen_verdict, gen_verdict, gen_count])(r))
    for f in FROMS:   # boundaries: count_within and inside over every from / suffix
        for s in SUFS:
            cases.append({'k': 'C', 'from': f, 'paths': [(f + s) if f else s, s, ''], 'rel': rel(f, (f + s) if f else s, s)})
    for f in ['/w', '/w/a', '/', '/x']:      # verdict order: each branch alone and in pairs
        for canonical in ['/w', '/w/a', '/w/a/b', '/', '/x', '/o', '/n']:
            for other in ['/w', '/n', '/o']:
                for real_ok in (True, False):
                    cases.append({'k': 'V', 'from': f, 'path': canonical, 'projectId': 'P1', 'real': canonical if real_ok else '/real',
                                  'canonical': canonical, 'projects': [{'id': 'P2', 'path': other}, {'id': 'P1', 'path': canonical}], 'rel': False})
    random_count = len(cases)
    fixed_cases(cases)
    print(f'{len(cases)} cases: {random_count} generated, {len(cases) - random_count} fixed')
    return cases


def scope_case(f, t, pid, sessions, worktrees):
    paths = [s['projectPath'] for s in sessions] + [w[k] for w in worktrees for k in ('sourceRoot', 'dir')]
    paths += [w[k] for w in worktrees for k in ('prepRoot', 'managedDir') if w[k]]
    paths += [d['write']['root'] for s in sessions for d in s['delegations'] if 'write' in d]
    return {'k': 'S', 'from': f, 'to': t, 'projectId': pid, 'sessions': sessions, 'worktrees': worktrees, 'rel': rel(f, t, *paths)}


def inside_case(f, t, sessions, sids, sources, stored):
    paths = [s['projectPath'] for s in sessions] + [s['path'] for s in sources] + stored
    return {'k': 'I', 'from': f, 'to': t, 'projectId': 'P1', 'sessions': sessions, 'sessionIds': sids, 'sources': sources,
            'stored': stored, 'rel': rel(f, t, *paths)}


# GAPS LMAPWXWY-T1: from / to / paths / session ids / project ids with each control character and the JSON / Unicode edge
# characters appended and prepended; empty session / root / worktree / path lists; relative targets with stacked '..'.
def fixed_cases(cases):
    for ch in [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']:
        for x in (lambda s: s + ch, lambda s: ch + s):
            f, t, inner = x('/w'), x('/n'), x('/w/a')
            cases.append({'k': 'C', 'from': '/w', 'paths': [inner, x('/w'), '/w/' + ch + '/b'], 'rel': rel('/w', inner, x('/w'))})
            cases.append({'k': 'C', 'from': f, 'paths': [f + '/a', '/w/a'], 'rel': rel(f, f + '/a')})
            wt = {'id': x('wt0'), 'sourceRoot': inner, 'dir': '/w/d', 'prepRoot': x('/w/p'), 'managedDir': None, 'removed': False, 'kind': 'worktree'}
            sess = [{'id': x('s1'), 'projectId': x('P1'), 'projectPath': inner, 'worktreeId': x('wt0'), 'delegations': [{'write': {'root': x('/w/r')}}]},
                    {'id': 's1', 'projectId': 'P1', 'projectPath': '/o', 'worktreeId': None, 'delegations': []}]
            cases.append(scope_case('/w', '/n', x('P1'), sess, [wt]))
            cases.append(scope_case(f, t, 'P1', sess, [wt]))
            cases.append(inside_case('/w', t, [{'id': x('i0'), 'projectPath': inner}], [x('i0')], [{'mode': 'reference', 'path': x('/w/b')}], [inner, '/o']))
            cases.append(inside_case(f, '/n', [], [], [{'mode': 'reference', 'path': f + '/c'}], [f + '/c']))
            canonical = x('/n')
            cases.append({'k': 'V', 'from': '/w', 'path': canonical, 'projectId': x('P1'), 'real': os.path.normpath(canonical) if canonical.startswith('/') else canonical,
                          'canonical': canonical, 'projects': [{'id': x('P1'), 'path': canonical}], 'rel': rel('/w', canonical)})
    cases.append({'k': 'C', 'from': '/w', 'paths': [], 'rel': False})
    cases.append(scope_case('/w', '/n', 'P1', [], []))
    cases.append(inside_case('/w', '/n', [], [], [], []))
    cases.append({'k': 'V', 'from': '/w', 'path': '/n', 'projectId': 'P1', 'real': '/n', 'canonical': '/n', 'projects': [], 'rel': False})
    for t in ['..', '../..', '../../n', 'a/../../..', './../../b']:
        cases.append(inside_case('/w', t, [], [], [{'mode': 'reference', 'path': '/w/a'}], ['/w', '/w/a/b']))


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def optx(v):
    return '-' if v is None else hx(v)


def pstr(xs):
    return ' '.join([str(len(xs))] + [hx(x) for x in xs])


def wt_index(wts, wid):
    hits = [i for i, w in enumerate(wts) if w['id'] == wid]
    return str(hits[-1]) if hits else '-'   # the host's byId Map: the last record with the id


def harness_line(cs, aux):
    k = cs['k']
    if k == 'V':
        return ' '.join(['V', hx(cs['projectId']), hx(cs['from']), hx(aux), hx(cs['real']), hx(cs['canonical']), str(len(cs['projects']))]
                        + [hx(p['id']) + ' ' + hx(p['path']) for p in cs['projects']])
    if k == 'C':
        return ' '.join(['C', hx(cs['from']), pstr(cs['paths'])])
    if k == 'S':
        toks = ['S', hx(cs['projectId']), hx(cs['from']), hx(cs['to']), str(len(cs['sessions']))]
        roots = []
        for i, s in enumerate(cs['sessions']):
            toks += [hx(s['id']), hx(s['projectId']), hx(s['projectPath']), wt_index(cs['worktrees'], s['worktreeId']) if s['worktreeId'] else '-']
            roots += [(i, d['write']['root']) for d in s['delegations'] if 'write' in d]
        toks.append(str(len(roots)))
        for o, root in roots:
            toks += [str(o), hx(root)]
        toks.append(str(len(cs['worktrees'])))
        for w in cs['worktrees']:
            toks += [hx(w['id']), hx(w['sourceRoot']), hx(w['dir']), optx(w['prepRoot']), optx(w['managedDir']), b(w['removed']),
                     '0' if w['kind'] == 'worktree' else '1']
        return ' '.join(toks)
    if k == 'I':
        smap = {s['id']: s['projectPath'] for s in cs['sessions']}
        inner = [smap.get(i, '') for i in cs['sessionIds']] + [s['path'] for s in cs['sources'] if s['mode'] == 'reference']
        return ' '.join(['I', hx(cs['from']), hx(cs['to']), pstr(inner), pstr(cs['stored'])])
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
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/relocscope.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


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
    assert not bad, f'ts != spec outside KD-1: {bad[:2]}'
    for cs, e in zip(cases, expect):
        cs['line'] = harness_line(cs, bytes.fromhex(e.split('\t')[3][1:]).decode())
        cs['want'] = e.split('\t')[1]
        cs['kd'] = 'KD-1' if e.split('\t')[2] else ''
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'], r[0]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    # the map block (relocrows' map_path copy)
    'map_dotdot_pops_dotdot': ('      if k > 0 && !is_dotdot(p, vec_get::<Span>(spans, k - 1).lo, vec_get::<Span>(spans, k - 1).hi) {', '      if k > 0 {'),
    'map_backslash_sep': ('    let e: usize = seg_end(p, false, i);', '    let e: usize = seg_end(p, true, i);'),
    'within_no_boundary': ('  return n < len(p) && eq_range(p, 0, r, 0, n) && p[n] == 47;', '  return n < len(p) && eq_range(p, 0, r, 0, n);'),
    'verdict_order': ('  if string_eq(from, canonical) {\n    return Some(TargetBad::Same);', '  if string_eq(from, canonical) {\n    return Some(TargetBad::Nested);'),
    'linked_inverted': ('  if !string_eq(real, given) {', '  if string_eq(real, given) {'),
    'other_self': ('if !string_eq(project_id, vec_get::<Proj>(projects, i).id) &&', 'if'),
    'nested_one_way': ('  if within(from, canonical) || within(canonical, from) {', '  if within(from, canonical) {'),
    'count_any_nonempty': ('if len(vec_get::<String>(paths, i)) > 0 && within(from, vec_get::<String>(paths, i)) {\n      count', 'if len(vec_get::<String>(paths, i)) > 0 {\n      count'),
    'inside_prep': ('|| opt_within(from, record.prep_root) ||', '||'),
    'inside_managed': ('|| opt_within(from, record.managed_dir);', ';'),
    'affected_project_id': ('string_eq(vec_get::<Sess>(sessions, i).project_id, project_id) || moved', 'moved'),
    'affected_to': ('\n      || within(to, vec_get::<Sess>(sessions, i).project_path) || source_inside;', '\n      || source_inside;'),
    'affected_source': ('|| within(to, vec_get::<Sess>(sessions, i).project_path) || source_inside;', '|| within(to, vec_get::<Sess>(sessions, i).project_path);'),
    'rewritten_all': ('      if moved {\n        rewritten = rewritten + 1;', '      if true {\n        rewritten = rewritten + 1;'),
    'sort_descending': ('  return str_cmp(a.id, b.id);', '  return str_cmp(b.id, a.id);'),
    'delegation_any': ('    if within(from, vec_get::<WriteRoot>(roots, r).root) {', '    if true {'),
    'git_removed': ('!vec_get::<Wt>(worktrees, at).removed && vec_get::<Wt>(worktrees, at).kind == WtKind::Worktree', 'vec_get::<Wt>(worktrees, at).kind == WtKind::Worktree'),
    'git_copy': ('vec_get::<Wt>(worktrees, at).kind == WtKind::Worktree\n', 'true\n'),
    'git_no_dedup': ('if prev < len(worktrees) && string_eq(', 'if false && string_eq('),
    'inside_no_dedup': ('if !set_contains::<String>(seen, mapped) &&', 'if true &&'),
    'inside_unmapped': ('let mapped: String = map_path(from, to, vec_get::<String>(paths, i));', 'let mapped: String = copy_text(vec_get::<String>(paths, i));'),
    'inside_skip_outside': ('len(vec_get::<String>(paths, i)) <= 1000000 && within(from, vec_get::<String>(paths, i)) {\n      let mapped', 'len(vec_get::<String>(paths, i)) <= 1000000 {\n      let mapped'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, name
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        hits = len(diffs(exe, 'pruv', cases))
        print(f'mutant {name}: {"detected (%d cases)" % hits if hits else "SURVIVED"}', flush=True)
        failed |= hits == 0
    return failed


# Every fn (name, parameter names) and type (name, fields / variants) of both files, pub and private, in order.
# `by_id` returns i64 in Pruv and Ordering in hand (SPEC R-6z2-5): return types are not compared.
def structure():
    def shapes(file):
        src = re.sub(r'(?m)//.*$', '', (HERE / file).read_text())
        fns = [(name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params))
               for name, params in re.findall(r'^(?:pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)', src, re.M)]
        types = []
        for kind, name, body in re.findall(r'^(?:pub )?(enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'\w+', body)))
        # relocrows' copied block names push_spans' first parameter `base` in Pruv and `out` in hand
        fns = [(n, ['out' if (n, a) == ('push_spans', 'base') else a for a in args_]) for n, args_ in fns]
        return fns, types
    h, p = shapes('hand/relocscope.rs'), shapes('root.pruv')
    diff = [x for pair in zip(h, p) for x in set(map(str, pair[0])) ^ set(map(str, pair[1]))]
    print(f'structure: {len(p[0])} fns, {len(p[1])} types in root.pruv; {len(h[0])} / {len(h[1])} in hand; shape/order diff = {int(h != p)}')
    if h != p:
        print(sorted(diff))
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    r = random.Random(7)

    def scope(ns, nr, nw):
        f = '/w'
        wts = [{'id': f'wt{k}', 'sourceRoot': f'/w/p{k % 40}', 'dir': f'/w/p{k % 40}/d{k}', 'prepRoot': None, 'managedDir': f'/m/{k}',
                'removed': k % 7 == 0, 'kind': 'worktree' if k % 3 else 'copy'} for k in range(nw)]
        sess = [{'id': f'{r.randrange(10 ** 8):08d}-s{k}', 'projectId': 'P1' if k % 5 == 0 else 'P9',
                 'projectPath': ('/w/p%d' % (k % 40)) if k % 2 else '/x/%d' % k, 'worktreeId': f'wt{k % nw}' if k % 3 == 0 else None,
                 'delegations': [{'write': {'root': f'/w/p{k % 40}/r'}}] if k < nr else []} for k in range(ns)]
        return {'k': 'S', 'from': f, 'to': '/n', 'projectId': 'P1', 'sessions': sess, 'worktrees': wts}
    cells = [('scope_M', scope(500, 100, 200), 2000), ('scope_L', scope(5000, 1000, 2000), 100)]
    cells.append(('count_M', {'k': 'C', 'from': '/w', 'paths': [f'/w/p{k % 40}/f{k}' if k % 3 else f'/o/{k}' for k in range(2000)]}, 2000))
    inner = [f'/w/p{k % 40}/f{k % 60}' if k % 4 else f'/o/{k}' for k in range(500)]
    cells.append(('inside_M', {'k': 'I', 'from': '/w', 'to': '/n', 'sessions': [], 'sessionIds': [], 'sources': [{'mode': 'reference', 'path': p} for p in inner], 'stored': []}, 2000))
    projects = [{'id': f'P{k}', 'path': f'/p/{k}'} for k in range(500)]
    cells.append(('verdict_M', {'k': 'V', 'from': '/w', 'path': '/n', 'projectId': 'P1', 'real': '/n', 'canonical': '/n', 'projects': projects}, 20000))
    for name, cs, n in cells:
        cs['name'] = name
        cs['n'] = n
        cs['line'] = harness_line(cs, cs.get('path', ''))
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
