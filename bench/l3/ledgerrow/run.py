"""Compare the pinned Lair oracle with hand Rust and both Pruv back ends.

usage: run.py [--only cases|mutants|structure|perf] [--lair-copy DIR] [--seed N] [--random N] [--rounds N] [--no-verify]
Judged: src/backend/store-migrate.ts 81-113 (parseDetail .. toItem, rows MigrateRunRow / MigrateItemRow), 116
(MemoryOriginRow) and 123-144 (readMemoryOrigins)."""
import argparse
from collections import Counter
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/ledgerrow.rs'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
SOURCE = 'src/backend/store-migrate.ts'
# (first line, last line, sha256 of the lines joined by '\n' without a final newline)
RANGES = [
    (81, 113, '644d6224959bea896d6c1305ae9f8b1749d335e474ac37d6c400946e0d1ae5af'),
    (116, 116, 'c0b43695ded9bbc67777690bbd65fc28b210bac3e977205e0d8eb81b0d99cb22'),
    (123, 144, '4c27a61e4f847f49d0d16c10a773f211f462e0f74f4fc417eb8757bdc3312bec'),
]
MUTANTS = [
    ('step_499', 'from = from + 500;', 'from = from + 499;'),
    ('step_501', 'from = from + 500;', 'from = from + 501;'),
    ('first_row_wins', 'let _old: usize = replace(inout out[slot], i);',
     'let _old: usize = vec_get::<usize>(out, slot);'),
    ('undo_drops_json_null', 'ParseKind::ParseFailure => { return false; }',
     'ParseKind::ParseFailure => { return false; }\n        ParseKind::JsonNull => { return false; }'),
    ('detail_keeps_array', 'ParseKind::Object => { return true; }',
     'ParseKind::Object => { return true; }\n        ParseKind::Array => { return true; }'),
    ('origin_keeps_empty_tool', 'tool: text_kept(s.tool),',
     'tool: text_kept(s.tool) || s.tool == Text::Empty,'),
    ('origin_none_keeps_tool', 'None => { return Origin { tool: false,', 'None => { return Origin { tool: true,'),
    ('item_undo_parse_failure', 'undo: undo_present(undo) };',
     'undo: undo_present(undo) || undo == ParseKind::ParseFailure };'),
    ('chunk_end_overshoot', 'if n - from > 500 { from + 500 } else { n };', 'from + 500;'),
    ('latest_first_insert_moves', 'Some(slot) => { let _old: usize = replace(inout out[slot], i); },',
     'Some(slot) => { out = vec_push::<usize>(move out, i); },'),
]


def execute(cmd):
    p = subprocess.run([str(a) for a in cmd], text=True, encoding='utf-8',
                       capture_output=True, timeout=600)
    if p.returncode:
        raise RuntimeError(f'{cmd[0]} exited {p.returncode}\n{p.stdout}\n{p.stderr}')
    return p.stdout


def lair_block(directory):
    """The judged ranges cut by number from the pinned file, each checked by sha256."""
    if directory:
        text = (directory / SOURCE).read_text(encoding='utf-8')
    else:
        text = execute(['git', '-C', LAIR, 'show', f'{LAIR_COMMIT}:{SOURCE}'])
    lines = text.split('\n')
    parts = []
    for a, b, digest in RANGES:
        part = '\n'.join(lines[a - 1:b])
        if hashlib.sha256(part.encode('utf-8')).hexdigest() != digest:
            raise RuntimeError(f'{SOURCE} {a}-{b} does not match {LAIR_COMMIT}')
        parts.append(part)
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} lines in {len(RANGES)} ranges of {SOURCE} match '
          f'{LAIR_COMMIT} (number, sha256)', flush=True)
    dest = WORK / 'judged.ts'
    dest.write_text('\n'.join(parts), encoding='utf-8')
    return dest


def rust_runner(rustc, out, compiled=None, extra=()):
    out.mkdir(parents=True, exist_ok=True)
    source = (HERE / 'harness.rs').read_text(encoding='utf-8').replace('@HAND@', str(HAND))
    flags = []
    if compiled:
        source = source.replace('@SOL@', str(compiled))
        flags += ['--cfg', 'pruv']
    main = out / 'main.rs'
    main.write_text(source, encoding='utf-8')
    exe = out / 'runner'
    execute([rustc, '-O', '--edition', '2021', *flags, main, '-o', exe, *extra])
    return exe


