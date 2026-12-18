#!/usr/bin/env python3
"""Compare the hand Rust and verified Pruv ports against the pinned Lair remote-ai-actions decisions (LMAP-PX, LMAP-ABN)."""
# Judged Lair source (lines and hashes: RANGES below). src/desktop/remote-ai-actions.ts: NAME_CHARS, OS_CHARS,
# VERSION_CHARS, DETAIL_CHARS, CHECK_ROWS, listenFields, revocable, deviceIdOf, nameOf, tailscaleServeFields,
# liveDevice, settle (its host is a RemoteAiHost; the remoteAiAction dispatch stays host-side).
# src/remote/shared.ts: InviteState, TailscaleServePhase (the enum orders of InviteState and ServePhase).
import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import re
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

LAIR_COMMIT = 'dc75b4738'
ACTIONS = 'src/desktop/remote-ai-actions.ts'
SHARED = 'src/remote/shared.ts'
# (path, first line, last line, sha256 of those lines joined by '\n'), asserted on the copy before the judge runs.
RANGES = [
    (ACTIONS, 18, 26, '37a64b1e4f1634e0a608371fc9ffa7d01e7769de2c3856601c4fd210da5836d0'),
    (ACTIONS, 51, 55, '648629f6c8d2587cc08a6c3ef0bdfec67a6259883dbba385f42bc69162151bc5'),
    (ACTIONS, 58, 60, '9b998d56501747baded7de004cecc993571fa3d0ffa9b5f94e4d6c6bd0855b35'),
    (ACTIONS, 80, 90, '32d50d68f6dec293c7d6abf83d87b604e4c1efc9d6355ecb140cbb7069a5c332'),
    (ACTIONS, 99, 102, '943aa6c2e23efd581ee8848dbbe2cf14cf864e0c0197450d8135b70b25141d3b'),
    (ACTIONS, 105, 109, '3638808e0b87e8ab943a6e245cd22acc539bac8aaa9baa191a7399ac0fae2049'),
    (ACTIONS, 116, 127, '00575ae381088be23f3274b3c2f3ede9c4e46c591a4c83edfb053a453ac7d292'),
    (SHARED, 328, 328, 'b81feac14bd03cfd6b223c02cdd38ab0c0e1f6ac005efb694ed461669b27e559'),
    (SHARED, 979, 979, '4bf455ae3a2a5502cb41b5e24e7ca6b3d5d422564318a7b276a3d056af3bca5c'),
]
SOURCES = (ACTIONS, SHARED)
HAND = HERE / 'hand/remoteaifields.rs'
# Each old text occurs once in root.pruv.
MUTANTS = {
    'door_ignored': ("if !door_on { return None; }", "if false { return None; }"),
    'ts_listening_inverted': ("tailscale.enabled && tailscale.listening", "tailscale.enabled && !tailscale.listening"),
    'cf_null_inverted': ("cloudflare.enabled && cloudflare.listening", "cloudflare.enabled && !cloudflare.listening"),
    'cf_wrong_field': ("Listen::Failed(ts, cf)", "Listen::Failed(cf, ts)"),
    'live_counts_revoked': ("if !device.revoked {", "if device.revoked {"),
    'invite_counts_used': ("invite.state == InviteState::Open", "invite.state == InviteState::Used"),
    'astral_one_unit': ("units = units + 2", "units = units + 1"),
    'reject_exact_id_limit': ("> device_id_max()", ">= device_id_max()"),
    'reject_exact_name_limit': ("> name_chars()", ">= name_chars()"),
    'id_accepts_empty': ("if !is_text || total == 0", "if !is_text"),
    'nbsp_not_trimmed': ("a == 194 && u8(bytes[i + 1]) == 160", "a == 194 && u8(bytes[i + 1]) == 161"),
    'feff_not_trimmed': ("a == 239 && b == 187 && c == 191", "a == 239 && b == 187 && c == 190"),
    'missing_conflict': ("        ServePhase::Conflict => { return true; }\n", ""),
    'gone_ignores_revoked': ("if found.revoked {", "if false {"),
    'settle_ignores_before': ("if before || !reflected_after { return", "if !reflected_after { return"),
    'name_untrimmed': ("subview(value, i64(bounds.0), i64(bounds.1))", "value"),
}
CELLS = ('name_of-M', 'needs_human-tiny', 'listen_state-tiny', 'revocable-L')


def check_ranges(copy):
    for path, first, last, digest in RANGES:
        lines = (copy / path).read_text(encoding='utf-8').split('\n')
        got = hashlib.sha256('\n'.join(lines[first - 1:last]).encode()).hexdigest()
        if got != digest:
            raise RuntimeError(f'{path} {first}-{last} differs from {LAIR_COMMIT}')
    count = sum(last - first + 1 for _, first, last, _ in RANGES)
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, sha256)', flush=True)


