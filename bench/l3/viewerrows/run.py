"""Check Lair viewer rows against hand Rust and Pruv on the Rust and LLVM backends."""
import argparse
from collections import Counter
import hashlib
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
SOURCE = 'src/renderer/panels/viewer.ts'
# Judged Lair ranges by line number; sha256 of the lines joined by newlines.
RANGES = [
    (462, 519, '30f8606b355bca3378a21bf7aff79a2e29911c717c134e8574752edc9084bbe3'),
    (533, 546, 'a25d25d82df428e936dbeeb46b30f8f82fa371f0170822df5e7e0b67c1cd7846'),
]
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/viewerrows.rs'
CELLS = ('M', 'L', 'editor_row')
MUTANTS = [
    ('source_not_early', 'if tab.tool || tab.source {', 'if tab.tool {'),
    ('save_background', 'save: save_info(active && view.preview_target && !tab.project, view.save_blocked),',
     'save: save_info(view.preview_target && !tab.project, view.save_blocked),'),
    ('target_no_fallback', 'if tab.tab_target { TargetFrom::Tab } else { TargetFrom::Workspace };',
     'if tab.tab_target { TargetFrom::Tab } else { TargetFrom::Tab };'),
    ('line_background', 'if is_front {\n        match editor_line {', 'if true {\n        match editor_line {'),
    ('source_over_tool', 'if tool { return TabKind::Tool; }\n    if source { return TabKind::Source; }',
     'if source { return TabKind::Source; }\n    if tool { return TabKind::Tool; }'),
    ('rows_all_inactive', 'active: is_active,\n            dirty', 'active: false,\n            dirty'),
    ('background_ignores_view', 'Some(m) => { return Some(ModesFrom::View); }', 'Some(m) => {}'),
    ('html_no_mode_override', 'if f.guess_markdown || f.guess_html {', 'if f.guess_markdown {'),
    ('attach-on-path', 'target: target, attach_busy: false });',
     'target: target, attach_busy: view.backend_unavailable || view.restarting });'),
    ('count-from-index', 'return Some(viewer_info_of(is_active, count, tab, view));',
     'return Some(viewer_info_of(is_active, index, tab, view));'),
    ('abs-joined-always', 'if has_path { return Some(AbsFrom::TabPath); }', 'if has_path { return Some(AbsFrom::Joined); }'),
]


def module_at(path):
    spec = importlib.util.spec_from_file_location(path.stem, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def checked(cmd, **kwargs):
    p = subprocess.run([str(x) for x in cmd], text=True, capture_output=True, timeout=1800, **kwargs)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exit {p.returncode}\n{(p.stderr or p.stdout)[-3000:]}')
    return p.stdout


def lair_copy(directory, work):
    if directory:
        source = (directory / SOURCE).read_text(encoding='utf-8')
    else:
        source = checked(['git', '-C', LAIR, 'show', f'{LAIR_COMMIT}:{SOURCE}'])
    source = source.split('\n')
    parts = []
    for first, last, want in RANGES:
        text = '\n'.join(source[first - 1:last])
        got = hashlib.sha256(text.encode()).hexdigest()
        if got != want:
            raise RuntimeError(f'{SOURCE}:{first}-{last} at {LAIR_COMMIT}: sha256 {got}, want {want}')
        parts.append(text)
    (work / 'lair.ts').write_text('\n'.join(parts) + '\nexport { editorRowOf };\n', encoding='utf-8')
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} Lair lines at {LAIR_COMMIT}, sha256 matched')


