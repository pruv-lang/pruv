"""Compare exact Lair source, hand Rust and Pruv on rs/rust and rs/llvm."""
import argparse
import hashlib
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'dc75b4738'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/savelang.rs'
BACKEND = Path('src/backend')

# Whole files (src/backend/conversation-language.ts, src/backend/recovery-postpone.ts, src/backend/save-locations.ts),
# pinned by line count and SHA-256 prefix. No Lair text is pasted here.
RANGES = {
    'conversation-language.ts': (1, 49, 'dbd5a23447a93b146'),
    'recovery-postpone.ts': (1, 23, '1ac0cdff94f42873d'),
    'save-locations.ts': (1, 28, '843ba4045c0ef3aa8'),
}
IMPORTS = {
    'conversation-language.ts': {
        9: ('../shared/engine-text', '../shared/engine-text.ts'),
    },
    'recovery-postpone.ts': {
        2: ('../shared/i18n/wire', '../shared/i18n/wire.ts'),
        3: ('./app-log', './app-log.ts'),
    },
    'save-locations.ts': {
        3: ('node:fs/promises', './fs-promises.ts'),
        4: ('../shared/i18n/wire', '../shared/i18n/wire.ts'),
        5: ('./path-compare', './path-compare.ts'),
        6: ('./workspace', './workspace.ts'),
    },
}
STUBS = {
    'src/shared/engine-text.ts': """
export const storedInstructionLanguage = x => String(x);
export const answerLanguageLine = (applied, engineLanguage) =>
  'line:' + JSON.stringify(applied) + ':' + engineLanguage;
""",
    'src/backend/app-log.ts': 'export const logLine = (...args) => globalThis.savelangLog.push(args);\n',
    'src/backend/fs-promises.ts': """
export const realpath = path => globalThis.savelangFs.realpath(path);
export const stat = path => globalThis.savelangFs.stat(path);
""",
    'src/shared/i18n/wire.ts': """
export const wire = (key, args) => ({ key, args });
export class WireError extends Error {
  constructor(value, message) {
    super(message);
    this.key = value.key;
  }
}
""",
    'src/backend/path-compare.ts': 'export const samePath = (...args) => globalThis.savelangFs.samePath(...args);\n',
    'src/backend/workspace.ts': 'export const checkFolderRoot = (...args) => globalThis.savelangFs.checkFolderRoot(...args);\n',
}


