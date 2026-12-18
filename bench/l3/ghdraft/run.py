"""LMAP-VQ differential cases, mutation checks, and performance smoke (Lair src/backend/github.ts text / baseCandidates /
positive / draftIssue / draftExtIssue)."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'edf5b7659'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/github.ts'
RANGES = [
    (BACKEND, 420, 420, '22bed89535689939acffef1bcf1115b944ac3bceca9aea94f5c13fa0a0ebfdd1'),
    (BACKEND, 978, 984, 'b74a2c3edf45c516c55ef6e75ead2e0ae2147dffaf523b7862bfca4fa1edf54a'),
    (BACKEND, 1232, 1232, '9861e95e69f595283ca9af3eaddf8155e21bcb3f8c0f084e3f75732ee14201e9'),
    (BACKEND, 1293, 1301, 'b450c40056b85cbe7918516c037f0cc80109e05f1de8f15e8a57b370d13df4fb'),
    (BACKEND, 1304, 1311, '59fd650ade255af2d254d4bef312b7ba4a00133f63e35eb2b4f5bc7a6b7810f1'),
]
EXPORTS = 'export { baseCandidates, draftIssue, draftExtIssue };'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/ghdraft.rs'),
}


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    lines = source(copy, BACKEND).split('\n')

    def block(first, last, digest):
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r[1:]) for r in RANGES]
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# JS trim set members, near misses (U+200B, U+180E, U+0085 are not trimmed) and ASCII / non-ASCII letters.
SPACES = [' ', '\t', '\n', '\r', '\x0b', '\x0c', '\u00a0', '\u1680', '\u2000', '\u200a', '\u2028', '\u2029', '\u202f', '\u205f',
          '\u3000', '\ufeff']
NEAR = ['\u200b', '\u180e', '\u0085', '\u2060', '\x1f', '\u00ad']
BRANCHES = ['main', 'Main', 'develop', 'feature/vq', 'release/2026-12', 'main ', 'ma in', '\ud55c\uae00', 'x', '']
HOSTS = ['github.com', 'GitHub.com', 'GITHUB.COM', 'ghe.example.com', 'github.co', 'github.comm', '', '\u00e9x.com', '\u00c9X.COM',
         '\u0130stanbul.io', 'istanbul.io', 'K.io', '\u212a.io', 'k.io']
REPOS = ['owner/repo', 'Owner/Repo', 'OWNER/REPO', 'owner/repo2', 'owner/rep', 'other/repo', '', 'caf\u00e9/x', 'CAF\u00c9/X',
         'Stra\u00dfe/x', 'STRASSE/X', 'a/b']
TEXTS = ['', 'Fix it', '\ud55c\uae00 \U0001f600', 'https://github.com/o/r/issues/7', ' spaced ', 'a"b\\c']
NUMBERS = [0, 1, -1, 7, 2147483646, 2147483647, 2147483648, -2147483648, 2 ** 53 - 1, 2 ** 53, 2 ** 53 + 2, 1.5, -0.0, 7.0, 1e300,
           '7', True, None]
SOURCES = ['linear', 'jira', 'Linear', 'JIRA', 'github', '', ' linear', 'jira ', None, 1, True]
KEYS = ['ENG-1', 'A', '', ' ', 'ABC-123', '\ud55c-1', None, 0, 1, False]


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def wanted_text():
        r = rng.random()
        if r < 0.15:
            return None
        pad = lambda: ''.join(pick(SPACES + NEAR if rng.random() < 0.3 else SPACES) for _ in range(rng.randrange(0, 3)))
        return pad() + pick(BRANCHES + [pick(SPACES)]) + pad()

    def nonascii(*texts):
        return any(isinstance(t, str) and any(ord(ch) > 127 for ch in t) for t in texts)

    def field(values):
        r = rng.random()
        if r < 0.1:
            return ('missing',)
        if r < 0.2:
            return pick([None, 3, True, [], {}])
        return pick(values)

    def record(spec):
        out = {}
        for name, values in spec:
            v = field(values)
            if v != ('missing',):
                out[name] = v
        return out

    def link():
        r = rng.random()
        if r < 0.08:
            return None
        return record([('host', HOSTS), ('repo', REPOS), ('number', NUMBERS), ('title', TEXTS), ('url', TEXTS)])

    def ext():
        r = rng.random()
        if r < 0.08:
            return None
        return record([('source', SOURCES), ('key', KEYS), ('title', TEXTS), ('url', TEXTS), ('origin', TEXTS), ('at', TEXTS)])

    def add_b(default, wanted, remote):
        cases.append({'op': 'B', 'def': default, 'wanted': wanted, 'onRemote': remote, 'kd': False})

    def add_d(host, base_repo, sessions):
        texts = [host, base_repo] + [v.get(k) for v in sessions or [] if isinstance(v, dict) for k in ('host', 'repo')]
        cases.append({'op': 'D', 'host': host, 'baseRepo': base_repo, 'sessions': sessions, 'kd': nonascii(*texts)})

    def add_e(sessions):
        cases.append({'op': 'E', 'sessions': sessions, 'kd': False})

    # baseCandidates: every default x wanted (bare, padded by each trim member and near miss) x git answer.
    for default in BRANCHES:
        for wanted in [None] + BRANCHES + SPACES + NEAR:
            for remote in (False, True):
                add_b(default, wanted, remote)
        for s in SPACES + NEAR:
            for remote in (False, True):
                add_b(default, s + 'feature/vq' + s, remote)
                add_b(default, s + default + s, remote)
                add_b(default, s + s + 'main', remote)
    # draftIssue: one link per field value, absent issueSessions, and the first-usable order.
    for host in HOSTS:
        for repo in REPOS:
            add_d('github.com', 'owner/repo', [{'host': host, 'repo': repo, 'number': 7, 'title': 't', 'url': 'u'}])
            add_d(host, repo, [{'host': 'GitHub.com', 'repo': 'Owner/Repo', 'number': 1}])
    for number in NUMBERS:
        add_d('github.com', 'owner/repo', [{'host': 'github.com', 'repo': 'owner/repo', 'number': number}])
        add_d('github.com', 'owner/repo', [{'host': 'github.com', 'number': number}, {'repo': 'o/r', 'number': number},
                                           {'host': 'h', 'repo': 'r', 'number': number, 'title': 5}, {'host': 'a', 'repo': 'b', 'number': 9}])
    for title in TEXTS + [None, 1, ['x']]:
        add_d('github.com', 'owner/repo', [{'host': 'github.com', 'repo': 'owner/repo', 'number': 3, 'title': title, 'url': title}])
    for sessions in [None, [], [None], [None, None], [{}], [None, {'host': 'h', 'repo': 'r', 'number': 2}]]:
        add_d('github.com', 'owner/repo', sessions)
        add_e(sessions)
    # draftExtIssue: every source x key, wrong-typed text fields, first-usable order.
    for source in SOURCES:
        for key in KEYS:
            add_e([{'source': source, 'key': key, 'title': 'T', 'url': 'U', 'origin': 'O', 'at': 'A'}])
    for t in TEXTS + [None, 1, ['x']]:
        add_e([{'source': 'jira', 'key': 'K-1', 'title': t, 'url': t, 'origin': t, 'at': t}])
        add_e([{'source': 'linear', 'key': ''}, {'source': 'jira', 'key': 'K-2', 'at': t}, {'source': 'linear', 'key': 'L-1'}])
    fixed = len(cases)
    for _ in range(count):
        op = pick('BDE')
        if op == 'B':
            add_b(pick(BRANCHES + [pick(SPACES) + 'main']), wanted_text(), rng.random() < 0.5)
        elif op == 'D':
            sessions = None if rng.random() < 0.05 else [link() for _ in range(rng.randrange(0, 6))]
            add_d(pick(HOSTS), pick(REPOS), sessions)
        else:
            add_e(None if rng.random() < 0.05 else [ext() for _ in range(rng.randrange(0, 6))])
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'])
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    wire = [row.split('\t')[0] + '\n' for row in rows]
    expected = [row.split('\t')[1] for row in rows]
    return cases, expected, wire


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('trim_start_off', 'root', 'let lo: usize = trim_start(text, 0, n);', 'let lo: usize = 0;'),
    ('trim_end_off', 'root', 'let hi: usize = trim_end(text, lo, n);', 'let hi: usize = n;'),
    ('space_nbsp', 'root', 'a == 194 && b[i + 1] == 160', 'a == 194 && b[i + 1] == 161'),
    ('space_feff', 'root', '(a == 239 && middle == 187 && c == 191)', '(a == 239 && middle == 187 && c == 190)'),
    ('space_202f', 'root', 'c == 168 || c == 169 || c == 175', 'c == 168 || c == 169'),
    ('needs_default', 'root', 'return len(wanted) > 0 && !string_eq(wanted, default_branch);', 'return len(wanted) > 0;'),
    ('base_empty_default', 'root', 'if len(default_branch) > 0 { branches', 'if true { branches'),
    ('base_no_default_move', 'root', 'return Bases { base_branches: move branches, default_base: string_from(wanted) };',
     'return Bases { base_branches: move branches, default_base: string_from(default_branch) };'),
    ('base_untrimmed', 'root', 'branches = vec_push::<String>(move branches, string_from(wanted));',
     'branches = vec_push::<String>(move branches, string_from(wanted_raw));'),
    ('positive_zero', 'root', 'return n > 0 && n <= 2147483647;', 'return n >= 0 && n <= 2147483647;'),
    ('positive_max', 'root', 'return n > 0 && n <= 2147483647;', 'return n > 0 && n < 2147483647;'),
    ('fold_upper', 'root', 'if b >= 65 && b <= 90 { return b + 32; }', 'if b >= 65 && b < 90 { return b + 32; }'),
    ('same_host_only', 'root', 'same_repo: fold_eq(h, host) && fold_eq(r, base_repo)', 'same_repo: fold_eq(h, host)'),
    ('fold_len', 'root', 'if n != usize(len(b)) { return false; }', 'if n < usize(len(b)) { return false; }'),
    ('title_url', 'root', 'title: text(link.title), url: text(link.url), same_repo', 'title: text(link.url), url: text(link.title), same_repo'),
    ('ext_key_empty', 'root', 'if len(k) > 0 {', 'if len(k) >= 0 {'),
    ('ext_jira', 'root', 'if string_eq(s, "jira") { return Some(Source::Jira); }', 'if string_eq(s, "Jira") { return Some(Source::Jira); }'),
    ('ext_origin_at', 'root', 'origin: text(link.origin), at: text(link.at)', 'origin: text(link.at), at: text(link.origin)'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        # The mutant lives in the work folder: the package paths are relative again from there (absolute paths are refused).
        manifest = json.loads((HERE / PIECES[piece]['manifest']).read_text(encoding='utf-8'))
        for dep in manifest['dependencies'].values():
            dep['path'] = os.path.relpath((HERE / dep['path']).resolve(), dest.resolve())
        (dest / 'pruv.json').write_text(json.dumps(manifest), encoding='utf-8')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.ghdraft-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
