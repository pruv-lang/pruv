#!/usr/bin/env python3
"""Run the Lair fc7754176 judge and the two proof-checked Pruv backends."""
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
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

MUTANTS = {
    'earlier_skips_one': ('if i > 0 { i = i - 1; }', 'if i > 1 { i = i - 2; } else { i = 0; }'),
    'earlier_accepts_equal': ('str_cmp(completed, at) > 0', 'str_cmp(completed, at) >= 0'),
    'paths_skip_done': ('if kind == Kind::Done {', 'if kind == Kind::Failed {'),
    'drop_delivered': ('!vec_get::<CRow>(results, j).delivered', 'vec_get::<CRow>(results, j).delivered'),
    'origin_three_hops': ('while hop < 4', 'while hop < 3'),
    'clip_equal': ('if size <= room', 'if size < room'),
    'skip_all_local_parents': (
        'sender.kind != SenderKind::Ai && !(sender.kind == SenderKind::Local && sender.scheduled)',
        'sender.kind != SenderKind::Ai', 'scheduled-local', 'delivery_origin'),
    'seed_fold_first_result': (
        'if !asked_by_human(row, session_id)', 'if first || !asked_by_human(row, session_id)',
        'no-owner-sender', 'delivery_origin'),
    'reverse_recorded_precedence': (
        '  if base.given_ai {\n    match base.given_recorded',
        '  match base.restart_recorded { Some(value) => { return Some(value); }, None => {}, }\n'
        '  if base.given_ai {\n    match base.given_recorded',
        'given-recorded-precedence', 'delivery_start'),
    'ignore_session_cap': (
        'approval = narrower(base.session, recorded);', 'approval = recorded;',
        'recorded-session-cap', 'delivery_start'),
}

def command(args, **kw):
    return subprocess.run(args, text=True, capture_output=True, timeout=120, **kw)

def checked(args, **kw):
    proc = command(args, **kw)
    if proc.returncode:
        raise RuntimeError(f'{args[0]} failed ({proc.returncode})\n{proc.stdout[-3000:]}\n{proc.stderr[-3000:]}')
    return proc.stdout

def build(work, backend, tag, source=None):
    out = work / tag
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
    args = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend,
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules')]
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
                    .replace('@HAND@', str(HERE / 'hand/subresult.rs')))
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
    def shapes(source):
        fns = []
        for visibility, name, params, result in re.findall(
                r'^(pub )?fn (\w+)\(([^)]*)\)\s*->\s*([\w<>]+)', source, re.M):
            names = re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)
            fns.append((visibility, name, names, result))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', source, re.M):
            fields = re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'\w+', body)
            types.append((kind, name, fields))
        return fns, types

    def function(source, name):
        return re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', source, re.M | re.S).group()

    def normalize(source):
        return re.sub(r'\s+', '', source)

    def normalize_pruv(source):
        source = re.sub(r'^\s*(?:requires|ensures|invariant|decreases)\b[^\n]*', '', source, flags=re.M)
        source = source.replace(' ! alloc', '').replace('ref str', '&str').replace('session_id: str', 'session_id: &str')
        source = source.replace('row: DeliveryRow', 'row: &DeliveryRow')
        source = source.replace('match row.child', 'match &row.child').replace('match row.owner', 'match &row.owner')
        source = source.replace('match owner.sender', 'match &owner.sender')
        source = source.replace('!string_eq(child.session_id, session_id)', 'child.session_id != session_id')
        source = source.replace('!string_eq(child.turn_id, row.chain_id)', 'child.turn_id != row.chain_id')
        source = source.replace('string_eq(row.id, id)', 'row.id == id')
        source = source.replace('set_new::<&str>()', 'HashSet::new()')
        source = source.replace('set_insert::<&str>(inout seen, id)', 'seen.insert(id)')
        source = source.replace('vec_get::<String>(batch_ids, i)', 'batch_ids[i].as_str()')
        source = source.replace('row: ref DeliveryRow = vec_get::<DeliveryRow>(results, j)', 'row = &results[j]')
        source = source.replace('row: ref SourceRow = vec_get::<SourceRow>(sources, i)', 'row = &sources[i]')
        source = re.sub(r'Vec<(DeliveryRow|SourceRow|String)>', r'&[\1]', source)
        source = re.sub(r'len\((\w+)\)', r'\1.len()', source)
        source = re.sub(r'\b(i|j) = \1 \+ 1;', r'\1 += 1;', source)
        return normalize(source.replace('Some(index)', 'Some(_)'))

    hand = (HERE / 'hand/subresult.rs').read_text()
    pruv = (HERE / 'root.pruv').read_text()
    matching_order = shapes(hand) == shapes(pruv)
    rewritten = ('asked_by_human', 'delivery_origin', 'recovery_recorded', 'delivery_start')
    differences = [name for name in rewritten
                   if normalize(function(hand, name)) != normalize_pruv(function(pruv, name))]
    if not matching_order:
        print('type/function order or names differ', flush=True)
    if differences:
        print(f'delivery body differences: {", ".join(differences)}', flush=True)

    # The previous check compared names and field order only. These witnesses
    # keep measured runs gated on the pre-existing differences as well.
    legacy = {
        'unreported_earlier': ('saturating_sub', 'if i > 0'),
        'units': ('len_utf16()', 'i64(c) >= 65536'),
        'clip': ('len_utf8()', 'offset = offset + 4'),
        'changed_paths': ('for path in turn_paths', 'while i < len(turn_paths)'),
        'drop_results': ('for row in results', 'while j < len(results)'),
        'hold_for_chain': ('for row in queue', 'while j < len(queue)'),
        'within': ('.zip(', 'while i < n'),
        'containing': ('.enumerate()', 'while i < len(worktrees)'),
        'origin_path': ('for _ in 0..4', 'while hop < 4'),
        'project_index': ('.position(', 'while i < len(projects)'),
        'inherited_place': ('.and_then(', 'if i < len(worktrees)'),
        'result_sections': ('.enumerate()', 'while i < len(queue)'),
        'delegation_owners': ('.enumerate()', 'while j < len(delegations)'),
    }
    for name, (hand_witness, pruv_witness) in legacy.items():
        if hand_witness not in function(hand, name) or pruv_witness not in function(pruv, name):
            raise RuntimeError(f'Legacy structure witness changed for {name}; recheck the function body')
    print(f'structure: delivery {len(differences)} body differences; '
          f'{len(legacy)} existing body differences ({", ".join(legacy)})', flush=True)
    return matching_order and not differences, len(legacy)


