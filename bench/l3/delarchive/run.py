"""Check the delegation archive port against pinned Lair source."""
import argparse
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import subprocess
import sys

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/delarchive.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
PIN = '8bd72631'
FILES = ('src/backend/delegation-texts.ts', 'src/backend/run-record.ts',
         'src/shared/contracts.ts', 'src/backend/store.ts')
MUTANTS = {
    'preview-limit': ('{ return 300; }', '{ return 299; }'),
    'empty-reply': ('if len(reply) != 0 { mask = mask + 1; }',
                    'if len(reply) == 0 { mask = mask + 1; }'),
    'keep-except': ('!string_eq(id, except)', 'string_eq(id, except)'),
    'ignore-storage-error': ('if temporary || storage_error { return move out; }',
                             'if temporary { return move out; }'),
    'read-task-only': ('return has_archived && (mask & 15) != 0;',
                       'return has_archived && mask != 0;'),
    'wrong-task-mark': ('if (mask & 16) != 0 || (prior & 8) != 0 { out = out + 8; }',
                        'if (mask & 8) != 0 || (prior & 8) != 0 { out = out + 8; }'),
    'first-text-wins': (
        'last = map_insert::<ref str, i64>(move last, vec_get::<String>(att_ids, i), i);',
        'let key: ref str = vec_get::<String>(att_ids, i);\n'
        '            if row_of(last, key, len(att_ids)) < 0 {\n'
        '                last = map_insert::<ref str, i64>(move last, key, i);\n'
        '            }',
    ),
    'drop-correction-turn': ('if len(correction) != 0 && set_contains::<ref str>(turns, correction)',
                             'if len(correction) == 0 && set_contains::<ref str>(turns, correction)'),
}


def command(cmd, *, input=None, check=True, timeout=600):
    return subprocess.run([str(v) for v in cmd], input=input, capture_output=True,
                          text=True, check=check, timeout=timeout)


def check_structure():
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    hand, pruv = (pattern.findall(path.read_text()) for path in (HAND, ROOT))
    print(f'structure: {len(hand)} hand / {len(pruv)} Pruv functions', flush=True)
    if hand != pruv:
        raise RuntimeError(f'function names/order differ: {hand} != {pruv}')


