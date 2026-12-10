"""LMAP-ACS runner: generated and fixed cases judged by Node on the Lair source at dc75b4738, hand Rust and Pruv compared
on rs/rust and rs/llvm; the structure diff (fns and types) of root.pruv against hand/budgettext.rs; mutants of
root.pruv; a smoke perf cell (M/L) with time, allocations, peak heap and max RSS against hand.
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='perf n (calls) for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the RANGES files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/budgettext.rs'
REPO = HERE.parents[2]

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of those lines joined by '\n'). Each range is
# cut by number and asserted by hash, so a different file cannot pass. The judge copy is the ranges joined in this
# order; Node strips the types and runs them as written. The card table inside BUDGET_TEXT rides along, not ported.
RANGES = [
    ('src/shared/schedule-lists.ts', 37, 37, '37560ec7c8373d001cdbbfc0d817088efef9f94dd1d0f3bc781103e1a6aaccce'),
    ('src/shared/request-budget.ts', 23, 23, '5a3c4f52a843f728f5e4f008c4ad5c1f2a4f699feed3092f8d301c7d086b4a6c'),
    ('src/shared/request-budget.ts', 26, 26, '9c01e952770b943e78d13e48d7230e74e7e84432b02d10374bd203ee7e230084'),
    ('src/shared/engine-text.ts', 54, 58, 'ab124fbaf9700f262112d4bd3afe404ad7841c0fef914976a4e047dfab89c4a9'),
    ('src/backend/request-budget.ts', 68, 110, '658ed563928a9cc884db1ea20dd6b7bab598547df60e55b2c7f2ab251765bd93'),
    ('src/backend/request-budget.ts', 113, 143, '7bb2ac32d84b165fb45087efe8c7431b6ecb632595e8c0bd2308ab25e827bd0e'),
    ('src/backend/request-budget.ts', 157, 160, 'a51097376e3e5b686f1a659b382d8544fb390f180d4a955425aa5c21e72fc013'),
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """budget.ts: the RANGES as of LAIR_COMMIT (git show, or --lair-copy), each asserted by number and hash."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    out = []
    count = 0
    for f, a, b, h in RANGES:
        if f not in texts:
            if args.lair_copy:
                texts[f] = (Path(args.lair_copy) / f).read_text()
            else:
                texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                          text=True, check=True).stdout
        w = '\n'.join(texts[f].split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
        out.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, hash)')
    (dst / 'budget.ts').write_text('\n'.join(out) + '\n')
    return dst


SAFE = 2 ** 53 - 1
MS = [0, 1, 59999, 60000, 60001, 119999, 120000, 7199999, 7200000, 7200001, 86400000, SAFE - 59999, SAFE]
COUNTS = [0, 1, 2, 3, 23, 24, 25, 99, 999, -1, SAFE, -SAFE]
LIMITS = [[120, 24, 3, 2, 1], [0, 0, 0, 0, 0], [1, 1, 1, 1, 1], [1440, 999, 99, 99, 99], [60, 12, 2, 2, 1],
          [SAFE, SAFE, SAFE, SAFE, SAFE], [-SAFE, -1, -SAFE, -7, -SAFE], [10, 1, 1, 1, 1]]
LANGS = [0, 1, 2, 3]     # judge: ko, en, ja, zh (no ja / zh entries: ko); the Pruv / hand side gets the same code


def rand_int(r):
    k = r.random()
    if k < 0.5:
        return r.randint(0, 100)
    if k < 0.8:
        return r.randint(0, 10 ** r.randint(1, 15))
    return r.choice([-1, -r.randint(1, SAFE), SAFE, r.randint(0, SAFE)])