def check_structure():
    """root.pruv against the hand: the same types (member names) and fns in file order, and per fn the same count of
    loops, ifs, matches, match arms, equality tests and returns of an error."""
    def code(path):
        text = re.sub(r'//[^\n]*', '', path.read_text(encoding='utf-8'))
        return re.sub(r'(?m)^\s*(requires|ensures|invariant|decreases)\b[^\n]*\n', '', text)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',')
                                          if m.strip())))
        return out

    def fns(src):
        starts = list(re.finditer(r'^(?:pub )?fn (\w+)', src, re.M))
        ends = [m.start() for m in starts[1:]] + [len(src)]
        return [(m.group(1), src[m.start():end]) for m, end in zip(starts, ends)]

    forms = (r'\b(?:while|for)\s', r'\bif\s', r'\bmatch\s', r'=>', r'[=!]=', r'\bErr\(')
    hand, root = code(HAND), code(HERE / 'root.pruv')
    diffs = 0
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ:\n  hand {ht}\n  root {rt}')
    hf, rf = fns(hand), fns(root)
    if [n for n, _ in hf] != [n for n, _ in rf]:
        diffs += 1
        print(f'fns differ:\n  hand {[n for n, _ in hf]}\n  root {[n for n, _ in rf]}')
    for (name, h), (_, g) in zip(hf, rf):
        a, b = [[len(re.findall(f, body)) for f in forms] for body in (h, g)]
        if a != b:
            diffs += 1
            print(f'  {name}: hand loop/if/match/arm/eq/err {a}, root {b}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)', flush=True)
    return bool(diffs)


def tool(name):
    return shutil.which(name) or Path.home() / '.cargo/bin' / name


def run(cmd, env, payload=None, check=True, cwd=HERE):
    result = subprocess.run(list(map(str, cmd)), cwd=cwd, env=env, input=payload,
                            capture_output=True, text=True, timeout=900)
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
        clang = env.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        link = llvm_lto.bench_link_args(clang, artifact, REPO / 'pruvc/runtime.c', 'gen', rustc=tool('rustc'))
    main = out / 'main.rs'
    harness = (HERE / 'harness.rs').read_text(encoding='utf-8')
    main.write_text(harness.replace('@SOL@', str(binding)).replace('@HAND@', str(HAND))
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
    """Run one bench cell; return (ns per call, max RSS KiB, allocations per call, peak heap bytes)."""
    start = subprocess.Popen(list(map(str, cmd)), cwd=HERE, env=env, stdout=subprocess.PIPE, text=True)
    out = start.stdout.read()
    _, status, usage = os.wait4(start.pid, 0)
    start.returncode = os.waitstatus_to_exitcode(status)
    if start.returncode:
        raise RuntimeError(f'bench exited {start.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    ns, peak, allocs, heap = out.split()
    return float(ns), int(peak) or rss, float(allocs), int(heap)


def bench(exe, backend, rounds, env):
    for cell in CELLS:
        samples = {'hand': [], 'pruv': []}
        for i in range(rounds):
            for lane in ('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand'):
                samples[lane].append(timed([exe, 'bench', lane, cell], env))
        hand, pruv = samples['hand'], samples['pruv']
        ratio = statistics.median(p[0] / h[0] for h, p in zip(hand, pruv))
        best = min(p[0] for p in pruv) / min(h[0] for h in hand)
        hm, pm = [[statistics.median(s[k] for s in side) for k in range(4)] for side in (hand, pruv)]
        print(f'rs/{backend} {cell}: hand {hm[0]:.1f} ns, Pruv {pm[0]:.1f} ns, time ratio {ratio:.3f} (best-of {best:.3f}); '
              f'allocs/call hand {hm[2]:.2f} Pruv {pm[2]:.2f}; peak heap B hand {hm[3]:.0f} Pruv {pm[3]:.0f}; '
              f'max RSS KiB hand {hm[1]:.0f} Pruv {pm[1]:.0f}, ratio {pm[1] / hm[1]:.3f} (smoke, {platform.system()})',
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--lair-copy', type=Path, help='directory containing the pinned sources')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=600)
    parser.add_argument('--backend', action='append', choices=('rust', 'llvm'))
    parser.add_argument('--bench', type=int, default=0, metavar='ROUNDS')
    parser.add_argument('--no-mutants', action='store_true')
    parser.add_argument('--only', action='append', metavar='NAME', help='`structure`, or run only these mutants')
    args = parser.parse_args()
    if min(args.random, args.bench) < 0:
        parser.error('--random and --bench must be non-negative')
    structure_failed = check_structure()
    if args.only == ['structure']:
        return int(structure_failed)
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
                                     'show', f'{LAIR_COMMIT}:{source_path}'], env).stdout, encoding='utf-8')
        check_ranges(copy)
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
        failed = structure_failed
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
