"""LMAP-EJ runner: generated cases (boundaries + random) judged by Node on Lair src/backend/common-memory-store.ts at
654d6c67, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv on both back ends; smoke perf cells
(M/L calls) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '654d6c67'
LAIR_FILES = ['src/backend/common-memory-store.ts', 'src/shared/common-memory.ts', 'src/backend/expiry.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='calls in the M and L perf cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of one Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


# ---------------------------------------------------------------- case generator
# Kinds: T normalizeTurnMemory, M normalizeMemoryCandidates, F normalizeTurnMemoryFields, O overLimit, D toDecision,
# U undoCandidate, E noteCandidateExpiry. `v` is the raw `unknown` value ("__undefined" for a top-level undefined).
# Texts avoid Unicode whitespace other than U+2028 / U+2029 (KD-1, inherited from memtext).
ODD = [None, 0, 1, -1, 1.5, True, False, [], {}, 'x', 2 ** 53, -(2 ** 53), 2 ** 53 - 1]
STATES = ['sent', 'withdrawn', 'off', 'Sent', 'sent ', '', 'on']
REASONS = ['temporary', 'session-off', 'empty', 'Empty', '', 'other']
SCOPES = ['global', 'project', 'session', 'Global', 'team', '', 'global ', 'sessio']
VERSIONS = ['0123456789ab', 'abcdef012345', 'ABCDEF012345', '0123456789a', '0123456789abc', '0123456789ag', '', 'ffffffffffff']
IDS = ['m', 'mem-1', 'A_b-9', 'x' * 80, 'x' * 81, '', 'a b', 'a.b', '가', 'Z' * 79 + '-', 'id\n']
KEYS = ['m1', 'm9', 'm10', 'm99', 'm0', 'm01', 'm100', 'M1', 'm', 'mx', 'm1 ', ' m1', 'm٣', 'n1', '']
TEXT_ALPHA = list('ab ') + ['가', '나', ' ', '\n', '\r', '\t', '\x01', '\x7f', '\x85', ' ', 'é', '😀', '.', '\x0b']
EXPIRY = ['2030-01-02T03:04Z', '2030-01-02 03:04+09:00', '2030-01-02', '2030-01-02 23:59', '2030-02-30', '2030-13-01',
          'tomorrow', '', '  2031-05-06T07:08:09.123456-0130  ', '9999-12-31T23:59:59.999Z', '10000-01-01', '0999-12-31T00:00Z',
          '2030-01-02T24:00Z', '2030-01-02T03:04:60Z']
SENS = ['', 'pw', 'x' * 80, 'x' * 81, '가' * 80, '가' * 81, '😀' * 40, '😀' * 41, 'a' + '😀' * 40]


def pick(r, xs, odd=0.15):
    return r.choice(ODD) if r.random() < odd else r.choice(xs)


def text(r):
    k = r.random()
    if k < 0.1:
        n = r.choice([499, 500, 501, 502])
        return r.choice([' ', '\n ', '']) + r.choice(['가', 'a', '😀']) * n + r.choice(['', ' ', '\n', '\x01'])
    if k < 0.15:
        return r.choice(['', ' ', '\n\n', '\x01\x02', '   '])
    return ''.join(r.choice(TEXT_ALPHA) for _ in range(r.randint(0, 20)))


def rec(r, fields):
    o = {}
    for k, f in fields.items():
        if r.random() < 0.85:
            o[k] = f()
    return o


def gen_tm(r):
    if r.random() < 0.06:
        return r.choice(['__undefined', None, 3, 'sent', [], [{'state': 'sent'}]])
    items = lambda: ([pick(r, [None], 0.3) if r.random() < 0.1 else rec(r, {
        'id': lambda: pick(r, IDS), 'scope': lambda: pick(r, SCOPES),
        'rev': lambda: pick(r, [1, 2, 7, 0, -3, 2 ** 53 - 1, 2 ** 53, 1.5, '1'], 0.1)}) for _ in range(r.randint(0, 6))]
        if r.random() < 0.9 else pick(r, [None], 1))
    return rec(r, {'state': lambda: pick(r, STATES), 'reason': lambda: pick(r, REASONS), 'version': lambda: pick(r, VERSIONS),
                   'chars': lambda: pick(r, [0, 1, 500, -1, 2 ** 53 - 1, 2 ** 53, 0.5, '3']), 'items': items})


def gen_cand(r, keys):
    if r.random() < 0.05:
        return r.choice([None, 1, 'm1', []])
    e = rec(r, {'key': lambda: pick(r, keys, 0.05), 'text': lambda: text(r) if r.random() > 0.05 else r.choice(ODD),
                'scope': lambda: pick(r, SCOPES[:5], 0.05), 'expiresAt': lambda: pick(r, EXPIRY, 0.1),
                'rule': lambda: r.choice([True, True, False, 1, 'true']), 'projectId': lambda: pick(r, IDS),
                'sensitive': lambda: pick(r, SENS)})
    for k, need in (('key', 0.97), ('text', 0.97), ('scope', 0.95)):
        if k not in e and r.random() < need:
            e[k] = {'key': lambda: r.choice(keys), 'text': lambda: text(r), 'scope': lambda: r.choice(SCOPES[:3])}[k]()
    if 'expiresAt' in e and r.random() < 0.5:
        del e['expiresAt']
    return e


def gen_mc(r):
    if r.random() < 0.05:
        return r.choice(['__undefined', None, {}, 'm1', 3])
    keys = r.sample(KEYS[:6], 3) + KEYS
    return [gen_cand(r, keys[:4] if r.random() < 0.7 else keys) for _ in range(r.randint(0, 8))]


def iso(r):
    return f'20{r.randint(1, 99):02d}-{r.randint(1, 12):02d}-{r.randint(1, 28):02d}T{r.randint(0, 23):02d}:' \
           f'{r.randint(0, 59):02d}:{r.randint(0, 59):02d}.{r.randint(0, 999):03d}Z'


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # Fixed boundaries.
    for c in [
        {'state': 'sent', 'items': [{'id': 'a', 'rev': 1, 'scope': 'global'}] * 4001},
        {'state': 'off', 'items': [{'id': 'a', 'rev': 1, 'scope': 'global'}, {'id': 'a', 'rev': 1, 'scope': 'global'}]},
        {'state': 'withdrawn', 'reason': 'empty', 'version': 'abcdef012345', 'chars': 0},
    ]:
        cases.append({'k': 'T', 'v': c})
    for c in [
        [{'key': 'm1', 'text': '가' * 500, 'scope': 'global'}, {'key': 'm2', 'text': '가' * 501, 'scope': 'global'}],
        [{'key': 'm1', 'text': '가' * 501, 'scope': 'global'}, {'key': 'm1', 'text': 'b', 'scope': 'global'}],
        [{'key': 'm1', 'text': 'a', 'scope': 'global'}, {'key': 'm1', 'text': 'b', 'scope': 'global'}],
        [{'key': f'm{i}', 'text': 'a', 'scope': 'global'} for i in range(1, 6)],
        [{'key': 'm1', 'text': 'a', 'scope': 'global', 'rule': True},
         {'key': 'm2', 'text': 'a', 'scope': 'session', 'rule': True, 'expiresAt': '2030-01-02'},
         {'key': 'm3', 'text': 'a', 'scope': 'project', 'rule': True, 'expiresAt': 'nope'}],
        [{'key': 'm1', 'text': ' \n ', 'scope': 'global'}, {'key': 'm1', 'text': 'x', 'scope': 'global', 'expiresAt': None}],
        [{'key': 'm1', 'text': '😀' * 500, 'scope': 'global', 'sensitive': '😀' * 40}],
    ]:
        cases.append({'k': 'M', 'v': c})
    for used in (0, 1499, 1500, 1501, 2000):
        for chars in (0, 1, 499, 500, 501):
            for counted in (True, False):
                cases.append({'k': 'O', 'v': {'chars': chars, 'used': used, 'counted': counted}})
    for st in ('saved', 'dismissed', 'Saved', ''):
        for how in ('candidate', 'auto', 'rules', 'Auto', ''):
            if how in ('candidate', 'auto', 'rules') or st == 'saved':
                cases.append({'k': 'D', 'v': {'state': st, 'how': how}})
    # Random.
    for _ in range(args.random):
        k = r.random()
        if k < 0.3:
            cases.append({'k': 'T', 'v': gen_tm(r)})
        elif k < 0.65:
            cases.append({'k': 'M', 'v': gen_mc(r)})
        elif k < 0.8:
            t = {}
            for f, g_ in (('memory', lambda: gen_tm(r)), ('memoryAuto', lambda: r.choice([True, False, 1, None, 'true'])),
                          ('memoryCandidates', lambda: gen_mc(r))):
                if r.random() < 0.7:
                    v = g_()
                    t[f] = None if v == '__undefined' else v
            cases.append({'k': 'F', 'v': t})
        elif k < 0.85:
            cases.append({'k': 'O', 'v': {'chars': r.randint(0, 700), 'used': r.randint(0, 2100), 'counted': r.random() < 0.7}})
        elif k < 0.9:
            dec = None if r.random() < 0.1 else {'state': r.choice(['saved', 'dismissed']), 'how': r.choice(['auto', 'candidate', 'rules']),
                                                  'memoryId': r.choice(['mem-1', None, '']), 'rev': r.randint(1, 3)}
            cur = None if r.random() < 0.2 else {'id': 'mem-1', 'rev': r.randint(1, 3)}
            cases.append({'k': 'U', 'v': {'decided': dec, 'current': cur}})
        else:
            ends = sorted({iso(r) for _ in range(r.randint(0, 12))})
            x = r.choice(ends) if ends and r.random() < 0.3 else iso(r)
            if r.random() < 0.3:  # a non-UTC form of the same instant / a short form
                x = x[:-1] + '+00:00' if r.random() < 0.5 else x[:16] + 'Z'
            cases.append({'k': 'E', 'v': {'ends': ends, 'iso': x}})
    return cases


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'memnorm', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'memnorm.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    diffs = []
    for i, (e, line) in enumerate(zip(expect, p.stdout.splitlines())):
        h, s = line.split('|')
        for lane, got in (('hand', h), ('pruv', s)):
            if lane in lanes and got != e:
                diffs.append((lane, i, e, got))
    return diffs, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[1] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kinds = {}
    for cs, e in zip(cases, expect):
        kinds.setdefault(cs['k'], [0, 0])[0] += 1
        kinds[cs['k']][1] += e not in ('0', '-', '-1')
    print('judge: ' + ', '.join(f'{k} {n} ({m} kept/non-zero)' for k, (n, m) in kinds.items()))
    return cases, expect


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            failed = True; show_err(err)
            continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences: none')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
MUTANTS = [
    ('key-first-digit-0', [('k[1] < 49 || k[1] > 57', 'k[1] < 48 || k[1] > 57', 1),
                           ('k[1] >= 49 && k[1] <= 57', 'k[1] >= 48 && k[1] <= 57', 1)]),
    ('items-cap-1', [('  return 4000;', '  return 1;', 1), ('ensures result == 4000', 'ensures result == 1', 1),
                     ('len(result) <= 4000', 'len(result) <= 1', 1), ('len(out) <= 4000', 'len(out) <= 1', 1)]),
    ('candidates-cap-4', [('ensures result == 3\n{\n  return 3;', 'ensures result == 4\n{\n  return 4;', 1),
                          ('len(result) <= 3', 'len(result) <= 4', 1), ('len(out) <= 3', 'len(out) <= 4', 1)]),
    ('no-seen-check', [('if !set_contains::<String>(seen, k) {', 'if true {', 1)]),
    ('item-limit-501', [('  return 500;', '  return 501;', 1), ('ensures result == 500', 'ensures result == 501', 1),
                        ('chars > 500 ==>', 'chars > 501 ==>', 1), ('chars <= 500 &&', 'chars <= 501 &&', 2)]),
    ('rule-keeps-expiry', [('if rule && expiry == 0 {', 'if rule {', 1), ('(rule && expiry == 0) == (result >= 4)', 'rule == (result >= 4)', 1)]),
    ('rev-ge-0', [('rev_ok && rev >= 1 && scope_code', 'rev_ok && rev >= 0 && scope_code', 1),
                  ('rev_ok && rev >= 1 && len(scope)', 'rev_ok && rev >= 0 && len(scope)', 1),
                  ('(!rev_ok || rev < 1 ||', '(!rev_ok || rev < 0 ||', 1),
                  ('&& revs[result[k]] >= 1', '&& revs[result[k]] >= 0', 1), ('&& revs[out[k]] >= 1', '&& revs[out[k]] >= 0', 1)]),
    ('undo-stale-before-current', [('  if !has_current {\n    return 2;\n  }\n  if !same_rev {\n    return 3;\n  }',
                                    '  if !same_rev {\n    return 3;\n  }\n  if !has_current {\n    return 2;\n  }', 1)]),
    ('expiry-dup-inserts', [('    return -1;\n  }\n  return low;', '    return low;\n  }\n  return low;', 1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for (_, backend), (name, edits) in [(b, m) for b in c.PAIRS for m in MUTANTS]:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build(backend, mdir / 'root.pruv', f'mut_{backend}_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'backend': backend, 'mutant': name, 'status': status})
        print(f'rs/{backend} mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke only (median ns over {args.rounds} rounds of n calls; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} calls={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