def source_bytes(file, copy):
    if copy is not None:
        return (copy / file).read_bytes()
    if not LAIR.is_dir():
        sys.exit(f'no Lair repository at {LAIR}: pass --lair-copy DIR (an untracked copy of the pinned files)')
    return subprocess.check_output(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{file.as_posix()}'])


def lair_copy(copy):
    dst = WORK / 'lair'
    modules = []
    for name, (first, last, digest) in RANGES.items():
        file = BACKEND / name
        source = source_bytes(file, copy)
        lines = source.split(b'\n')
        assert len(lines) == last + 1 and lines[-1] == b'', file
        assert hashlib.sha256(source).hexdigest().startswith(digest), file
        rewritten = lines.copy()
        changes = IMPORTS[name]
        for number, (old, new) in changes.items():
            line = rewritten[number - 1]
            original = ("'" + old + "'").encode()
            assert line.startswith(b'import { ') and line.endswith(original + b';'), (file, number)
            rewritten[number - 1] = line.replace(original, ("'" + new + "'").encode())
        output = dst / file
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_bytes(b'\n'.join(rewritten))
        written = output.read_bytes().split(b'\n')
        assert len(written) == len(lines), file
        for number, (before, after) in enumerate(zip(lines, written), 1):
            assert (before != after) == (number in changes), (file, number)
            assert after == rewritten[number - 1], (file, number)
        modules.append(output)
    for file, stub in STUBS.items():
        output = dst / file
        output.parent.mkdir(parents=True, exist_ok=True)
        output.write_text(stub, encoding='utf-8')
        modules.append(output)
    for module in [HERE / 'judge.mjs', *modules]:
        subprocess.run(['node', '--check', str(module)], check=True)
    print(f'source: {sum(last - first + 1 for first, last, _ in RANGES.values())} lines match Lair {COMMIT}')
    return dst


def gen_cases(seed, count):
    rng = random.Random(seed)
    chars = [chr(n) for n in sorted({
        0, 1, 9, 10, 13, 30, 31, 32, 33, 126, 127, 128, 129, 158, 159, 160, 161,
        0x201F, 0x2027, 0x2028, 0x2029, 0x202A, 0x2068, 0x20A8, 0x20A9, 0x1F642,
    })]
    out = [('T', (session,)) for session in range(2)]
    out += [('E', args) for args in product(range(2), range(6), range(-1, 6))]
    out += [('A', args) for args in product(range(3), range(4), range(4), range(3), range(3), range(2), range(6))]
    out += [('P', args) for args in product((None, '', 'id', 'other'), ('', 'id'), range(2), (0, 1, 60000))]
    out += [('R', args) for args in product(range(3), range(3), range(2), range(2))]
    paths = ['', '/', '/가/é/🙂', 'a' * 4096]
    for char in chars:
        paths += [char + '/abc', '/ab' + char + 'cd', '/abc' + char, char]
        pad = 'a' * (4096 - len(char.encode('utf-8')))
        paths += [char + pad, pad[:2000] + char + pad[2000:], pad + char]
    out += [('C', args) for args in product(paths, range(2))]

    for i in range(count):
        kind = 'ACPRE'[i % 5]
        if kind == 'A':
            args = tuple(rng.randrange(n) for n in (3, 4, 4, 3, 3, 2, 6))
        elif kind == 'C':
            path = ''.join(rng.choices(chars + list('/abcé한'), k=rng.randrange(24)))
            args = path, rng.randrange(2)
        elif kind == 'P':
            args = rng.choice((None, '', 'id', 'other')), rng.choice(('', 'id')), rng.randrange(2), rng.randrange(60001)
        elif kind == 'R':
            args = tuple(rng.randrange(n) for n in (3, 3, 2, 2))
        else:
            args = rng.randrange(2), rng.randrange(6), rng.randrange(-1, 6)
        out.append((kind, args))
    return out


def fixed_cases():
    """Inputs the random generator rarely makes (LMAPWXWY-T1), and a fresh load of the recovery module."""
    odd = [chr(n) for n in (*range(32), 127, *range(128, 160), 0x2028, 0x2029)] + ['"', '\\', '\ufeff']
    paths = ['']
    for char in odd:
        pad = 'a' * (4096 - len(char.encode('utf-8')))
        paths += [char, char + '/abc', '/abc' + char, char + pad, pad + char]
    out = [('C', args) for args in product(paths, range(2))]
    out += [('L', (recovery, 'id', save_ok, 60000)) for recovery in ('id', 'other') for save_ok in range(2)]
    return out


def harness_line(case):
    kind, args = case
    if kind == 'C':
        path, exists = args
        fields = (path.encode('utf-8').hex() or '-', exists)
    elif kind in ('P', 'L'):
        recovery, pending, save_ok, delay = args
        ids = {None: -1, '': 0, 'id': 1, 'other': 2}
        fields = ids[recovery], ids[pending], save_ok, delay
    else:
        fields = args
    return ' '.join([kind, *map(str, fields)])


def judged_cases(cases, copy):
    lair = lair_copy(copy)
    input_path = WORK / 'cases.json'
    input_path.write_text(json.dumps({'cases': cases}), encoding='utf-8')
    result = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(input_path)],
                            check=True, capture_output=True, text=True, timeout=300)
    expected = result.stdout.splitlines()
    lines = [harness_line(case) for case in cases]
    assert len(expected) == len(lines), (len(expected), len(lines))
    (WORK / 'cases.txt').write_text('\n'.join(lines) + '\n', encoding='utf-8')
    return lines, expected


