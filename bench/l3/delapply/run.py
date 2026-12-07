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
    'judge_cand': ('matches_opt(f.cur, f.cur_sha, f.cand, windows) { state', 'matches_opt(f.cur, f.cur_sha, f.base, windows) { state'),
    'windows_mode': ('let mode: bool = windows || (cur', 'let mode: bool = (cur'),
    'link_kind': ('return cur == CurKind::Link && string_eq(cur_sha, sha);', 'return string_eq(cur_sha, sha);'),
    'unknown_kept': ('if f.kind != FKind::Unknown {', 'if f.kind != FKind::Deleted {'),
    'snap_err': ('else if f.snap_err {', 'else if !f.snap_err {'),
    'other_reason': ('else if f.cur == CurKind::Other {', 'else if f.cur == CurKind::Link {'),
    'preview_remove': ('if it.action == Act::Write { p.write', 'if it.action == Act::Delete { p.write'),
    'plan_merged': ('it.action == Act::Write && it.merged { act', 'it.merged { act'),
    'plan_same': ('else if it.state == JState::Same { act = PlanAct::SkipSame; }', 'else if it.state == JState::Same { act = PlanAct::Apply; }'),
    'bounds_last': ('last_op[usize(found)] = oi;', 'last_op[usize(found)] = 0;'),
    'bounds_file': ('file_at[usize(found)] = fi;', 'file_at[usize(found)] = 0;'),
    'bounds_kinds': ('if f.result == OpResult::Written || f.result == OpResult::Deleted {', 'if f.result == OpResult::Written {'),
    'bounds_before': ('if vec_get::<bool>(has_before, k) { before_op = Some(fo); }', 'before_op = Some(fo);'),
    'undo_merged': ('if merged && !op_has_sha(f)', 'if merged'),
    'undo_skip': ('f.result == OpResult::Written && !merged && !has_after', 'f.result == OpResult::Written && !has_after'),
    'rows_failed': ('else if r.before == Ans::Failed {', 'else if r.before == Ans::Absent {'),
    'rows_from': ('else if r.merged { from = From::Sha; }', 'else if !r.merged { from = From::Sha; }'),
    'rec_not_writing': ('if !was_writing {', 'if was_writing {'),
    'rec_kind': ('if !windows && (f.cur == CurKind::Exec) != (k == WKind::Exec)', 'if (f.cur == CurKind::Exec) != (k == WKind::Exec)'),
    'rec_merged_apply': ('kind == OpKind::Apply && f.merged', 'f.merged'),
    'rec_undo_orig': ('kind == OpKind::Undo && f.merged && pend_has_sha(f)', 'kind == OpKind::Undo && f.merged'),
    'rec_delete': ('if f.action == Act::Delete { return RecRow { result: OpResult::Deleted', 'if f.action == Act::Write { return RecRow { result: OpResult::Deleted'),
    'rec_result_missing': ('f.action == Act::Write && !f.has_after', 'f.action == Act::Delete && !f.has_after'),
    'rec_read_err': ('\n  if f.read_err {', '\n  if f.read_err && f.merged {'),
    'totals_removed': ('if f.has_removed { t.removed = wrapping_add(t.removed, f.removed); }', 'if f.has_added { t.removed = wrapping_add(t.removed, f.removed); }'),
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
                    .replace('@HAND@', str(HERE / 'hand/delapply.rs')))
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

    hand, pruv = shapes('hand/delapply.rs'), shapes('root.pruv')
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
            n = {'judge_M': 2000, 'judge_L': 200, 'preview_M': 20000, 'plan_M': 20000, 'bounds_M': 500, 'bounds_L': 50, 'rec_M': 5000, 'totals_M': 20000}.get(case['name'], 2000)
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
