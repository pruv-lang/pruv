"""Differential test for the Lair engine-import shadow port. No external engines."""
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
WORK = HERE / 'work'
PIN = '8df146059'
SUITE = Counter(claude=41, grok=37, qwen=41, codex=23, opencode=30, bound=6, policy=14, directory=3)
SOURCES = ['src/backend/engine-import', 'src/shared/contracts.ts', 'src/shared/engine-import.ts']
TRACKER = {'claude-' + case for case in ('plan-recovery', 'plan-result-order', 'task-lifecycle', 'todo')}
RUSTC = shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc')
CLANG = os.getenv('CLANG') or next((str(p) for p in [Path('/opt/homebrew/opt/llvm@22/bin/clang'),
                                                  Path('/usr/bin/clang-22')] if p.exists()), 'clang')


def run(*args, **kw):
    subprocess.run(args, cwd=HERE, check=True, **kw)


def generate(args, cases):
    def oracle(src):
        run('node', 'oracle.mjs', src, cases, env=dict(os.environ, TMPDIR=str(WORK)))
    if args.lair_copy:
        oracle(args.lair_copy.resolve())
        return
    with tempfile.TemporaryDirectory(dir='/tmp', prefix='shadowei_', suffix='_lair') as src:
        print(f'Extracting {PIN} into {src}', flush=True)
        with subprocess.Popen(['git', '-C', args.lair, 'archive', PIN, *SOURCES],
                              stdout=subprocess.PIPE) as archive:
            run('tar', '-x', '-C', src, stdin=archive.stdout)
            if archive.wait():
                raise RuntimeError('git archive failed')
        oracle(src)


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


def engine_root():
    # The LLVM backend cannot lower bound::Index. All other modules are unchanged.
    src = (HERE / 'root.pruv').read_text()
    root = ''.join(line for line in src.splitlines(True)
                   if line != 'mod bound;\n' and not line.startswith('pub fn bindings('))
    manifest = json.loads((HERE / 'pruv.json').read_text())
    for dep in manifest['dependencies'].values():
        dep['path'] = '../' + dep['path']
    manifest['root'] = 'engine.pruv'
    for path in HERE.glob('*.pruv'):
        if path.stem not in ('root', 'bound', 'tracker'):
            shutil.copyfile(path, WORK / path.name)
    (WORK / 'engine.pruv').write_text(root)
    (WORK / 'engine.json').write_text(json.dumps(manifest))


def build(args):
    hand_parser()
    rust = [RUSTC, '--edition=2021', '-O', '-Awarnings']
    run(*rust, '--cfg', 'hand', 'harness.rs', '-o', 'work/hand')
    run(*rust, '--crate-name', 'pruv_str', '--crate-type', 'rlib',
        '../json/str_adapter/src/lib.rs', '-o', 'work/libpruv_str.rlib')
    lib = 'pruv_str=work/libpruv_str.rlib'
    flags = ['--rust-extern', lib]
    flags.extend(['--proof-cache', 'work/proofs'] if args.verify else ['--no-verify'])
    run(args.pruvc, 'root.pruv', '--manifest', 'pruv.json', *flags, '--emit', 'rs', '-o', 'work/gen.rs')
    run(*rust, '--cfg', 'generated', '--extern', lib, 'harness.rs', '-o', 'work/rust')
    if not args.rust_only:
        engine_root()
        run(args.pruvc, 'work/engine.pruv', '--manifest', 'work/engine.json', *flags,
            '--emit', 'll', '-o', 'work/gen.ll', '--rust-bindings', 'work/llvm.rs')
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
        eligible = [p for p in cases if tag != 'llvm' or not p.name.startswith('bound-')]
        run(WORK / tag, *eligible)
        counts = Counter()
        for p in eligible:
            want = json.loads((p / 'expected').read_bytes())
            got = json.loads((p / tag).read_bytes())
            row = rows.setdefault(p.name, {'ts': digest(want)})
            row[tag] = digest(got)
            if row[tag] == row['ts']:
                counts['equal'] += 1
            elif (tag != 'hand' and p.name in TRACKER and 'lastPlan' in want['read']
                  and 'lastPlan' not in got['read']
                  and row[tag] == digest({**want, 'read': {k: v for k, v in want['read'].items()
                                                           if k != 'lastPlan'}})):
                counts['EI-1'] += 1
            else:
                failures.append((tag, p.name))
        print(tag, len(eligible), dict(counts))
    (WORK / 'hashes.json').write_text(json.dumps(rows, indent=2, sort_keys=True) + '\n')
    if failures:
        raise SystemExit(f'Unexpected differences: {failures}')


def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument('--pruvc', type=Path, default=os.getenv('PRUVC', ROOT / 'pruvc-rs/target/release/pruvc'))
    cli.add_argument('--lair', type=Path, default=os.getenv('LAIR_REPO', Path.home() / 'Projects/lair'))
    cli.add_argument('--lair-copy', type=Path, help='existing archive at ' + PIN)
    cli.add_argument('--verify', action='store_true', help='also request Z3 verification')
    cli.add_argument('--rust-only', action='store_true')
    args = cli.parse_args()
    args.pruvc = args.pruvc.resolve()
    WORK.mkdir(exist_ok=True)
    with tempfile.TemporaryDirectory(dir=WORK) as scratch:
        cases = Path(scratch) / 'cases'
        generate(args, cases)
        build(args)
        judge(cases, ['hand', 'rust'] if args.rust_only else ['hand', 'rust', 'llvm'])


if __name__ == '__main__':
    main()
