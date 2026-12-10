"""Rewind and restore gates against the pinned Lair reader."""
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
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
COMMIT = '16373fdf'
ROOT = HERE / 'root.pruv'
MANIFEST = HERE / 'pruv.json'
HAND = HERE / 'hand/rewindgate.rs'
SOURCES = [
    ('src/shared/contracts.ts', 2740, [472, 671],
     'eb206ac72cc1c6c450d1e7cd2a623182da789a42afb25c4decca4e6893de4c0e'),
    ('src/backend/requests/common.ts', 78, [71],
     'ca935de1282472c4420fee064a9bb098739c3b78b79b35ad2aff548b664ab438'),
    ('src/backend/inputs/common.ts', 123,
     [22, 28, 29, 39, 42, 89, 90, 91, 94, 97, 98, 100, 107, 115, 119, 123],
     '292f0bd8f750d0d07dbcb760d831c016c65f11961a396d30532fa2c9b134f247'),
    ('src/backend/inputs/rewind.ts', 121, [1, *range(5, 122)],
     'ba5db77d05bffa9bc6e963afe607e036ff1f6ad5889a1ef201c92d9323d6aa83'),
]
MUTANTS = [
    ('ids_cap', 'pub fn ids_max() -> i64 { return 100; }', 'pub fn ids_max() -> i64 { return 101; }'),
    ('request_min', 'if len(s) < 8 ||', 'if len(s) < 7 ||'),
    ('overwrite_nul', 'if c == 0 { return false; }', 'if c == 1 { return false; }'),
    ('send_kind', 'if (kind != 1 && kind != 2 && kind != 3) ||', 'if (kind != 0 && kind != 1 && kind != 2 && kind != 3) ||'),
    ('whole_with_input', 'kind == 0 && !input_present && start_op_state == 0);',
     'kind == 0 && start_op_state == 0);'),
    ('plan_apply', 'if !has_turn && !has_op && has_apply { return 3; }',
     'if !has_turn && !has_op && has_apply { return 2; }'),
    ('unknown_kept', 'return unknown && !trashed;', 'return unknown;'),
    ('reason_over', 'if units + size > reason_max()', 'if units + size > reason_max() + 1'),
]
UUID = 'abcdef12-abcd-1234-ABCD-0123456789ab'
REQ = 'Ab.c_123'
HASH = 'a0' * 32


def invoke(argv, timeout=300):
    result = subprocess.run([str(arg) for arg in argv], capture_output=True, text=True, timeout=timeout)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} ({result.returncode})\n{result.stdout[-3000:]}{result.stderr[-3000:]}')
    return result.stdout


def source_copy(lair_copy):
    valibot = next((p / 'node_modules/valibot/dist/index.mjs'
                    for p in (lair_copy, LAIR) if p and (p / 'node_modules/valibot/dist/index.mjs').is_file()), None)
    if valibot is None:
        raise RuntimeError('valibot/dist/index.mjs missing in --lair-copy and the Lair checkout')
    parts = [f'import * as v from {json.dumps(valibot.resolve().as_uri())};\n']
    # Only these pinned lines are brought into the light-weight oracle module.
    for name, count, selected, digest in SOURCES:
        data = (lair_copy / name).read_text(encoding='utf-8') if lair_copy else invoke(
            ['git', '-C', LAIR, 'show', f'{COMMIT}:{name}'])
        lines = data.splitlines()
        excerpt = ''.join(lines[i - 1] + '\n' for i in selected)
        if len(lines) != count or hashlib.sha256(excerpt.encode()).hexdigest() != digest:
            raise RuntimeError(f'Lair {COMMIT}: pinned source mismatch in {name}')
        parts.append(excerpt)
    parts.extend([
        'type BranchKind = typeof BRANCH_KINDS[number];\n',
        'type EngineId = string; type BranchInput = unknown; type InputReaders<T> = unknown;\n',
    ])
    out = WORK / 'lair.ts'
    out.write_text('\n'.join(parts), encoding='utf-8')
    print(f'Lair {COMMIT}: {sum(len(s[2]) for s in SOURCES)} pinned lines', flush=True)
    return out


def repeated(n, value):
    return {'$repeat': [n, value]}


def text(ch, n, tail=''):
    return {'$text': [ch, n, tail]}


