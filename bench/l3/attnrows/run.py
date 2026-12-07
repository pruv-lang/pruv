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
    'delivery_keep': ('if item.origin == Origin::Delivery { return 1; }', 'if item.origin == Origin::Delivery { return 0; }'),
    'schedule_empty': ('if len(item.schedule_id) > 0 { return 2; }', 'if len(item.schedule_id) >= 0 { return 2; }'),
    'newest_ge': ('at > vec_get::<i64>(best_at, usize(found))', 'at >= vec_get::<i64>(best_at, usize(found))'),
    'newest_nan_wins': ('if at_ok && vec_get::<bool>(best_ok, usize(found)) && at >', 'if at_ok && at >'),
    'unit_lead': ('if c >= 240 { return 2; }', 'if c >= 240 { return 1; }'),
    'unit_continuation': ('if c >= 128 && c < 192 { return 0; }', 'if c >= 128 && c < 192 { return 1; }'),
    'clip_limit': ('units + w > 200', 'units + w >= 200'),
    'after_ge': ('Some(a) => { return a > s; },', 'Some(a) => { return a >= s; },'),
    'apply_lt': ('Some(a) => { return a <= s; },', 'Some(a) => { return a < s; },'),
    'interrupt_gate': ('status == TStatus::Interrupted && !app_exit', 'status == TStatus::Interrupted'),
    'unknown_kind': ('if status == TStatus::Unknown { return Some(EndedKind::Unknown); }', 'if status == TStatus::Failed { return Some(EndedKind::Unknown); }'),
    'whole_command': ('within(command, 2000)', 'within(command, 1999)'),
    'whole_reason': ('within(reason, 1000)', 'within(reason, 999)'),
    'action_name': ('if a.name { detail = DetailSrc::BrowserActionName; }', 'if a.origin { detail = DetailSrc::BrowserActionName; }'),
    'app_title': ('if a.title { detail = DetailSrc::AppActionTitle; }', 'if !a.title { detail = DetailSrc::AppActionTitle; }'),
    'human_plan': ('a.has_app && !a.plan && a.human', 'a.has_app && a.human'),
    'restart_auto': ('item.restart == Restart::Auto', 'item.restart != Restart::Off'),
    'superseded_ge': ('Some(y) => { return x > y; },', 'Some(y) => { return x >= y; },'),
    'held_budget': ('if item.has_budget && string_eq(item.budget_id, id) { skip = true; }', 'if string_eq(item.budget_id, id) { skip = true; }'),
    'waits_running': ('if has_last && !last_running { rows = stage_waits', 'if has_last { rows = stage_waits'),
    'budget_request': ('if deliverable { return push_row(move rows, RowKind::Budget', 'if !deliverable { return push_row(move rows, RowKind::Budget'),
    'plan_line': ('if plan.line { rows = push_row(', 'if !plan.line { rows = push_row('),
    'held_request': ('if h.line { request = ReqSrc::Prompt; } else if h.delivery { request = ReqSrc::Delivery; }', 'if h.delivery { request = ReqSrc::Delivery; } else if h.line { request = ReqSrc::Prompt; }'),
    'notice_plan': ('if plan_pending { return Some(TitleKey::Plan); }', 'if plan_pending && kind == AKind::Result { return Some(TitleKey::Plan); }'),
    'ended_unknown_line': ('if error_i18n { return EndedText { detail: DetailSrc::EndedLine, i18n: I18nSrc::ErrorKeyClipped }; }', 'if !error_i18n { return EndedText { detail: DetailSrc::EndedLine, i18n: I18nSrc::ErrorKeyClipped }; }'),
    'term_done': ('if !is_absent(done) && after_seen(stamp_ms(done), seen)', 'if after_seen(stamp_ms(done), seen)'),
    'comp_bad_fallback': ('if completed_bad { return None; }', 'if completed_bad { return created; }'),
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
                    .replace('@HAND@', str(HERE / 'hand/attnrows.rs')))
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
            if name not in ('EndedText', 'ApprText'):
                types.append((kind, name, fields))
        return fns, types

    hand, pruv = shapes('hand/attnrows.rs'), shapes('root.pruv')
    print(f'structure: {len(pruv[0])} functions, {len(pruv[1])} types (EndedText / ApprText are the Pruv spelling of the hand tuples); '
          f'entry shape/order diff = {int(hand != pruv)}', flush=True)
    if hand != pruv:
        print(hand, pruv)
    return hand != pruv


def smoke(binaries, cases, rounds):
    measurements = []
    for backend, exe in binaries.items():
        for case in cases:
            samples = {'hand': [], 'pruv': []}
            n = {'rows_L': 20, 'rows_M': 200, 'quiet_L': 5, 'quiet_M': 100, 'clip_L': 20, 'clip_M': 400, 'failed_L': 20, 'failed_M': 400}.get(case['name'], 20000)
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
