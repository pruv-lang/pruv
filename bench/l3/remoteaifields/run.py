#!/usr/bin/env python3
"""Compare the hand Rust and verified Pruv ports against the pinned Lair remote-ai-actions decisions (LMAP-PX)."""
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
import llvm_lto  # noqa: E402

COMMIT = '15d7f777'
SOURCES = ('src/desktop/remote-ai-actions.ts',)
# Each old text occurs once in root.pruv.
MUTANTS = {
    'door_ignored': ("if !door_on { return 0; }", "if false { return 0; }"),
    'ts_null_inverted': ("ts_enabled && !ts_listening_null", "ts_enabled && ts_listening_null"),
    'cf_null_inverted': ("cf_enabled && !cf_listening_null", "cf_enabled && cf_listening_null"),
    'cf_wrong_bit': ("failed = failed + 2", "failed = failed + 1"),
    'live_counts_revoked': ("count_flags(revoked, 0)", "count_flags(revoked, 1)"),
    'invite_counts_closed': ("count_flags(open, 1)", "count_flags(open, 0)"),
    'astral_one_unit': ("units = units + 2", "units = units + 1"),
    'reject_exact_id_limit': ("> usize(device_id_max())", ">= usize(device_id_max())"),
    'reject_exact_name_limit': ("> usize(name_chars())", ">= usize(name_chars())"),
    'id_accepts_empty': ("if !is_text || total == 0", "if !is_text"),
    'nbsp_not_trimmed': ("a == 194 && u8(bytes[i + 1]) == 160", "a == 194 && u8(bytes[i + 1]) == 161"),
    'feff_not_trimmed': ("a == 239 && b == 187 && c == 191", "a == 239 && b == 187 && c == 190"),
    'missing_conflict': (" || string_eq(phase, \"conflict\")", ""),
    'gone_ignores_revoked': ("if !found || revoked", "if !found"),
    'settle_ignores_before': ("if before || !reflected_after", "if !reflected_after"),
}
CELLS = ('name_code-M', 'needs_human-tiny', 'listen_state-tiny')


def tool(name):
    return shutil.which(name) or Path.home() / '.cargo/bin' / name


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run(list(map(str, cmd)), cwd=cwd, env=env, input=payload,
                            capture_output=True, text=True, timeout=900)
    if check and result.returncode:
        raise RuntimeError(f'{cmd[0]} exited {result.returncode}\n{result.stdout}{result.stderr}')
    return result


OUTIMPL = 'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }'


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
        clang = env.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link, error = llvm_lto.host_objects(tool('rustc'), clang, artifact, REPO / 'pruvc/runtime.c', out, 'gen')
        if error:
            raise RuntimeError(error)
    main = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main.write_text(harness.replace('@SOL@', str(binding)).replace('@HAND@', str(HERE / 'hand/remoteaifields.rs'))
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
    backends = tuple(dict.fromkeys(args.backend or ('rust', 'llvm')))
    with tempfile.TemporaryDirectory(prefix='.remoteaifields-', dir=HERE) as temp:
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
                if mutant is None and all(m.get('code') == 'verify_unknown' for m in messages):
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
