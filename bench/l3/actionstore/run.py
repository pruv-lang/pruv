#!/usr/bin/env python3
"""LMAP-OO action store cases, verifier mutants and perf smoke on the Rust compiler."""
import sys

sys.dont_write_bytecode = True
import argparse
from collections import Counter
import hashlib
import importlib.util
from itertools import product
import json
import os
from pathlib import Path
import random
import re
import subprocess

HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/actionstore.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = 'dc75b4738'
SOURCE = 'src/backend/automation/action-store.ts'
LINES = 129
# (first, last, sha256 prefix of the raw lines, newline kept): the header, the replaced import, the judged bodies.
RANGES = [(1, 1, '52df0a83cd765abf'), (5, 5, '51f9a639a6cedd12'), (31, 32, '4844bba28856b894'),
          (35, 38, '9d12f0a5215daf88'), (57, 62, 'c1009d4e04834918'), (64, 69, '2b2e193eda97e33f'),
          (76, 87, '94b463ef85cf0416'), (91, 94, '97d6cf562afe9a55'), (102, 110, '8c3132a8e42e4391'),
          (118, 127, '082fb3342e2f3f50')]
SHA256 = '074ff47e81670d7e957184c907c8cd13dfdac6c0e200b71411cbe3994c9b0eac'
NEW_IMPORT = b"import { insertTaskEvent, trimTaskEvents } from './store-stub.ts';\n"
STUB = """import type { DatabaseSync } from 'node:sqlite';
type Event = { id: string; scheduleId: string };
export function insertTaskEvent(db: DatabaseSync, event: Event) {
  db.prepare('INSERT INTO task_events (id, schedule_id, data) VALUES (?, ?, ?)').run(event.id, event.scheduleId, JSON.stringify(event));
}
export function trimTaskEvents(_db: DatabaseSync, scheduleId: string) {
  (globalThis as typeof globalThis & { __trims: string[] }).__trims.push(scheduleId);
}
"""


def lair_copy(source_dir):
    data = ((source_dir / SOURCE).read_bytes() if source_dir is not None
            else subprocess.check_output(['git', '-C', str(LAIR), 'show', f'{COMMIT}:{SOURCE}']))
    assert hashlib.sha256(data).hexdigest() == SHA256, (SOURCE, COMMIT)
    lines = data.splitlines(keepends=True)
    assert len(lines) == LINES
    for first, last, digest in RANGES:
        assert hashlib.sha256(b''.join(lines[first - 1:last])).hexdigest()[:len(digest)] == digest, (first, last)
    original = lines.copy()
    lines[4] = NEW_IMPORT
    dst = WORK / 'lair/automation'
    dst.mkdir(parents=True, exist_ok=True)
    target = dst / 'action-store.ts'
    target.write_bytes(b''.join(lines))
    written = target.read_bytes().splitlines(keepends=True)
    assert len(written) == len(original) and written[4] == NEW_IMPORT
    assert written[:4] == original[:4] and written[5:] == original[5:]
    (dst / 'store-stub.ts').write_text(STUB, encoding='utf-8')
    return dst.parent


CLAIMS = ('done', 'failed', 'unknown', 'pending', '', 'DONE', 'Done ', 'x', 'unknown\0', '완료')
INSERT_STATES = ('pending', 'waiting', 'closed', '', 'PENDING', 'waiting ', None)
EVENT_STATES = ('pending', 'waiting', 'closed', 'other', 'nostate')
CLOSE_LISTS = ((), ('pending',), ('waiting',), ('pending', 'waiting'), ('waiting', 'pending'),
               ('pending', 'pending'), ('waiting', 'waiting'), ('pending', 'waiting', 'pending'))
DAYS = ('', '2026-12-04', '2026-12-05', '2026-12-06', '2026-12-5', 'a')
COUNTS = (0, 1, 99_999, 999_999_999_998, 999_999_999_999)


def joined(items):
    return ','.join(items) or '-'


