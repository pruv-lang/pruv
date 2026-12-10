"""LMAP-AX runner: generated cases (boundaries + random) judged by Node on the Lair source at b90b6c53, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; a small perf cell (M/L) against hand.
Every entry but FIELD_FOCUS takes `Vec<String>` next to `str` params; rs/llvm builds them since LG-LLVM-4 (LMAPAJ-G1
closed), so both backends run every case from the full root.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'b90b6c53'
SRC = 'src/desktop/browser/fill-frame.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=15)
ap.add_argument('--sizes', default='16,10000', help='perf frame counts for the M and L cells (chain depth 16)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/fillframe.rs'

# The judged lines: fill-frame.ts at b90b6c53 is 78 lines; lines 1..54 (the header comment to the end of frameHolds)
# are loaded, lines 55..78 (the async ownersFocused, CDP `send`) are not. The line count and the anchor lines are
# asserted, so a different file cannot pass for this one.
FIELD_LINE = 'export const FIELD_FOCUS = `function () { return this === document.activeElement && this.isConnected; }`;'
CHAIN_LINE = 'export function sameOriginChain(tree: { all: FillFrameInfo[] }, frameId: string, origin: string): boolean {'
HOLDS_LAST = '  return now.top.origin === guard.origin && sameOriginChain(now, guard.frameId, guard.origin);'
OWNERS = 'export async function ownersFocused('


def source_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text().split('\n')
    assert len(lines) == 79 and lines[78] == '' and lines[19] == FIELD_LINE and lines[24] == CHAIN_LINE \
        and lines[52] == HOLDS_LAST and lines[53] == '}' and lines[59].startswith(OWNERS), 'not the b90b6c53 fill-frame.ts'
    (dst / 'fillframe.ts').write_text('\n'.join(lines[:54]) + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def fr(i, o, p, l=None):
    """one frame: id, origin, parent (None: null), loader (default L<id>)"""
    return {'i': hx(i), 'l': hx('L' + i if l is None else l), 'o': hx(o), 'p': None if p is None else hx(p)}


A, B, X = 'https://a.example', 'https://b.example', 'https://x.example'


def chain(n, origin=A, bad=-1, bad_origin=B, prefix='f'):
    """n frames, f0 the top (parent null) down to f{n-1}; frame `bad` has bad_origin"""
    return [fr(f'{prefix}{d}', bad_origin if d == bad else origin, None if d == 0 else f'{prefix}{d - 1}') for d in range(n)]


def fixed_trees():
    """(frames, target id, origin) boundary trees for C and R"""
    t = []
    t.append(([], 'f0', A))                                   # empty tree
    t.append(([], '', ''))
    for n in range(1, 19):                                    # chain lengths around the cap 16 (16 and 17 exact)
        t.append((chain(n), f'f{n - 1}', A))
        t.append((list(reversed(chain(n))), f'f{n - 1}', A))
    for bad in range(0, 17):                                  # one foreign origin at each depth of a 17 / 16 chain
        t.append((chain(16, bad=bad), 'f15', A))
    t.append((chain(17, bad=0), 'f16', A))                    # the foreign top sits past the cap
    t.append((chain(3), 'f2', B))                             # whole chain foreign to the asked origin
    t.append((chain(3), 'f9', A))                             # target missing
    t.append(([fr('f1', A, 'f0')], 'f1', A))                  # parent missing
    t.append(([fr('f0', A, 'f0')], 'f0', A))                  # self cycle
    t.append(([fr('a', A, 'b'), fr('b', A, 'a')], 'a', A))    # two-frame cycle
    t.append(([fr('f0', A, None), fr('f1', A, '')], 'f1', A))  # parent '' (not null), no frame ''
    t.append(([fr('', A, None), fr('f1', A, '')], 'f1', A))   # parent '' and a top frame with id ''
    t.append(([fr('', A, None)], '', A))
    t.append(([fr('f0', '', None)], 'f0', ''))                # opaque origin '' both sides
    t.append(([fr('f0', 'null', None)], 'f0', ''))
    # duplicate ids: the first match decides
    t.append(([fr('f0', A, None), fr('f1', A, 'f0'), fr('f1', B, 'f0')], 'f1', A))
    t.append(([fr('f0', A, None), fr('f1', B, 'f0'), fr('f1', A, 'f0')], 'f1', A))
    t.append(([fr('f0', A, None), fr('f1', A, None), fr('f1', A, 'f0')], 'f1', A))
    t.append(([fr('f0', A, None), fr('f1', A, 'f0'), fr('f1', A, None)], 'f1', A))
    t.append(([fr('f0', A, None), fr('f0', B, None), fr('f1', A, 'f0')], 'f1', A))
    t.append(([fr('f0', B, None), fr('f0', A, None), fr('f1', A, 'f0')], 'f1', A))
    t.append(([fr('f1', A, 'f0'), fr('f0', A, 'f1'), fr('f0', A, None)], 'f1', A))
    t.append(([fr('f0', A + '/', None)], 'f0', A))            # near-miss origins
    t.append(([fr('f0', 'HTTPS://A.EXAMPLE', None)], 'f0', A))
    t.append(([fr('f0', A, None), fr('é', A, 'f0')], 'é', A))
    return t


def tree_case(p, frames, f, o):
    return {'p': p, 'fr': frames, 'f': hx(f), 'o': hx(o)}


def guard(f, l, tf, tl, o, x=None):
    return {'f': hx(f), 'l': hx(l), 'tf': hx(tf), 'tl': hx(tl), 'o': hx(o), 'x': None if x is None else hx(x)}


def now(top, frames):
    return {'top': top, 'all': frames}


def fixed_holds():
    out = []
    for n in (1, 2, 3, 15, 16, 17):
        ch = chain(n)
        top = ch[0]
        tgt = f'f{n - 1}'
        out.append((now(top, ch), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A)))
        out.append((now(top, ch), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A, A)))
        out.append((now(top, ch), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A, '')))
        xc = [fr('f0', X, None)] + ch[1:]                       # a cross top: the top origin differs
        out.append((now(xc[0], xc), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A, X)))
        out.append((now(xc[0], xc), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A)))
        out.append((now(xc[0], xc), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A, A)))
        mid = chain(n, bad=n // 2)                               # a foreign frame in the middle
        out.append((now(mid[0], mid), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A)))
        out.append((now(mid[0], mid), guard(tgt, 'L' + tgt, 'f0', 'Lf0', A, bytes.fromhex(mid[0]['o']).decode())))
    ch = chain(3)
    top = ch[0]
    out.append((None, guard('f2', 'Lf2', 'f0', 'Lf0', A)))                       # no tree
    out.append((None, guard('f2', 'Lf2', 'f0', 'Lf0', A, A)))
    out.append((now(top, ch), guard('f2', 'Lf2', 'f9', 'Lf0', A)))               # top id differs
    out.append((now(top, ch), guard('f2', 'Lf2', 'f0', 'Lf9', A)))               # top loader differs
    out.append((now(top, ch), guard('f2', 'Lx', 'f0', 'Lf0', A)))                # target loader differs
    out.append((now(top, ch), guard('f2', 'Lf2', 'f0', 'Lf0', B)))               # target origin differs
    out.append((now(top, ch), guard('f9', 'Lf9', 'f0', 'Lf0', A)))               # target missing
    out.append((now(top, ch), guard('f0', 'Lf0', 'f0', 'Lf0', A)))               # the top itself, same origin: holds
    out.append((now(top, ch), guard('f0', 'Lf0', 'f0', 'Lf0', A, A)))            # the top itself, cross: never
    out.append((now(fr('f0', B, None), ch), guard('f2', 'Lf2', 'f0', 'Lf0', A)))  # now.top origin differs from all[0]
    out.append((now(fr('f0', B, None), ch), guard('f2', 'Lf2', 'f0', 'Lf0', A, B)))
    out.append((now(fr('f0', A, None), []), guard('f0', 'Lf0', 'f0', 'Lf0', A)))  # top not in all
    out.append((now(fr('', '', None), [fr('', '', None)]), guard('', 'L', '', 'L', '')))
    out.append((now(fr('', '', None), [fr('', '', None)]), guard('', 'L', '', 'L', '', '')))
    # duplicate target id: the first match's loader / origin decide
    dup = ch + [fr('f2', B, 'f1', 'Lz')]
    out.append((now(top, dup), guard('f2', 'Lf2', 'f0', 'Lf0', A)))
    out.append((now(top, dup), guard('f2', 'Lz', 'f0', 'Lf0', B)))
    out.append((now(top, dup), guard('f2', 'Lz', 'f0', 'Lf0', B, A)))
    dup2 = [ch[0], fr('f1', B, 'f0'), ch[1], ch[2]]
    out.append((now(top, dup2), guard('f2', 'Lf2', 'f0', 'Lf0', A)))
    out.append((now(top, dup2), guard('f2', 'Lf2', 'f0', 'Lf0', A, A)))
    return out


IDS = ['', 'a', 'b', 'c', 'd', 'A', 'é', 'f0', 'f1']
ORIGINS = ['', A, B, X, 'null', A + '/']


def rand_frames(r):
    n = r.randint(0, 8)
    ids = [r.choice(IDS) for _ in range(n)]
    out = []
    for k in range(n):
        p = None if r.random() < 0.3 else (r.choice(ids) if ids and r.random() < 0.8 else r.choice(IDS))
        out.append(fr(ids[k], r.choice(ORIGINS) if r.random() < 0.4 else A, p, r.choice(['La', 'Lb', '', 'L' + ids[k]])))
    return out


def rand_chain(r):
    n = r.randint(1, 18)
    ch = chain(n, bad=r.randrange(n) if r.random() < 0.3 else -1, bad_origin=r.choice(ORIGINS))
    if r.random() < 0.3:
        ch.insert(r.randint(0, n), fr(f'f{r.randrange(n)}', r.choice(ORIGINS), None if r.random() < 0.5 else 'f0'))
    if r.random() < 0.5:
        r.shuffle(ch)
    return ch, n


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'F'}]
    for frames, f, o in fixed_trees():
        cases.append(tree_case('C', frames, f, o))
        cases.append(tree_case('R', frames, f, o))
    cases += [{'p': 'H', 'now': nw, 'g': gd} for nw, gd in fixed_holds()]
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            if r.random() < 0.5:
                frames, f = rand_frames(r), r.choice(IDS)
            else:
                frames, n = rand_chain(r)
                f = f'f{r.randrange(n)}'
            cases.append(tree_case(r.choice('CR'), frames, f, r.choice(ORIGINS) if r.random() < 0.3 else A))
        else:
            if r.random() < 0.5:
                frames = rand_frames(r)
                tgt = r.choice(IDS)
            else:
                frames, n = rand_chain(r)
                tgt = f'f{r.randrange(n)}'
            top = r.choice(frames) if frames and r.random() < 0.8 else fr(r.choice(IDS), r.choice(ORIGINS), None)
            top_id, top_l = bytes.fromhex(top['i']).decode(), bytes.fromhex(top['l']).decode()
            hit = [x for x in frames if bytes.fromhex(x['i']).decode() == tgt]
            gl = bytes.fromhex(hit[0]['l']).decode() if hit and r.random() < 0.8 else r.choice(['La', 'Lb', ''])
            go = bytes.fromhex(hit[0]['o']).decode() if hit and r.random() < 0.8 else r.choice(ORIGINS)
            x = None if r.random() < 0.5 else (bytes.fromhex(top['o']).decode() if r.random() < 0.7 else r.choice(ORIGINS))
            gd = guard(tgt, gl, top_id if r.random() < 0.9 else r.choice(IDS), top_l if r.random() < 0.9 else 'Lq', go, x)
            cases.append({'p': 'H', 'now': None if r.random() < 0.05 else now(top, frames), 'g': gd})
    return cases


def t(h):
    return 'x' + h


def frames_field(frames):
    return '-' if not frames else ','.join(f"x{f['i']}:x{f['l']}:x{f['o']}:{'n' if f['p'] is None else 'x' + f['p']}"
                                            for f in frames)


def harness_line(cs):
    p = cs['p']
    if p == 'F':
        return 'F'
    if p == 'C':
        return f"C {frames_field(cs['fr'])} {t(cs['f'])} {t(cs['o'])}"
    if p == 'R':
        return f"R {frames_field(cs['fr'])} {t(cs['f'])}"
    g_ = cs['g']
    nw = cs['now']
    head = 'H 0 x x x -' if nw is None else \
        f"H 1 {t(nw['top']['i'])} {t(nw['top']['l'])} {t(nw['top']['o'])} {frames_field(nw['all'])}"
    return (f"{head} {t(g_['f'])} {t(g_['l'])} {t(g_['tf'])} {t(g_['tl'])} {t(g_['o'])} "
            f"{0 if g_['x'] is None else 1} {t(g_['x'] or '')}")


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'fillframe', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SB@', '.as_slice()' if backend == 'llvm' else '.as_bytes()'))
    exe = out / 'runner'
    cfg = ['--cfg', 'llvm'] if backend == 'llvm' else []
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', *cfg, str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    kinds, trues = {}, {}
    for cs, e in zip(cases, expect):
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        trues[cs['p']] = trues.get(cs['p'], 0) + (e == '1')
    print(f'cases by kind {kinds}; judged true {trues}')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for d in diffs[:12]:
            print('  DIFF', str(d)[:500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
FIND_FIRST = '''    if string_eq(vec_get::<String>(ids, i), id) {
      return i;
    }
    i = i + 1;
  }
  return -1;'''
FIND_LAST = '''    if string_eq(vec_get::<String>(ids, i), id) {
      last = i;
    }
    i = i + 1;
  }
  return last;'''
MUTANTS = [
    ('skip_origin', 'if k < 0 || !string_eq(vec_get::<String>(origins, k), origin) {', 'if k < 0 {'),
    ('depth_off_chain', 'while live && depth < MAX_DEPTH', 'while live && depth <= MAX_DEPTH'),
    ('depth_off_reach', '  while depth < MAX_DEPTH\n', '  while depth <= MAX_DEPTH\n'),
    ('depth_cap_15', 'const MAX_DEPTH: i64 = 16;', 'const MAX_DEPTH: i64 = 15;'),
    ('depth_cap_17', 'const MAX_DEPTH: i64 = 16;', 'const MAX_DEPTH: i64 = 17;'),
    ('last_match', '  let mut i: i64 = 0;\n  while i < len(ids)\n', '  let mut last: i64 = -1;\n  let mut i: i64 = 0;\n  while i < len(ids)\n'),
    ('reach_top_self', 'return depth > 0;', 'return depth >= 0;'),
    ('chain_end_live', '  return !live;', '  return true;'),
    ('holds_target_loader', ' || !string_eq(vec_get::<String>(loader_ids, t), loader_id)', ''),
    ('holds_top_loader', ' || !string_eq(top_loader, top_loader_id)', ''),
    ('holds_cross_top', 'string_eq(top_origin, cross) && ', ''),
    ('holds_top_origin', 'string_eq(top_origin, origin) && ', ''),
    ('cross_uses_chain', 'reaches_top(ids, parent_ids, has_parent, frame_id);',
     'same_origin_chain(ids, origins, parent_ids, has_parent, frame_id, origin);'),
    ('field_focus_text', 'this.isConnected; }', 'this.isConnected(); }'),
]


def mutant_source(src, name, old, new):
    assert src.count(old) == 1, name
    src = src.replace(old, new)
    if name == 'last_match':                  # the find keeps walking and returns the last match (its range kept
        assert src.count(FIND_FIRST) == 1     # in an invariant, so the verifier accepts it and the cases must catch it)
        src = src.replace(FIND_FIRST, FIND_LAST)
        inv = '    invariant 0 <= i && i <= len(ids)\n'
        assert src.count(inv) == 1
        src = src.replace(inv, inv + '    invariant -1 <= last && last < len(ids)\n')
    return src


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(mutant_source(src, name, old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} frames={n:<6} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
