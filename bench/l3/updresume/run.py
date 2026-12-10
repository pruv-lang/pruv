"""Generated cases (boundaries + random + fixed) judged by Node on the Lair source (decideResume of
src/desktop/update/resume.ts, its ResumeDecision / ResumeFacts types, ACTIVE_STAGES of src/desktop/update/workdir.ts;
the host passes swapMarkMatches), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure
check; perf smoke against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
WORKDIR = 'src/desktop/update/workdir.ts'
RESUME = 'src/desktop/update/resume.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--lair-copy', help=f'a folder holding {WORKDIR} and {RESUME} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/updresume.rs'
g = None

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n' without a final
# newline). Each range is asserted by number and hash, so a different file cannot pass.
RANGES = [
    (WORKDIR, 149, 149, '6312ff5518e2c864a9bc0debc82887d91cc2b209fb1506a1970f55c2d3f3f243'),
    (RESUME, 5, 42, '5160c208429a78cbb1a50150dc0c7636f041be7e13ee2f3e94156d0bdcc5c93d'),
]


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text(encoding='utf-8')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, encoding='utf-8',
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, a, b, h in RANGES:
        w = '\n'.join(source_text(f).split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {WORKDIR} and {RESUME} match {LAIR_COMMIT} (number, sha256)')
    # ACTIVE_STAGES, then resume.ts after its imports (dropped: both sit in one module)
    (dst / 'lair.ts').write_text(parts[0] + '\n\n' + parts[1] + '\n', encoding='utf-8')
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
    return cases + fixed_cases()


# Fixed cases (LMAPWXWY-T1): boundaries named one by one, appended after the generated ones.
def fixed_cases():
    row = lambda st, f, t, a, n: f'D {st} {hx(f)} {hx(t)} {hx(a)} {bits(n)}'
    out = [row('x', f, t, a, 0) for f, t, a in relations()]                     # not a JobStage, each build relation
    out += [row(st, B16, B16, B16, 0) for st in STAGES[:10]]                    # each stage, a reinstall of the same build
    for st in STAGES[:10]:                                                      # empty and non-ASCII builds, app == to
        out += [row(st, 'x', '', '', 0), row(st, '판-1', '판-2', '판-2', 0)]
    out += [row(st, B16, B64, B64, n) for st in STAGES[2:6] for n in (0, 63)]   # active stages, all facts false / true
    return out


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
        sys.path.insert(0, str(REPO / 'tests'))
        import llvm_lto
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text(encoding='utf-8').replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)),
                       encoding='utf-8')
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
    print(f'{len(cases)} cases ({len(fixed_cases())} fixed)')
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
    ('build_gate_or', '    if !is_from && !is_to {\n', '    if !is_from || !is_to {\n'),
    ('healthy_from', 'if !facts.result_for_job && is_to {', 'if !facts.result_for_job && is_from {'),
    ('failed_hold', 'Stage::Failed => { return Decision::Nothing; }', 'Stage::Failed => { return Decision::Hold; }'),
    ('held_flip', '                    if facts.result_for_job {\n                        return Decision::Nothing;\n                    }\n                    return Decision::Finish;',
     '                    if facts.result_for_job {\n                        return Decision::Finish;\n                    }\n                    return Decision::Nothing;'),
    ('rolled_to', 'if !facts.result_for_job && is_from {', 'if !facts.result_for_job && is_to {'),
    ('active_drop_launched', '        Stage::Launched => { return true; }\n', ''),
    ('active_add_healthy', '        Stage::Launched => { return true; }\n',
     '        Stage::Launched => { return true; }\n        Stage::Healthy => { return true; }\n'),
    ('fail_mark_drop', 'if facts.steps.back_begin || facts.fail_mark {', 'if facts.steps.back_begin {'),
    ('swapped_launched', 'if s == Stage::Swapped || s == Stage::Launched || ', 'if s == Stage::Swapped || '),
    ('swap_mark_drop', '\n                            || facts.swap_mark_matches\n', '\n'),
    ('hold_none', 'return Decision::Hold;', 'return Decision::Nothing;'),
    ('entry_to_from', 'let is_to: bool = string_eq(app_build, to_build);', 'let is_to: bool = string_eq(app_build, from_build);'),
    ('entry_from_swap', 'let is_from: bool = string_eq(app_build, from_build);', 'let is_from: bool = string_eq(to_build, from_build);'),
    ('none_stage_hold', 'None => { return Decision::Nothing; }', 'None => { return Decision::Hold; }'),
    ('steps_new_moved_drop', 'facts.steps.new_moving || facts.steps.new_moved\n', 'facts.steps.new_moving\n'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text(encoding='utf-8')
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for _, backend in c.PAIRS:
        for name, old, new in MUTANTS[a:b]:
            assert src.count(old) == 1, name
            d = mdir / name
            d.mkdir(exist_ok=True)
            (d / 'root.pruv').write_text(src.replace(old, new), encoding='utf-8')
            exe, err = build(backend, f'mut_{backend}_{name}', d / 'root.pruv')
            if err:
                # only a verifier diagnostic kills; any other failure to build is BROKEN, not a kill
                stages = {e.get('stage') for e in err} if isinstance(err, list) else set()
                status = f'rejected ({err[0].get("code")})' if stages == {'verify'} else f'BROKEN ({str(err)[:120]})'
            else:
                res, rerr = compare(exe, cases, expect, lanes=('pruv',))
                status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
            results.append((backend, name, status))
            print(f'rs/{backend} mutant {name}: {status}', flush=True)
        mine = [s for b_, _, s in results if b_ == backend]
        killed = sum(not s.startswith(('SURVIVED', 'BROKEN')) for s in mine)
        print(f'rs/{backend}: {killed}/{len(mine)} mutants killed ({sum(s.startswith("rejected") for s in mine)} by the verifier'
              f'{", --no-verify" if args.no_verify else ""})', flush=True)
    return any(s.startswith(('SURVIVED', 'BROKEN')) for _, _, s in results)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, cell, lane):
    """allocations and peak heap bytes of one pass, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read().split()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return f'{out[0]} allocs, peak {out[1]} B, rss {rss} KB'


