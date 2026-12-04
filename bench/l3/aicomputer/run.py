"""LMAP-EY runner: generated cases (boundaries + random) judged by Node on Lair src/desktop/targets/ai-computer-route.ts
at 5ee126a9, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv on both back ends; smoke perf cells
against hand (clip L, resolve M over 200 computers, failure L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5ee126a9'
LAIR_FILES = ['src/desktop/targets/ai-computer-route.ts', 'src/shared/core-types.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='1000,100000', help='calls in the M (resolve) and L (clip, failure) perf cells')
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
# Kinds: C clip, R resolve, P computerPageForAi, K call. "__undefined" stands for undefined.
CLIP_ALPHA = ['a', 'Z', ' ', ',', '(', 'é', '가', '😀', '…', '𝔸']
IDS = ['local', 'LOCAL', 'Local', 'h1', 'H1', 'host-1', 'host-2', 'abc', 'ABC', 'É1', 'é1', 'İ', 'i̇', 'ß', 'SS', '', ' h1',
       'K', 'K', 'ﬀ', 'Ω']
NAMES = ['Office', 'office', 'OFFICE', 'Desk', 'desk ', 'local', '맥', 'Éa', 'éa', 'h1', 'Shared', 'K', 'ǅ', '']
QUERY_PAD = ['', ' ', '\t', '\n', '\r\n', '\x0b', '\x0c', '\xa0', ' ', '﻿', '　', '​']
ODD = [None, '__undefined', 0, 1, True, False, [], {}, 1.5]
PHASES = ['connected', 'version-mismatch', 'revoked', 'connecting', 'Connected', '', 'idle']
CODES = ['disconnected', 'not-received', 'version-mismatch', 'unknown', 'timeout', 'rejected', 'other', 'Rejected', '',
         'denied']
KEYS = ['aiSender', 'AiSender', 'text', 'sessionId', 'aisender', 'aiSender ', 'x', '가']


def clip_text(r):
    k = r.random()
    if k < 0.5:  # near the cap: n units of one char plus a tail
        base = r.choice(['a', '가', '😀', 'é'])
        units = 2 if base == '😀' else 1
        n = r.randint(495, 503) // units
        return r.choice(['', 'b', 'bb']) + base * n + ''.join(r.choice(CLIP_ALPHA) for _ in range(r.randint(0, 4)))
    if k < 0.65:  # exactly across 499 / 500 / 501 with a pair at the edge
        return 'a' * r.randint(496, 501) + '😀' * r.randint(0, 3)
    return ''.join(r.choice(CLIP_ALPHA) for _ in range(r.randint(0, 700)))


def gen_list(r):
    rows = [['local', r.choice(['이 맥', 'local', 'Office'])]] if r.random() < 0.9 else []
    for _ in range(r.randint(0, 6)):
        rows.append([r.choice(IDS) if r.random() < 0.8 else f'host-{r.randint(1, 9)}', r.choice(NAMES)])
    return rows


def gen_query(r, rows):
    k = r.random()
    if k < 0.08:
        return r.choice(ODD)
    if k < 0.75 and rows:
        id_, name = r.choice(rows)
        core = id_ if r.random() < 0.5 else name
        core = ''.join(ch.upper() if r.random() < 0.3 else ch for ch in core)
    else:
        core = r.choice(IDS + NAMES + ['nobody', 'local', 'LoCaL'])
    return r.choice(QUERY_PAD) + core + r.choice(QUERY_PAD)


def gen_first(r):
    if r.random() < 0.15:
        return r.choice([None, 'text', 3, True, ['aiSender']])
    ks = r.sample(KEYS, r.randint(0, 4))
    if r.random() < 0.5 and 'aiSender' not in ks:
        ks.insert(r.randint(0, len(ks)), 'aiSender')
    return {k: r.choice([1, 'v', None, False]) for k in ks}


def gen_call(r):
    conn = None if r.random() < 0.1 else {'phase': r.choice(PHASES[:3] * 3 + PHASES), 'participant': r.random() < 0.5}
    t = r.random()
    thr = None if t < 0.25 else '__nullerr' if t < 0.3 else {} if t < 0.35 else {'code': r.choice(ODD)} if t < 0.45 \
        else {'code': r.choice(CODES)}
    return {'k': 'K', 'conn': conn, 'thr': thr, 'mutate': r.random() < 0.5, 'first': gen_first(r)}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # Fixed boundaries.
    for s in ['', 'a' * 500, 'a' * 501, 'a' * 499 + '😀', 'a' * 498 + '😀', 'a' * 498 + '😀b', 'a' * 497 + '😀😀',
              '가' * 500, '가' * 501, '😀' * 250, '😀' * 251, 'a' + '😀' * 250, 'é' * 501]:
        cases.append({'k': 'C', 's': s})
    base = [['local', '이 맥'], ['h1', 'Office'], ['h2', 'Desk'], ['h3', 'office']]
    for q in ['__undefined', None, 3, {}, '', '  ', 'local', ' LOCAL\t', 'h1', 'H1 ', 'desk', 'office', 'nobody', '\xa0h1',
              'É1', 'locaL ']:
        cases.append({'k': 'R', 'q': q, 'list': base})
    cases.append({'k': 'R', 'q': 'x', 'list': [['local', 'x']]})
    cases.append({'k': 'R', 'q': 'local', 'list': [['h1', 'local']]})
    for off in ['__undefined', None, 0, 1, 2, 3, 4, 5, -1, 1.5, 2 ** 53, 2 ** 53 - 1, '1', True, -0.0]:
        cases.append({'k': 'P', 'ids': ['local', 'h1', 'h2', 'local'], 'sup': [True, True, False, False], 'off': off})
    cases.append({'k': 'P', 'ids': [], 'sup': [], 'off': 1})
    for phase in [None] + PHASES:
        for thr in [None, '__nullerr', {}, {'code': 7}] + [{'code': x} for x in CODES]:
            for mutate in (False, True):
                cases.append({'k': 'K', 'conn': None if phase is None else {'phase': phase, 'participant': True}, 'thr': thr,
                              'mutate': mutate, 'first': {'aiSender': 1, 'text': 't'}})
    # Random.
    for _ in range(args.random):
        k = r.random()
        if k < 0.25:
            cases.append({'k': 'C', 's': clip_text(r)})
        elif k < 0.6:
            rows = gen_list(r)
            cases.append({'k': 'R', 'q': gen_query(r, rows), 'list': rows})
        elif k < 0.75:
            ids = [r.choice(['local', 'h1', 'h2', 'LOCAL', 'x']) for _ in range(r.randint(0, 8))]
            off = r.choice(ODD + [r.randint(-3, 10)] * 6)
            cases.append({'k': 'P', 'ids': ids, 'sup': [r.random() < 0.6 for _ in ids], 'off': off})
        else:
            cases.append(gen_call(r))
    return cases


OUTIMPL = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'aicomputer', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'aicomputer.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if built['ll'] else ''))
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
    (WORK / 'cases.txt').write_text('\n'.join(r[3] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kd = {}
    for row in rows:
        assert row[2] != 'UNKNOWN', ('spec and lair differ without a KD', row[:3])
        if row[2] != '-':
            kd[row[2]] = kd.get(row[2], 0) + 1
    kinds = {}
    for cs, e in zip(cases, expect):
        kinds.setdefault(cs['k'], [0, set()])
        kinds[cs['k']][0] += 1
        kinds[cs['k']][1].add(e.split(';')[0] if cs['k'] != 'C' else 'clipped' if len(e) < 2 * len(cs['s'].encode()) + 1 else 'whole')
    print('judge: ' + ', '.join(f'{k} {n} (answers {sorted(a)})' for k, (n, a) in kinds.items()))
    print(f'judge: known differences (spec != lair): {kd or "none"}')
    return cases, expect, kd


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect, kd):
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences vs lair: {kd or "none"}')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
MUTANTS = [
    ('clip-at-500', [('units + size > names_max() - 1', 'units + size > names_max()', 1)]),
    ('clip-keeps-pair-half', [('if size != 0 && cut == n && units + size > names_max() - 1 {',
                               'if size != 0 && cut == n && units + 1 > names_max() - 1 {', 1)]),
    ('resolve-no-trim-end', [('while b > a && is_ws(query[b - 1])', 'while false && b > a && is_ws(query[b - 1])', 1)]),
    ('resolve-case-sensitive', [('  if c >= 65 && c <= 90 {\n    return c + 32;', '  if false {\n    return c + 32;', 1),
                                ('ensures (c >= 65 && c <= 90) ==> result == c + 32\n  ensures !(c >= 65 && c <= 90) ==> result == c',
                                 'ensures result == c', 1)]),
    ('resolve-keeps-local-row', [('if !is_here(vec_get::<String>(ids, i)) && (', 'if (', 1)]),
    ('resolve-first-of-many', [('      if found >= 0 {\n        return -3;\n      }\n      found = i;',
                                '      if found < 0 {\n        found = i;\n      }', 1)]),
    # offset >= 0 instead of > 0 is an equivalent mutant (an offset of 0 gives from 0 either way): not listed.
    ('page-no-cap', [('  if from < total {\n    return from;\n  }\n  return total;', '  return from;', 1),
                     ('(offset_kind == 1 && offset > 0 && offset >= total) ==> result == total',
                      '(offset_kind == 1 && offset > 0 && offset >= total) ==> result == offset', 1)]),
    ('unconfirmed-without-mutate', [('if mutate && unknown_code(code)', 'if unknown_code(code)', 1),
                                    ('(code == 4 || code == 5) && !mutate) ==> result == 6', '(code == 4 || code == 5) && !mutate) ==> result == 4', 1)]),
    ('not-received-sent', [('return c == 1 || c == 2;', 'return c == 1;', 1), ('ensures result == (c == 1 || c == 2)', 'ensures result == (c == 1)', 1),
                           ('(phase == 1 && (code == 1 || code == 2)) ==> result == 1', '(phase == 1 && code == 1) ==> result == 1', 1),
                           ('(phase == 1 && (code < 0 || code > 6))', '(phase == 1 && (code < 0 || code > 6 || code == 2))', 1)]),
    ('sender-keeps-all', [('if !participant || !string_eq(vec_get::<String>(keys, i), "aiSender") {', 'if true {', 1)]),
]


def run_mutants(expect):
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds of n calls; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} calls={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, kd = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
