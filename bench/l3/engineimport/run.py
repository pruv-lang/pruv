"""Differential test for the engine-import parser package (pkgs/engineimport). No external engines."""
import argparse
from collections import Counter
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile

HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
PKG = ROOT / 'pkgs/engineimport'
WORK = HERE / 'work'
SUITE = Counter(claude=44, grok=37, qwen=41, codex=23, opencode=31, bound=6, policy=14, directory=3)
TRACKER = {'claude-' + case for case in ('plan-recovery', 'plan-result-order', 'task-lifecycle', 'todo')}
RUSTC = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
CLANG = os.getenv('CLANG') or next((str(p) for p in [Path('/opt/homebrew/opt/llvm@22/bin/clang'),
                                                  Path('/usr/bin/clang-22')] if p.exists()), 'clang')


def run(*args, **kw):
    subprocess.run(args, cwd=HERE, check=True, **kw)


def hand_parser():
    # Expose five private accessors to the benchmark without editing the shared library.
    source = (HERE.parent / 'json/hand/hand_json.rs').read_text().replace('struct Document', 'pub struct Document')
    for name in ('record', 'value', 'span', 'field', 'units'):
        source = source.replace('fn ' + name + '(', 'pub fn ' + name + '(')
    (WORK / 'json.rs').write_text(source + """
pub type JsonDocument<'a> = Document<'a>;
pub fn parse_json(source:&[u8])->Option<JsonDocument<'_>> {
    Some(Document { source, tape: parse(source).ok()? })
}
""")


def build(args):
    hand_parser()
    rust = [RUSTC, '--edition=2021', '-O', '-Awarnings']
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    run(*rust, '--crate-name', 'pruv_str', '--crate-type', 'rlib',
        PKG.parent / 'json/adapter/src/lib.rs', '-o', 'work/libpruv_str.rlib')
    lib = 'pruv_str=work/libpruv_str.rlib'
    flags = ['--rust-extern', lib, '--proof-cache', 'work/proofs', '--module-cache', 'work/modules']
    if not args.rust_only:
        flags.extend(['--also-llvm', 'work/gen.ll', 'work/llvm.rs'])
    run(args.pruvc, PKG / 'root.pruv', '--manifest', PKG / 'pruv.json', *flags, '--emit', 'rs', '-o', 'work/gen.rs')
    run(*rust, '--cfg', 'generated', '--extern', lib, 'harness.rs', '-o', 'work/rust')
    if not args.rust_only:
        run(CLANG, '-O2', '-c', 'work/gen.ll', '-o', 'work/gen.o')
        run(CLANG, '-O2', '-std=c11', '-DPRUV_RUST_ALLOCATOR', '-c',
            ROOT / 'pruvc/runtime.c', '-o', 'work/rt.o')
        run(*rust, '--cfg', 'native', '--extern', lib, 'harness.rs',
            '-C', 'link-arg=work/gen.o', '-C', 'link-arg=work/rt.o', '-o', 'work/llvm')


def digest(obj):
    data = json.dumps(obj, sort_keys=True, separators=(',', ':'), ensure_ascii=True).encode()
    return hashlib.sha256(data).hexdigest()


def judge(cases, tags):
    rows = {}
    failures = []
    cases = sorted(cases.iterdir())
    actual = Counter(p.name.split('-', 1)[0] for p in cases)
    if actual != SUITE or not TRACKER.issubset({p.name for p in cases}):
        raise RuntimeError(f'Unexpected fixture inventory: {actual}')
    for tag in tags:
        run(WORK / tag, *cases)
        counts = Counter()
        for p in cases:
            want = json.loads((p / 'expected').read_bytes())
            got = json.loads((p / tag).read_bytes())
            row = rows.setdefault(p.name, {'expected': digest(want)})
            row[tag] = digest(got)
            if row[tag] == row['expected']:
                counts['equal'] += 1
            else:
                failures.append((tag, p.name))
            # window_read and window_edge have no oracle: every build must match the first one.
            window = p / f'{tag}.window'
            if window.exists():
                got = digest(json.loads(window.read_bytes()))
                row[f'{tag}.window'] = got
                if got == row.setdefault('window', got):
                    counts['window'] += 1
                else:
                    failures.append((tag + '.window', p.name))
        if counts['window'] != SUITE['claude'] + SUITE['grok'] + SUITE['qwen']:
            failures.append((tag + '.window', f"{counts['window']} cases"))
        print(tag, len(cases), dict(counts))
    (WORK / 'hashes.json').write_text(json.dumps(rows, indent=2, sort_keys=True) + '\n')
    if failures:
        raise SystemExit(f'Unexpected differences: {failures}')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT / 'pruvc-rs/target/release/pruvc'))
    cli.add_argument('cases', type=Path, help='recorded case folders, each with its inputs and an `expected` file')
    cli.add_argument('--verify', action='store_true', help='retained for compatibility, verification is always enabled')
    cli.add_argument('--rust-only', action='store_true')
    args = cli.parse_args()
    args.pruvc = args.pruvc.resolve()
    source = args.cases.resolve()
    WORK.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as scratch:
        cases = Path(scratch) / 'cases'
        shutil.copytree(source, cases)
        build(args)
        judge(cases, ['hand', 'rust'] if args.rust_only else ['hand', 'rust', 'llvm'])


if __name__ == '__main__':
    main()