def run_perf():
    if sys.platform == 'darwin':
        print('performance smoke skipped on macOS')
        return
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        print(f'rs/{backend} perf smoke (ratio = Pruv / hand, median (min-max) of {args.rounds} alternating rounds)')
        print(p.stdout, end='')
        for cell in ('decide M', 'decide L', 'decide tiny'):
            print(f'  {cell}: hand {memory(exe, cell, "hand")} | Pruv {memory(exe, cell, "pruv")}', flush=True)


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same types (members in order) and fns, and per fn the same count of loops, ifs,
    matches and equality tests."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text(encoding='utf-8'))
    root = re.sub(r'//[^\n]*', '', ROOT.read_text(encoding='utf-8'))
    # contracts are not code: they sit between the signature and the `{` that opens the body
    root = re.sub(r'(?ms)^\s*(?:requires|ensures)\b.*?^\{', '{', root)

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = tuple(re.sub(r'\s+', ' ', re.sub(r'^pub ', '', m.strip())) for m in body.split(',') if m.strip())
            out.append((kind, name, members))
        return out

    def body(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        return src[start:src.index('\n}\n', start)]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        pats = [r'\b(?:while|for) ', r'\bif ', r'\bmatch ', r'==']
        h = tuple(len(re.findall(p, body(hand, name))) for p in pats)
        x = tuple(len(re.findall(p, body(root, name))) for p in pats)
        # the entry's byte compares are `string_eq` calls in Pruv
        if name == 'decide':
            x = x[:3] + (x[3] + body(root, name).count('string_eq'),)
        if h != x:
            diffs += 1
            print(f'  {name}: hand loops/ifs/matches/eqs {h}, root {x}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = False
if args.only in (None, 'structure'):
    failed |= check_structure()
if args.only != 'structure':
    WORK.mkdir(exist_ok=True)
    g, _ = c.configure(WORK)
    if args.only in (None, 'cases', 'mutants'):
        cases, expect = judged_cases()
        if args.only in (None, 'cases'):
            failed |= run_cases(cases, expect)
        if args.only in (None, 'mutants'):
            failed |= run_mutants(cases, expect)
    if args.only in (None, 'perf'):
        run_perf()
sys.exit(1 if failed else 0)
