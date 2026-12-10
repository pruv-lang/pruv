#!/usr/bin/env python3
"""LMAP-TU / LMAP-ZT runner: generated cases (boundaries + random) judged by Node on the Lair dc75b4738 source blocks of
project-relocate/scope.ts (relocateBlocks, unmanagedWorktrees, gitTopLevel, planIdOf) and project-relocate/job.ts (readShape,
recoveryAction, renameRecoveryAction, rollbackArchives); hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; structure check; smoke perf cells with allocs and peak heap.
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
SCOPE = 'src/backend/project-relocate/scope.ts'
JOB = 'src/backend/project-relocate/job.ts'
PATHCMP = 'src/backend/path-compare.ts'

SCOPE_PREAMBLE = r'''import { samePath, withinPath as realWithinPath } from './src/backend/path-compare.ts';
type RelocateBlock = any; type RelocateBlockCode = any; type RelocatePlan = any; type RelocateBlockDeps = any;
type RelocateScopeDeps = any; type RelocateScope = any; type WorktreeRecord = any; type RunGit = any;
const sessionBusyReason = (deps: any, id: string) => deps.busyOf.get(id);
const createHash = (_a: string) => { throw new Error('unused'); };
const cmpBytes = (x: string, y: string) => Buffer.compare(Buffer.from(x, 'utf8'), Buffer.from(y, 'utf8'));
const asciiTrim = (x: string) => x.replace(/^[ \t\n\v\f\r]+|[ \t\n\v\f\r]+$/g, '');
'''
WITHIN_TS = 'const withinPath = realWithinPath;\n'
WITHIN_SPEC = "const withinPath = (a: string, b: string) => a.startsWith('/') && b.startsWith('/') && realWithinPath(a, b);\n"
SCOPE_TAIL = '\nexport { relocateBlocks, unmanagedWorktrees, gitTopLevel, planIdOf };\n'
JOB_PREAMBLE = '''import { samePath } from './src/backend/path-compare.ts';
type RelocateJob = any; type RelocateJobStage = any; type RelocateArchiveMove = any;
let have = (_p: string) => false;
let renames: string[] = [];
export const setFs = (f: (p: string) => boolean) => { have = f; renames = []; };
export const takeRenames = () => renames;
const existsSync = (p: string) => have(p);
const renameSync = (a: string, b: string) => { renames.push(a + '>' + b); };
'''
JOB_TAIL = '\nexport { readShape, recoveryAction, renameRecoveryAction, rollbackArchives };\n'
# the judged blocks, by line number: (name, first line, last line, sha256 prefix of the lines, each ending in '\n')
SCOPE_RANGES = [('BUSY_STAGES', 171, 171, '8a30d6e350eba5ac'), ('liveWorktree', 99, 99, 'd4f89ecac5a4d16f'),
                ('relocateBlocks', 178, 221, '86e7763959dc077c'), ('unmanagedWorktrees', 230, 247, 'deb502f699d09cdf'),
                ('gitTopLevel', 250, 256, '6230a1f8533c18d8'), ('planIdOf', 282, 286, '107d824f6887c083')]
JOB_RANGES = [('JOB_STAGES', 11, 11, '360724c6507aec0f'), ('object', 53, 53, '409aa34d4628ad35'), ('text', 54, 54, 'd118e3530831a745'),
              ('readShape', 56, 66, 'd4e84e2ce857b7b7'), ('recoveryAction', 92, 94, '8e0395147efdad0a'),
              ('renameRecoveryAction', 102, 108, 'a97ea09b3c791399'), ('rollbackArchives', 114, 126, '7b1c341e87967b04')]
HASH_LINE = (285, 'c121603864244a29')    # planIdOf's hashing line: the judge returns the text it would hash
# whole-file sha256 prefixes (path-compare.ts goes into the lair copy whole)
FILE_SHA = {SCOPE: '530abf6c3a1f4d24', JOB: '2e0d16d17df2088b', PATHCMP: '787d093891684bea'}

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def sha(text):
    return hashlib.sha256(text.encode()).hexdigest()[:16]


def lair_text(f):
    if args.lair_copy:
        text = (Path(args.lair_copy) / f).read_text()
    else:
        text = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout
    assert sha(text) == FILE_SHA[f], f'{f} is not the file at {COMMIT}'
    return text


def slice_blocks(lines, ranges):
    out = []
    for name, a, b, h in ranges:
        block = '\n'.join(lines[a - 1:b])
        assert sha(block + '\n') == h, (name, a, b)
        out.append(block.replace('export ', '', 1) + '\n')
    return '\n'.join(out)


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    pc = dst / PATHCMP
    pc.parent.mkdir(parents=True, exist_ok=True)
    pc.write_text(lair_text(PATHCMP))
    lines = lair_text(SCOPE).split('\n')
    n, h = HASH_LINE
    assert sha(lines[n - 1] + '\n') == h, 'planIdOf hashing line changed'
    plan = lines[:n - 1] + ['  return text;'] + lines[n:]
    slice_blocks(lines, SCOPE_RANGES)    # the sha256 asserts, on the unchanged lines
    scope = slice_blocks(plan, [r if r[0] != 'planIdOf' else (*r[:3], sha('\n'.join(plan[r[1] - 1:r[2]]) + '\n')) for r in SCOPE_RANGES])
    job = slice_blocks(lair_text(JOB).split('\n'), JOB_RANGES)
    print(f'source: {sum(b - a + 1 for _, a, b, _ in SCOPE_RANGES + JOB_RANGES)} lines in {len(SCOPE_RANGES + JOB_RANGES)} ranges and three whole files match {COMMIT}')
    spec = scope
    sortkeys = re.compile(r'a\.(path)\.localeCompare\(b\.path\) \|\| a\.(root)\.localeCompare\(b\.root\)')
    spec, n1 = sortkeys.subn(lambda m: ' || '.join(f'cmpBytes(a.{k}, b.{k})' for k in m.groups()), spec)
    spec, n2 = re.subn(r'result\.out\.trim\(\)', 'asciiTrim(result.out)', spec)
    assert (n1, n2) == (1, 1)
    (dst / 'blocks_ts.ts').write_text(SCOPE_PREAMBLE + WITHIN_TS + scope + SCOPE_TAIL)
    (dst / 'blocks_spec.ts').write_text(SCOPE_PREAMBLE + WITHIN_SPEC + spec + SCOPE_TAIL)
    (dst / 'job_ts.ts').write_text(JOB_PREAMBLE + job + JOB_TAIL)
    (dst / 'job_spec.ts').write_text(JOB_PREAMBLE + job + JOB_TAIL)
    return dst


# ---------------------------------------------------------------- cases
ABS = ['/w', '/w', '/w/a', '/w/a/b', '/n', '/n/b', '/o', '/x/y', '/w2', '/', '/w/', '/w/./a']
FROMS = ['/w', '/w', '/w', '/w/a', '/w/', '/', 'rel', '']
IDS = ['a', 'b', 'c', 'é', '한', 'Z', '10', '9', 'a1', 'B']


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


BUSY = {None: '-', 'terminal': 't', 'delegation': 'd', 'apply': 'a', 'restore': 'r'}
STG = {'creating': 'c', 'preparing': 'p', 'merging': 'm', 'ready': 'r', 'removed': 'x'}


def gen_blocks(r):
    f, t = r.choice(FROMS), r.choice(['/n', '/n/b', '/w/a', '/', 'rel2', '/o'])
    ids = r.sample(IDS, r.choice([0, 1, 2, 3, 5, 8]))
    sess = [{'id': i, 'projectPath': r.choice(ABS + [f, t, 'rel']), 'running': r.random() < 0.3,
             'busy': r.choice([None, None, None, 'terminal', 'delegation', 'apply', 'restore']), 'foreign': r.random() < 0.2} for i in ids]
    wts = []
    for _ in range(r.choice([0, 1, 2, 3, 5])):
        wts.append({'dir': r.choice(ABS + [f, t]), 'sourceRoot': r.choice(ABS + [f]), 'stage': r.choice(list(STG)),
                    'kind': r.choice(['worktree', 'worktree', 'copy']), 'inside': r.random() < 0.7,
                    'sessionIds': r.sample(IDS + ['ghost'], r.choice([0, 0, 1, 2, 3]))})
    tops = r.sample(ABS + ['/w/a'], r.choice([0, 0, 1, 2, 3]))
    roots = r.sample(ABS, r.choice([0, 1, 2, 3]))
    pool = [f, t] + roots + [w['dir'] for w in wts] + tops
    def sub(xs, p):
        return [x for x in dict.fromkeys(xs) if r.random() < p]
    cs = {'k': 'B', 'from': f, 'to': t, 'rename': r.random() < 0.3, 'oldExists': r.random() < 0.6, 'noWorkspace': r.random() < 0.15,
          'restart': r.random() < 0.15, 'sourceRead': r.random() < 0.2, 'coedit': r.random() < 0.2, 'scopeSessions': r.sample(IDS + ['ghost'], r.choice([0, 1, 3])),
          'sessions': sess, 'worktrees': wts, 'gitRoots': roots, 'gitTops': tops,
          'held': sub(pool, 0.3), 'precheck': sub([f, t], 0.4), 'prCreating': sub(pool, 0.3), 'github': sub(pool, 0.3)}
    cs['rel'] = rel(f, t, *tops, *roots, *[s['projectPath'] for s in sess], *[w[k] for w in wts for k in ('dir', 'sourceRoot')])
    return cs


SAFE = ['/r1', '/r1/a', '/r2/b', '/w/a', '/w/b/c', '/z/y/x', '/a', '/ab', '/a/b', '/a1']
UNSAFE = ['/R3', '/r-1', '/r.2', '/r_3', '/é/x', '/A/b', '/r 1', '/a-b']


def porcelain(r, paths, eol):
    lines = []
    for k, pth in enumerate(paths):
        lines += ['worktree ' + pth, 'HEAD abc', 'branch refs/heads/b%d' % k, '']
    if r.random() < 0.2:
        lines.insert(r.randrange(len(lines) + 1), r.choice(['worktree', 'worktree ', 'xworktree /q', 'Worktree /q', ' worktree /q', 'worktree\t/q']))
    text = eol.join(lines)
    if r.random() < 0.4:
        text += eol
    if r.random() < 0.1:
        text = text.replace('HEAD abc', 'HEAD a\rb', 1)
    return text


def gen_unmanaged(r):
    roots = r.sample(['/r1', '/r2', '/R3', '/r4/x', '/a'], r.choice([0, 1, 2, 3]))
    pool = SAFE + (UNSAFE if r.random() < 0.4 else [])
    outs = []
    for root in roots:
        paths = [root] + [r.choice(pool + [root]) for _ in range(r.choice([0, 1, 2, 4]))]
        if r.random() < 0.1:
            paths = paths[1:]
        outs.append({'ok': r.random() < 0.85, 'how': r.choice(['throw', 'code']), 'out': porcelain(r, paths, r.choice(['\n', '\n', '\r\n']))})
    known = [x for x in pool if r.random() < 0.2]
    cs = {'k': 'U', 'roots': roots, 'outs': outs, 'known': known}
    cs['kd2'] = any(c not in 'abcdefghijklmnopqrstuvwxyz0123456789/\n\r' and False for c in '')  # set below
    texts = [o['out'] for o in outs] + known
    cs['kd2'] = any(re.search(r'[^a-z0-9/\n\r]', ''.join(re.findall(r'^worktree (.*)$', t, re.M))) for t in texts) or any(re.search(r'[^a-z0-9/]', k) for k in known) or any(re.search(r'[^a-z0-9/]', x) for x in roots)
    return cs


TOPS = [('/a/b\n', 0), ('  /a/b  \n', 0), ('', 0), ('\n', 0), ('/a\r\n', 0), ('\t/a\t', 0), ('/a b\n', 0), ('/é/x\n', 0), (' \x0b/a\x0c', 0),
        ('\u00a0/a\u00a0', 1), ('\u2003/a\n', 1), ('\ufeff/a', 1), ('/a\u2028', 1), ('\u0085/a\n', 0), ('/a\n/b\n', 0), ('   ', 0), ('\u3000', 1)]


def gen_top(r):
    out, kd3 = r.choice(TOPS)
    return {'k': 'T', 'ok': r.random() < 0.85, 'how': r.choice(['throw', 'code']), 'out': out, 'kd3': bool(kd3)}


TXT = ['', 'a', '/w/a', 'é', '한', 'q"r', 'b\\s', 'tab\t', 'nl\n', '\x01\x1f', '\x7f', '\u2028\u2029', 'a|b', '/x y', '\u00a0', 'Z', 'z', '/r1', '/r1|/a']


def gen_plan(r):
    ids = [r.choice(TXT) + r.choice(['', '1', 'b']) for _ in range(r.choice([0, 1, 3, 6]))]
    found = [{'root': r.choice(TXT), 'path': r.choice(TXT)} for _ in range(r.choice([0, 1, 3]))]
    counts = {k: r.choice([0, 1, 7, 1000, 123456789012]) for k in COUNTS}
    rename = {'fromName': r.choice(TXT), 'toName': r.choice(TXT)} if r.random() < 0.4 else None
    return {'k': 'J', 'from': r.choice(TXT), 'to': r.choice(TXT), 'ids': ids, 'counts': counts, 'found': found,
            'unknown': [r.choice(TXT) for _ in range(r.choice([0, 1, 3]))], 'rename': rename}


COUNTS = ['sessions', 'sessionFolders', 'worktrees', 'schedules', 'sources', 'browserKeys', 'checkpoints', 'delegations', 'githubPrs', 'ruleTargets', 'extraFolders']
VALS = [None, True, False, 0, 1, 1.5, '', 'x', [], {}, 'started', 'bogus', 2, 1.0, -1, '@@INF@@', 10 ** 30, 'links', 'db', 'linking']
STAGES = ['started', 'renamed', 'archive', 'linking', 'links', 'db']


def gen_shape(r):
    job = {'version': 1, 'projectId': 'p', 'from': '/a', 'to': '/b', 'planId': 'x', 'stage': r.choice(STAGES), 'at': r.choice([123, 1.5, 0]),
           'archives': [{'from': '/f%d' % k, 'to': '/t%d' % k, 'done': r.random() < 0.5} for k in range(r.choice([0, 1, 3]))]}
    if r.random() < 0.4:
        job['rename'] = r.choice([True, False, 'x'])
    for _ in range(r.choice([0, 0, 1, 1, 2])):
        key = r.choice(list(job) + ['version', 'planId', 'at'])
        if r.random() < 0.3:
            job.pop(key, None)
        elif key == 'archives' and job.get('archives') and r.random() < 0.7:
            item = r.choice(job['archives'])
            k2 = r.choice(['from', 'to', 'done'])
            if r.random() < 0.3:
                item.pop(k2, None)
            else:
                item[k2] = r.choice(VALS)
            if r.random() < 0.15:
                job['archives'][r.randrange(len(job['archives']))] = r.choice([None, 'x', [], 1])
        else:
            job[key] = r.choice(VALS)
    value = job
    if r.random() < 0.06:
        value = r.choice([None, [], 1, 'x', True, [{'version': 1}]])
    raw = json.dumps(value).replace('"@@INF@@"', '1e999')
    return {'k': 'R', 'raw': raw}


def jval(x):
    if x is KeyError:
        return 'A'
    if x is None:
        return 'N'
    if x is True:
        return 't'
    if x is False:
        return 'f'
    if isinstance(x, str):
        return 'T' + x.encode('utf-8').hex()
    if isinstance(x, int):
        return 'I%d' % x if abs(x) < 2 ** 62 else 'O'
    if isinstance(x, float):
        if x != x or x in (float('inf'), float('-inf')):
            return 'X'
        return 'I%d' % int(x) if x.is_integer() and abs(x) < 2 ** 62 else 'O'
    if isinstance(x, dict):
        return 'o'
    if isinstance(x, list):
        return 'a'
    return 'X'


def shape_line(raw):
    v = json.loads(raw)
    g = lambda d, k: d.get(k, KeyError) if isinstance(d, dict) else KeyError
    obj = isinstance(v, dict)
    arch = g(v, 'archives')
    arr = isinstance(arch, list)
    toks = ['R', b(obj)] + [jval(g(v, k)) for k in ('version', 'projectId', 'from', 'to', 'planId', 'stage', 'at')] + [b(arr), jval(g(v, 'rename'))]
    items = arch if arr else []
    toks.append(str(len(items)))
    for it in items:
        toks += [b(isinstance(it, dict))] + [jval(g(it, k)) for k in ('from', 'to', 'done')]
    return ' '.join(toks)


def fixed_cases():
    """LMAPWXWY-T1: every text input with each control character, quote, backslash, U+2028 / U+2029, U+FEFF appended and
    prepended, then empty lists and flag-only rows. A lone surrogate cannot be UTF-8: host-side."""
    out = []
    counts = {k: 1 for k in COUNTS}
    for ch in [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']:
        for f in (lambda t: t + ch, lambda t: ch + t):
            wt = {'dir': f('/w/a'), 'sourceRoot': f('/w'), 'stage': 'creating', 'kind': 'worktree', 'inside': True, 'sessionIds': [f('a')]}
            cs = {'k': 'B', 'from': f('/w'), 'to': f('/n'), 'rename': False, 'oldExists': True, 'noWorkspace': False, 'restart': False,
                  'sourceRead': False, 'coedit': True, 'scopeSessions': [f('a')],
                  'sessions': [{'id': f('a'), 'projectPath': f('/w/a'), 'running': True, 'busy': 'terminal', 'foreign': True},
                               {'id': 'b', 'projectPath': f('/w/b'), 'running': True, 'busy': None, 'foreign': False}],
                  'worktrees': [wt], 'gitRoots': [f('/w')], 'gitTops': [f('/w')], 'held': [f('/w/a')], 'precheck': [f('/n')],
                  'prCreating': [f('/w')], 'github': [f('/n')]}
            cs['rel'] = rel(cs['from'], cs['to'], wt['dir'])
            out.append(cs)
            text = 'worktree /r1\nHEAD abc\n\nworktree ' + f('/r1/a') + '\nHEAD abc\n\nworktree ' + f('/r1/b') + '\n'
            out.append({'k': 'U', 'roots': [f('/r1')], 'outs': [{'ok': True, 'how': 'code', 'out': text}], 'known': [f('/r1/b')], 'kd2': True})
            out.append({'k': 'U', 'roots': ['/r1', f('/r2')], 'outs': [{'ok': True, 'how': 'code', 'out': f(text)}, {'ok': False, 'how': 'code', 'out': ''}], 'known': [], 'kd2': True})
            out.append({'k': 'T', 'ok': True, 'how': 'code', 'out': f('/a/b'), 'kd3': ch in '\u2028\u2029\ufeff'})
            out.append({'k': 'J', 'from': f('/w'), 'to': f('/n'), 'ids': [f('a'), 'a'], 'counts': counts, 'found': [{'root': f('/r'), 'path': f('/r/x')}],
                        'unknown': [f('/u'), '/u'], 'rename': {'fromName': f('a'), 'toName': f('b')}})
            job = {'version': 1, 'projectId': f('p'), 'from': f('/a'), 'to': f('/b'), 'planId': f('x'), 'stage': 'db', 'at': 5,
                   'archives': [{'from': f('/f'), 'to': f('/t'), 'done': True}]}
            out.append({'k': 'R', 'raw': json.dumps(job)})
            out.append({'k': 'R', 'raw': json.dumps({**job, 'stage': f('db')})})
            for db, to in ((f('/b'), f('/b')), ('/b', f('/b'))):
                out.append({'k': 'A', 'to': to, 'db': db, 'rel': False})
                out.append({'k': 'N', 'stage': 'archive', 'to': to, 'db': db, 'fromExists': True, 'toExists': False, 'rel': False})
    empty = {'k': 'B', 'from': '/w', 'to': '/n', 'rename': False, 'oldExists': False, 'noWorkspace': False, 'restart': False, 'sourceRead': False,
             'coedit': False, 'scopeSessions': [], 'sessions': [], 'worktrees': [], 'gitRoots': [], 'gitTops': [], 'held': [], 'precheck': [],
             'prCreating': [], 'github': [], 'rel': False}
    out.append(empty)
    out.append({**empty, 'oldExists': True, 'noWorkspace': True, 'restart': True, 'sourceRead': True, 'coedit': True,
                'held': ['/w', '/n'], 'precheck': ['/w', '/n'], 'prCreating': ['/w', '/n'], 'github': ['/w', '/n']})
    out.append({**empty, 'rename': True})
    out.append({'k': 'U', 'roots': [], 'outs': [], 'known': [], 'kd2': False})
    out.append({'k': 'U', 'roots': ['/r1'], 'outs': [{'ok': True, 'how': 'code', 'out': ''}], 'known': [], 'kd2': False})
    out.append({'k': 'T', 'ok': True, 'how': 'code', 'out': '', 'kd3': False})
    out.append({'k': 'J', 'from': '', 'to': '', 'ids': [], 'counts': {k: 0 for k in COUNTS}, 'found': [], 'unknown': [], 'rename': None})
    out.append({'k': 'R', 'raw': json.dumps({'version': 1, 'projectId': 'p', 'from': '/a', 'to': '/b', 'planId': 'x', 'stage': 'db', 'at': 5, 'archives': []})})
    out.append({'k': 'R', 'raw': '{}'})
    out.append({'k': 'A', 'to': '', 'db': '', 'rel': False})
    for top, path in (('/w', '/w/a/..'), ('/w', '/w/../o'), ('/w/a/..', '/w/b'), ('/w', '/o/../w/a'), ('/w', '/../w'), ('/w/a/../../n', '/n/x')):
        out.append({**empty, 'sessions': [{'id': 'a', 'projectPath': path, 'running': True, 'busy': None, 'foreign': False}], 'gitTops': [top]})
    for cs in out:
        cs['fixed'] = True
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    gens = [gen_blocks] * 5 + [gen_unmanaged] * 3 + [gen_top, gen_plan, gen_plan, gen_shape, gen_shape, gen_shape]
    for _ in range(args.random):
        cases.append(r.choice(gens)(r))
    for stage in STAGES:     # the recovery tables, exhaustively
        for db in (None, '/b', '/b/', '/a', ''):
            cases.append({'k': 'A', 'to': '/b', 'db': db, 'rel': False})
            for fe in (False, True):
                for te in (False, True):
                    cases.append({'k': 'N', 'stage': stage, 'to': '/b', 'db': db, 'fromExists': fe, 'toExists': te, 'rel': False})
    for te in (False, True):
        for fe in (False, True):
            for done in (False, True):
                cases.append({'k': 'S', 'toExists': te, 'fromExists': fe, 'done': done})
    base = {'version': 1, 'projectId': 'p', 'from': '/a', 'to': '/b', 'planId': 'x', 'stage': 'db', 'at': 5, 'archives': [{'from': '/f', 'to': '/t', 'done': True}]}
    for key in list(base) + ['rename']:
        for val in VALS + [KeyError]:
            job = json.loads(json.dumps(base))
            if val is KeyError:
                job.pop(key, None)
            else:
                job[key] = val
            cases.append({'k': 'R', 'raw': json.dumps(job).replace('"@@INF@@"', '1e999')})
    for key in ('from', 'to', 'done'):
        for val in VALS + [KeyError]:
            job = json.loads(json.dumps(base))
            if val is KeyError:
                job['archives'][0].pop(key)
            else:
                job['archives'][0][key] = val
            cases.append({'k': 'R', 'raw': json.dumps(job).replace('"@@INF@@"', '1e999')})
    cases += fixed_cases()
    big = 'a' * 1048577
    cases.append({'k': 'J', 'from': big, 'to': 'b', 'ids': [], 'counts': {k: 1 for k in COUNTS}, 'found': [], 'unknown': [], 'rename': None, 'big': True})
    cases.append({'k': 'J', 'from': 'a' * 1048576, 'to': 'b', 'ids': ['i'], 'counts': {k: 0 for k in COUNTS}, 'found': [], 'unknown': [], 'rename': None})
    cases.append({'k': 'J', 'from': 'a', 'to': 'b', 'ids': [], 'counts': {k: 1099511627775 for k in COUNTS}, 'found': [], 'unknown': [], 'rename': {'fromName': big, 'toName': 'z'}, 'big': True})
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def wt_tokens(wts, held):
    toks = [str(len(wts))]
    for w in wts:
        toks += [hx(w['dir']), hx(w['sourceRoot']), STG[w['stage']], '0' if w['kind'] == 'worktree' else '1', b(w['dir'] in held), b(w['inside'])]
    return toks


def harness_line(cs, aux):
    k = cs['k']
    if k == 'B' or k == 'P':
        folders = [bytes.fromhex(x[1:]).decode('utf-8') for x in aux.split(',')] if aux else []
        if k == 'P':
            return ' '.join(['P', hx(cs['from']), hx(cs['to']), lx(cs['gitRoots'])] + wt_tokens(cs['worktrees'], []) + [lx(cs['gitTops'])])
        held = set(cs['held'])
        toks = ['B', hx(cs['from']), hx(cs['to']), b(cs['oldExists']), b(cs['rename']), b(cs['noWorkspace']), b(cs['restart']), b(cs['sourceRead']),
                b(cs['coedit']), b(cs['from'] in held), b(cs['to'] in held), b(cs['from'] in cs['precheck']), b(cs['to'] in cs['precheck']), lx(cs['scopeSessions'])]
        toks.append(str(len(cs['sessions'])))
        for s in cs['sessions']:
            toks += [hx(s['id']), hx(s['projectPath']), b(s['running']), BUSY[s['busy']], b(s['foreign'])]
        toks += wt_tokens(cs['worktrees'], held)
        ws = [(i, sid) for i, w in enumerate(cs['worktrees']) for sid in w['sessionIds']]
        toks.append(str(len(ws)))
        for i, sid in ws:
            toks += [str(i), hx(sid)]
        toks += [lx(cs['gitRoots']), lx(cs['gitTops']), str(len(folders))]
        for f in folders:
            toks += [b(f in cs['prCreating']), b(f in cs['github'])]
        return ' '.join(toks)
    if k == 'U':
        toks = ['U', lx(cs['roots']), str(len(cs['outs']))]
        for o in cs['outs']:
            toks += [b(o['ok']), hx(o['out'])]
        return ' '.join(toks + [lx(cs['known'])])
    if k == 'T':
        return ' '.join(['T', b(cs['ok']), hx(cs['out'])])
    if k == 'J':
        c = cs['counts']
        toks = ['J', hx(cs['from']), hx(cs['to']), lx(cs['ids'])] + [str(c[x]) for x in COUNTS]
        toks.append(str(len(cs['found'])))
        for f in cs['found']:
            toks += [hx(f['root']), hx(f['path'])]
        rn = cs['rename']
        return ' '.join(toks + [lx(cs['unknown']), b(rn is not None), hx(rn['fromName'] if rn else ''), hx(rn['toName'] if rn else '')])
    if k == 'R':
        return shape_line(cs['raw'])
    if k == 'A':
        return ' '.join(['A', optx(cs['db']), hx(cs['to'])])
    if k == 'N':
        return ' '.join(['N', str(STAGES.index(cs['stage'])), optx(cs['db']), hx(cs['to']), b(cs['fromExists']), b(cs['toExists'])])
    if k == 'S':
        return ' '.join(['S', b(cs['toExists']), b(cs['fromExists'])])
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
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/relocblock.rs')))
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
    assert not bad, f'ts != spec outside the KDs: {bad[:2]}'
    extra = []
    for cs, e in zip(cases, expect):
        want, spec_row, kd, aux = e.split('\t')
        cs['line'] = harness_line(cs, aux)
        cs['want'] = spec_row
        cs['kd'] = kd
        if cs['k'] == 'B':    # the PR check folder list is a result of its own (pr_folders)
            extra.append({**cs, 'k': 'P', 'line': harness_line({**cs, 'k': 'P'}, aux), 'want': aux or '_', 'kd': ''})
    return cases + extra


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
    'pr_live': ('if vec_get::<WtB>(worktrees, w).inside && live(vec_get::<WtB>(worktrees, w)) {\n      out = push_new', 'if vec_get::<WtB>(worktrees, w).inside {\n      out = push_new'),
    'pr_no_dedup': ('if has_text(out, folder) || len(out) >= 1099511627775 {', 'if len(out) >= 1099511627775 {'),
    'pr_no_tops': ('  let mut t: usize = 0;\n  while t < len(git_tops)\n    invariant t <= len(git_tops)\n    decreases len(git_tops) - t\n  {\n    out = push_new', '  let mut t: usize = len(git_tops);\n  while t < len(git_tops)\n    invariant t <= len(git_tops)\n    decreases len(git_tops) - t\n  {\n    out = push_new'),
    'sort_descending': ('let c: i64 = str_cmp(a.id, b.id);', 'let c: i64 = str_cmp(b.id, a.id);'),
    'busy_terminal_code': ('if b == Busy::Terminal {\n            evs = add(move evs, Code::Terminal,', 'if b == Busy::Terminal {\n            evs = add(move evs, Code::Apply,'),
    'foreign_always': ('if vec_get::<SessB>(sessions, at).foreign {', 'if true {'),
    'running_never': ('if vec_get::<SessB>(sessions, at).running {', 'if false {'),
    'cand_dead_worktree': ('if live(vec_get::<WtB>(worktrees, o)) && top_holds(', 'if top_holds('),
    'cand_no_project_path': ('|| within_any(git_tops, vec_get::<SessB>(sessions, i).project_path)', ''),
    'wt_busy_merging': ('|| vec_get::<WtB>(worktrees, w).stage == Stage::Merging', ''),
    'wt_busy_held': ('|| vec_get::<WtB>(worktrees, w).held {', '{'),
    'wt_path_only': ('if !any {', 'if false {'),
    'held_to': ('if scope.held_to {', 'if false {'),
    'precheck_from_to': ('if scope.precheck_from {\n    evs = add(move evs, Code::SchedulePrecheck, "", false, scope.from, true);', 'if scope.precheck_from {\n    evs = add(move evs, Code::SchedulePrecheck, "", false, scope.to, true);'),
    'pr_create_github': ('if p < len(pr) && vec_get::<PrFlag>(pr, p).creating {', 'if p < len(pr) && vec_get::<PrFlag>(pr, p).github {'),
    'coedit_path': ('Code::CoeditUnsaved, "", false, scope.from, true', 'Code::CoeditUnsaved, "", false, scope.to, true'),
    'old_alive_rename': ('if !scope.rename && scope.old_exists && alive_worktree {', 'if scope.old_exists && alive_worktree {'),
    'old_alive_copy': ('if vec_get::<WtB>(worktrees, w).kind == WtKind::Worktree {\n        alive_worktree = true;', 'if true {\n        alive_worktree = true;'),
    'first_path_last': ('&& vec_get::<Ev>(evs, x).has_path && !have {', '&& vec_get::<Ev>(evs, x).has_path {'),
    'unman_first': ('if first {\n          first = false;', 'if false {\n          first = false;'),
    'unman_cr': ('if end < n && line_end > start && byte(text, line_end - 1) == 13 {', 'if false {'),
    'unman_known': ('!has_text(known, path) && ', ''),
    'unman_dedup': ('&& !has_path(found, path)', ''),
    'unman_sort_desc': ('return str_cmp(a.path, b.path);', 'return str_cmp(b.path, a.path);'),
    'top_trim_end': ('while hi > lo && is_blank(byte(out, hi - 1))', 'while false && hi > lo && is_blank(byte(out, hi - 1))'),
    'top_failed_run': ('if !ok {\n    return None;', 'if false {\n    return None;'),
    'plan_count_key': ('"worktrees", counts.worktrees,', '"worktrees", counts.schedules,'),
    'plan_ids_unsorted': ('vec_sort_by::<IdKey>(inout keys, by_id);\n  return move keys;', 'return move keys;'),
    'plan_rename_dropped': ('if has_rename {', 'if false {'),
    'shape_stage_linking': ('if string_eq(s, "linking") { return Some(JobStage::Linking); }', 'if string_eq(s, "linking") { return Some(JobStage::Links); }'),
    'shape_version': ('return n == 1;', 'return n >= 1;'),
    'shape_num_other': ('JVal::NumOther => { return true; },', 'JVal::NumOther => { return false; },'),
    'shape_done': ('&& is_bool(item.done)', ''),
    # inside the copied map_path block (bench/l3/relocrows' and relocscope's mutants of the same fns)
    # (keeping the pop when the last kept span is '..' is an equivalent change here: only absolute paths are normalised)
    'norm_dotdot_no_pop': ('if k > 0 && !is_dotdot(p, vec_get::<Span>(spans, k - 1).lo, vec_get::<Span>(spans, k - 1).hi) {', 'if false {'),
    'sep_posix_backslash': ('return b == 47 || (windows && b == 92);', 'return b == 47 || b == 92;'),
    'within_key_boundary': ('return n < len(p) && eq_range(p, 0, r, 0, n) && p[n] == 47;', 'return n < len(p) && eq_range(p, 0, r, 0, n);'),
    'rename_db_stage': ('stage == JobStage::Links || stage == JobStage::Db', 'stage == JobStage::Links'),
    'rename_to_only': ('if to_exists && !from_exists {', 'if to_exists {'),
    'recovery_inverted': ('if string_eq(p, to) {\n        return Recover::Finished;\n      }\n      return Recover::Rollback;', 'if string_eq(p, to) {\n        return Recover::Rollback;\n      }\n      return Recover::Finished;'),
    'archive_occupied': ('if from_exists {\n    return ArchStep::Occupied;', 'if false {\n    return ArchStep::Occupied;'),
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


# Language-forced differences (GAPS LMAPTU-G4: a push must stay in bounds, so Pruv has bounded push helpers and passes `bad`
# through the two builders that use them; hand pushes plainly). `base`: relocrows' copied block names push_spans' first
# parameter so in Pruv and `out` in hand.
PUSH_HELPERS = {'push_c', 'push_s', 'push_u'}
BAD_THREADED = {'push_count', 'join_pair'}


def structure():
    def shapes(file):
        src = re.sub(r'(?m)//.*$', '', (HERE / file).read_text())
        fns = []
        for name, params in re.findall(r'^(?:pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            names = re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)
            if name in PUSH_HELPERS:
                continue
            if name in BAD_THREADED:
                names = [a for a in names if a != 'bad']
            if name == 'push_spans':
                names = ['out' if a == 'base' else a for a in names]
            fns.append((name, names))
        types = []
        for kind, name, body in re.findall(r'^(?:pub )?(enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'\w+', re.sub(r'\([^)]*\)', '', body))))
        return fns, types
    h, p = shapes('hand/relocblock.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} fns, {len(p[1])} types in root.pruv; {len(h[0])} / {len(h[1])} in hand; shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h, p):
            for x, y in zip(a, b2):
                if x != y:
                    print('  hand', x, '\n  pruv', y)
                    break
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    r = random.Random(7)

    def blocks(ns, nw, nws):
        ids = [f'{r.randrange(10 ** 8):08d}-s{k}' for k in range(ns)]
        sess = [{'id': ids[k], 'projectPath': ('/w/p%d' % (k % 40)) if k % 2 else '/x/%d' % k, 'running': k % 11 == 0,
                 'busy': [None, None, None, 'terminal', 'delegation', 'apply', 'restore'][k % 7], 'foreign': k % 13 == 0} for k in range(ns)]
        wts = [{'dir': f'/w/p{k % 40}/d{k}', 'sourceRoot': f'/w/p{k % 40}', 'stage': list(STG)[k % 5], 'kind': 'worktree' if k % 3 else 'copy',
                'inside': k % 4 != 0, 'sessionIds': [ids[(k * 7 + j) % ns] for j in range(nws // max(nw, 1))]} for k in range(nw)]
        tops = ['/w/p1', '/w/p2', '/n/p3', '/x/1']
        return {'k': 'B', 'from': '/w', 'to': '/n', 'rename': False, 'oldExists': True, 'noWorkspace': False, 'restart': False, 'sourceRead': True,
                'coedit': True, 'scopeSessions': ids[::3], 'sessions': sess, 'worktrees': wts, 'gitRoots': ['/w/p1', '/w/p5'], 'gitTops': tops,
                'held': ['/w/p1/d1', '/w'], 'precheck': ['/n'], 'prCreating': ['/w', '/w/p1'], 'github': ['/w/p2', '/n']}
    cells = []
    for name, (ns, nw, nws), n in (('blocks_M', (200, 100, 300), 400), ('blocks_L', (2000, 1000, 3000), 10)):
        cs = blocks(ns, nw, nws)
        folders = ['/w', '/n'] + cs['gitRoots'] + [w['dir'] for w in cs['worktrees'] if w['inside'] and w['stage'] != 'removed'] + cs['gitTops']
        cs['aux'] = ','.join(hx(x) for x in dict.fromkeys(folders))
        cells.append((name, cs, n))
    pr = dict(cells[0][1])
    cells.append(('prfolders_M', {**pr, 'k': 'P', 'aux': ''}, 2000))
    outs = [{'ok': True, 'out': '\n'.join(f'worktree /r{i}/wt{j}\nHEAD abc\nbranch refs/heads/b{j}\n' for j in range(50))} for i in range(10)]
    cells.append(('unmanaged_M', {'k': 'U', 'roots': [f'/r{i}' for i in range(10)], 'outs': outs, 'known': [f'/r{i}/wt{j}' for i in range(10) for j in range(0, 50, 5)]}, 400))
    cells.append(('plan_M', {'k': 'J', 'from': '/w', 'to': '/n', 'ids': [f'{r.randrange(10 ** 8):08d}-s{k}' for k in range(500)], 'counts': {c: 12 for c in COUNTS},
                             'found': [{'root': f'/r{k}', 'path': f'/r{k}/wt{k}'} for k in range(100)], 'unknown': ['/u1', '/u2'], 'rename': {'fromName': 'a', 'toName': 'b'}}, 400))
    shape = {'version': 1, 'projectId': 'p', 'from': '/a', 'to': '/b', 'planId': 'x', 'stage': 'archive', 'at': 5,
             'archives': [{'from': f'/f{k}', 'to': f'/t{k}', 'done': k % 2 == 0} for k in range(200)]}
    cells.append(('shape_M', {'k': 'R', 'raw': json.dumps(shape)}, 2000))
    cells.append(('rename_recovery', {'k': 'N', 'stage': 'archive', 'to': '/b', 'db': '/a', 'fromExists': True, 'toExists': False}, 200000))
    for name, cs, n in cells:
        cs['name'] = name
        cs['n'] = n
        cs['line'] = harness_line(cs, cs.get('aux', ''))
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
        print(f'judged: {len(cases)} cases ({sum(bool(c.get("fixed")) for c in cases)} fixed incl. their P rows) {dict(Counter(c["k"] for c in cases))} KD {dict(Counter(c["kd"] for c in cases if c["kd"]))}', flush=True)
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