def gen_cases():
    """The generated set of the previous port; inputs outside the typed domain are dropped by typed_cases."""
    r = random.Random(args.seed)
    cases = []
    for reason in range(5):
        for lang in LANGS:
            for unl in (0, 1):
                for lim in LIMITS:
                    for k, ms in enumerate(MS):
                        used = [COUNTS[(k + j) % len(COUNTS)] for j in range(4)]
                        cases.append({'p': 'R', 'r': reason, 'ms': ms, 'u': used, 'l': lim, 'unl': unl, 'lang': lang})
    for _ in range(args.random):
        cases.append({'p': 'R', 'r': r.randrange(5), 'ms': r.choice(MS) if r.random() < 0.3 else r.randint(0, r.choice([10 ** 9, SAFE])),
                      'u': [rand_int(r) for _ in range(4)], 'l': [rand_int(r) for _ in range(5)],
                      'unl': r.randrange(2), 'lang': r.choice(LANGS)})
    for lang in LANGS:
        for unl in (0, 1):
            for lim in [0, 1, 9, 10, 120, 1440, -1, -SAFE, SAFE, 10 ** 15]:
                cases.append({'p': 'L', 'unl': unl, 'lim': lim, 'lang': lang})
        cases.append({'p': 'C', 'lang': lang})
    for has in (0, 1):
        for lim in LIMITS:
            cases.append({'p': 'B', 'has': has, 'l': lim})
    for _ in range(200):
        cases.append({'p': 'B', 'has': r.randrange(2), 'l': [rand_int(r) for _ in range(5)]})
    return cases


def outside(cs):
    """Why a case is outside the typed domain: 'lang' (ja / zh: not InstructionLanguage), 'negative' (counts, times and
    limits are non-negative in Lair: usize here), or None."""
    if cs.get('lang', 0) >= 2:
        return 'lang'
    values = [*cs.get('u', []), *cs.get('l', []), cs.get('ms', 0), cs.get('lim', 0)]
    return 'negative' if min(values) < 0 else None


def fixed_cases():
    """Boundaries the random generator rarely makes (GAPS LMAPWXWY-T1)."""
    cases = []
    for reason in range(5):
        for lang in (0, 1):
            for unl in (0, 1):
                for ms in (0, 59999, 60000, SAFE):
                    for v in (0, SAFE):
                        cases.append({'p': 'R', 'r': reason, 'ms': ms, 'u': [v] * 4, 'l': [v] * 5, 'unl': unl, 'lang': lang})
            # all values distinct, so a wrong field is visible
            cases.append({'p': 'R', 'r': reason, 'ms': 660000, 'u': [12, 13, 14, 15], 'l': [21, 22, 23, 24, 25], 'unl': 0,
                          'lang': lang})
    for lang in (0, 1):
        for unl in (0, 1):
            for lim in (0, SAFE):
                cases.append({'p': 'L', 'unl': unl, 'lim': lim, 'lang': lang})
    cases.append({'p': 'B', 'has': 0, 'l': [0] * 5})
    cases.append({'p': 'B', 'has': 1, 'l': [0] * 5})
    cases.append({'p': 'B', 'has': 1, 'l': [21, 22, 23, 24, 25]})
    return cases


def typed_cases():
    gen = gen_cases()
    why = [outside(cs) for cs in gen]
    kept = [cs for cs, w in zip(gen, why) if w is None]
    fixed = fixed_cases()
    print(f"cases: {len(gen)} generated, {why.count('lang')} dropped (ja / zh), {why.count('negative')} dropped "
          f"(negative), {len(kept)} kept + {len(fixed)} fixed")
    return kept + fixed


def harness_line(cs):
    p = cs['p']
    if p == 'R':
        return ' '.join(str(x) for x in ['R', cs['r'], cs['ms'], *cs['u'], *cs['l'], cs['unl'], cs['lang']])
    if p == 'L':
        return f"L {cs['unl']} {cs['lim']} {cs['lang']}"
    if p == 'C':
        return f"C {cs['lang']}"
    return ' '.join(str(x) for x in ['B', cs['has'], *cs['l']])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Out for sol::pruv_owned::PruvText { fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } fn tlen(&self) -> usize { self.as_slice().len() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        sys.path.insert(0, str(REPO / 'tests'))
        import llvm_lto
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = typed_cases()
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
    """Returns ((diffs, wire_diffs), err). wire_diffs: the refusalWire column of R cases."""
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, wire = [], []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] == want:
                continue
            if cs['p'] == 'R' and res[lane].split(' ')[:2] == want.split(' ')[:2]:
                wire.append((lane, cs, want, res[lane]))
            else:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, wire), None


