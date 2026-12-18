#!/usr/bin/env python3
"""Compare the hand Rust and verified Pruv ports against the pinned Lair browser-import row decisions (LMAP-QB)."""
import argparse
import json
import os
from pathlib import Path
import platform
import shutil
import statistics
import subprocess
import sys
import tempfile
import time

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))

COMMIT = '15d7f777'
SOURCES = tuple(f'src/desktop/browser/import/{name}-read.ts' for name in ('chromium', 'firefox'))
# Every `old` text occurs exactly once in root.pruv.
MUTANTS = {
    'drop_bigint': ("if kind == 0 || kind == 1 { return v; }", "if kind == 0 { return v; }"),
    'drop_strict': ("raw >= 0 && raw <= 2", "raw >= 0 && raw <= 1"),
    'drop_raw_override': ("has_raw && same_site == 1 && raw == 0", "has_raw && same_site == 1 && raw == -1"),
    'keep_chromium_dots': ("while i < n && u8(bytes[i]) == 46", "while i < n && u8(bytes[i]) == 47"),
    'wrong_chromium_domain': ("usize(len(bytes)) > 0 && u8(bytes[0]) == 46", "usize(len(bytes)) > 0 && u8(bytes[0]) == 47"),
    'no_source_scheme': ("secure || source_scheme == 2", "secure || source_scheme == 3"),
    'no_path_slash': ("if usize(len(path_bytes)) == 0 || u8(path_bytes[0]) != 47 { url = string_push_str(move url, \"/\"); }", ""),
    'wrong_epoch': ("return 11644473600;", "return 11644473601;"),
    'no_session': ("if expires_us == 0 { return 0; }", ""),
    'no_floor': ("return -1 - (-(value + 1)) / unit;", "return value / unit;"),
    'no_plus': ("u8(bytes[i]) == 45 || u8(bytes[i]) == 43", "u8(bytes[i]) == 45"),
    'wrong_version_cutoff': ("if version >= 16", "if version >= 17"),
    'expiry_strict': ("<= floor_div(now_ms, 1000)", "< floor_div(now_ms, 1000)"),
    'no_query_prefix': ("if i < n && u8(bytes[i]) == 63 { i = i + 1; }", ""),
    'no_percent': ("else if b == 37 && end - i >= 2", "else if b == 36 && end - i >= 2"),
    'ignore_user_context': ("if (mask & 1) != 0 { return 2; }", ""),
    'ignore_partition_flag': ("|| partitioned_flag == 1", "|| partitioned_flag == 2"),
    'wrong_firefox_scheme': ("(scheme_map & 1) == 0", "(scheme_map & 1) != 0"),
    'wrong_firefox_path': ("return !is_text || usize(len(path)) == 0;", "return !is_text;"),
}
CELLS = ('chromium_cookie_url-M', 'firefox_row_code-M', 'same_site_code-tiny')


def tool(name):
    return shutil.which(name) or Path.home() / '.cargo/bin' / name


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run(list(map(str, cmd)), cwd=cwd, env=env, input=payload,
                            capture_output=True, text=True, encoding='utf-8', timeout=900)
    if check and result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'


def build(compiler, backend, source, out, env, verify=True):
    out.mkdir()
    root = out / 'root.pruv'
    root.write_text(source, encoding='utf-8')
    manifest = out / 'pruv.json'
    shutil.copyfile(HERE / 'pruv.json', manifest)
    binding = out / 'solution.rs'
    llvm = backend == 'llvm'
    artifact = out / 'gen.ll' if llvm else binding
    command = [compiler, root, '--manifest', manifest, '--backend', backend,
               '--proof-cache', out.parent / 'proof', '--module-cache', out.parent / 'modules',
               '-o', artifact]
    if not verify:
        command.append('--no-verify')
    if llvm:
        command += ['--rust-bindings', binding]
    built = run(command, env, check=False)
    if built.returncode:
        diagnostic = built.stdout + built.stderr
        messages = []
        for line in diagnostic.splitlines():
            try:
                messages.append(json.loads(line))
            except json.JSONDecodeError:
                continue
        if messages and all(isinstance(m, dict) and m.get('stage') == 'verify' for m in messages):
            return None, diagnostic, messages
        raise RuntimeError(diagnostic)
    link = []
    if llvm:
        import llvm_lto

        clang = env.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link, error = llvm_lto.host_objects(tool('rustc'), clang, artifact, REPO / 'pruvc/runtime.c', out, 'gen')
        if error:
            raise RuntimeError(error)
    main = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main.write_text(harness.replace('@SOL@', str(binding)).replace('@HAND@', str(HERE / 'hand/importrows.rs'))
                    .replace('@OUTIMPL@', OUTIMPL if llvm else ''),
                    encoding='utf-8')
    exe = out / 'runner'
    run([tool('rustc'), '--edition=2021', '-O', '--cfg', 'pruv', main, '-o', exe, *link], env)
    return exe, '', []


def compare(exe, cases, env):
    payload = ''.join(case['input'] + '\n' for case in cases)
    lines = run([exe], env, payload).stdout.splitlines()
    if len(lines) != len(cases):
        raise RuntimeError(f'expected {len(cases)} lines, received {len(lines)}')
    differences = []
    for index, (line, case) in enumerate(zip(lines, cases)):
        hand, pruv = line.split('|')
        for lane, actual in (('hand', hand), ('pruv', pruv)):
            if actual != case['expected']:
                differences.append((index, lane, case, actual))
    return differences


