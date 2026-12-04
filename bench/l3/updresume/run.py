"""LMAP-CT runner: generated cases (boundaries + random) judged by Node on the Lair source at 17101ad5
(src/desktop/update/workdir.ts line 149, src/desktop/update/resume.ts lines 5-42), hand Rust and Pruv compared on rs/rust
and rs/llvm; mutants of root.pruv; a structure check; perf cells against hand (decide_resume, M = 10,000 calls,
L = 1,000,000 calls). Every entry takes i64 / `str` / bool and returns i64, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '17101ad5'
WORKDIR = 'src/desktop/update/workdir.ts'
RESUME = 'src/desktop/update/resume.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {WORKDIR} and {RESUME} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/updresume.rs'

# The judged lines at LAIR_COMMIT: (file, line count, first line, last line, sha256 prefix of the lines joined by '\n'
# plus a final '\n', the first line's text). Each range is asserted by number, text and hash, so a different file
# cannot pass.
RANGES = [
    (WORKDIR, 266, 149, 149, 'c629eccb73bc7bee',
     "export const ACTIVE_STAGES: readonly JobStage[] = ['helper-started', 'waiting-exit', 'swapped', 'launched'];"),
    (RESUME, 43, 5, 42, '9c3009f61a9a42ec', '/**'),
]


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, total, a, b, h, first in RANGES:
        lines = source_text(f).split('\n')
        assert len(lines) == total, (f, len(lines))
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {WORKDIR} and {RESUME} match {LAIR_COMMIT} (number, first line, hash)')
    # ACTIVE_STAGES, then resume.ts after its imports (l2-3, dropped: both sit in one module)
    (dst / 'lair.ts').write_text(parts[0] + '\n\n' + parts[1] + '\n')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


STAGES = [str(k) for k in range(10)] + ['x']
B16, B64 = '2026.12.04-a1b2c', '2026.12.04-' + 'f' * 53
# (from, to, app): the relations that pick the branches, both sizes, from == to (a reinstall of the same build), an app
# that is a prefix / extension / last-byte miss of a build, empty and non-ASCII builds
def relations():
    out = []
    for a, b in [(B16, B16[:-1] + 'd'), (B64, B64[:-1] + 'e'), ('', 'x'), ('판-1', '판-2')]:
        out += [(a, b, a), (a, b, b), (a, b, 'other'), (a, a, a), (a, a, b), (a, b, a[:-1]), (a, b, b + '0'),
                (a, b, b[:-1] + 'Z')]
    return out


def bits(n):
    return ''.join('1' if n >> k & 1 else '0' for k in range(6))


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for st in STAGES:
        for f, t, a in relations()[:8]:
            for n in range(64):
                cases.append(f'D {st} {hx(f)} {hx(t)} {hx(a)} {bits(n)}')
        for f, t, a in relations()[8:]:
            for n in (0, 1, 2, 4, 8, 16, 32, 63):
                cases.append(f'D {st} {hx(f)} {hx(t)} {hx(a)} {bits(n)}')
    pool = [B16, B64, '', '1', 'a', 'é', '판', '2026.12.04', '2026.12.05']
    for _ in range(args.random):
        f = r.choice(pool)
        t = f if r.random() < 0.2 else r.choice(pool)
        a = r.choice([f, t, r.choice(pool)])
        cases.append(f'D {r.choice(STAGES)} {hx(f)} {hx(t)} {hx(a)} {bits(r.randrange(64))}')
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'updresume', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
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
                diffs.append((lane, cs[:200], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, ones = {}, {}
    for cs, e in zip(cases, expect):
        per[cs[0]] = per.get(cs[0], 0) + 1
        ones[f'{cs[0]}={e}'] = ones.get(f'{cs[0]}={e}', 0) + 1
    print('judge results:', dict(sorted(ones.items(), key=lambda kv: -kv[1])[:12]))
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('build_gate_or', '  if !is_from && !is_to {\n    return resume_none();', '  if !is_from || !is_to {\n    return resume_none();'),
    ('healthy_from', '    if !result_for_job && is_to {\n      return resume_finish();', '    if !result_for_job && is_from {\n      return resume_finish();'),
    ('failed_hold', '  if stage == stage_failed() {\n    return resume_none();', '  if stage == stage_failed() {\n    return resume_hold();'),
    ('held_flip', '    if result_for_job {\n      return resume_none();\n    }\n    return resume_finish();',
     '    if result_for_job {\n      return resume_finish();\n    }\n    return resume_none();'),
    ('rolled_to', '    if !result_for_job && is_from {\n      return resume_handoff();', '    if !result_for_job && is_to {\n      return resume_handoff();'),
    ('active_table', '    return 3;\n  } else if i == 2', '    return 6;\n  } else if i == 2'),
    ('active_drop', ' || stage == active_stage_at(3);', ';'),
    ('fail_mark_drop', '  if back_begin || fail_mark {', '  if back_begin {'),
    ('swapped_launched', 'stage == stage_launched() || new_moving', 'new_moving'),
    ('swap_mark_drop', ' || new_moved || swap_mark_matches;', ' || new_moved;'),
    ('hold_none', '  return resume_hold();\n}', '  return resume_none();\n}'),
    ('entry_to_from', '  let is_to: bool = string_eq(app_build, to_build);', '  let is_to: bool = string_eq(app_build, from_build);'),
    ('entry_from_swap', '  let is_from: bool = string_eq(app_build, from_build);', '  let is_from: bool = string_eq(to_build, from_build);'),
    ('code_watch', '  ensures result == 2\n{\n  return 2;', '  ensures result == 2\n{\n  return 3;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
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
        for n in args.cells.split(','):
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
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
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