def structure():
    """root.pruv against the hand: the same fns and the same types (with member names) in file order, and per fn the
    same count of loops, vector reservations and pushes."""
    hand = re.sub(r'(?m)^\s*(//|#\[)[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            members = tuple(re.sub(r'^pub ', '', ' '.join(m.split())) for m in body.split(',') if m.strip())
            out.append((kind, name, members))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

    diffs = []
    hf, rf = fns(hand), fns(root)
    if hf != rf or not hf:
        diffs.append(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt or not ht:
        diffs.append(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'\.push\('))
        p = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != p:
            diffs.append(f'{name}: hand loops/reservations/pushes {h}, root {p}')
    if diffs:
        raise RuntimeError('structure mismatch:\n' + '\n'.join(diffs))
    print(f'structure: {len(hf)} functions and {len(ht)} types in identical order (diff 0)')


FIXED = [
    ('I', 1, 0, -1, 0, 0, 0, 0),          # no tabs
    ('I', 1, 0, 0, 1, 248, 255, 0),       # one tab
    ('I', 1, 0, -1, 3, 8, 255, 0),        # active -1 with tabs present
    ('I', 1, 3, 0, 3, 8, 255, 0),         # index == count
    ('I', 1, 1, 1, 3, 2, 255, 0),         # a tool tab
    ('I', 1, 1, 1, 3, 4, 255, 0),         # a source tab
    ('I', 1, 0, 0, 1, 8, 255, 0),         # project tab without tab.target: workspace fallback
    ('I', 1, 0, 0, 1, 32, 255, 1),        # outside tab with an empty path
    ('R', -1),
    ('R', 0, 8),
    ('E', 1 | 2, 2, 1, 0, 0, 0),          # modes from the current document
    ('E', 4, 0, 2, 1, 0, 0),              # modes from the saved view
    ('E', 8 | 16 | 32, 0, 0, 2, 0, 0),    # guess without tab.mode
    ('E', 8 | 16 | 32 | 128, 0, 0, 2, 0, 0),  # guess with tab.mode
    ('E', 0, 0, 0, 0, 0, 0),              # no modes
]


def gen_cases(seed, count):
    rng = random.Random(seed)

    # Every tab/view mask in both front and background contexts. The fake binds
    # editor_is_tab separately for each of viewerTabInfo and shownViewerInfo.
    for tab, view, active in product(range(256), range(256), (0, 1)):
        yield ('I', 1, 0, active, 2, tab, view, (tab ^ view) & 1)
    for panel, size, active, index in product(range(2), (0, 1, 3), (-1, 0, 2, 3), (-1, 0, 1, 3)):
        yield ('I', panel, index, active, size, 248, 255, 0)
    for size in (0, 1, 3):
        yield ('I', 1, size, size, size, 0, 0, 0)
    for front, editor, has_line, project in product(range(2), repeat=4):
        for e, p in ((0, 19), (23, 0), (-1, -2)):
            yield ('L', front, has_line, e, project, p, editor)
    for active in (-1, 0, 64, 127, 128):
        yield ('R', active, *range(128))
        yield ('R', active)
    yield ('R', 9999, *(k % 128 for k in range(10000)))

    # Fixed boundaries (GAPS LMAPWXWY-T1), counted by FIXED below.
    yield from FIXED

    # Sweep all editor flags with independent seeded mode codes and pin
    # every mode combination at each reachable source of modes.
    for mask in range(65536):
        yield ('E', mask, *(rng.randrange(3) for _ in range(4)), rng.randrange(2))
    for mask in (0, 3, 4, 24, 24 | 128, 24 | 32 | 128, 24 | 64 | 128, 24 | 32 | 64 | 128):
        for modes in product(range(3), repeat=4):
            yield ('E', mask | 1024, *modes, 1)

    for _ in range(count):
        size = rng.randrange(21)
        yield ('I', rng.randrange(2), rng.randint(-1, size), rng.randint(-1, size), size,
               rng.randrange(256), rng.randrange(256), rng.randrange(2))
        yield ('R', rng.randint(-1, size), *(rng.randrange(128) for _ in range(size)))


def judged_cases(args, work):
    lair_copy(args.lair_copy, work)
    cases = list(gen_cases(args.seed, args.random))
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    expect = checked(['node', HERE / 'judge.mjs', work, data]).splitlines()
    if len(expect) != len(cases):
        raise RuntimeError(f'Node produced {len(expect)} outputs for {len(cases)} cases')
    payload = work / 'cases.txt'
    payload.write_text(''.join(' '.join(map(str, c)) + '\n' for c in cases), encoding='utf-8')
    print(f'node exit 0: {len(cases)} cases {dict(Counter(c[0] for c in cases))}, fixed {len(FIXED)}')
    return cases, payload, expect


def build(g, backend, work, root=ROOT):
    work.mkdir(exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.parent / 'pruv.json'
        manifest.write_text(MANIFEST.read_text())
    result = g.compile_pruv('rs', str(root), str(work), backend, ['--manifest', str(manifest)], wall=60)
    if result['rc']:
        return None, result
    extra = []
    if result['ll']:
        extra, err = g.build_llvm_objects(result['ll'], 'viewerrows', str(work))
        if err:
            raise RuntimeError(err)
        extra += ['--cfg', 'pruv_llvm']
    harness = work / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs']).replace('@HAND@', str(HAND)))
    runner = work / 'runner'
    checked([g.RUSTC, '-O', '--edition', '2021', harness, '-o', runner, *extra], cwd=work)
    return runner, None


def compare(runner, cases, payload, expect, lanes):
    got = checked([runner, 'cases', payload]).splitlines()
    if len(got) != len(expect):
        raise RuntimeError(f'harness produced {len(got)} outputs for {len(expect)} cases')
    differences = Counter()
    for case, want, actual in zip(cases, expect, got):
        hand, pruv = actual.split('\t')
        for lane, value in [('hand', hand), ('pruv', pruv)]:
            if lane in lanes and value != want:
                if not differences[lane]:
                    print(f'  {lane}: {case!r}\n    expected {want}\n    got      {value}')
                differences[lane] += 1
    return differences


def run_mutants(g, work, data):
    source = ROOT.read_text()
    killed = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'{name}: mutation must match exactly once')
        out = work / name
        out.mkdir()
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new, 1))
        runner, err = build(g, 'rust', out, root)
        if err:
            errors = err['errors']
            verified = bool(errors) and all(e.get('stage') == 'verify' for e in errors)
            verdict = 'killed by verifier' if verified else 'invalid mutant'
            print(f'{name}: {verdict}, compiler exit {err["rc"]}: {errors or err["stderr"]}')
            killed += verified
        else:
            diffs = compare(runner, *data, lanes=('pruv',))
            print(f'{name}: {"killed by judge" if diffs else "survived"}, {diffs["pruv"]} mismatches')
            killed += bool(diffs)
    print(f'mutants: {killed}/{len(MUTANTS)} killed')
    return killed == len(MUTANTS)


