#!/usr/bin/env python3
"""Judge browser visit replay with pinned Lair source and both Pruv backends."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/visitreplay.rs'
LAIR = Path(os.environ.get('LAIR_REPO') or str(Path.home() / 'Projects/lair'))
PIN = 'dc75b4738'
HISTORY = 'src/desktop/browser/history.ts'
REDACT = 'src/desktop/browser/net-redact.ts'
# The first line of every range judge.mjs cuts: (file, line number, how the line starts).
RANGES = [
    (HISTORY, 16, 'const VERSION = '),
    (HISTORY, 84, 'function originIfKeepable('),
    (HISTORY, 94, 'const clipTitle = '),
    (HISTORY, 231, '  function dropRows('),
    (HISTORY, 241, '  function expire('),
    (HISTORY, 252, '  function enforceLimits('),
    (HISTORY, 279, '  function parse('),
    (HISTORY, 380, '  function applyRemove('),
    (REDACT, 5, 'const SECRET_QUERY = '),
    (REDACT, 23, 'export function redactUrlQuery('),
]
# (name, Pruv before, Pruv after, hand before, hand after)
MUTANTS = [
    ("expire_equal", "&& ats[i] < cutoff", "&& ats[i] <= cutoff", "&& ats[i] < cutoff", "&& ats[i] <= cutoff"),
    ("limit_and", "n - drop <= target_rows() && bytes <= target_units()",
     "n - drop <= target_rows() || bytes <= target_units()",
     "n - drop <= TARGET_ROWS && bytes <= TARGET_UNITS", "n - drop <= TARGET_ROWS || bytes <= TARGET_UNITS"),
    ("replay_threshold", "file_lines > usize(len(rows)) * 2", "file_lines >= usize(len(rows)) * 2",
     "file_lines > rows.len() * 2", "file_lines >= rows.len() * 2"),
    ("url_not_redacted", "let url: String = redact_url_query(line.url);", "let url: String = string_push_str(string_new(), line.url);",
     "let url = redact_url_query(&line.url);", "let url = line.url.clone();"),
    ("visit_title_change_ignored", "if !string_eq(url, line.url) || !string_eq(title, line.title) {",
     "if !string_eq(url, line.url) {", "if url != line.url || title != line.title {", "if url != line.url {"),
    ("title_record_change_ignored", "if !string_eq(title, line.title) { damaged = true; }\n                            let old",
     "\n                            let old", "if title != line.title {\n                                damaged",
     "if false {\n                                damaged"),
    ("clip_before_redact",
     "let mut out: String = redact_url_query(title);\n    let cut: usize = title_cut(out);\n    out = string_truncate(move out, i64(cut));",
     "let cut: usize = title_cut(title);\n    let out: String = redact_url_query(subview(title, 0, i64(cut)));",
     "let mut out = redact_url_query(title);\n    let cut = title_cut(&out);\n    out.truncate(cut);",
     "let out = redact_url_query(&title[..title_cut(title)]);"),
    ("cut_at_301", "if units > 300 { return i; }", "if units > 301 { return i; }",
     "if units > 300 {", "if units > 301 {"),
    ("range_edge_excluded", "recent = row.at >= now - ms;", "recent = row.at > now - ms;",
     "Some(ms) => rows[i].at >= now - ms,", "Some(ms) => rows[i].at > now - ms,"),
    ("agent_matches_any", "Some(w) => { return w == who; }", "Some(w) => { return true; }",
     "Some(w) => w == who,", "Some(_) => true,"),
]


def command(argv, **kwargs):
    return subprocess.run([str(x) for x in argv], text=True, encoding='utf-8',
                          capture_output=True, timeout=600, **kwargs)


def checked(argv, **kwargs):
    result = command(argv, **kwargs)
    if result.returncode:
        raise RuntimeError(result.stdout + result.stderr)
    return result.stdout


def prepare(args, work):
    pinned = args.lair_copy.resolve() if args.lair_copy else work / 'pinned'
    if not args.lair_copy:
        for source in (HISTORY, REDACT):
            path = pinned / source
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_text(checked(['git', '-C', LAIR, 'show', f'{PIN}:{source}']), encoding='utf-8')
    for source, number, start in RANGES:
        line = (pinned / source).read_text(encoding='utf-8').split('\n')[number - 1]
        if not line.startswith(start):
            raise RuntimeError(f'{source}:{number} does not start with {start!r}: not the pinned file')
    print(checked(['node', HERE / 'judge.mjs', 'prepare', work, pinned, args.seed, args.random]).strip())
    return (work / 'cases.txt').read_text(encoding='utf-8')


def harness(path, rustc, solution=None, extra=(), hand=HAND):
    path.mkdir(parents=True, exist_ok=True)
    main = path / 'main.rs'
    source = (HERE / 'harness.rs').read_text()
    main.write_text(source.replace('"@SOL@"', json.dumps(str(solution or hand), ensure_ascii=False))
                    .replace('"@HAND@"', json.dumps(str(hand), ensure_ascii=False)))
    exe = path / 'runner'
    cfg = ['--cfg', 'hand_only'] if solution is None else []
    checked([rustc, '-O', '--edition', '2021', '-C', 'target-cpu=native', *cfg, main, '-o', exe, *extra])
    return exe


def compare(exe, work, inputs, mutant=False):
    output = exe.parent / 'answers.txt'
    output.write_text(checked([exe, 'cases'], input=inputs))
    judge = command(['node', HERE / 'judge.mjs', 'check', work, output])
    if judge.returncode == 0:
        print(judge.stdout.strip())
        return not mutant
    if mutant and judge.returncode == 1 and ' differences' in judge.stdout:
        print(judge.stdout.strip())
        return True
    raise RuntimeError(judge.stdout + judge.stderr)


def configure():
    spec = importlib.util.spec_from_file_location('l3_g2', REPO / 'bench/g2/run.py')
    g = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(g)
    compiler = Path(os.environ.get('PRUVC_RS', REPO / 'pruvc-rs/target/release/pruvc')).resolve()
    if not compiler.is_file():
        raise RuntimeError('Build pruvc-rs on the test PC or set PRUVC_RS to an existing binary')
    g.COMPILERS['rs'] = [str(compiler)]
    return g


def build(g, backend, path, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    result = g.compile_pruv('rs', str(root), str(path), backend, ['--manifest', str(manifest)])
    if result['rc']:
        return None, result['errors'] or result['stderr']
    extra = []
    if result['ll']:
        extra = llvm_lto.bench_link_args(os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang',
                                         result['ll'], REPO / 'pruvc' / 'runtime.c', stem='visitreplay',
                                         rustc=g.RUSTC, native=True)
    return harness(path, g.RUSTC, result['rs'], extra), None


def mutation(source, before, after):
    if source.count(before) != 1:
        raise RuntimeError(f'Mutation site must be unique: {before}')
    return source.replace(before, after)


def mutants(work, base, inputs, rustc, backend=None, g=None):
    ok = True
    for name, pruv_old, pruv_new, hand_old, hand_new in MUTANTS:
        path = base / name
        path.mkdir(parents=True)
        if backend is None:
            hand = path / 'mutant.rs'
            hand.write_text(mutation(HAND.read_text(), hand_old, hand_new))
            exe = harness(path, rustc, hand=hand)
        else:
            root = path / 'root.pruv'
            manifest = path / 'pruv.json'
            root.write_text(mutation(ROOT.read_text(), pruv_old, pruv_new))
            shutil.copyfile(MANIFEST, manifest)
            exe, error = build(g, backend, path, root, manifest)
            if error:
                if isinstance(error, list) and all(e.get('stage') == 'verify'
                                                    and e.get('code') not in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error):
                    print(f'{name}: killed by verifier')
                    continue
                raise RuntimeError(f'{name}: {error}')
        killed = compare(exe, work, inputs, mutant=True)
        print(f'{name}: ' + ('killed by cases' if killed else 'SURVIVED'))
        ok &= killed
    return ok


def run(args, work):
    os.environ['TMPDIR'] = str(work)
    rustc = os.environ.get("RUSTC") or shutil.which('rustc') or Path.home() / '.cargo/bin/rustc'
    cases = args.only != 'perf'
    mutate = args.only in (None, 'mutants')
    perf = args.only in (None, 'perf')
    ok = True
    if cases:
        inputs = prepare(args, work)
        print('Standalone hand Rust')
        compare(harness(work / 'hand', rustc), work, inputs)
        if args.hand_only and mutate:
            ok &= mutants(work, work / 'hand-mutants', inputs, rustc)
    if args.hand_only:
        return ok
    g = configure()
    for backend in ('rust', 'llvm') if args.backend == 'both' else (args.backend,):
        path = work / backend
        try:
            exe, error = build(g, backend, path)
            if error:
                raise RuntimeError(str(error))
            print(f'rs/{backend}: verified and built')
            if cases:
                compare(exe, work, inputs)
            if mutate:
                ok &= mutants(work, path / 'mutants', inputs, rustc, backend, g)
            if perf:
                print(checked([exe, 'perf', args.rounds, args.calls]).strip())
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr)
            ok = False
    return ok


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--backend', choices=['both', 'rust', 'llvm'], default='both')
    parser.add_argument('--hand-only', action='store_true')
    parser.add_argument('--lair-copy', type=Path, help='directory containing the pinned src/ file')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=500)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--calls', type=int, default=10)
    args = parser.parse_args()
    if args.random < 0 or args.rounds < 1 or args.calls < 1 or (args.hand_only and args.only == 'perf'):
        parser.error('invalid trial counts or performance lane')
    try:
        with tempfile.TemporaryDirectory(prefix='.run-', dir=HERE) as work:
            return int(not run(args, Path(work)))
    except (OSError, RuntimeError, subprocess.TimeoutExpired) as exc:
        print(exc, file=sys.stderr)
        return 1


if __name__ == '__main__':
    sys.exit(main())