def fixtures(seed, count):
    rng = random.Random(seed)
    b = dict(sessionId=UUID, atTurnId=UUID, branchKind='edit', requestId=REQ)
    p = dict(sessionId=UUID)
    r = dict(sessionId=UUID, turnId=UUID, opId=UUID, requestId=REQ, planHash=HASH, overwrite=[])
    t = dict(opId=UUID, results=[])
    singles = [
        None, [], {}, {'text': None}, {'attachments': 1}, {'attachments': False},
        {'text': '', 'send': {}}, {'attachments': True, 'send': {}}, {'send': []}, {'send': None},
        {'send': {'allowMissing': False, 'check': False, 'text': None}},
        {'send': {'check': False, 'text': None}},
        {'send': {'text': None, 'extra': False}}, {'send': {'extra': False, 'attachmentIds': None}},
        {'send': {'attachmentIds': None, 'approvePlan': False}}, {'send': {'approvePlan': False}},
        {'send': {'allowMissing': True, 'check': True, 'approvePlan': True}},
        {'send': {'text': '', 'extra': '', 'attachmentIds': []}},
        {'send': {'attachmentIds': [UUID, UUID.upper()]}},
        {'send': {'attachmentIds': [UUID, UUID.replace('-', '_', 1)]}},
        {'send': {'attachmentIds': [UUID, 1]}},
        {'send': {'attachmentIds': {'$holes': 3}}},
        {'send': {'attachmentIds': {'$holes': 101}}},
    ]
    for n in (99, 100, 101):
        singles.append({'send': {'attachmentIds': repeated(n, UUID)}})
    for bound in (49999, 50000, 50001):
        for value in (text('한', bound), text('😀', bound // 2, 'x' if bound % 2 else '')):
            singles.extend([{'text': value}, {'send': {'text': value}}, {'send': {'extra': value}}])
    for kind in ('rewind', 'edit', 'regenerate', 'compare', 'other', None):
        yield 'branch-create', dict(b, branchKind=kind)
        for value in singles:
            yield 'branch-create', dict(b, branchKind=kind, input=value)
        for overrides in (
            {'whole': True}, {'whole': False}, {'whole': 'true'}, {'whole': True, 'input': {}},
            {'whole': True, 'startOp': UUID}, {'startOp': False}, {'startOp': 'bad'},
            {'engine': 'codex'}, {'engine': 'invalid'}, {'model': 'a/b:v1'}, {'model': '/bad'},
            {'effort': None}, {'effort': 'high'}, {'effort': ''}, {'effort': 'x' * 41},
            {'sessionId': False}, {'atTurnId': UUID + 'a'}, {'sessionId': UUID.upper()},
        ):
            yield 'branch-create', dict(b, branchKind=kind, **overrides)
    for selections in product((None, UUID, 'invalid'), repeat=3):
        yield 'restore-plan', {**p, **{key: value for key, value in zip(
            ('turnId', 'opId', 'applyTurnId'), selections) if value is not None}}
    yield 'restore-plan', dict(p, turnId=None)
    yield 'restore-plan', dict(p, sessionId='bad', turnId=UUID)

    restore_overrides = [
        {'overwrite': None}, {'overwrite': {}}, {'overwrite': ['']}, {'overwrite': ['ok', 'a\0b']},
        {'overwrite': ['ok', False]}, {'overwrite': {'$holes': 2}}, {'overwrite': {'$holes': 5001}},
        {'sessionId': None}, {'turnId': 'bad'}, {'opId': 0}, {'apply': True}, {'apply': False},
    ]
    for n in (7, 8, 200, 201):
        restore_overrides.append({'requestId': 'z' * n})
        yield 'branch-create', dict(b, requestId='z' * n)
    restore_overrides.extend({'requestId': x} for x in ('abcdefgh!', 'abcdefgh\n', 'abcdéefg', 'A.b_c-12'))
    restore_overrides.extend({'planHash': x} for x in ('a' * 63, HASH, 'a' * 65, 'A' * 64, 'g' * 64))
    restore_overrides.extend({'overwrite': repeated(n, 'a')} for n in (4999, 5000, 5001))
    paths = [text('é', n) for n in (4095, 4096, 4097)]
    paths += [text('😀', n, tail) for n, tail in ((2047, '한'), (2048, ''), (2048, '한'))]
    restore_overrides.extend({'overwrite': [path]} for path in paths)
    for kind in ('restore-run', 'restore-undo'):
        yield kind, r
        for override in restore_overrides:
            yield kind, dict(r, **override)

    for path in ['', '\0', None, *paths]:
        yield 'restore-trashed', dict(t, results=[dict(path=path, trashed=False)])
    for value in (None, {}, [None], [False], [dict(path='p')], {'$holes': 9}, {'$holes': 5001}):
        yield 'restore-trashed', dict(t, results=value)
    for n in (4999, 5000, 5001):
        yield 'restore-trashed', dict(t, results=repeated(n, dict(path='p', trashed=True)))
    yield 'restore-trashed', dict(t, opId='invalid')
    yield 'restore-trashed', dict(t, results=[{'$arrayObject': dict(path='p', trashed=True)}])
    reasons = ['', 'ok', None, 17]
    reasons.extend(text(ch, n) for ch in 'xé한' for n in (499, 500, 501))
    reasons.extend(text('😀', n, tail) for n, tail in ((249, 'x'), (249, 'x😀'), (250, ''), (251, '')))
    for reason, trashed, unknown in product(reasons, (False, True), (True, False, None)):
        yield 'restore-trashed', dict(t, results=[dict(path='p', trashed=trashed, unknown=unknown, reason=reason)])
    for _ in range(count):
        kind = rng.choice(('branch-create', 'restore-plan', 'restore-run', 'restore-undo', 'restore-trashed'))
        if kind == 'branch-create':
            value = rng.choice(singles)
            data = dict(b, branchKind=rng.choice(('rewind', 'edit', 'regenerate', 'compare')), input=value)
            if rng.random() < .35:
                data.update(rng.choice(({'whole': True}, {'engine': 'claude'}, {'effort': None}, {'model': 42})))
        elif kind == 'restore-plan':
            data = dict(p, **{key: rng.choice((UUID, 'invalid', None)) for key in (
                'turnId', 'opId', 'applyTurnId') if rng.random() < .4})
        elif kind == 'restore-trashed':
            data = dict(t, results=[dict(path=rng.choice(('', 'p', '\0', True)), trashed=rng.choice((True, False, 0)),
                                         reason=text(rng.choice('xé한😀'), rng.randrange(260, 520)),
                                         **rng.choice(({}, {'unknown': True}))) for _ in range(rng.randrange(4))])
        else:
            data = dict(r, overwrite=rng.choices(('', 'x', '한', '😀', '\0', 7), k=rng.randrange(8)),
                        **rng.choice(({}, {'apply': True}, {'apply': False})))
        yield kind, data


def check_structure():
    pruv = ROOT.read_text()
    pruv = re.sub(r"^pub pred fn [\s\S]*?^\}\n", "", pruv, flags=re.M)
    pruv = re.sub(r"^\s*assert .*;\n", "", pruv, flags=re.M)
    pruv = re.sub(r'^[ \t]*(?:ensures|requires|invariant|decreases) [^\n]+(?:\n {6}&& [^\n]+)*$', '', pruv, flags=re.M)
    pruv = (pruv.replace(': str', ': &str').replace(': Vec<String>', ': &Vec<String>')
            .replace('vec_get::<String>(items, i)', '&items[i]')
            .replace('usize(array_max())', 'array_max() as usize')
            .replace('i64(i)', 'i as i64')
            )
    pruv = re.sub(r'\bs\[i\]', 's.as_bytes()[i]', pruv)
    pruv = re.sub(r'len\((\w+)\)', r'\1.len()', pruv)
    if pruv.split() != HAND.read_text().split():
        raise RuntimeError('hand/Pruv structure differs')
    print('structure: 0 differences in signatures and bodies (language syntax and contracts normalized)', flush=True)


def compile_lane(g, backend, tag, root=ROOT):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    manifest = root.with_name("pruv.json")
    if root != ROOT:
        manifest.write_bytes(MANIFEST.read_bytes())
    sol = g.compile_pruv('rs', str(root), str(out), backend, ('--manifest', str(manifest)))
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, error = g.build_llvm_objects(sol['ll'], 'rewindgate', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@HAND@', str(HAND)).replace('@SOL@', sol['rs']))
    exe = out / 'runner'
    invoke([g.RUSTC, '-O', '--edition', '2021', harness, '-o', exe, *extra])
    return exe, None


def differences(exe, wire, expected, mutant=False):
    output = invoke([exe, 'cases', wire]).splitlines()
    if len(output) != len(expected):
        raise RuntimeError(f'{len(output)} answers for {len(expected)} fixtures')
    return [(i + 1, want, line) for i, (want, line) in enumerate(zip(expected, output))
            if line.split('\t')[1:] != [want] or (not mutant and line.split('\t')[0] != want)]


def run_mutants(g, backend, wire, expected):
    source = ROOT.read_text()
    results = Counter()
    for name, old, new in MUTANTS:
        if source.count(old) != 1:
            raise RuntimeError(f'mutant anchor must be unique: {name}')
        tag = f'{backend}_mut_{name}'
        out = WORK / tag
        out.mkdir(exist_ok=True)
        mutant = out / 'root.pruv'
        mutant.write_text(source.replace(old, new))
        exe, errors = compile_lane(g, backend, tag, mutant)
        if errors:
            if isinstance(errors, list) and all(e.get('stage') == 'verify' for e in errors):
                status = 'rejected'
                detail = ', '.join(e.get('code', '?') for e in errors)
            else:
                status, detail = 'unverified', str(errors)
        else:
            ds = differences(exe, wire, expected, mutant=True)
            status, detail = ('detected' if ds else 'survived'), f'{len(ds)} differing cases'
        results[status] += 1
        print(f'rs/{backend} mutant {name}: {status} ({detail})', flush=True)
    print(f'rs/{backend} mutants: {results["rejected"] + results["detected"]}/{len(MUTANTS)} killed, '
          f'{results["survived"]} surviving, {results["unverified"]} unverified', flush=True)
    return bool(results['survived'] or results['unverified'])


def main():
    ap = argparse.ArgumentParser(description=__doc__)
    ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
    ap.add_argument('--seed', type=int, default=1)
    ap.add_argument('--random', type=int, default=3000)
    ap.add_argument('--rounds', type=int, default=7)
    ap.add_argument('--lair-copy', type=Path)
    ap.add_argument('--cells', default='M,L')
    args = ap.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or set(cells) - {'M', 'L'}:
        ap.error('expected --rounds >= 1, --random >= 0 and --cells M,L or a single cell')

    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    check_structure()
    if args.only != 'perf':
        cases = WORK / 'fixtures.jsonl'
        cases.write_text(''.join(json.dumps(case, ensure_ascii=False) + '\n'
                                 for case in fixtures(args.seed, args.random)), encoding='utf-8')
        wire = WORK / 'cases.txt'
        invoke(['node', HERE / 'judge.mjs', source_copy(args.lair_copy), cases, wire])
        judged = [line.split('\t') for line in wire.read_text().splitlines()]
        expected = [row[1] for row in judged]
        counts = Counter(kd for _, _, label in judged for kd in label.split('+') if kd != '-')
        print(f'Node judge: {len(expected)} cases, seed {args.seed}, known differences {dict(counts)}', flush=True)

    spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    g, _ = common.configure(WORK)
    failed = False
    for _, backend in common.PAIRS:
        try:
            exe, errors = compile_lane(g, backend, f'rs_{backend}')
            if errors:
                raise RuntimeError(str(errors))
            print(f'rs/{backend}: verified and compiled', flush=True)
            if args.only in (None, 'cases'):
                ds = differences(exe, wire, expected)
                print(f'rs/{backend}: {len(expected)} cases, {len(ds)} unexplained differences', flush=True)
                for i, want, got in ds[:8]:
                    print(f'  fixture {i} expected {want[:90]} got {got[:90]}')
                failed |= bool(ds)
            if args.only in (None, 'mutants'):
                failed |= run_mutants(g, backend, wire, expected)
            if args.only in (None, 'perf'):
                for cell in cells:
                    hand, pruv = [tuple(map(float, line.split())) for line in
                                  invoke([exe, 'perf', args.rounds, cell]).splitlines()]
                    print(f'rs/{backend} {cell} smoke: hand {hand[0]:.0f} ns, Pruv {pruv[0]:.0f} ns, '
                          f'ratio {pruv[0] / max(1, hand[0]):.3f}x, allocs Pruv/hand {pruv[1]:g}/{hand[1]:g}',
                          flush=True)
        except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
            print(f'rs/{backend}: {error}', file=sys.stderr, flush=True)
            failed = True
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