def perf_report(runner, backend, cells, args):
    reps = {}
    for cell in cells:
        for k in range(args.k):
            # hand and Pruv alternate, the first lane flips every repetition (one process per lane so RSS is per lane)
            for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                out = checked([runner, 'perf', args.rounds, cell, lane])
                for line in out.splitlines():
                    j = json.loads(line)
                    reps.setdefault((j['lane'], j['n']), []).append(j)
    rows = {}
    for key, js in reps.items():
        by_t = sorted(js, key=lambda j: j.get('median_ns', j.get('max_rss_raw', 0)))
        rows[key] = dict(by_t[len(by_t) // 2])
        if 'max_rss_raw' in rows[key]:
            rows[key]['max_rss_raw'] = max(j['max_rss_raw'] for j in js)
    print(f'rs/{backend}: perf median over K={args.k} alternating repetitions of {args.rounds} rounds (ratio = Pruv / hand; allocs per round; peak heap bytes; RSS raw)')
    for (lane, n), j in rows.items():
        if lane != 'pruv' and lane != 'rss_pruv':
            continue
        h = rows[('rss_hand' if lane == 'rss_pruv' else 'hand', n)]
        if lane == 'rss_pruv':
            print(f"  rss {n:<12} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")
        else:
            print(f"  {n:<12} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} "
                  f"allocs {j['allocs_per_round']}/{h['allocs_per_round']} heap {j['peak_heap_bytes']}/{h['peak_heap_bytes']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=('cases', 'mutants', 'perf', 'structure'))
    ap.add_argument('--lair-copy', type=Path, help=f'folder holding {SOURCE} at {LAIR_COMMIT}')
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1000, help='number of random info and row cases each')
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--k', type=int, default=3, help='perf repetitions (alternating hand/Pruv processes)')
    ap.add_argument('--cells', default=','.join(CELLS), help='comma-separated M,L,editor_row')
    args = ap.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in CELLS for cell in cells):
        ap.error('require positive rounds, nonnegative random count, and cells M,L,editor_row')

    structure()
    if args.only == 'structure':
        return 0
    with TemporaryDirectory(dir=HERE, prefix='.viewerrows-') as directory:
        work = Path(directory)
        cargo_target = work / 'cargo-target'
        cargo_target.mkdir()
        os.environ.update(TMPDIR=directory, CARGO_TARGET_DIR=str(cargo_target))
        common = module_at(HERE.parent / 'supervisor/common.py')
        g, _ = common.configure(work)
        data = judged_cases(args, work) if args.only != 'perf' else None
        success = True
        rust_baseline = False
        for _, backend in common.PAIRS:
            if args.only == 'mutants' and backend != 'rust':
                continue
            try:
                runner, err = build(g, backend, work / backend)
                if err:
                    print(f'rs/{backend}: compiler exit {err["rc"]}: {err["errors"] or err["stderr"]}')
                    success = False
                    continue
                print(f'rs/{backend}: compiler and rustc exit 0')
                if data:
                    diffs = compare(runner, *data, lanes=('hand', 'pruv'))
                    print(f'rs/{backend}: harness exit 0, {len(data[0])} cases per lane, {sum(diffs.values())} differences')
                    success &= not diffs
                    if backend == 'rust':
                        rust_baseline = not diffs
                if args.only in (None, 'perf'):
                    perf_report(runner, backend, cells, args)
            except RuntimeError as exc:
                print(f'rs/{backend}: {exc}', file=sys.stderr)
                success = False
        if args.only in (None, 'mutants'):
            if not rust_baseline:
                print('mutants skipped: rs/rust baseline did not pass')
                success = False
            else:
                success &= run_mutants(g, work, data)
        return int(not success)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        sys.exit(str(exc))
