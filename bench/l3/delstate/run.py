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
    'worker_slash': ('rel[k] == 47', 'rel[k] == 46'),
    'worker_empty': ('if k > lo && is_char_boundary(rel, lo)', 'if is_char_boundary(rel, lo)'),
    'live_preparing': ('return status == AStatus::Preparing || status == AStatus::Running;', 'return status == AStatus::Running;'),
    'applicable_status': ('if a.status != AStatus::Completed || a.blocked', 'if a.status == AStatus::Preparing || a.blocked'),
    'applicable_reap': ('|| a.reap_failed || a.files_error { return false; }', '|| a.files_error { return false; }'),
    'problem_outcome': ('if o == Outcome::Applied { return Some(Refusal::AlreadyApplied); }', 'if o == Outcome::Discarded { return Some(Refusal::AlreadyApplied); }'),
    'problem_item_running': ('let mut live: bool = item_running;', 'let mut live: bool = false;'),
    'problem_order': ('if a.reap_failed { return Some(Refusal::ReapFailed); }\n  if a.blocked { return Some(Refusal::Blocked); }',
                      'if a.blocked { return Some(Refusal::Blocked); }\n  if a.reap_failed { return Some(Refusal::ReapFailed); }'),
    'problem_ops': ('if ops >= 40 {', 'if ops > 40 {'),
    'problem_files_error': ('if a.files_error { return Some(Refusal::NoFileList); }', 'if a.files_error { return None; }'),
    'problem_empty': ('if n == 0 { return Some(Refusal::NoChangedFiles); }', 'if n == 1 { return Some(Refusal::NoChangedFiles); }'),
    'wpick_scheduled': ('let mut open: bool = write_mode && has_write && !scheduled;', 'let mut open: bool = write_mode && has_write;'),
    'wapply_place': ('if a.has_place && applicable(a) { n = n + 1; }', 'if applicable(a) { n = n + 1; }'),
    'wapply_running': ('has_write && !item_running && !scheduled;', 'has_write && !scheduled;'),
    'aggr_completed': ('if completed { return DStatus::Completed; }', 'if completed && failed { return DStatus::Completed; }'),
    'aggr_order': ('} else if failed { status = DStatus::Failed; }', '} else if timeout { status = DStatus::Failed; }'),
    'aggr_map': ('if status == DStatus::Interrupted && map_interrupted {', 'if status == DStatus::Interrupted && !map_interrupted {'),
    'aggr_preparing': ('if s == AStatus::Preparing || s == AStatus::Running { return DStatus::Running; }', 'if s == AStatus::Running { return DStatus::Running; }'),
    'clip_pair': ('if c >= 240 { width = 4; w = 2; }', 'if c >= 240 { width = 4; w = 1; }'),
    'clip_limit': ('if w > limit - used {', 'if w >= limit - used {'),
    'settle_clear': ('clear_pid: !got.unconfirmed && !reap_failed', 'clear_pid: !got.unconfirmed'),
    'settle_empty': ('let mut empty: bool = has_place && !got.blocked;', 'let mut empty: bool = has_place;'),
    'settle_ignored': ('remove_place: empty && !got.ignored_new', 'remove_place: empty'),
    'settle_units': ('clip_text(e, 4000)', 'clip_text(e, 4001)'),
    'pick_recovered': ('if policy_on && !recovered && candidates == 1 { auto = only; }', 'if policy_on && candidates == 1 { auto = only; }'),
    'pick_mode': ('None => { if policy_on && candidates > 1 { mode = ApplyMode::Pick; } },', 'None => { if policy_on && candidates > 0 { mode = ApplyMode::Pick; } },'),
    'pick_first_error': ('if a.has_error {', 'if a.has_error && i > 0 {'),
    'cut_limit': ('if n > 40 { return Cut { kept: 40, rest: n - 40 }; }', 'if n > 41 { return Cut { kept: 40, rest: n - 40 }; }'),
    'sweep_dropped': ('let nd: i64 = len(dropped);', 'let nd: i64 = 0;'),
    'sweep_worker_started': ('if !attempt_live(a.status) && !a.worker_started && !a.start_cp {', 'if !attempt_live(a.status) && !a.start_cp {'),
    'sweep_start_cp': ('&& !a.worker_started && !a.start_cp {', '&& !a.worker_started && a.start_cp {'),
    'sweep_removed': ('if a.place_removed && len(s_rel)', 'if !a.place_removed && len(s_rel)'),
    'sweep_root': ('set_insert::<ref str>(inout s_roots, item.root)', 'set_insert::<ref str>(inout s_roots, item.id)'),
    'sweep_live_dir': ('set_insert::<String>(inout s_live, copy_text(dir))', 'set_insert::<String>(inout s_live, copy_text(a.placed))'),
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
                    .replace('@HAND@', str(HERE / 'hand/delstate.rs')))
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
                r'^(pub )?fn (\w+)\(([^)]*)\)\s*->\s*(\([^)]*\)|[\w<>]+)', source, re.M):
            names = re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)
            if visibility:
                fns.append((name, names))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', source, re.M):
            fields = re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'\w+', re.sub(r'\w+\s*:\s*', '', body))
            if True:
                types.append((kind, name, fields))
        return fns, types

    hand, pruv = shapes('hand/delstate.rs'), shapes('root.pruv')
    print(f'structure: {len(pruv[0])} functions, {len(pruv[1])} types; '
          f'entry shape/order diff = {int(hand != pruv)}', flush=True)
    if hand != pruv:
        print(hand, pruv)
    return hand != pruv


def smoke(binaries, cases, rounds):
    measurements = []
    for backend, exe in binaries.items():
        for case in cases:
            samples = {'hand': [], 'pruv': []}
            n = {'sweep_M': 2000, 'sweep_L': 100, 'pick_M': 20000, 'aggr_M': 20000, 'apply_T': 200000, 'wapply_T': 200000, 'settle_M': 5000}.get(case['name'], 2000)
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [case], n)[0]
                    if ans != case['answer']:
                        raise RuntimeError(f'smoke diff {backend}/{case["name"]}/{lane}')
                    samples[lane].append(list(map(int, nums)))
            for metric, hand, pruv in zip(('ns', 'allocs', 'peak_bytes'),
                                          map(statistics.median, zip(*samples['hand'])),
                                          map(statistics.median, zip(*samples['pruv']))):
                ratio = pruv / hand if hand else (float('inf') if pruv else 1)
                measurements.append(dict(backend=backend, cell=case['name'], metric=metric,
                                         hand=hand, pruv=pruv, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{case["name"]} {metric}: {pruv}/{hand} = {ratio:.4f}x')
    (WORK / 'smoke.json').write_text(json.dumps(measurements, indent=2)+'\n')

def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
    parser.add_argument('--lair-copy')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=400)
    parser.add_argument('--rounds', type=int, default=5)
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
            assert source.count(before) == 1, name
            try:
                exe = build('rust', name, source.replace(before, after))
            except RuntimeError as err:
                print(f'{name}: build failed ({err})')
                failed = True
                continue
            hits = len(diffs(exe, 'pruv', cases))
            print(f'{name}: {hits} counterexamples', flush=True)
            failed |= hits == 0
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, judge('perf', args), args.rounds)
    return failed

if __name__ == '__main__':
    sys.exit(main())
