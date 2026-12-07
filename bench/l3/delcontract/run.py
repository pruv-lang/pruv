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
    'parse_command_and': ('if command && (done.given || returns.given)', 'if command && (done.given && returns.given)'),
    'parse_done_six': ('if len(list) > 5 {', 'if len(list) > 6 {'),
    'parse_done_200': ('units(vec_get::<String>(list, j)) > 200', 'units(vec_get::<String>(list, j)) >= 200'),
    'parse_returns_301': ('if units(t) > 300 {', 'if units(t) > 301 {'),
    'parse_keeps_empty': ('if len(t) > 0 { out = vec_push::<String>(move out, own(t)); }', 'out = vec_push::<String>(move out, own(t));'),
    'parse_returns_empty_kept': ('if len(t) > 0 { kept = Some(own(t)); }', 'kept = Some(own(t));'),
    'trim_ufeff_off': ('(c == 239 && d == 187 && e == 191)', '(c == 239 && d == 187 && e == 190)'),
    'trim_range_short': ('(e >= 128 && e <= 138)', '(e >= 128 && e <= 137)'),
    'finish_caps_or': ('if !generate && has_caps {', 'if !generate || has_caps {'),
    'finish_parallel_unconditional': ('if files { lines = vec_push::<FLine>(move lines, FLine { line: FinishLine::Parallel }); }', 'lines = vec_push::<FLine>(move lines, FLine { line: FinishLine::Parallel });'),
    'method_shell_line_always': ('if shell_line { lines = vec_push::<MLine>(move lines, MLine { line: MethodLine::ShellLine }); }', 'lines = vec_push::<MLine>(move lines, MLine { line: MethodLine::ShellLine });'),
    'parts_scope_generate': ('if mode != TaskMode::Generate && has_folder {', 'if has_folder {'),
    'parts_write_and': ('if done_any || has_returns {', 'if done_any && has_returns {'),
    'parts_returns_swap': ('if has_returns { parts = vec_push::<PartRow>(move parts, PartRow { part: Part::ReturnsText }); }\n  else {', 'if !has_returns { parts = vec_push::<PartRow>(move parts, PartRow { part: Part::ReturnsText }); }\n  else {'),
    'carry_body_cap': ('if bl > 4000 { bl = 4000; }', 'if bl > 3999 { bl = 3999; }'),
    'carry_total': ('while n > 6000 && bl > 0', 'while n > 6001 && bl > 0'),
    'carry_evidence_two': ('ev = ev - 1;', 'if ev > 1 { ev = ev - 2; } else { ev = 0; }'),
    'carry_summary_drop': ('if over >= sl { sl = 0; } else { sl = sl - over; }', 'sl = 0;'),
    'carry_body_drop': ('if over >= bl { bl = 0; } else { bl = bl - over; }', 'bl = 0;'),
    'carry_reason_empty': ('if len(vec_get::<Miss>(r.missing, i).reason) > 0 {', 'if len(vec_get::<Miss>(r.missing, i).reason) >= 0 {'),
    'carry_not_full': ('if bl < body_units {', 'if bl <= body_units {'),
    'slice_pair_units': ('used = used + 2;', 'used = used + 1;'),
    'slice_drops_replacement': ('if split { out = string_push_str(move out, "�"); }', ''),
    'report_runs_gate': ('if runs == 0 || !last.ok { return None; }', 'if !last.ok { return None; }'),
    'report_number_by_index': ('line = string_push_int(move line, i64(len(missing) + 1));', 'line = string_push_int(move line, i64(i + 1));'),
    'report_reason_empty': ('if len(reason) > 0 && len(reason) <= 100000 {', 'if len(reason) <= 100000 {'),
    'rule_unset_ok': ('!vec_get::<OutSlot>(outcomes, i).set ||', 'false ||'),
    'chain_default_zero': ('None => { return Some(1); },', 'None => { return Some(0); },'),
    'remaining_cap': ('if used >= 2 { return 0; }', 'if used >= 1 { return 0; }'),
    'remaining_prefix_nine': ('.id, 8),', '.id, 9),'),
    'still_ceil': ('return (now - started) / 60000;', 'return (now - started + 59999) / 60000;'),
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
                    .replace('@HAND@', str(HERE / 'hand/delcontract.rs')))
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

    hand, pruv = shapes('hand/delcontract.rs'), shapes('root.pruv')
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