# The one language-forced difference: the hand returns refusalWire as one record, Pruv as args + key
# (LMAPUS-L1 / LMAPPLAN107-G1).
SPLIT_FN = ('refusal_wire', ['refusal_wire_args', 'refusal_wire_key'])
SPLIT_TYPE = (('struct', 'WireText', ('key', 'used', 'limit')), ('struct', 'WireArgs', ('used', 'limit')))


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, apart from the listed split."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    hf = [n for f in fns(hand) for n in (SPLIT_FN[1] if f == SPLIT_FN[0] else [f])]
    ht = [SPLIT_TYPE[1] if t == SPLIT_TYPE[0] else t for t in types(hand)]
    rf, rt = fns(root), types(root)
    diffs = 0
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    print(f'structure diff vs hand: {diffs} ({len(rf)} fns, {len(rt)} types); listed: refusalWire split into '
          f'refusal_wire_args + refusal_wire_key, WireText -> WireArgs (LMAPUS-L1 / LMAPPLAN107-G1)')
    return bool(diffs)


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, wire = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; '
              f'refusalWire column (on the gate): {len(wire)} differences')
        for d in (diffs + wire)[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs or wire)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv, rs/rust)
MUTANTS = [
    ('minutes', 'return u.active_ms / 60000;', 'return u.active_ms / 6000;'),
    ('count_slot', 'BudgetCounter::Delegations => { return u.delegations; },', 'BudgetCounter::Delegations => { return u.commands; },'),
    ('slash', 'o = string_push_char(move o, 47);', 'o = string_push_char(move o, 58);'),
    ('space', 's = string_push_char(move s, 32);', 's = string_push_char(move s, 95);'),
    ('no_limit_en', 'return "no limit";', 'return "no-limit";'),
    ('unlimited_flip', '  if unlimited {\n    let nl', '  if !unlimited {\n    let nl'),
    ('name_commands', '"빌드·명령"', '"빌드/명령"'),
    ('pre_en', '"The request budget limit ("', '"The request budget limit ["'),
    ('lang_en', 'Lang::En => { return "The user raised the request budget limit ("; },\n    Lang::Ko => { return "사용자가 예산 한도("; },',
     'Lang::Ko => { return "The user raised the request budget limit ("; },\n    Lang::En => { return "사용자가 예산 한도("; },'),
    ('continue_pre_swap', 'let pre: str = continue_pre(lang);', 'let pre: str = refusal_pre(lang);'),
    ('card_en', 'with the work_card tool', 'with the work-card tool'),
    ('wire_key', '"budget.refusal."', '"budget.refusals"'),
    ('wire_used', 'return WireArgs { used: used, limit: limit };', 'return WireArgs { used: limit, limit: limit };'),
    ('unit_default', 'commands: 3, reviews: 2, checks: 1 };', 'commands: 3, reviews: 2, checks: 2 };'),
    ('unit_flag', 'BudgetUnit { limits: l, default_unlimited: false }', 'BudgetUnit { limits: l, default_unlimited: true }'),
    ('time-not-floored', 'return u.active_ms / 60000;', 'return u.active_ms / 1000;'),
    ('limit-swap', 'BudgetCounter::Reviews => { return l.reviews; },', 'BudgetCounter::Reviews => { return l.checks; },'),
    ('unit-default-flag', 'default_budget(), default_unlimited: true }', 'default_budget(), default_unlimited: false }'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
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
            n = len(res[0]) + len(res[1]) if res else 0
            status = 'detected (runner failed)' if rerr else f'detected ({n} cases)' if n else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<9} n={n:<7} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = check_structure() if args.only in (None, 'structure', 'cases') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