def hex_state(state):
    return '~' if state is None else state.encode().hex() or '_'


def row_token(rows):
    return joined(f'{day}:{count}' for day, count in rows)


def ai_cases(rows, day):
    today = day or '-'
    token = row_token(rows)
    return [('V', [token, today]), ('A', ['0', token, today]), ('A', ['1', token, today])]


ODD_CHARS = [chr(c) for c in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def fixed_cases():
    """Every state text with an odd character appended and prepended, and the empty lists."""
    cases = []
    for ch in ODD_CHARS:
        for text in ('done', 'failed', 'unknown', 'pending'):
            cases.extend(('C', ['1', state.encode().hex()]) for state in (text + ch, ch + text))
        for text in ('pending', 'waiting', 'closed'):
            cases.extend(('I', [hex_state(state), '0']) for state in (text + ch, ch + text))
    cases.extend(('K', ['-', states]) for states in ('-', 'pending', 'waiting', 'pending,waiting,closed,other,nostate'))
    cases.extend(('K', [joined(closing), '-']) for closing in CLOSE_LISTS)
    for day in DAYS:
        cases.extend(ai_cases([], day))
    return cases


def gen_cases(seed, n_random):
    cases = [('C', [str(p), state.encode().hex() or '-']) for p, state in product(range(2), CLAIMS)]
    for size in range(3):
        for states in product(INSERT_STATES, repeat=size):
            for other in ('0', '1'):
                cases.append(('I', [joined(map(hex_state, states)), other]))
        for states in product(EVENT_STATES, repeat=size):
            for closing in CLOSE_LISTS:
                cases.append(('K', [joined(closing), joined(states)]))
    for state in EVENT_STATES:
        cases.append(('U', [state]))
        for where, resumed in product(('0', '1', '2'), ('0', '1')):
            cases.append(('X', [where, state, resumed]))
    for day in DAYS:
        cases.extend(ai_cases([], day))
        for key, count in product(DAYS, COUNTS):
            cases.extend(ai_cases([(key, count)], day))
        for count in COUNTS:
            cases.extend(ai_cases([(key, count) for key in reversed(DAYS)], day))

    rng = random.Random(seed)
    for i in range(n_random):
        family = 'CIUKAVX'[i % 7]
        flag = str(rng.randrange(2))
        if family == 'C':
            state = rng.choice([*CLAIMS, str(rng.getrandbits(32))])
            args = [flag, state.encode().hex() or '-']
        elif family == 'I':
            args = [joined(hex_state(s) for s in rng.choices(INSERT_STATES, k=rng.randrange(9))), flag]
        elif family == 'U':
            args = [rng.choice(EVENT_STATES)]
        elif family == 'K':
            closing = rng.choices(('pending', 'waiting'), k=rng.randrange(6))
            states = rng.choices(EVENT_STATES, k=rng.randrange(9))
            args = [joined(closing), joined(states)]
        elif family == 'X':
            args = [str(rng.randrange(3)), rng.choice(EVENT_STATES), flag]
        else:
            rows = [(key, rng.choice([*COUNTS, rng.randrange(10**12)]))
                    for key in rng.sample(DAYS, rng.randrange(len(DAYS) + 1))]
            day = rng.choice(DAYS) or '-'
            args = [row_token(rows), day]
            if family == 'A':
                args.insert(0, flag)
        cases.append((family, args))
    return cases


def judged_cases(args):
    fixed = fixed_cases()
    cases = gen_cases(args.seed, args.random) + fixed
    print(f'{len(cases)} cases, {len(fixed)} of them fixed', flush=True)
    inputs = WORK / 'cases.json'
    inputs.write_text(json.dumps(cases), encoding='utf-8')
    lair = lair_copy(args.lair_copy)
    result = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(inputs)],
                            capture_output=True, text=True, timeout=300)
    if result.returncode:
        raise RuntimeError(f'Node judge exited {result.returncode}:\n{result.stderr}')
    expected = result.stdout.splitlines()
    assert len(expected) == len(cases), (len(expected), len(cases))
    (WORK / 'cases.txt').write_text(''.join(' '.join([f, *words]) + '\n' for f, words in cases))
    return cases, expected