def build(g, backend, out, root=ROOT, no_verify=False):
    out.mkdir(parents=True, exist_ok=True)
    flags = ['--manifest', str(root.with_name('pruv.json'))] + (['--no-verify'] if no_verify else [])
    built = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        sys.path.insert(0, str(REPO / 'tests'))
        import llvm_lto
        extra = llvm_lto.bench_link_args(g.CLANG, built['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    return rust_runner(g.RUSTC, out, built['rs'], extra), None


def check(exe, cases, pruv=False):
    got = execute([exe, 'cases', WORK / 'cases.txt']).splitlines()
    if len(got) != len(cases):
        raise RuntimeError(f'Expected {len(cases)} results, received {len(got)}')
    differences = []
    for (case, expected), line in zip(cases, got):
        columns = line.split('|')
        if len(columns) != 1 + pruv:
            raise RuntimeError(f'Unexpected result format: {line!r}')
        for lane, value in enumerate(columns):
            if value != expected:
                differences.append((lane, case[:120], expected[:120], value[:120]))
    return differences


def mutants(g, backend, cases, no_verify):
    source = ROOT.read_text(encoding='utf-8')
    killed = rejected_count = 0
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'Expected one edit site for {name}')
        out = WORK / backend / ('mut_' + name)
        out.mkdir(parents=True, exist_ok=True)
        root = out / 'root.pruv'
        root.write_text(source.replace(old, new), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', out / 'pruv.json')
        exe, error = build(g, backend, out, root, no_verify)
        if error:
            rejected = isinstance(error, list) and bool(error) and all(
                e.get('stage') == 'verify' and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            killed += rejected
            rejected_count += rejected
            status = f'rejected by the verifier ({error[0].get("code")})' if rejected else f'build failed: {error}'
        else:
            try:
                diffs = check(exe, cases, pruv=True)
                detected = bool(diffs) and all(lane == 1 for lane, *_ in diffs)
                status = f'{len(diffs)} differences' if detected else f'not killed: {diffs[:1]}'
            except RuntimeError as exc:
                detected = True
                status = f'runner failed ({str(exc).splitlines()[0][:80]})'
            killed += detected
        print(f'rs/{backend} {name}: {status}', flush=True)
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed ({rejected_count} by the verifier'
          f'{", --no-verify" if no_verify else ""})', flush=True)
    return killed == len(MUTANTS)


def check_structure():
    """root.pruv against the hand: the same fns and types (members in order), and per fn the same count of loops, ifs,
    matches, equality tests, reservations and pushes. `own` (a borrow-signature helper) is Pruv only."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text(encoding='utf-8'))
    root = re.sub(r'//[^\n]*', '', ROOT.read_text(encoding='utf-8'))
    # contracts are not code
    root = re.sub(r'(?m)^\s*(?:requires|ensures|invariant|decreases)\b.*(?:\n\s{8,}(?:[(&]|some_val).*)*\n', '', root)

    def fns(src):
        return [f for f in re.findall(r'^(?:pub )?fn (\w+)', src, re.M) if f != 'own']

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            members = tuple(re.sub(r'\s+', ' ', re.sub(r'^pub ', '', m.strip())) for m in body.split(',') if m.strip())
            out.append((kind, name, members))
        return out

    def body(src, name):
        start = re.search(rf'^(?:pub )?fn {name}\b', src, re.M).start()
        return src[start:src.index('\n}\n', start)]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    common = [r'\bwhile ', r'\bif ', r'\bmatch ', r'==']
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in common + [r'Vec::with_capacity\(', r'\.push\('])
        r = tuple(len(re.findall(p, body(root, name))) for p in common + [r'vec_reserve::', r'vec_push::'])
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/ifs/matches/eqs/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)', flush=True)
    return bool(diffs)


def memory(exe, cell, lane):
    """allocations and peak heap bytes of one call, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read().split()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {cell} {lane} exited {p.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return f'{out[0]} allocs, peak {out[1]} B, rss {rss} KB'


def perf(exe, backend, rounds):
    print(f'rs/{backend} perf smoke (ratio = Pruv / hand, median (min-max) of {rounds} alternating rounds)', flush=True)
    print(execute([exe, 'perf', rounds]), end='', flush=True)
    for cell in ('latest M', 'latest L', 'chunk M', 'item tiny', 'origin tiny'):
        print(f'  {cell}: hand {memory(exe, cell, "hand")} | Pruv {memory(exe, cell, "pruv")}', flush=True)


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
    ap.add_argument('--lair-copy', type=Path)
    ap.add_argument('--rounds', type=int, default=5)
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=1000)
    ap.add_argument('--hand-only', action='store_true')
    ap.add_argument('--no-verify', action='store_true', help='build the mutants with --no-verify')
    args = ap.parse_args()
    if args.rounds < 1 or args.random < 0:
        ap.error('Use positive rounds and nonnegative random count')
    if args.hand_only and args.only not in (None, 'cases'):
        ap.error('--hand-only supports cases')
    failed = False
    if args.only in (None, 'structure'):
        failed |= check_structure()
        if args.only == 'structure':
            return int(failed)
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    if args.only != 'perf':
        judged = json.loads(execute(['node', HERE / 'judge.mjs', lair_block(args.lair_copy), args.seed, args.random]))
        cases = judged['cases']
        (WORK / 'cases.txt').write_text(''.join(line + '\n' for line, _ in cases), encoding='utf-8')
        print(f'{len(cases)} cases ({judged["fixed"]} fixed) {dict(Counter(line[0] for line, _ in cases))}', flush=True)
        if args.only != 'mutants':
            rustc = shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
            diffs = check(rust_runner(rustc, WORK / 'hand'), cases)
            print(f'hand: {len(diffs)} unexplained differences', flush=True)
            if diffs:
                print(diffs[:3], flush=True)
            failed |= bool(diffs)
    if args.hand_only:
        return int(failed)
    spec = importlib.util.spec_from_file_location('common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    for _, backend in common.PAIRS:
        try:
            if args.only in (None, 'cases', 'perf'):
                exe, error = build(g, backend, WORK / backend)
                if error:
                    raise RuntimeError(error)
            if args.only in (None, 'cases'):
                diffs = check(exe, cases, pruv=True)
                print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences', flush=True)
                if diffs:
                    print(diffs[:3], flush=True)
                failed |= bool(diffs)
            if args.only in (None, 'mutants'):
                failed |= not mutants(g, backend, cases, args.no_verify)
            if args.only in (None, 'perf'):
                if sys.platform == 'darwin':
                    print(f'rs/{backend}: performance smoke skipped on macOS', flush=True)
                else:
                    perf(exe, backend, args.rounds)
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            failed = True
            print(f'rs/{backend}: {exc}', file=sys.stderr, flush=True)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