# Each old string targets a single implementation site.
MUTANTS = [
    ('text_inverted', 'if has_session { return TextSource::Session; }', 'if !has_session { return TextSource::Session; }'),
    ('engine_inverted', 'if follows_screen { return EngineSource::Text; }', 'if !follows_screen { return EngineSource::Text; }'),
    ('lineage_missing', 'if !earlier_found { return Lineage::Nothing; }', 'if !earlier_found { return Lineage::Earlier; }'),
    ('retry_fallback', 'if retry_of_present && retry_found { return Lineage::RetryOf; }', 'if retry_of_present { return Lineage::RetryOf; }'),
    ('current_missing', 'return AnswerSource::Nothing;', 'return AnswerSource::AskHost;'),
    ('asked_ignored', 'if asked_present { return AnswerSource::Asked; }', 'if !asked_present { return AnswerSource::Asked; }'),
    ('postpone_mismatch', 'if !id_matches { return Postpone::IdMismatch; }', 'if !id_matches { return Postpone::Saved; }'),
    ('postpone_failure', 'if save_ok { return Postpone::Saved; }', 'if save_ok { return Postpone::SaveThrew; }'),
    ('c0_edge', 'if c < 32 || c == 127', 'if c <= 32 || c == 127'),
    ('del_ignored', 'if c < 32 || c == 127', 'if c < 32'),
    ('c1_edge', 'path[i + 1] <= 159', 'path[i + 1] < 159'),
    ('paragraph_ignored', 'path[i + 2] == 168 || path[i + 2] == 169', 'path[i + 2] == 168'),
    ('control_precedence', 'if control { return Some(RootError::Control); }\n  if !present { return Some(RootError::Missing); }',
     'if !present { return Some(RootError::Missing); }\n  if control { return Some(RootError::Control); }'),
    ('directory_ignored', 'if !resolved || !is_dir { return RealRoot::Missing; }', 'if !resolved { return RealRoot::Missing; }'),
    ('linked_ignored', 'if !same_path { return RealRoot::Link; }', 'if !same_path { return RealRoot::Ok; }'),
    ('lineage_swapped', '{ return Lineage::RetryOf; }\n  return Lineage::Earlier;', '{ return Lineage::Earlier; }\n  return Lineage::RetryOf;'),
    ('root_error_swapped', 'if control { return Some(RootError::Control); }\n  if !present { return Some(RootError::Missing); }',
     'if control { return Some(RootError::Missing); }\n  if !present { return Some(RootError::Control); }'),
]


def build(g, backend, tag, no_verify, root=ROOT):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.with_name('pruv.json')
        manifest.write_bytes(MANIFEST.read_bytes())
    flags = ['--manifest', str(manifest)] + (['--no-verify'] if no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', 'savelang', g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def compare(exe, lines, expected, lanes=(0, 1)):
    result = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')],
                            capture_output=True, text=True, check=True, timeout=300)
    got = result.stdout.splitlines()
    assert len(got) == len(lines), (len(got), len(lines))
    diffs = []
    for case, want, line in zip(lines, expected, got):
        hand, pruv = line.split('\t')
        for lane in lanes:
            output = (hand, pruv)[lane]
            if output != want:
                diffs.append((('hand', 'pruv')[lane], case[:120], want, output))
    return diffs


def run_cases(g, pairs, args, lines, expected):
    failed = False
    for _, backend in pairs:
        exe, error = build(g, backend, f'rs_{backend}', args.no_verify)
        if error is not None:
            print(f'rs/{backend}: compile/verify failed: {error}')
            failed = True
            continue
        diffs = compare(exe, lines, expected)
        print(f'rs/{backend}: {len(lines)} cases, {len(diffs)} unexplained differences')
        for diff in diffs[:6]:
            print('  DIFF', diff)
        failed |= bool(diffs)
    return failed