def build(g, args, backend, tag, root=ROOT):
    out = WORK / tag
    out.mkdir(parents=True, exist_ok=True)
    manifest = MANIFEST
    if root != ROOT:
        manifest = root.parent / 'pruv.json'
        manifest.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    flags = ['--manifest', str(manifest)]
    if args.no_verify:
        flags.append('--no-verify')
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, error = g.build_llvm_objects(sol['ll'], 'actionstore', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    # JSON string escaping is compatible with Rust literals for these filesystem paths.
    template = (HERE / 'harness.rs').read_text()
    harness.write_text(template.replace('"@SOL@"', json.dumps(sol['rs'], ensure_ascii=False))
                               .replace('"@HAND@"', json.dumps(str(HAND), ensure_ascii=False)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def compare(exe, cases, expected, mutant=False):
    result = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')],
                            capture_output=True, text=True, timeout=300)
    if result.returncode:
        raise RuntimeError(f'{exe} exited {result.returncode}:\n{result.stderr}')
    got = result.stdout.splitlines()
    assert len(got) == len(cases), (len(got), len(cases))
    diffs = []
    for cs, want, line in zip(cases, expected, got):
        hand, pruv = line.split('\t')
        if not mutant and hand != want:
            diffs.append(('hand', cs, want, hand))
        if pruv != want:
            diffs.append(('pruv', cs, want, pruv))
    return diffs


MUTANTS = [
    ('fresh_claim_unknown', 'if fresh {\n    return ClaimState::Pending;', 'if fresh {\n    return ClaimState::Unknown;'),
    ('lost_done', '  if string_eq(saved, "done") {\n    return ClaimState::Done;\n  }\n', ''),
    ('lost_failed', '  if string_eq(saved, "failed") {\n    return ClaimState::Failed;\n  }\n', ''),
    ('lost_unknown', '  if string_eq(saved, "unknown") {\n    return ClaimState::Unknown;\n  }\n', ''),
    ('claim_unknown_pending', 'return ClaimState::Unknown;\n  }\n  return ClaimState::Pending;',
     'return ClaimState::Pending;\n  }\n  return ClaimState::Pending;'),
    ('waiting_reads_pending', 'return EventState::Waiting;', 'return EventState::Pending;'),
    ('open_allows_insert', 'return !open_exists;', 'return open_exists;'),
    ('close_skips_single_state', 'return n_states > 0;', 'return n_states > 1;'),
    ('trim_skips_single_close', 'return closed > 0;', 'return closed > 1;'),
    ('trim_on_waiting_update', 'EventState::Closed => { return true; }', 'EventState::Waiting => { return true; }'),
    ('accept_duplicate', 'if !fresh {\n    return None;', 'if !fresh {\n    return Some(1);'),
    ('accept_no_increment', 'return Some(n + 1);', 'return Some(n);'),
    ('first_accept_zero', 'None => { return Some(1); }', 'None => { return Some(0); }'),
    ('unused_day_one', 'Some(n) => { return n; }\n    None => { return 0; }', 'Some(n) => { return n; }\n    None => { return 1; }'),
    ('used_count_zeroed', 'Some(n) => { return n; }', 'Some(n) => { return 0; }'),
    ('answer_pending', 'EventState::Waiting => { return true; }', 'EventState::Pending => { return true; }'),
]
VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved',
                'decreases', 'call_requires', 'overflow'}


def run_mutants(g, args, cases, expected):
    source = ROOT.read_text()
    start, end = (int(x) if x else None for x in args.mutants.split(':'))
    results = []
    failed = False
    for name, old, new in MUTANTS[start:end]:
        path = WORK / 'mutants' / name / 'root.pruv'
        path.parent.mkdir(parents=True, exist_ok=True)
        path.write_text(source.replace(old, new, 1))
        exe, error = build(g, args, 'rust', 'mut_' + name, path)
        if error:
            codes = {e.get('code') for e in error} if isinstance(error, list) else set()
            killed = not args.no_verify and bool(codes) and codes <= VERIFY_CODES
            status = f'verifier rejected ({error})' if killed else f'build failed ({error})'
        else:
            diffs = compare(exe, cases, expected, mutant=True)
            killed = bool(diffs)
            status = f'detected ({len(diffs)} cases)' if killed else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        failed |= not killed
        print(f'{name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2) + '\n')
    return failed


def declarations(source):
    """(types, functions) of a file: names, variants, parameter names and result types, in order."""
    types = [(name, re.findall(r'\w+', body))
             for name, body in re.findall(r'^pub enum (\w+)\s*\{([^}]*)\}', source, re.M)]
    functions = []
    for name, params, result in re.findall(r'^(?:pub )?fn (\w+)\(([^)]*)\)\s*->\s*(Option<\w+>|\w+)', source, re.M):
        params = [tuple(x.strip() for x in p.split(':')) for p in params.split(',') if p.strip()]
        functions.append((name, [(n, t.replace('&', '')) for n, t in params], result))
    return types, functions


def check_structure():
    source = ROOT.read_text()
    pruv = declarations(source)
    hand = declarations(HAND.read_text())
    assert pruv == hand, (pruv, hand)
    assert len(pruv[0]) == 2 and len(pruv[1]) == 9, (len(pruv[0]), len(pruv[1]))
    assert len(re.findall(r'^(?:pub )?fn ', source, re.M)) == len(pruv[1])
    print(f'structure: {len(pruv[1])} fns, {len(pruv[0])} types, 0 differences', flush=True)
    for name, old, _ in MUTANTS:
        assert source.count(old) == 1, name


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=6000)
    parser.add_argument('--rounds', type=int, default=11)
    parser.add_argument('--cells', default='claim,plan,M')
    parser.add_argument('--lair-copy', type=Path, default=None)
    parser.add_argument('--no-verify', action='store_true')
    parser.add_argument('--mutants', default=':', metavar='A:B')
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.random < 0 or args.rounds < 1 or not set(cells) <= {'claim', 'plan', 'M'}:
        parser.error('expected --random >= 0, --rounds >= 1 and cells from claim,plan,M')
    if not re.fullmatch(r'(?:-?\d+)?:(?:-?\d+)?', args.mutants):
        parser.error('--mutants must be a slice A:B')

    check_structure()
    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    c = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(c)
    g, _ = c.configure(WORK)
    failed = False
    do_cases = args.only in (None, 'cases')
    do_perf = args.only in (None, 'perf')
    do_mutants = args.only in (None, 'mutants')
    if do_cases or do_mutants:
        cases, expected = judged_cases(args)
    if do_cases or do_perf:
        for _, backend in c.PAIRS:
            exe, error = build(g, args, backend, f'rs_{backend}')
            if error:
                print(f'rs/{backend}: compile failed: {error}')
                failed = True
                continue
            if do_cases:
                diffs = compare(exe, cases, expected)
                print(f'rs/{backend}: {len(cases)} cases {dict(Counter(f for f, _ in cases))}, '
                      f'{len(diffs)} differences')
                for diff in diffs[:10]:
                    print('  DIFF', diff)
                failed |= bool(diffs)
            if do_perf:
                for cell in cells:
                    result = subprocess.run([str(exe), 'perf', str(args.rounds), cell], check=True,
                                            capture_output=True, text=True, timeout=300)
                    hand, pruv = map(json.loads, result.stdout.splitlines())
                    assert hand['check'] == pruv['check'], (backend, cell)
                    ratio = pruv['median_ns'] / max(1, hand['median_ns'])
                    print(f'rs/{backend} {cell}: {ratio:.3f}x Pruv/hand; hand={hand}; pruv={pruv}')
    if do_mutants:
        failed |= run_mutants(g, args, cases, expected)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
