"""syncproj runner: the Node judge evaluates the Lair source lines at dc75b4738 (read by line range at run time, none
committed) and prints case lines with the expected answers; hand Rust and Pruv answer the same lines through one harness
on rs/rust and rs/llvm. Also mutants of root.pruv, the structure check against hand, and smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, os, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SOURCES = ('src/backend/sync-engine.ts', 'src/shared/sync-contract.ts')
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=600)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the two pinned sources at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/syncproj.rs'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root or ROOT), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    if args.lair_copy:
        lair = Path(args.lair_copy).resolve()
    else:
        lair = WORK / 'lair'
        for rel in SOURCES:
            (lair / rel).parent.mkdir(parents=True, exist_ok=True)
            (lair / rel).write_bytes(subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{rel}'],
                                                    capture_output=True, check=True).stdout)
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(args.seed), str(args.random)],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    sys.stdout.write(p.stderr[p.stderr.find('Node oracle'):])
    return json.loads(p.stdout)


def compare(exe, cases, lanes=('hand', 'pruv')):
    """returns (diffs, err); diffs: (lane, case, got)"""
    path = WORK / 'lines.txt'
    path.write_text(''.join(x['input'] + '\n' for x in cases))
    p = subprocess.run([str(exe), 'cases', str(path)], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs = []
    for case, line in zip(cases, got):
        answers = dict(zip(('hand', 'pruv'), line.split('\t')))
        diffs += [(lane, case, answers[lane]) for lane in lanes if answers[lane] != case['expected']]
    return diffs, None


def run_cases(cases):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences')
        for lane, case, got in diffs[:10]:
            print('  DIFF', lane, 'want', case['expected'][:200], 'got', got[:200], 'case', case['input'][:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('allow_unsafe_integer', 'if n > 9007199254740991 { return false; }', 'if n > 9007199254740992 { return false; }'),
    ('lift_uuid_version', 'if i == 14 { c = 52; }', 'if i == 14 { c = 53; }'),
    ('merge_prefers_b_on_tie', 'vec_get::<VvEntry>(b, at).n > e.n', 'vec_get::<VvEntry>(b, at).n >= e.n'),
    ('keep_false_execution', 'if kind == TurnField::Execution && !truthy', 'if kind == TurnField::Execution && truthy'),
    ('cap_151', 'if units + step > 150 { break; }', 'if units + step > 151 { break; }'),
    ('ignore_reply', '|| !string_eq(other.reply, turn.reply)', '|| false'),
    ('omit_auto_compactions', '    if string_eq(name, "autoCompactions") { return TurnField::Copy; }\n', ''),
    ('pick_b_index', 'vec_push::<Pick>(move out, Pick::B(k));', 'vec_push::<Pick>(move out, Pick::B(k / 2));'),
    ('none_as_zero', 'None => { return false; }', 'None => {}'),
    ('stamp_ignores_owner', 'let mine: bool = !own_exists || (owner_is_me && !has_conflict_of);',
     'let mine: bool = !own_exists || !has_conflict_of;'),
    ('stamp_fresh_by_owner', 'fresh: !own_exists,', 'fresh: !own_exists || !owner_is_me,'),
    ('missing_version_is_one', 'let mut other: u64 = 0;', 'let mut other: u64 = 1;'),
    ('fallback_with_origin', 'path_fallback: reference && !has_origin,', 'path_fallback: reference,'),
]


def run_mutants(cases):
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
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            diffs, rerr = compare(exe, cases, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append(status)
        print(f'mutant {name}: {status}', flush=True)
    return any(s == 'SURVIVED' or s.startswith('BROKEN') for s in results)


# ---------------------------------------------------------------- structure (types, fn order, loop / push / call spots)
def run_structure():
    """the same types and fns in the same order, and per fn the same count of loops, pushes, map inserts, helper calls"""
    hand, root = HAND.read_text(), ROOT.read_text()
    diffs = 0
    for what, pattern in (('type', r'^(?:pub )?(?:enum|struct) (\w+)'), ('fn', r'^(?:pub )?fn (\w+)')):
        h, r = re.findall(pattern, hand, re.M), re.findall(pattern, root, re.M)
        print(f'{what}s hand {len(h)}, root {len(r)}, same order: {h == r}')
        diffs += h != r

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [m.start() for m in re.finditer(r'^(?:pub )?(?:pred )?fn ', src[i + 1:], re.M)]
        return src[i:i + 1 + ends[0] if ends else len(src)]
    helpers = ('unit_width(', 'space_len(', 'space_before(', 'push_tail(', 'hex_byte(', 'dash_at(', 'variant(',
               'replace_byte(', 'vv_leq(', 'turn_field_kind(')
    for f in re.findall(r'^(?:pub )?fn (\w+)', hand, re.M):
        hb = re.sub(r'//[^\n]*', '', body(hand, f))
        rb = re.sub(r'//[^\n]*', '', body(root, f))
        hb = hb[hb.index('{'):]
        rb = rb[re.search(r'^\{|\{$', rb, re.M).start():]
        rb = re.sub(r'(\bwhile [^\n{]*)\n(?:(?!\s*\{\s*\n).*\n)*\s*\{\s*\n', r'\1 {\n', rb)
        h = (len(re.findall(r'\b(?:while|for) [\w(]', hb)), hb.count('.push('), len(re.findall(r'\.insert\(', hb)),
             *(len(re.findall(r'\b' + re.escape(x), hb)) for x in helpers))
        r = (len(re.findall(r'\bwhile ', rb)), len(re.findall(r'vec_push|string_push_char', rb)),
             len(re.findall(r'(?:map|set)_insert', rb)), *(len(re.findall(r'\b' + re.escape(x), rb)) for x in helpers))
        if h != r:
            print(f'  {f}: hand loops/pushes/inserts/helper calls {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
CELLS = {'vv_leq-M': '64 + 64 devices', 'need_copy-L': '512 + 512 turns', 'safe_file_name-M': 'mixed 300-unit name',
         'turn_field-tiny': 'one field name'}
ALTERNATE = 5


def run_perf():
    head = subprocess.run(['git', '-C', str(REPO), 'merge-base', 'HEAD', 'main'],
                          capture_output=True, text=True).stdout.strip()[:8]
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf smoke on main {head}, load {os.getloadavg()[0]:.1f} (median ns over {args.rounds} rounds, '
              f'{ALTERNATE} alternating process pairs; ratio = Pruv / hand)')
        for cell, size in CELLS.items():
            runs = {'hand': [], 'pruv': []}
            for i in range(ALTERNATE):
                for lane in ('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand'):
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, lane],
                                       capture_output=True, text=True, timeout=1800)
                    if p.returncode:
                        raise RuntimeError(f'{cell} {lane}: {p.stderr[-500:]}')
                    runs[lane].append(json.loads(p.stdout))
            h, s = (sorted(runs[k], key=lambda j: j['median_ns'])[ALTERNATE // 2] for k in ('hand', 'pruv'))
            print(f"  {cell:<17} {size:<20} pruv {s['median_ns']:>10} hand {h['median_ns']:>10} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']} "
                  f"peak heap {s['peak_heap']}/{h['peak_heap']}{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