def run_mutants(g, args, lines, expected):
    source = ROOT.read_text()
    start, end = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    results = []
    failed = False
    for name, old, new in MUTANTS[start:end]:
        assert source.count(old) == 1, name
        root = WORK / 'mutants' / name / 'root.pruv'
        root.parent.mkdir(parents=True, exist_ok=True)
        root.write_text(source.replace(old, new))
        exe, error = build(g, 'rust', f'mut_{name}', args.no_verify, root)
        if error is not None:
            status = f'rejected ({error})'
        else:
            try:
                diffs = compare(exe, lines, expected, (1,))
            except subprocess.CalledProcessError as exc:
                status = f'detected (runner exited {exc.returncode}: {exc.stderr[-300:]})'
            else:
                status = f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        failed |= status == 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2) + '\n')
    return failed


def run_perf(g, pairs, args):
    failed = False
    for _, backend in pairs:
        exe, error = build(g, backend, f'rs_{backend}', args.no_verify)
        if error is not None:
            print(f'rs/{backend}: compile/verify failed: {error}')
            failed = True
            continue
        for cell in args.cells.split(','):
            result = subprocess.run([str(exe), 'perf', str(args.rounds), cell], check=True,
                                    capture_output=True, text=True, timeout=1800)
            rows = {row['lane']: row for row in map(json.loads, result.stdout.splitlines())}
            hand, pruv = rows['savelang_hand'], rows['savelang_pruv']
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            rss = {}
            for lane in ('hand', 'pruv'):
                child = subprocess.Popen([str(exe), 'perf', '1', cell, lane])
                _, status, usage = os.wait4(child.pid, 0)
                child.returncode = os.waitstatus_to_exitcode(status)
                failed |= child.returncode != 0
                rss[lane] = usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
            mismatch = pruv['check'] != hand['check']
            cite = ' LMAPJM-P1 / LMAPEV-P1' if cell.startswith('S') and ratio > 1.5 else ''
            print(f"rs/{backend} {cell}: median ns Pruv {pruv['median_ns']} / hand {hand['median_ns']}, "
                  f"ratio {ratio:.3f}, allocs {pruv['allocs_per_round']}/{hand['allocs_per_round']}, "
                  f"peak heap {pruv['peak_heap_bytes']}/{hand['peak_heap_bytes']}, max RSS {rss['pruv']}/{rss['hand']}, "
                  f"checksum {pruv['check']}/{hand['check']}{cite}{' MISMATCH' if mismatch else ''}")
            failed |= mismatch
    return failed


def check_structure():
    pattern = re.compile(r'^pub fn (\w+)', re.M)
    pruv, hand = (pattern.findall(file.read_text()) for file in (ROOT, HAND))
    assert len(pruv) == 8 and pruv == hand, (pruv, hand)
    print('structure: eight public functions in the same order')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=1500)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='S100,S4096,tiny,M')
    parser.add_argument('--lair-copy', type=Path)
    parser.add_argument('--no-verify', action='store_true')
    parser.add_argument('--mutants', help='mutant slice a:b')
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1:
        parser.error('--random must be nonnegative and --rounds must be positive')

    check_structure()
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)

    failed = False
    if args.only in (None, 'cases', 'mutants'):
        fixed = fixed_cases()
        lines, expected = judged_cases(gen_cases(args.seed, args.random) + fixed, args.lair_copy)
        print(f'cases: {len(lines)}, of which fixed: {len(fixed)}')
        if args.only in (None, 'cases'):
            failed |= run_cases(g, common.PAIRS, args, lines, expected)
        if args.only in (None, 'mutants'):
            failed |= run_mutants(g, args, lines, expected)
    if args.only in (None, 'perf'):
        failed |= run_perf(g, common.PAIRS, args)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