def smoke(work, binaries, cases, rounds):
    measurements = []
    for backend, exe in binaries.items():
        for case in cases:
            samples = {'hand': [], 'pruv': []}
            n = 100000 if case['name'] in ('rooms', 'clip') else 500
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
    (work / 'smoke.json').write_text(json.dumps(measurements, indent=2)+'\n')

def verify(args, work):
    matched, legacy = structure()
    if not matched:
        return 1
    if args.only == 'structure':
        return int(legacy != 0)
    if args.only == 'perf' and legacy:
        print('Performance requires zero structural differences.', flush=True)
        return 1
    (work / 'tmp').mkdir()
    os.environ['TMPDIR'] = str(work / 'tmp')
    failed = False
    cases = judge('cases', args) if args.only != 'perf' else []
    if cases:
        fixed = sum(not c['seeded'] for c in cases)
        print(f'cases: {fixed} fixed + {len(cases)-fixed} comparisons from {args.random} seeded fixtures; '
              f'0 exclusions; {dict(Counter(c["name"] for c in cases))}; '
              f'KD {dict(Counter(c["kd"] for c in cases if c["kd"]))}', flush=True)
    if args.only == 'judge':
        return 0
    binaries = {}
    for backend in ('rust', 'llvm'):
        try:
            binaries[backend] = build(work, backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                delta = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(delta)} unexplained diffs of {len(cases)}', delta[:3], flush=True)
                failed |= bool(delta)
    if args.only in (None, 'mutants'):
        source = (HERE / 'root.pruv').read_text()
        fixed_cases = [c for c in cases if not c['seeded']]
        for backend in binaries:
            for name, (before, after, *fixture) in MUTANTS.items():
                assert source.count(before) == 1, name
                selected = [c for c in fixed_cases if not fixture or
                            (c['fixture'], c['name']) == tuple(fixture)]
                assert selected, (name, fixture)
                try:
                    exe = build(work, backend, f'{backend}-{name}', source.replace(before, after))
                except RuntimeError as err:
                    diagnostics = []
                    for line in str(err).splitlines():
                        try:
                            diagnostics.append(json.loads(line))
                        except ValueError:
                            pass
                    stages = {d.get('stage') for d in diagnostics if isinstance(d, dict) and 'stage' in d}
                    if stages == {'verify'}:
                        print(f'rs/{backend} {name}: proof rejection', flush=True)
                    else:
                        print(f'rs/{backend} {name}: build failed ({err})', flush=True)
                        failed = True
                    continue
                delta = diffs(exe, 'pruv', selected)
                print(f'rs/{backend} {name}: {len(delta)} counterexamples'
                      + (f' ({fixture[0]})' if fixture else ''), flush=True)
                failed |= not delta
    if args.only == 'perf' and binaries:
        smoke(work, binaries, judge('perf', args), args.rounds)
    return int(failed)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['judge', 'cases', 'mutants', 'structure', 'perf'])
    parser.add_argument('--lair-copy')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=20_000)
    parser.add_argument('--rounds', type=int, default=5)
    args = parser.parse_args()
    if args.random < 0:
        parser.error('--random must be non-negative')
    if args.only == 'perf' and args.rounds < 5:
        parser.error('performance requires at least five alternating rounds')
    with TemporaryDirectory(prefix='aekl_subresult_', dir='/tmp' if os.name != 'nt' else None) as work:
        return verify(args, Path(work))


if __name__ == '__main__':
    sys.exit(main())
