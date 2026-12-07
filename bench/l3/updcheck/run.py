#!/usr/bin/env python3
"""Run the pinned Lair judge, the two Pruv backends, and allocation/time smoke."""
import argparse
from collections import Counter
import json
import os
from pathlib import Path
import re
import shutil
import statistics
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

MUTANTS = {
    'keep_old_50': ('  return 49;', '  return 50;'),
    'empty_id_replaces': ('      if len(view(id)) == 0 { return false; }\n', ''),
    'dup_ignores_build': ('&& string_eq(vec_get::<Failed>(failed, k).build, vec_get::<Failed>(new_failed, 0).build)', '&& true'),
    'failed_none_skips': ('        None => { return Some(i); },', '        None => {},'),
    'describe_settled_open': ('JState::Settled => { return Describe { last: last, unfinished: false }; },', 'JState::Settled => { return Describe { last: last, unfinished: true }; },'),
    'check_failed_inverted': ('if failed { return CheckMsg::Skipped; }', 'if !failed { return CheckMsg::Skipped; }'),
    'settle_rolled_back_prune': ('prune: Prune::FromOnly }', 'prune: Prune::ToAndFrom }'),
    'cut_199': ('if used == 200 { break; }', 'if used == 199 { break; }'),
    'cut_split_dropped': ('if used + 1 == 200 { split = true; break; }', 'if used + 1 == 200 { break; }'),
    'supp_gt': ('>= 0;', '> 0;'),
    'supp_healthy_failed': ('Phase::Healthy => { return Supplement::Add; },', 'Phase::Healthy => { return Supplement::AddFailed; },'),
    'supp_aborted_unsettled': ('Phase::Aborted => { settled = true; },', 'Phase::Aborted => {},'),
    'sub_apply_check': ('if string_eq(x, "apply") { return Sub::Apply; }', 'if string_eq(x, "apply") { return Sub::Check; }'),
    'feed_blank_one': ('if len(tr) == 0 { return FlagOut::Bad; }', 'if len(tr) == 1 { return FlagOut::Bad; }'),
    'data_dir_relative': ('if len(tr) == 0 || !is_absolute(view(t)) { return FlagOut::Bad; }', 'if len(tr) == 0 { return FlagOut::Bad; }'),
    'stuck_backup_inverted': ('if has_backup { backup = Backup::Recorded; }', 'if !has_backup { backup = Backup::Recorded; }'),
    'stuck_left_inverted': ('if left { service = Service::Left; }', 'if !left { service = Service::Left; }'),
    'shq_no_escape': ('"\'' + chr(92) * 2 + '\'\'"', '"\'\'\'\'"'),
    'source_any': ('if has_value && entries_array && failed_array { return HistSource::Read; }', 'if has_value && entries_array { return HistSource::Read; }'),
}

def command(args, **kw):
    return subprocess.run(args, text=True, capture_output=True, timeout=120, **kw)

def checked(args, **kw):
    proc = command(args, **kw)
    if proc.returncode:
        raise RuntimeError(f'{args[0]} failed ({proc.returncode})\n{proc.stdout[-3000:]}\n{proc.stderr[-3000:]}')
    return proc.stdout

def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root = HERE / 'root.pruv'
    manifest = HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        local_manifest = out / 'pruv.json'
        local_manifest.write_text(manifest.read_text())
        manifest = local_manifest
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    args = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(args + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(args + ['--emit', 'rs', '-o', str(generated)])
        rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated))
                    .replace('@HAND@', str(HERE / 'hand/updcheck.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe

def judge(mode, args):
    return json.loads(checked(['node', str(HERE / 'judge.mjs'), mode, args.lair_copy or '',
                               str(args.seed), str(args.random)]))

def output(exe, lane, cases, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(c['packet']+'\n' for c in cases))
    rows = [line.split('\t') for line in text.splitlines()]
    if len(rows) != len(cases):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(cases)} cases')
    return rows

def diffs(exe, lane, cases):
    return [(i, c['name'], c['answer'], a[0]) for i, (c, a) in enumerate(zip(cases, output(exe, lane, cases)))
            if c['answer'] != a[0]]

def structure():
    def shapes(file):
        source = (HERE / file).read_text()
        fns = []
        for visibility, name, params, result in re.findall(
                r'^(pub )?fn (\w+)\(([^)]*)\)\s*->\s*([\w<>]+)', source, re.M):
            names = re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)
            if visibility:
                fns.append((visibility, name, names, result))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', source, re.M):
            fields = re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'\w+', re.sub(r'\([^)]*\)', '', body))
            types.append((kind, name, fields))
        return fns, types

    hand, pruv = shapes('hand/updcheck.rs'), shapes('root.pruv')
    print(f'structure: {len(pruv[0])} pub entries, {len(pruv[1])} types (private helpers differ by design); '
          f'entry shape/order diff = {int(hand != pruv)}', flush=True)
    if hand != pruv:
        print(hand, pruv)
    return hand != pruv


def label(case):
    return f"{case['name']}_{len(case['packet'])}"

def smoke(binaries, cases, rounds):
    measurements = []
    for backend, exe in binaries.items():
        for case in cases:
            samples = {'hand': [], 'pruv': []}
            n = 5 if len(case['packet']) > 3000 else 500
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [case], n)[0]
                    if ans != case['answer']:
                        raise RuntimeError(f'smoke diff {backend}/{label(case)}/{lane}')
                    samples[lane].append(list(map(int, nums)))
            for metric, hand, pruv in zip(('ns', 'allocs', 'peak_bytes'),
                                          map(statistics.median, zip(*samples['hand'])),
                                          map(statistics.median, zip(*samples['pruv']))):
                ratio = pruv / hand if hand else (float('inf') if pruv else 1)
                measurements.append(dict(backend=backend, cell=label(case), metric=metric,
                                         hand=hand, pruv=pruv, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{label(case)} {metric}: {pruv}/{hand} = {ratio:.4f}x')
    (WORK / 'smoke.json').write_text(json.dumps(measurements, indent=2)+'\n')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
    parser.add_argument('--lair-copy')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=400)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--mutant', action='append', help='run only the named mutant(s)')
    args = parser.parse_args()
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judge('cases', args) if args.only != 'perf' else []
    if args.only in (None, 'cases'):
        print(f'cases: {len(cases)} {dict(Counter(c["name"] for c in cases))} '
              f'KD {dict(Counter(c["kd"] for c in cases if c["kd"]))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                delta = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(delta)} unexplained diffs', delta[:6], flush=True)
                failed |= bool(delta)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        source = (HERE / 'root.pruv').read_text()
        for name, (before, after) in MUTANTS.items():
            if args.mutant and name not in args.mutant:
                continue
            assert source.count(before) == 1, name
            try:
                exe = build('rust', name, source.replace(before, after))
            except RuntimeError as err:
                proved = '"stage": "verify"' in str(err)
                print(f'{name}: ' + ('rejected by the proof checker' if proved else f'build failed ({err})'), flush=True)
                failed |= not proved
                continue
            hits = len(diffs(exe, 'pruv', cases))
            print(f'{name}: {hits} counterexamples', flush=True)
            failed |= hits == 0
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, judge('perf', args), args.rounds)
    return failed

if __name__ == '__main__':
    sys.exit(main())
