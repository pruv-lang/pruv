"""LMAP-ACA remote-result differential judge, proof mutants, structure check and performance smoke.

Judged Lair code: `withoutSandboxCommands`, `phoneEngines` and `forRemote` of src/backend/remote-result.ts,
and the engine id list of src/shared/contracts.ts. No Lair text is kept here: ranges are cut by number and hash.
"""
import argparse
import functools
import hashlib
import importlib.util
import json
import os
import random
import re
import shutil
import subprocess
import sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402

WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/remoteres.rs'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO') or Path.home() / 'Projects/lair')
SOURCE = 'src/backend/remote-result.ts'
CONTRACTS = 'src/shared/contracts.ts'
# (path, first line, last line, sha256 of those lines joined by '\n'). Lines 2-3 of SOURCE are its imports.
RANGES = (
    (SOURCE, 1, 1, '9caef07098ecefb956b5aba83f56ee937e92a6effb3fa394040829f15a5aea44'),
    (SOURCE, 4, 68, 'eb5a2b8aa5f15c766e2dda1d2e181ec94b6695512517917d6b610b5c8ce916b7'),
    (CONTRACTS, 466, 466, '9c51e8a54c67ca399e6e5891cad0669ad2a768c08487cf99ededdde0fda36f42'),
)
# the line of SOURCE that lists the keys a hidden selection deletes
SELECTION_LINE = 52


def source_text(directory, path):
    if directory:
        return (directory / path).read_text(encoding='utf-8')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'],
                          check=True, capture_output=True, encoding='utf-8').stdout


def lair_copy(directory):
    """Cut the judged ranges into work/lair/lair.ts. Returns (directory, engine ids, selection keys)."""
    texts = {path: source_text(directory, path).split('\n') for path in (SOURCE, CONTRACTS)}
    cuts = []
    for path, first, last, want in RANGES:
        cut = texts[path][first - 1:last]
        if len(cut) != last - first + 1 or hashlib.sha256('\n'.join(cut).encode()).hexdigest() != want:
            raise ValueError(f'{path}:{first}-{last} differs from {LAIR_COMMIT}')
        cuts.append('\n'.join(cut))
    header, body, ids_line = cuts
    ids = re.findall(r"'(\w+)'", ids_line)
    line = texts[SOURCE][SELECTION_LINE - 1]
    keys = re.findall(r"'(\w+)'", line[line.index('['):line.index(']') + 1])
    if not ids or not keys:
        raise ValueError('no engine ids or selection keys in the cut lines')
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    # host glue: the EngineId type stub (Node strips the types)
    (dst / 'lair.ts').write_text(f'type EngineId = string;\n{ids_line}\n{header}\n{body}\n', encoding='utf-8')
    print(f'source: {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)')
    return dst, ids, keys


def session(id_, path, temporary):
    return {'id': id_, 'projectPath': path, 'temporary': temporary}


def fixture(engines, **fields):
    return {
        'rows': [], 'all': [], 'resource': [], 'attention': [], 'first': None,
        'selected': False, 'workspace': None, 'projects': [], 'folders': [], 'status': [],
        'enabled': [False] * engines, 'install': [False] * engines, 'sandbox': [0, 0],
        **fields,
    }


def fixed_cases(fx, engines):
    """Boundaries that the random generator rarely makes (LMAPWXWY-T1)."""
    shown = session('shown', '/kept', False)
    temp = session('temp', '/temp', True)
    both = [shown, temp]
    # no resource rows; one row: temporary, not temporary, a non-string id, a null row
    cases = [fx(resource=r, all=both, rows=both) for r in ([], ['temp'], ['shown'], [4], [None])]
    # all rows temporary
    cases.append(fx(rows=[temp, session('temp2', '/temp2', True)], all=[temp], resource=['temp', 'temp'],
                    attention=['temp', 'temp2'], status=['/temp', '/temp2']))
    # all four gate values
    cases += [fx(rows=rows, selected=selected, all=both, attention=['temp', 'shown'])
              for rows in (None, both) for selected in (False, True)]
    # nothing hidden, attention not empty
    cases.append(fx(rows=[shown], all=[shown], attention=['shown', 'temp']))
    # a temporary-only path equal to the workspace path
    cases.append(fx(rows=[temp], all=[temp], workspace='/temp', status=['/temp']))
    # empty workspace and a temporary session with an empty path
    cases.append(fx(rows=[temp], all=[session('empty', '', True)], workspace='', status=['', '/temp']))
    # duplicate status keys
    cases.append(fx(rows=[temp], all=[temp], status=['/temp', '/temp', '/kept', '/kept']))
    # every sandbox value on `engine` and on one `engines` entry
    cases += [fx(sandbox=[a, b]) for a in range(3) for b in range(3)]
    # all engines disabled, one installing
    cases.append(fx(install=[i == engines - 1 for i in range(engines)]))
    return cases