def cases(seed, count):
    def row(id, **fields):
        return dict(id=id, status='completed', deliveredTurnId='done', task='', **fields)

    def world(rows, **changes):
        return dict(dict(rows=rows, active=[{}, {'turnId': ''}, {'turnId': 'live'},
                                           {'turnId': 'skip'}, {'turnId': 'live'}, {'turnId': '한'}],
                         runningDelegations=['held'], before={},
                         sessions=[{'id': 'dup', 'delegations': [{'id': 'old'}]}, {'id': 'empty'},
                                   {'id': 'dup', 'delegations': [{'id': '한'}, {'id': '한'}, {'id': ''}]}]),
                    **({'except': 'skip'} | changes))

    yield world([], active=[], sessions=[])
    tasks = ['', 'a' * 299, 'a' * 300, 'a' * 301, '한' * 300, '한' * 301,
             'a' * 299 + '😀', 'a' * 298 + '😀' + '한', '😀' * 151]
    yield world([dict(row(f'task{i}', archived={}), task=task) for i, task in enumerate(tasks)])
    for options in ({}, {'temporary': True}, {'storageError': True}, {'putFails': True}):
        yield world([
            row('m', archived={'activity': True}, result='now', activity=[],
                write={'attempts': [{'id': 'x', 'reply': 'first'}, {'id': 'y', 'partialReply': 'partial'},
                                    {'id': 'x', 'partialReply': 'last'}, {'id': 'x', 'reply': ''},
                                    {'id': 'z', 'reply': '', 'partialReply': ''}]}),
            row('empty', archived={}, partialResult='now'),
            row('missing', archived={}, result='now'),
            row('held', result='held'),
            row('correction', correctionDeliveredTurnId='live', result='held'),
            row('defined-empty-correction', correctedAt='', correctionDeliveredTurnId='', result='now'),
            row('pending-correction', correctedAt='', result='held'),
            row('archived-task', archived={'task': True}, result='', partialResult=''),
        ], before={'m': {'result': '', 'partialResult': '', 'activity': [],
                         'attempts': {'x': {'reply': '', 'partialReply': 'before'},
                                      'before': {}, 'other': {'reply': 'before'}}},
                   'empty': {'attempts': {}}}, **options)

    rng = random.Random(seed)
    value = [None, '', 'x', '한', 'a\x00b', '🙂']
    statuses = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']
    gate_rows = []
    for status in statuses:
        for flags in range(32):
            for delivered in ('', 'done', 'live'):
                item = row(f'gate{len(gate_rows)}', result='result')
                item.update(status=status, deliveredTurnId=delivered, deliveryCanceled=bool(flags & 1))
                if flags & 2:
                    item['correctedAt'] = ''
                if flags & 4:
                    item['correctionDeliveredTurnId'] = ''
                if flags & 8:
                    item['mainApply'] = {'state': 'scheduled'}
                if flags & 16:
                    item['archived'] = {'task': True}
                gate_rows.append(item)
    yield world(gate_rows)
    for _ in range(count):
        rows, before = [], {}
        for i in range(rng.randrange(8)):
            item = dict(id=f'd{i}', status=rng.choice(statuses), task=rng.choice(tasks))
            for key in ('result', 'partialResult', 'correctedAt', 'deliveredTurnId', 'correctionDeliveredTurnId'):
                pick = rng.choice(value + (['live', 'done'] if key.endswith('TurnId') else []))
                if pick is not None:
                    item[key] = pick
            item['deliveryCanceled'] = rng.randrange(4) == 0
            if rng.randrange(5) == 0:
                item['mainApply'] = {'state': 'scheduled'}
            if rng.randrange(2):
                item['activity'] = [{'id': 'activity'}] * rng.randrange(3)
            if rng.randrange(2):
                item['write'] = {'attempts': [
                    dict({'id': rng.choice(['a', 'b', 'c', '한', ''])},
                         **{key: text for key in ('reply', 'partialReply')
                            if (text := rng.choice(value)) is not None})
                    for _ in range(rng.randrange(7))]}
            if rng.randrange(2):
                item['archived'] = {key: True for key in ('result', 'partialResult', 'activity', 'task')
                                    if rng.randrange(4) == 0}
                if rng.randrange(3):
                    before[item['id']] = {key: rng.choice(value[1:])
                                          for key in ('result', 'partialResult') if rng.randrange(2)}
                    if rng.randrange(2):
                        before[item['id']]['attempts'] = {
                            rng.choice(['a', 'b', '한', '']): {'reply': rng.choice(value[1:])}
                            for _ in range(rng.randrange(4))}
            rows.append(item)
        active = [rng.choice([{}, {'turnId': ''}, {'turnId': 'live'}, {'turnId': '한'}])
                  for _ in range(rng.randrange(7))]
        sessions = [{'id': rng.choice(['s1', 's2', '한', '']),
                     'delegations': [{'id': rng.choice(['d1', 'd2', '', '한'])}
                                     for _ in range(rng.randrange(5))]}
                    for _ in range(rng.randrange(6))]
        yield world(rows, active=active, sessions=sessions, before=before,
                    runningDelegations=[item['id'] for item in rows if rng.randrange(5) == 0],
                    **{'except': rng.choice([None, '', 'live', '한'])},
                    temporary=rng.randrange(15) == 0, storageError=rng.randrange(15) == 0,
                    putFails=rng.randrange(15) == 0)


def prepare(args):
    if args.lair_copy:
        src = Path(args.lair_copy).resolve()
    else:
        src = WORK / 'pinned'
        for file in FILES:
            dst = src / file
            dst.parent.mkdir(parents=True, exist_ok=True)
            dst.write_text(command(['git', '-C', LAIR, 'show', f'{PIN}:{file}']).stdout)
    (WORK / 'cases.json').write_text(json.dumps(list(cases(args.seed, args.random))))
    command(['node', HERE / 'judge.mjs', src, WORK, 'prepare'])
    print(f'Lair excerpts match {PIN}', flush=True)


def configure():
    cargo = shutil.which('cargo') or str(Path.home() / '.cargo/bin/cargo')
    local = WORK / 'target/release/pruvc'
    if 'PRUVC_RS' not in os.environ:
        existing = REPO / 'pruvc-rs/target/release/pruvc'
        if not local.exists() and existing.exists():
            local = existing
        if not local.exists():
            env = dict(os.environ, CARGO_TARGET_DIR=str(WORK / 'target'))
            subprocess.run([cargo, 'build', '--offline', '--release', '--manifest-path',
                            REPO / 'pruvc-rs/Cargo.toml'], env=env, check=True)
        os.environ['PRUVC_RS'] = str(local)
    spec = importlib.util.spec_from_file_location('l3_common', HERE.parent / 'supervisor/common.py')
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)
    return common.configure(WORK)[0]