def timed(cmd, env):
    """Run one bench cell; return (ns per call, max RSS in KiB) from the child's own rusage."""
    start = subprocess.Popen(list(map(str, cmd)), cwd=HERE, env=env, stdout=subprocess.PIPE, text=True)
    out = start.stdout.read()
    _, status, usage = os.wait4(start.pid, 0)
    start.returncode = os.waitstatus_to_exitcode(status)
    if start.returncode:
        raise RuntimeError(f'bench exited {start.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    ns, _, peak = out.partition(' ')
    return float(ns), int(peak) or rss


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {'hand': [], 'pruv': []}
        rss = {'hand': [], 'pruv': []}
        for i in range(rounds):
            for lane in ('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand'):
                ns, kib = timed([exe, 'bench', lane, cell], env)
                samples[lane].append(ns)
                rss[lane].append(kib)
        hand, pruv = samples['hand'], samples['pruv']
        ratio = statistics.median(p / h for h, p in zip(hand, pruv))
        best = min(pruv) / min(hand)
        memory = statistics.median(rss['pruv']) / statistics.median(rss['hand'])
        print(f'rs/{backend} {cell}: hand {statistics.median(hand):.1f} ns, Pruv {statistics.median(pruv):.1f} ns, '
              f'time ratio {ratio:.3f} (best-of {best:.3f}); max RSS hand {statistics.median(rss["hand"]):.0f} KiB, '
              f'Pruv {statistics.median(rss["pruv"]):.0f} KiB, ratio {memory:.3f} (smoke, {platform.system()})',
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='directory containing the pinned sources')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=600)
    parser.add_argument('--backend', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--bench', type=int, default=0, metavar='ROUNDS')
    parser.add_argument('--no-mutants', action='store_true')
    parser.add_argument('--only', action='append', metavar='MUTANT', help='run only these mutants')
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error('--random and --bench must be non-negative')
    if args.only and (unknown := set(args.only) - MUTANTS.keys()):
        parser.error(f'unknown mutant(s): {", ".join(sorted(unknown))}')
    backends = tuple(dict.fromkeys(args.backend or ('rust', 'llvm')))
    with tempfile.TemporaryDirectory(prefix='.importrows-', dir=HERE) as temp:
        work = Path(temp)
        env = dict(os.environ, TMPDIR=str(work))
        copy = args.lair_copy.resolve() if args.lair_copy else work / 'lair'
        if args.lair_copy is None:
            for source_path in SOURCES:
                path = copy / source_path
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_text(run(['git', '-C', env.get('LAIR_REPO', str(Path.home() / 'Projects/lair')),
                                     'show', f'{COMMIT}:{source_path}'], env).stdout, encoding='utf-8')
        judged = run(['node', '--disable-warning=ExperimentalWarning', HERE / 'judge.mjs', copy, args.seed, args.random], env)
        cases = json.loads(judged.stdout)
        print(f'judge: {len(cases)} cases; {judged.stderr.strip().splitlines()[-1]}', flush=True)
        compiler = env.get('PRUVC_RS')
        if compiler:
            compiler = Path(compiler).expanduser().resolve()
        else:
            target = work / 'target'
            run([tool('cargo'), 'build', '--release', '--offline', '--manifest-path',
                 REPO / 'pruvc-rs/Cargo.toml', '--target-dir', target, '--bin', 'pruvc'], env)
            compiler = target / 'release/pruvc'
        failed = False
        source = (HERE / 'root.pruv').read_text(encoding='utf-8')
        for backend in backends:
            exe, error, _ = build(compiler, backend, source, work / backend, env)
            if exe is None:
                print(error)
                failed = True
                continue
            differences = compare(exe, cases, env)
            killed = 0
            mutants = {} if args.no_mutants else {k: v for k, v in MUTANTS.items()
                                                  if not args.only or k in args.only}
            for name, (old, new) in mutants.items():
                if source.count(old) != 1:
                    raise RuntimeError(f'expected a unique mutation site: {name} ({source.count(old)})')
                mutated = source.replace(old, new)
                mutant, _, messages = build(compiler, backend, mutated, work / f'{backend}-{name}', env)
                how = 'proof'
                if mutant is None and all(m.get('code') in ('verify_unknown', 'verify_resource_limit', 'verify_timeout') for m in messages):
                    mutant, _, _ = build(compiler, backend, mutated, work / f'{backend}-{name}-nv', env, verify=False)
                    how = 'oracle'
                    killed_here = bool(any(diff[1] == 'pruv' for diff in compare(mutant, cases, env)))
                elif mutant is None:
                    killed_here = True
                else:
                    how = 'oracle'
                    killed_here = bool(any(diff[1] == 'pruv' for diff in compare(mutant, cases, env)))
                killed += killed_here
                print(f'rs/{backend} {name}: {how if killed_here else "survived"}', flush=True)
            print(f'rs/{backend}: {len(cases)} cases per lane, {len(differences)} unexplained diffs, '
                  f'{killed}/{len(mutants)} mutants killed', flush=True)
            for diff in differences[:10]:
                print(diff)
            failed |= bool(differences) or killed != len(mutants)
            if args.bench and not differences:
                bench(exe, backend, args.bench, env)
        return int(failed)


if __name__ == '__main__':
    raise SystemExit(main())