def gen_cases(seed, size, engines):
    fx = functools.partial(fixture, engines)
    visible = session('visible', '/kept', False)
    hidden = session('hidden', '/hidden', True)
    mounted = [
        session(f'mount-{i}', path, True)
        for i, path in enumerate(['/root', '/project', '/folder', '/kept', '/hidden', '', '/한😀', '/한😀'])
    ]
    cases = [
        fx(rows=rows, selected=selected, all=[hidden], first='hidden',
                resource=['hidden', 'visible', None, 4, {}, False], attention=['hidden', 'visible'],
                status=['/hidden'], sandbox=[2, 1])
        for rows in (None, [], [visible, hidden])
        for selected in (False, True)
    ]
    cases += [
        fx(rows=[hidden, visible, session('another', '/kept', False)], all=[hidden, *mounted],
                attention=['hidden', 'visible', 'hidden', 'unknown'], first='visible',
                workspace='/root', projects=['/project', '/project'], folders=['', '/folder'],
                status=['/root', '/project', '/folder', '/kept', '/hidden', '', '/한😀', '/한', '2', '1'],
                enabled=[True, False, False, True] + [False] * (engines - 4),
                install=[False, True, False, True] + [False] * (engines - 4), sandbox=[1, 2]),
        fx(rows=[hidden], all=[hidden, session('empty', '', True)], status=['', '/hidden']),
        fx(rows=[hidden], all=[], status=['', '/hidden']),
        fx(rows=[visible], all=[hidden], status=['/hidden']),
        fx(),
    ]
    base = len(cases)
    cases += fixed_cases(fx, engines)
    fixed = len(cases) - base
    rng = random.Random(seed)
    paths = ['', '/root', '/root/', '/ROOT', '/project', '/폴더', '/😀', '/é', '/e\u0301', '2', '__proto__']
    ids = ['', 'a', 'b', '가', '😀', 'missing']
    for _ in range(size):
        all_sessions = [session(id_, rng.choice(paths), bool(rng.getrandbits(1))) for id_ in ids[:-1]]
        cases.append(fx(
            rows=None if rng.random() < .25 else rng.sample(all_sessions, rng.randrange(len(ids))),
            all=all_sessions, resource=rng.choices(ids + [None, 2, {}, False], k=rng.randrange(9)),
            attention=rng.choices(ids, k=rng.randrange(9)), first=rng.choice(ids + [None]),
            selected=bool(rng.getrandbits(1)), workspace=rng.choice(paths + [None]),
            projects=rng.choices(paths, k=rng.randrange(5)), folders=rng.choices(paths, k=rng.randrange(5)),
            status=rng.choices(paths, k=rng.randrange(12)),
            enabled=[bool(rng.getrandbits(1)) for _ in range(engines)],
            install=[bool(rng.getrandbits(1)) for _ in range(engines)],
            sandbox=[rng.randrange(3), rng.randrange(3)],
        ))
    return cases, fixed


