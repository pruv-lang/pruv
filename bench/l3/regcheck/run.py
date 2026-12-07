#!/usr/bin/env python3
"""Run the pinned Lair judge, the two Pruv back ends, mutants, structure diff and allocation/time smoke."""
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
LIB = HERE.parent / 'lib'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

MUTANTS = {
    'time_len_23': ('n != 22 && n != 23 && n != 24', 'n != 22 && n != 24'),
    'uuid_dash_23': ('if i == 8 || i == 13 || i == 18 || i == 23 {', 'if i == 8 || i == 13 || i == 18 {'),
    'hex64_upper': ('if !((c >= 48 && c <= 57) || (c >= 97 && c <= 102)) { return false; }', 'if !hex_digit(c) { return false; }'),
    'units_pairs_one': ('if i64(c) >= 65536 { n = n + 1; }', 'if i64(c) >= 1114112 { n = n + 1; }'),
    'trim_no_nbsp': ('c == 160 || c == 5760', 'c == 5760'),
    'trim_nel': ('c == 160 || c == 5760', 'c == 160 || c == 133 || c == 5760'),
    'name_blank_empty': ('if is_empty_text(d.name) { return Some(Bad::DevNameEmpty); }', 'if is_blank(d.name) { return Some(Bad::DevNameEmpty); }'),
    'person_perm_full': ('if !is_str(d.permission, "view-only") { return Some(Bad::PersonPerm); }', 'if !is_str(d.permission, "full") { return Some(Bad::PersonPerm); }'),
    'email_253': ('units(t) <= 254', 'units(t) < 254'),
    'access_dup_skip': ('while b < end\n      invariant a < b + 1', 'while b + 1 < end\n      invariant a < b + 1'),
    'actor_keys_le2': ('return e.actor_keys == 1;', 'return e.actor_keys <= 2;'),
    'outbox_dup_label': ('if dup_outbox(outbox) { return Some(Bad::OutboxDup); }', 'if dup_outbox(outbox) { return Some(Bad::RegDupPerson); }'),
    'identity_sep_space': ("'\\n'", "' '"),
    'v2_ignores_policy': ('present(reg.policy) || any_device_person(devices)', 'any_device_person(devices)'),
    'orphan_revoked': ('is_null(d.revoked_at) && !person_known', '!person_known'),
    'version_no_four': ('n == 2 || n == 3 || n == 4', 'n == 2 || n == 3'),
    'detail_other_ok': ('JVal::Other => { return false; }, _ => { return true; }', 'JVal::Other => { return true; }, _ => { return true; }'),
    'action_set_runs': ('string_eq(action, "set-run")', 'string_eq(action, "set-runs")'),
    'id_text_121': ('if n == 0 || n > 120 { return false; }', 'if n == 0 || n > 121 { return false; }'),
    'web_origin_301': ('is_text(d.web_origin, 300)', 'is_text(d.web_origin, 301)'),
    'v3_four_no_sign_in': ('|| any_device_sign_in(devices)) { return Some(Bad::RegV3Four)', ') { return Some(Bad::RegV3Four)'),
    'identity_empty_and': ('is_empty_text(p.id_issuer) || is_empty_text(p.id_subject)', 'is_empty_text(p.id_issuer) && is_empty_text(p.id_subject)'),
    'generation_positive': ('JVal::Num(n) => { return n >= 0; }', 'JVal::Num(n) => { return n > 0; }'),
}
SMALL = {'iso_time_ok': 100000, 'uuid_ok': 100000, 'check_device': 20000}

def command(args, **kw):
    return subprocess.run(args, text=True, capture_output=True, timeout=600, **kw)

def checked(args, **kw):
    proc = command(args, **kw)
    if proc.returncode:
        raise RuntimeError(f'{args[0]} failed ({proc.returncode})\n{proc.stdout[-3000:]}\n{proc.stderr[-3000:]}')
    return proc.stdout

def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root = HERE / 'root.pruv'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    args = [pruvc, str(root), '--lib', str(LIB), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(args + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(args + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated))
                    .replace('@HAND@', str(HERE / 'hand/regcheck.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe

def judge(mode, args):
    return json.loads(checked(['node', '--no-warnings', str(HERE / 'judge.mjs'), mode, args.lair_copy or '',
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
        fns, consts = [], []
        for visibility, name, params, result in re.findall(
                r'^(pub )fn (\w+)\(([^)]*)\)\s*->\s*([\w<>]+)', source, re.M):
            names = re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)
            if file.endswith('.pruv') and not names:
                consts.append(name)   # a zero-argument private fn is how root.pruv spells a Rust const
                continue
            fns.append((visibility, name, names, result))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', source, re.M):
            fields = re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'\w+', re.sub(r'\([^)]*\)', '', body))
            types.append((kind, name, fields))
        return fns, types, consts

    hand, pruv = shapes('hand/regcheck.rs'), shapes('root.pruv')
    hand_consts = {n.lower() for n in re.findall(r'^(?:pub )?const (\w+)', (HERE / 'hand/regcheck.rs').read_text(), re.M)}
    missing = [c for c in pruv[2] if c not in hand_consts]
    bad = (hand[0], hand[1]) != (pruv[0], pruv[1]) or bool(missing)
    print(f'structure: {len(pruv[0])} functions, {len(pruv[1])} types, {len(pruv[2])} consts; '
          f'entry shape/order diff = {int(bad)}', flush=True)
    if bad:
        print(hand[:2], pruv[:2], missing)
    return bad

def smoke(binaries, cases, rounds):
    measurements = []
    for backend, exe in binaries.items():
        for case in cases:
            samples = {'hand': [], 'pruv': []}
            n = SMALL.get(case['name']) or max(1, 4000000 // len(case['packet']))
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
    parser.add_argument('--lair-copy', help='directory holding src/remote/{registry,shared}.ts at the pinned commit')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=400)
    parser.add_argument('--rounds', type=int, default=9)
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
                print(f'{name}: build failed ({str(err)[:300]})')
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