def harness(g, path, solution, extra=(), hand_only=False):
    path.mkdir(parents=True, exist_ok=True)
    main = path / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text()
                    .replace('@HAND@', str(HAND)).replace('@SOL@', str(solution)))
    exe = path / 'runner'
    rustc = g.RUSTC if g else (shutil.which('rustc') or Path.home() / '.cargo/bin/rustc')
    cmd = [rustc, '-O', '--edition', '2021', main, '-o', exe, *extra]
    if hand_only:
        cmd.extend(['--cfg', 'hand_only'])
    command(cmd)
    return exe


def build(g, backend, path, root=ROOT, manifest=MANIFEST):
    path.mkdir(parents=True, exist_ok=True)
    compiled = g.compile_pruv('rs', str(root), str(path), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        return None, compiled['errors'] or compiled['stderr']
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'delarchive', str(path))
        if error:
            raise RuntimeError(error)
    return harness(g, path, compiled['rs'], extra), None


def compare(exe, lanes):
    output = exe.parent / 'answers.txt'
    output.write_text(command([exe, 'cases'], input=(WORK / 'cases.txt').read_text()).stdout)
    results = []
    for lane in lanes:
        judge = command(['node', HERE / 'judge.mjs', '-', WORK, 'check', output, lane], check=False)
        print(('hand' if lane == 0 else 'Pruv') + ': ' + (judge.stderr if judge.returncode else judge.stdout).strip(), flush=True)
        results.append(judge.returncode == 0)
    return all(results)


def mutants(g, backend, path):
    killed = 0
    source = ROOT.read_text()
    for name, (old, new) in MUTANTS.items():
        assert source.count(old) == 1, name
        folder = path / name
        folder.mkdir(parents=True, exist_ok=True)
        root, manifest = folder / 'root.pruv', folder / 'pruv.json'
        root.write_text(source.replace(old, new))
        shutil.copyfile(MANIFEST, manifest)
        exe, error = build(g, backend, folder, root, manifest)
        rejected = isinstance(error, list) and any(e.get('stage') == 'verify' for e in error)
        if error and not rejected:
            raise RuntimeError(f'{name}: unexpected compiler failure: {error}')
        dead = rejected or not compare(exe, [1])
        killed += dead
        print(f'rs/{backend} {name}: ' + ('verifier' if rejected else 'cases' if dead else 'SURVIVED'))
    print(f'rs/{backend}: {killed}/{len(MUTANTS)} mutants killed')
    return killed == len(MUTANTS)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
    parser.add_argument('--lair-copy', help='directory containing the pinned src/ files')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=500)
    parser.add_argument('--rounds', type=int, default=7)
    parser.add_argument('--cells', default='pick:2000:500:1000,movable:1:2:100000,merge_mask:50:0:10000',
                        help='comma-separated name:rows:running:repetitions')
    args = parser.parse_args()
    check_structure()
    if args.only == 'structure':
        return 0
    WORK.mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK)
    run_cases = args.only in (None, 'cases')
    run_mutants = args.only in (None, 'mutants')
    run_perf = args.only in (None, 'perf')
    if run_cases or run_mutants:
        prepare(args)
        print('Standalone Rust reference', flush=True)
        if not compare(harness(None, WORK / 'hand', HAND, hand_only=True), [0]):
            return 1
    g = configure()
    ok = True
    for backend in ('rust', 'llvm'):
        path = WORK / backend
        try:
            exe, error = build(g, backend, path)
            if error:
                print(f'rs/{backend}: {error}')
                ok = False
                continue
            print(f'rs/{backend}: verified and built', flush=True)
            if run_cases or run_mutants:
                if not compare(exe, [0, 1]):
                    ok = False
                    continue
            if run_mutants:
                ok &= mutants(g, backend, path / 'mutants')
            if run_perf:
                for cell in args.cells.split(','):
                    name, n, running, calls = cell.split(':')
                    print(command([exe, 'perf', name, args.rounds, n, running, calls], timeout=1800).stdout.strip())
        except subprocess.CalledProcessError as exc:
            print(f'rs/{backend}: {exc.stderr}', file=sys.stderr)
            ok = False
        except (RuntimeError, subprocess.TimeoutExpired) as exc:
            print(f'rs/{backend}: {exc}', file=sys.stderr)
            ok = False
    return int(not ok)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except subprocess.CalledProcessError as exc:
        sys.exit(exc.stderr or str(exc))
