"""LMAP-CF runner: generated cases (boundaries + random) judged by Node on Lair src/backend/memory-similarity.ts at
cabeafa5, hand Rust and Pruv compared on rs/rust (rs/llvm refuses the HashSet fn result, LMAPCF-G3, and is reported as
off); mutants of root.pruv; a small smoke perf cell (M/L memories) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'cabeafa5'
LAIR_FILES = ['src/backend/memory-similarity.ts', 'src/shared/common-memory.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='100,10000', help='memories in the M and L perf cells')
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


# Raw texts: the judge's host prep (normalizeMemoryText, NFC, lower, \p{L}\p{N}) runs on them, so these also exercise
# the prep: spaces, line breaks, controls, punctuation, upper case, NFD, Turkish dotted I, emoji, digits of other scripts.
FIXED = [
    ('abcd', ['abcd']),                                   # 3 grams: below MIN_SHARED
    ('abcde', ['abcde']),                                 # 4 grams, all shared
    ('abcde', ['xabcdex', 'abcd']),
    ('abcdefghijk', ['abcde']),                           # 4/10 = 0.4 exactly
    ('abcdefghijk', ['abcd']),                            # 3 shared
    ('abcdefghijkl', ['abcde']),                          # 4/11 < 0.4
    ('abcdefghijkl', ['abcdef']),                         # 5/11
    ('abcdefghijk', ['abcde', 'fghijk', 'abcdef']),       # later better
    ('abcdefghij', ['abcdef', 'bcdefg', 'abcdef']),       # ties: first
    ('abababab', ['abababab']),                           # 2 distinct grams
    ('abcabcabcabc', ['abcabc', 'cab']),                  # 3 distinct
    ('abcdabcdabcd', ['xxabcdxx', 'dabc']),
    ('ABCDE', ['abcde']), ('a b c d e', ['abcde']), ('a-b.c,d!e', ['abcde']), ('a\nb\r\nc\td e', ['abcde']),
    ('ab\x00cd\x7fe', ['abcde']), ('ab cde', ['abcde']), ('  abcde  ', ['abcde']), ('', ['abcde']), ('abcde', []),
    ('abcde', ['', ' ', '\n']), ('사용자기억후보', ['사용자 기억 후보를']), ('사용자기억', ['사용자기억후보']),
    ('한국어로 답한다', ['답은 한국어로 한다']), ('café menu', ['cafémenu']), ('한글과자', ['한글과자']),
    ('İstanbul', ['i̇stanbul']), ('İİİİİ', ['iiiii']), ('😀a😀b😀c😀d😀e', ['abcde']), ('١٢٣٤٥', ['١٢٣٤٥']),
    ('ＡＢＣＤＥ', ['ａｂｃｄｅ']), ('ΣΑΣΑΣ', ['σασας']), ('straße', ['STRASSE', 'strasse', 'straße']),
    ('ab\ud800cde', ['abcde']), ('abcde', ['ab\udc00cde']), ('x' * 300, ['x' * 2]), ('build failed twice', ['the build failed']),
]
ALPHA = list('abcdeab') + ['가', '나', '다', '가나', 'A', 'B', ' ', '\n', '.', '1', '2', 'é', 'é', '😀', 'İ', '\x01']


def rnd(r, lo, hi):
    return ''.join(r.choice(ALPHA) for _ in range(r.randint(lo, hi)))


def mutate(r, s):
    out = list(s)
    for _ in range(r.randint(0, max(1, len(out) // 2))):
        op = r.randint(0, 2)
        if op == 0 and out:
            del out[r.randrange(len(out))]
        elif op == 1:
            out.insert(r.randint(0, len(out)), r.choice(ALPHA))
        elif out:
            out[r.randrange(len(out))] = r.choice(ALPHA)
    return ''.join(out)


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'c': cand, 't': ts} for cand, ts in FIXED]
    for _ in range(args.random):
        cand = rnd(r, 0, 24)
        ts = []
        for _ in range(r.randint(0, 6)):
            k = r.random()
            ts.append(mutate(r, cand) if k < 0.5 else cand[r.randint(0, len(cand)):] + rnd(r, 0, 8) if k < 0.7
                      else rnd(r, 0, 30))
        cases.append({'c': cand, 't': ts})
    return cases


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'memsimilar', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'memsimilar.rs')))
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
    hits = sum(e != '-1' for e in expect)
    print(f'judge: {len(cases)} cases, {hits} with a match, {len(cases) - hits} without')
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
            refused = backend == 'llvm' and isinstance(err, list) and err and err[0].get('code') == 'unsupported_type'
            print(f'rs/{backend}: ' + ('off (refused: HashSet needs the Rust backend, LMAPCF-G3)' if refused
                                       else 'compile/verify failed:'))
            if not refused:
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


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('no_min_shared', [('if shared >= need && shared * den', 'if shared * den', 1)]),
    ('containment_strict', [('shared * den >= size * num', 'shared * den > size * num', 1)]),
    ('containment_3_5', [('  return 2;\n}', '  return 3;\n}', 1), ('ensures result == 2', 'ensures result == 3', 1)]),
    ('tie_last_wins', [('&& shared > best_shared {', '&& shared >= best_shared {', 1)]),
    ('early_return_le', [('if size < need {', 'if size <= need {', 1)]),
    ('no_dedupe', [('      if set_insert::<i64>(inout seen, g) {\n        out = vec_push::<i64>(move out, g);\n      }',
                    '      let _n: bool = set_insert::<i64>(inout seen, g);\n      out = vec_push::<i64>(move out, g);', 1)]),
    ('key_sum', [('prev * 2097152 + x', 'prev + x', 2)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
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
        print(f'\nrs/{backend} perf, smoke only (median ns over {args.rounds} rounds of 9 candidates; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<6} memories={n:<6} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
