"""Verify voicegate, compare against pinned Lair, and run optional timing smoke cells."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE / 'root.pruv'
LAIR = Path('/Users/spica4345/Projects/lair')
COMMIT = '85998d42'
SOURCE = 'src/renderer/voice-gate.ts'
MUTANTS = (
    ('needed_strict', 'return g.count >= needed();', 'return g.count > needed();'),
    ('no_evict', 'g.count = g.count + value - spoken[at];', 'g.count = g.count + value;'),
    ('late_wrap', 'g.at = if at + 1 == usize(window()) { 0 }', 'g.at = if at == usize(window()) { 0 }'),
    ('reset_keeps_ring', 'spoken[i] = 0;', 'spoken[i] = spoken[i];'),
    ('reset_keeps_at', 'g.at = 0;\n    g.count = 0;', 'g.count = 0;'),
    ('index_plus_one', 'vec_push::<i64>(move out, i64(i))', 'vec_push::<i64>(move out, i64(i) + 1)'),
)


def load(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def command(args):
    p = subprocess.run([str(a) for a in args], capture_output=True, text=True,
                       encoding='utf-8', timeout=120)
    if p.returncode:
        raise RuntimeError(f'{args[0]} exit {p.returncode}\n{p.stdout}{p.stderr}')
    return p.stdout


def generate(seed, count):
    cases = []
    # boundary: threshold 9/10/11 set frames, wrap at 17, eviction, reset in the middle, all-true / all-false
    for n in (0, 1, 8, 9, 10, 11, 16, 17, 18, 27, 33, 34, 35, 60):
        for text in ('1' * n, '0' * n, ('10' * n)[:n], '0' * 17 + '1' * n, '1' * 17 + '0' * n,
                     '1' * n + 'R' + '1' * 10, '1' * 9 + '0' * n + '1'):
            cases.append(('S', text))
            if 'R' not in text:
                cases.append(('W', text))
    for ones in range(8, 13):
        cases.append(('W', '1' * ones + '0' * (17 - ones) + '1' * 20))
    rng = random.Random(seed)
    for _ in range(count):
        op = rng.choice('SSW')
        n = rng.randrange(90)
        p = rng.choice((0.2, 0.55, 0.6, 0.8, 0.95))
        text = ''.join('1' if rng.random() < p else '0' for _ in range(n))
        if op == 'S':
            text = ''.join('R' if rng.random() < 0.02 else c for c in text)
        cases.append((op, text))
    return cases


def judge(work, args):
    destination = work / 'lair' / SOURCE
    destination.parent.mkdir(parents=True)
    source = ((Path(args.lair_copy) / SOURCE).read_text(encoding='utf-8') if args.lair_copy
              else command(['git', '-C', LAIR, 'show', f'{COMMIT}:{SOURCE}']))
    destination.write_text(source, encoding='utf-8')
    cases = generate(args.seed, args.random)
    inputs = work / 'cases.json'
    inputs.write_text(json.dumps(cases), encoding='utf-8')
    output = command(['node', HERE / 'judge.mjs', work / 'lair', inputs])
    rows = [json.loads(line) for line in output.splitlines()]
    assert len(rows) == len(cases)
    path = work / 'cases.txt'
    path.write_text(''.join(wire + '\n' for _, wire in rows), encoding='utf-8')
    print(f'Lair {COMMIT}: exact source assertions passed', flush=True)
    return cases, [value for value, _ in rows], path


def build(g2, dest, backend=None, root=ROOT):
    dest.mkdir()
    solution = 'use hand as sol;'
    extra = []
    if backend:
        compiled = g2.compile_pruv('rs', str(root), str(dest), backend,
                                   ['--manifest', str(root.with_name('pruv.json'))])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        solution = f'#[path = {json.dumps(compiled["rs"], ensure_ascii=False)}]\nmod sol;'
        if compiled['ll']:
            extra, error = g2.build_llvm_objects(compiled['ll'], 'voicegate', str(dest))
            if error:
                raise RuntimeError(error)
    source = (HERE / 'harness.rs').read_text(encoding='utf-8')
    hand = json.dumps(str(HERE / 'hand/voicegate.rs'), ensure_ascii=False)
    main = dest / 'main.rs'
    gate = 'sol::pruv_elements::Gate' if backend == 'llvm' else 'sol::Gate'
    from_sol = ('impl FromParts for SolGate {\n    fn from_parts(at: usize, count: i64) -> Self {\n'
                '        Self { at, count }\n    }\n}' if backend else '')
    main.write_text(source.replace('"@HAND@"', hand).replace('@SOLUTION@', solution)
                    .replace('@SOLGATE@;', gate + ';').replace('@FROMSOL@', from_sol), encoding='utf-8')
    exe = dest / 'runner'
    command([g2.RUSTC, '-O', '--edition', '2021', main, '-o', exe, *extra])
    return exe, None


def compare(exe, judged, lane):
    cases, expected, path = judged
    output = command([exe, 'cases', path]).splitlines()
    if len(output) != len(cases):
        raise RuntimeError(f'{lane}: expected {len(cases)} answers, got {len(output)}')
    differences = 0
    for case, want, got in zip(cases, expected, output):
        if got != want:
            differences += 1
            if differences <= 3:
                print(f'{lane} {case}: expected {want!r}, got {got!r}')
    print(f'{lane}: {len(cases)} cases, {differences} differences', flush=True)
    return differences


def mutants(g2, work, judged):
    source = ROOT.read_text(encoding='utf-8')
    killed = 0
    for name, before, after in MUTANTS:
        assert source.count(before) == 1, name
        dest = work / name
        dest.mkdir()
        root = dest / ROOT.name
        root.write_text(source.replace(before, after), encoding='utf-8')
        (dest / 'pruv.json').write_bytes(ROOT.with_name('pruv.json').read_bytes())
        exe, error = build(g2, dest / 'build', 'rust', root)
        if error:
            dead = isinstance(error, list) and any(e.get('stage') in ('proof', 'verify') for e in error)
            print(f'{name}: {"killed by verifier" if dead else "build failed"} {error}', flush=True)
        else:
            dead = bool(compare(exe, judged, name))
            print(f'{name}: {"killed by cases" if dead else "SURVIVED"}', flush=True)
        killed += dead
    print(f'Mutants: {killed}/{len(MUTANTS)} killed')
    return killed != len(MUTANTS)


def smoke_report(exe, backend, args):
    reps = {}
    for k in range(args.k):
        # hand and Pruv alternate, the first lane flips every repetition (one process per lane so RSS is per lane)
        for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
            for line in command([exe, 'smoke', args.rounds, lane]).splitlines():
                j = json.loads(line)
                reps.setdefault((j['lane'], j['n']), []).append(j)
    rows = {}
    for key, js in reps.items():
        by_t = sorted(js, key=lambda j: j.get('median_ns', j.get('max_rss_raw', 0)))
        rows[key] = dict(by_t[len(by_t) // 2])
        if 'max_rss_raw' in rows[key]:
            rows[key]['max_rss_raw'] = max(j['max_rss_raw'] for j in js)
    print(f'rs/{backend}: smoke median over K={args.k} alternating processes x {args.rounds} rounds (ratio = Pruv / hand; allocs; peak heap bytes; RSS raw)')
    for n in ('feed M', 'run L'):
        p, h = rows[('pruv', n)], rows[('hand', n)]
        print(f"  {n:<7} pruv {p['median_ns']:>12} hand {h['median_ns']:>12} ratio {p['median_ns'] / max(h['median_ns'], 1):6.3f} "
              f"allocs {p['allocs_per_round']}/{h['allocs_per_round']} heap {p['peak_heap_bytes']}/{h['peak_heap_bytes']}"
              f"{'' if p['check'] == h['check'] else '  CHECK MISMATCH'}")
    p, h = rows[('rss_pruv', 'all')], rows[('rss_hand', 'all')]
    print(f"  rss     pruv {p['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {p['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', help=f'folder holding {SOURCE} from {COMMIT}')
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'hand'))
    mode.add_argument('--smoke', action='store_true')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--k', type=int, default=3, help='smoke repetitions (alternating hand/Pruv processes)')
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('random must be non-negative and rounds must be positive')

    with TemporaryDirectory(prefix='.voicegate-', dir=HERE) as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = str(work)
        judged = None if args.smoke else judge(work, args)
        failed = False
        if not args.smoke and args.only != 'mutants':
            g2 = load('g2', HERE.parents[1] / 'g2/run.py')
            exe, _ = build(g2, work / 'hand')
            failed |= bool(compare(exe, judged, 'hand/Node'))
        if args.only == 'hand':
            return failed

        common = load('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        rust_ok = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                exe, error = build(g2, work / backend, backend)
                if error:
                    print(f'rs/{backend}: compile/verify failed: {error}')
                    failed = True
                    continue
                rust_ok |= backend == 'rust'
                if args.smoke:
                    smoke_report(exe, backend, args)
                elif args.only != 'mutants':
                    failed |= bool(compare(exe, judged, f'rs/{backend}'))
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
                print(f'rs/{backend}: {e}')
                failed = True

        if not args.smoke and args.only in (None, 'mutants'):
            if rust_ok:
                failed |= mutants(g2, work, judged)
            else:
                print('Mutants skipped: rs/rust baseline did not build')
        return failed


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as e:
        sys.exit(str(e))
