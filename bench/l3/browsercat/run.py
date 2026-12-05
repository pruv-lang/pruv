"""Verify and benchmark the browser catalog against the Lair 8bd72631 source oracle."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/browsercat.rs'
SOURCE = Path('src/desktop/browser/import/catalog.ts')

spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
common = importlib.util.module_from_spec(spec)
spec.loader.exec_module(common)


E = '😀'
# Path boundary inputs adapted from bench/l3/enginepath/run.py.
NASTY = ['', '.', '..', '...', '/', '\\', '//', '\\\\', '///', '\\\\\\', '/a', 'a/', 'a//b', 'a/./b', 'a/../b', '../..',
         '/..', '/../a', 'a/b/../../..', './', '.\\', 'C:', 'c:', 'C:\\', 'C:/', 'c:/x', 'C:x', 'C:..\\x', 'C:\\..',
         'C:\\a\\..\\..', 'C:.', 'Z:\\', '1:', ':', 'a:b', 'a/b:', 'x:\\y:z', 'CON', 'con', 'con:', 'CON:', 'CONx:',
         'COM1:', 'com9:', 'COM0:', 'COM10:', 'COM¹:', 'lpt³:', 'LPT²:', 'LPT4:x', 'aux:/a', 'AUX:\\b', 'nul:', 'PRN:',
         'x/CON:', 'x\\CON:', 'a\\nul:x', '\\\\?\\COM1:x', '\\\\?\\C:\\x', '\\\\.\\x', '\\\\.\\COM1', '\\\\server\\share',
         '\\\\server\\share\\', '\\\\server\\share\\x\\..\\..', '//server/share/', '//server', '\\\\server', '\\\\\\x',
         '/\\x', '\\/x', 'a\\b/c', E, 'COM' + E, E + ':', '가/나', '폴더\\..\\x', 'ß:', 'ı:', 'ſ:', 'ﬆ:', 'COß:', 'Cı:',
         'NUſ:', 'AUX ', ' CON:', 'CON.txt:', 'node_modules', '@openai', '@anthropic-ai/x', 'codex', '.local', '~']
PIECES_R = ['a', 'b', 'C:', 'c:', '\\', '/', '/', '\\', '.', '..', 'CON', 'con', 'COM1', 'LPT¹', 'AUX', ':', 'x:', E, '가',
            'ß', 'ı', 'ﬆ', '\\\\', '//', 'server', 'share', ' ', 'nul.txt', 'npm', 'lib', 'bin', '?']
HOMES = ['', '/Users/me', '/home/u/', 'C:\\Users\\me', 'C:/Users/me/', '\\\\srv\\home\\me', 'rel', '.', '/', 'C:',
         '/a/../b', '홈', 'CON:', 'x\\CON:']


def r_path(r):
    if r.random() < 0.4:
        return r.choice(NASTY)
    return ''.join(r.choice(PIECES_R) for _ in range(r.choice([0, 1, 2, 3, 5, 8, r.randint(0, 20)])))


def gen_cases(seed, count):
    def path_case(platform, home, local='', roaming='', xdg=''):
        case = {'kind': 'P', 'platform': platform}
        for name, value in zip(('home', 'local', 'roaming', 'xdg'), (home, local, roaming, xdg)):
            case[name] = value.encode().hex() or '-'
        return case

    rng = random.Random(seed)
    platforms = (0, 1, 2, -1, 3)
    cases = []
    for platform in platforms:
        for home in dict.fromkeys(HOMES + NASTY):
            cases.append(path_case(platform, home))
            cases.append(path_case(platform, home, r'C:\Local', r'\\srv\share\Roaming', '/config/../xdg'))
        for env in NASTY:
            cases += [path_case(platform, '/home/u', env),
                      path_case(platform, r'C:\Users\me', roaming=env),
                      path_case(platform, '/home/u', xdg=env)]
    for _ in range(count):
        cases.append(path_case(rng.choice(platforms), r_path(rng),
                               *('' if rng.random() < 0.4 else r_path(rng) for _ in range(3))))
    for i in range(-1, 16):
        for brand in range(-1, 8):
            for k in range(-1, 5):
                cases.append(dict(kind='T', i=i, brand=brand, k=k))
    return cases


def judge(args):
    cases = gen_cases(args.seed, args.random)
    case_json = WORK / 'cases.json'
    case_json.write_text(json.dumps(cases))
    case_input = WORK / 'cases.txt'
    lines = []
    for case in cases:
        keys = ('kind', 'i', 'brand', 'k') if case['kind'] == 'T' else (
            'kind', 'platform', 'home', 'local', 'roaming', 'xdg')
        lines.append(' '.join(str(case[k]) for k in keys))
    case_input.write_text('\n'.join(lines) + '\n')
    process = subprocess.run(['node', '--experimental-strip-types', HERE / 'judge.mjs',
                              args.lair_copy / SOURCE, WORK / 'lair.mts', case_json],
                             check=True, text=True, stdout=subprocess.PIPE, timeout=60)
    expected = process.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node returned {len(expected)} rows for {len(cases)} cases')
    return cases, expected, case_input


def build(g, backend, tag, *, root=ROOT, hand_only=False):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    selected = HAND
    extra = []
    if not hand_only:
        manifest = root.with_name('pruv.json')
        compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
        if compiled['rc']:
            return None, compiled['errors'] or compiled['stderr']
        selected = compiled['rs']
        if compiled['ll']:
            extra, error = g.build_llvm_objects(compiled['ll'], 'browsercat', str(out))
            if error:
                raise RuntimeError(error)

    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(selected)).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    result = subprocess.run([g.RUSTC, '-O', '--edition', '2021', harness, '-o', exe, *extra],
                            capture_output=True, text=True, timeout=120)
    if result.returncode:
        raise RuntimeError(result.stderr[-4000:])
    return exe, None


def compare(exe, data, lanes):
    cases, expected, case_input = data
    result = subprocess.run([exe, 'cases', case_input], capture_output=True, text=True, timeout=120)
    if result.returncode:
        return [], result.stderr[-2000:] or f'exit {result.returncode}'
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        return [], f'runner returned {len(rows)} rows for {len(cases)} cases'
    differences = []
    for cs, want, row in zip(cases, expected, rows):
        hand, pruv = row.split('\t')
        for lane, got in (('hand', hand), ('pruv', pruv)):
            if lane in lanes and got != want:
                differences.append((lane, cs, want, got))
    return differences, None


# One source edit per mutant. Proof rejects invalid contracts before the oracle compares output.
MUTANTS = [
    ('mac_dir_typo', 'return "Google/Chrome";', 'return "Google/Chroma";'),
    ('win_dir_typo', 'return "Opera Software\\\\Opera GX Stable";', 'return "Opera Software\\\\Opera GY Stable";'),
    ('linux_dir_typo', 'return "naver-whale";', 'return "naver-whales";'),
    ('win_wrong_base', 'if win_base_local(i) {', 'if !win_base_local(i) {'),
    ('linux_wrong_base', 'if linux_base_config(i) {', 'if !linux_base_config(i) {'),
    ('empty_xdg', 'if non_empty(xdg) {', 'if !non_empty(xdg) {'),
    ('empty_local', 'if non_empty(local) {', 'if !non_empty(local) {'),
    ('secret_order', 'if brand == 1 && k == 0 {\n    return 1;', 'if brand == 1 && k == 0 {\n    return 2;'),
    ('secret_dedup', 'if brand == 5 && k == 1 {\n    return 0;', 'if brand == 5 && k == 1 {\n    return 6;'),
    ('candidate_count', 'if platform == 1 {\n    return 15;', 'if platform == 1 {\n    return 14;'),
    ('account_presence', None, None),
    ('firefox_order', None, None),
]


def mutation(name, old, new, src):
    if name == 'account_presence':
        offset = src.index('{', src.index('pub fn mac_has_account'))
        return src[:offset] + src[offset:].replace('i < 7', 'i < 8', 1)
    if name == 'firefox_order':
        start = src.index('pub fn firefox_roots')
        branch = src.index('if platform == 1', start)
        a = '    out = vec_push::<String>(move out, move s0_root);\n'
        b = '    out = vec_push::<String>(move out, move s1_root);\n'
        tail = src[branch:]
        assert tail.count(a) == tail.count(b) == 1
        return src[:branch] + tail.replace(a, '').replace(b, b + a)
    assert old != new and src.count(old) == 1, name
    return src.replace(old, new)


def mutants(g, data):
    src = ROOT.read_text()
    failures = []
    for name, old, new in MUTANTS:
        folder = WORK / 'mutants' / name
        folder.mkdir(parents=True, exist_ok=True)
        root = folder / ROOT.name
        root.write_text(mutation(name, old, new, src))
        (folder / 'pruv.json').write_text(ROOT.with_name('pruv.json').read_text())
        exe, error = build(g, 'rust', 'mut_' + name, root=root)
        if error:
            if isinstance(error, list) and error[0].get('stage') in ('verify', 'type', 'proof'):
                status = f"rejected ({error[0]['code']})"
            else:
                status = f'build failure ({error})'
                failures.append(name)
        else:
            diffs, runtime_error = compare(exe, data, ('pruv',))
            status = 'detected (runner assertion)' if runtime_error else f'detected ({len(diffs)} differences)' if diffs else 'SURVIVED'
            if not runtime_error and not diffs:
                failures.append(name)
        print(f'mutant {name}: {status}', flush=True)
    return bool(failures)


def structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    left, right = (pattern.findall(p.read_text()) for p in (ROOT, HAND))
    print(f'structure: {len(left)} Pruv / {len(right)} hand; diff {0 if left == right else 1}', flush=True)
    if left != right:
        print(f'Pruv: {left}\nhand: {right}')
    return left == right


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--lair-copy', type=Path, default=HERE / 'lair_copy')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=9)
    parser.add_argument('--cells', default='1,1000', help='comma-separated calls per round (M and L)')
    parser.add_argument('--structure-only', action='store_true')
    parser.add_argument('--hand-only', action='store_true', help='check only hand Rust against Node')
    args = parser.parse_args()
    cells = [int(n) for n in args.cells.split(',')]
    if args.rounds < 1 or min(cells) < 1 or args.random < 0:
        parser.error('use positive rounds and cells, and nonnegative random count')
    if not structure():
        return 1
    if args.structure_only:
        return 0
    g, _ = common.configure(WORK)
    data = judge(args) if args.hand_only or args.only != 'perf' else None
    failed = False
    rust_passed = False
    lanes = ('hand',) if args.hand_only else ('hand', 'pruv')
    backends = ('rust',) if args.hand_only else tuple(backend for _, backend in common.PAIRS)
    for backend in backends:
        try:
            tag = 'hand' if args.hand_only else 'rs_' + backend
            exe, error = build(g, backend, tag, hand_only=args.hand_only)
            if error:
                print(f'{tag}: compile/verify failed: {error}', flush=True)
                failed = True
                continue
            if data is not None:
                diffs, error = compare(exe, data, lanes)
                if error:
                    raise RuntimeError(error)
                print(f'{tag}: {len(data[0])} cases, {len(diffs)} unexplained differences', flush=True)
                for detail in diffs[:8]:
                    print('  DIFF', str(detail)[:1000])
                failed |= bool(diffs)
                rust_passed |= backend == 'rust' and not diffs
            if not args.hand_only and args.only in (None, 'perf'):
                for calls in cells:
                    subprocess.run([exe, 'perf', str(args.rounds), str(calls)], check=True, timeout=300)
        except (RuntimeError, OSError, subprocess.SubprocessError) as error:
            print(f'{backend}: {error}', flush=True)
            failed = True
    if not args.hand_only and args.only in (None, 'mutants'):
        if rust_passed:
            failed |= mutants(g, data)
        else:
            print('mutants skipped: rs/rust baseline did not pass')
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