def check_structure():
    """root.pruv against the hand: the same types (with member names) and fns in file order, and per fn the same count
    of loops, ifs, matches, equality tests, pushes, set inserts and set lookups."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text(encoding='utf-8'))
    root = re.sub(r'//[^\n]*', '', ROOT.read_text(encoding='utf-8'))

    def types(src):
        return [(kind, name, tuple(m.strip() for m in body.split(',') if m.strip()))
                for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)]

    def shape(body, pruv):
        # contract lines are not code
        body = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*$', '', body)
        calls = (r'vec_push::', r'set_insert::', r'set_contains::') if pruv else (r'\.push\(', r'\.insert\(', r'\.contains\(')
        return tuple(len(re.findall(p, body)) for p in (r'\bwhile\b', r'\bif\b', r'\bmatch\b', r'==|!=') + calls)

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)(.*?)^\}', src, re.M | re.S)

    diffs = 0
    ht, rt = types(hand), types(root)
    hf, rf = fns(hand), fns(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    if [n for n, _ in hf] != [n for n, _ in rf]:
        diffs += 1
        print(f'fns differ: hand {[n for n, _ in hf]}\n  root {[n for n, _ in rf]}')
    for (name, h), (_, r) in zip(hf, rf):
        if shape(h, False) != shape(r, True):
            diffs += 1
            print(f'  {name}: loop/if/match/eq/push/insert/contains hand {shape(h, False)}, root {shape(r, True)}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs) or not hf


def judge(args):
    lair, ids, keys = lair_copy(args.lair_copy)
    fixtures, fixed = gen_cases(args.seed, args.random, len(ids))
    source = WORK / 'cases.json'
    source.write_text(json.dumps({'selectionKeys': keys, 'cases': fixtures}), encoding='utf-8')
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair), str(source)],
        encoding='utf-8', timeout=120,
    ).splitlines()
    if len(output) != len(fixtures):
        raise ValueError('judge returned the wrong number of cases')
    wire, expected = zip(*(line.split('\t') for line in output))
    (WORK / 'cases.txt').write_text('\n'.join(wire) + '\n', encoding='utf-8')
    print(f'{len(fixtures)} cases, {fixed} of them new fixed cases')
    return expected


MUTANTS = [
    ('negate_temporary', 'if !t {', 'if t {'),
    ('drop_hidden', 'if m == 0 || !set_contains::<ref str>(excluded, vec_get::<String>(items, i)) {', 'if true {'),
    ('missing_workspace', 'let _added: bool = set_insert::<ref str>(inout excluded, vec_get::<String>(shared, j));',
     'if j > 0 { let _added: bool = set_insert::<ref str>(inout excluded, vec_get::<String>(shared, j)); }'),
    ('index_off_by_one', 'if !t {\n      out = vec_push::<usize>(move out, i);',
     'if !t {\n      out = vec_push::<usize>(move out, i + 1);'),
    ('enabled_install_mixup', 'return enabled || has_install;', 'return enabled || enabled;'),
    ('gate-swap', '    return Gate::ListOnly;\n  }\n  if hidden_selected {\n    return Gate::SelectionOnly;',
     '    return Gate::SelectionOnly;\n  }\n  if hidden_selected {\n    return Gate::ListOnly;'),
    ('sandbox-plain-strips', 'Sandbox::Commands => { return true; }',
     'Sandbox::Commands => { return true; }\n    Sandbox::Plain => { return true; }'),
]


class Rejected(Exception):
    pass


def build(g, compiler, backend, label, root=ROOT, extra_flags=()):
    out = WORK / label
    out.mkdir(parents=True, exist_ok=True)
    manifest = out / 'pruv.json'
    manifest.write_text((HERE / 'pruv.json').read_text())
    local_root = out / 'root.pruv'
    local_root.write_text(root.read_text())
    result = g.compile_pruv(compiler, str(local_root), str(out), backend, ['--manifest', str(manifest), *extra_flags])
    if result['rc']:
        if result['rc'] > 0 and any(error.get('code') for error in result['errors']):
            raise Rejected(result['errors'])
        raise RuntimeError(result['stderr'])
    extra = []
    if result['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, error = llvm_lto.host_objects(g.RUSTC, clang, result['ll'], REPO / 'pruvc/runtime.c', str(out), 'remoteres')
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', result['rs']).replace('@HAND@', str(HAND)))
    executable = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(executable), *extra], check=True)
    return executable


def differences(exe, expected, mutant=False):
    proc = subprocess.run([exe, 'cases', WORK / 'cases.txt'], capture_output=True,
                          encoding='utf-8', timeout=120)
    if proc.returncode:
        if mutant and 'index out of bounds' in proc.stderr:
            return [(len(proc.stdout.splitlines()), 'pruv', 'valid index', 'index out of bounds')]
        raise RuntimeError(proc.stderr)
    lines = proc.stdout.splitlines()
    if len(lines) != len(expected):
        raise ValueError('harness returned the wrong number of cases')
    diffs = []
    for i, (line, want) in enumerate(zip(lines, expected)):
        hand, pruv = line.split('\t')
        for lane, got in (('hand', hand), ('pruv', pruv)):
            if got != want:
                if mutant and lane == 'hand':
                    raise ValueError(f'hand changed on mutant case {i}')
                diffs.append((i, lane, want, got))
    return diffs


def run_mutants(g, compiler, backend, expected, flags):
    original = ROOT.read_text()
    survived = False
    for name, old, new in MUTANTS:
        if original.count(old) != 1:
            raise ValueError(f'{name}: target is not unique')
        label = f'{compiler}_{backend}/mutants/{name}'
        source = WORK / label / 'mutation.pruv'
        source.parent.mkdir(parents=True, exist_ok=True)
        source.write_text(original.replace(old, new))
        try:
            exe = build(g, compiler, backend, label, source, flags)
        except Rejected as error:
            print(f'{name}: rejected ({error.args[0][0].get("code")})')
            continue
        killed = bool(differences(exe, expected, mutant=True))
        print(f'{name}: {"killed" if killed else "SURVIVED"}')
        survived |= not killed
    return survived


def memory(exe, cell, lane):
    """allocations and peak heap of one lane run alone, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {cell} {lane}: exit {p.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf(exe, rounds, cells):
    failed = False
    for cell in cells:
        output = subprocess.check_output([exe, 'perf', str(rounds), cell], encoding='utf-8', timeout=600)
        rows = {row['lane']: row for row in map(json.loads, output.splitlines())}
        for lane, pruv in rows.items():
            if lane.endswith('_pruv'):
                name = lane[:-5]
                hand = rows[name + '_hand']
                ratio = pruv['median_ns'] / max(1, hand['median_ns'])
                matches = pruv['check'] == hand['check']
                failed |= not matches
                mp, mh = memory(exe, cell, lane), memory(exe, cell, name + '_hand')
                print(f'{cell:4} {name:18} {hand["per_call_ns"]:12.2f} ns hand {pruv["per_call_ns"]:12.2f} ns pruv  '
                      f'ratio {ratio:.3f}  allocs {mh["allocs_per_round"]}/{mp["allocs_per_round"]}  '
                      f'heap {mh["peak_heap"]}/{mp["peak_heap"]}  rss {mh["rss_kb"]}/{mp["rss_kb"]} (hand/pruv)'
                      f'{" CHECK MISMATCH" if not matches else ""}')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L,tiny')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc (cases must kill mutants)')
    args = parser.parse_args()
    flags = ('--no-verify',) if args.no_verify else ()
    cells = args.cells.split(',')
    if args.random < 0 or args.rounds < 1 or any(cell not in {'M', 'L', 'tiny'} for cell in cells):
        parser.error('use --random >= 0, --rounds >= 1 and --cells selected from M,L,tiny')
    failed = check_structure()
    if args.only == 'structure':
        return int(failed)
    WORK.mkdir(exist_ok=True)
    expected = judge(args) if args.only != 'perf' else None
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    for compiler, backend in common.PAIRS:
        print(f'{compiler}/{backend}', flush=True)
        try:
            exe = build(g, compiler, backend, f'{compiler}_{backend}', extra_flags=flags)
            if expected is not None:
                diffs = differences(exe, expected)
                print(f'{len(expected)} cases, {len(diffs)} unexplained differences')
                for diff in diffs[:10]:
                    print(diff)
                failed |= bool(diffs)
                if not diffs and args.only in (None, 'mutants'):
                    failed |= run_mutants(g, compiler, backend, expected, flags)
            if args.only in (None, 'perf'):
                failed |= run_perf(exe, args.rounds, cells)
        except (Rejected, RuntimeError, ValueError, OSError, subprocess.SubprocessError) as error:
            print(f'{compiler}/{backend}: {error}', file=sys.stderr)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
