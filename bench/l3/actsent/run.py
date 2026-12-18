"""LMAP-WG differential cases, mutation checks, and performance smoke (Lair src/backend/app-actions.ts readSentFrom /
readRoot, unattendedScreen / deliveryOnly, leanResultOf, limitedWithMergeNextStep over limited / clipBytes, sawExternal
and outcomeDetailI18n with isWireText)."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = '3a86c2288'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
ACTIONS = 'src/backend/app-actions.ts'
CORE = 'src/shared/core-types.ts'
WIRE = 'src/shared/i18n/wire.ts'
# (path, first, last, sha256, prefix, suffix): the judged lines.
RANGES = [
    (CORE, 33, 33, '47b9d961ca3526658f5269f91b34d38def8ec730a85d8be647b410fd0a602e34', '', ''),       # REMOTE_AI_TITLE_MAX
    (WIRE, 39, 46, '1c2dd68b0b31ac41fd216d21eef0867d2706216003959dfe76bb4a3b399073be', '', ''),       # isWireText
    (ACTIONS, 243, 243, 'e422290306044f41c280d4c07a818dd77f025bb968bdc4bc7e35c20263feab8d', '', ''),  # ID
    (ACTIONS, 299, 299, '087de5c8a6de64fcff5913d8fea87de4befb739f42125ba122098b41d46a5cd7', '', ''),  # isRecord
    (ACTIONS, 326, 337, '7d12862a7b40f20e297b392203b99f17fff84f7aa0397577ff80a9d3f57d032b', '', ''),  # readRoot
    (ACTIONS, 339, 352, '795ec6b99d6d3acf2ac11f7535a48692b78f0a6caba6eeae6f2e9533b94b367c', '', ''),  # readSentFrom
    (ACTIONS, 365, 367, '48188f328de7646fff561b9a1d2a144efaaf69e3f73b2b631f1563e615da4a9c', '', ''),  # deliveryOnly
    (ACTIONS, 370, 372, '9b97feb95b410ce77e56b2c7f8f17790d60e3aa80840d2c17f4591b775e45dea', '', ''),  # unattendedScreen
    (ACTIONS, 384, 384, 'b41ac90af459aa4d71bb1407b0f8e0afbb606ceb79f746d5e63fc4fc490e1c01', '', ''),  # LEAN
    (ACTIONS, 416, 420, '98b77df2353c2879ffbbbe040e4454e8b1c2e76313510f12574c0a3f92c660de', '', ''),  # leanResultOf
    (ACTIONS, 756, 760, '76a11640b908301d83bf87d6782ec4e3e29433a7def54109ff5eee9a35d2aadc', '', ''),  # clipBytes
    (ACTIONS, 766, 777, 'c6601b274c0227a85e348fcb789f380cab10963d96cd31e897b041d368c9017c', '', ''),  # limited
    (ACTIONS, 857, 860, '0e3278cac0a151e802a16e4e032dd0adba9489acb81d3ec9b0c97d2582c2c3e1', '', ''),  # limitedWithMergeNextStep
    (ACTIONS, 871, 875, 'e9e8ac9cba4e35513857cbce26993d639922f3789516d47ab678af7f2bab467b', '', ''),  # sawExternal
    (ACTIONS, 952, 955, 'c9f5e0b31e858ccf8ca05012f554e5c73bf8cf0a9b3b4bfcb964977d0cbc6a92', '', ''),  # outcomeDetailI18n
]
# Host stubs before the judged lines (the case passes the redacted guide text as `language`) and the exports after them.
STUBS = 'const mergeGuide = (language: string) => language;'
GLUE = 'export { limited, limitedWithMergeNextStep, sawExternal, outcomeDetailI18n };'

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/actsent.rs'),
}


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    files = {}
    blocks = [STUBS]
    for path, first, last, digest, prefix, suffix in RANGES:
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append('\n'.join(part for part in (prefix, text, suffix) if part))
    blocks.append(GLUE)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


APPROVAL = ['command', 'file-change', 'question', 'elicitation', 'browser-origin', 'browser-handoff', 'browser-action',
            'mcp-tool', 'app-action']
STATUS = ['pending', 'accepted', 'declined', 'expired']
NO_IMAGE = ['external', 'user-tab', 'human', 'limit', 'dialog', 'closed', 'changed', 'failed']
ACTIVITY = ['note', 'reasoning', 'plan', 'command', 'file-change', 'tool', 'web-search', 'image', 'agent', 'notice']
# JS trim() whitespace and near misses (U+200B and U+180E are not whitespace in JS).
SPACES = [' ', '\t', '\n', '\r', '\v', '\f', ' ', ' ', ' ', ' ', ' ', ' ', ' ',
          ' ', '　', '﻿']
NOT_SPACES = ['​', '᠎', 'x', '\u0085', '가']
EMOJI = '\U0001F600'


def units(n, tail=''):
    """A text of n UTF-16 units ending with `tail` (an emoji counts 2)."""
    return 'a' * (n - len(tail.encode('utf-16-le')) // 2) + tail


def ident(rng):
    pick = rng.randrange(12)
    if pick == 0:
        return ''
    if pick == 1:
        return rng.choice(['_a', '-a', 'a b', 'a.b', 'é', 'aа', 'a/b', '0', 'Z_-9'])
    if pick == 2:
        return 'a' * rng.choice([127, 128, 129])
    if pick == 3:
        return rng.choice([5, None, ['a'], {'a': 1}])
    alphabet = 'abcXYZ019_-'
    first = rng.choice('aZ9')
    return first + ''.join(rng.choice(alphabet) for _ in range(rng.randrange(0, 12)))


def flag(rng):
    return rng.choice([True, True, False, 'true', 1, None])


def some(rng, depth=0):
    pick = rng.randrange(9 if depth < 3 else 6)
    if pick == 0:
        return None
    if pick == 1:
        return rng.choice([True, False])
    if pick == 2:
        return rng.choice([0, 1, -1, 7, 2.5, -0.0, 10 ** 21, 123456789, 1e-7])
    if pick in (3, 4, 5):
        return rng.choice(['', 'a', 'x"y', 'b\\c', '\n\t\u0001', '한글', EMOJI, 'é' * 3, ' ', '</'])
    if pick in (6, 7):
        return {rng.choice(['a', 'b', 'id', '1', '01', 'ok', 'k"', '키']): some(rng, depth + 1) for _ in range(rng.randrange(4))}
    return [some(rng, depth + 1) for _ in range(rng.randrange(4))]


def root(rng):
    pick = rng.randrange(10)
    if pick == 0:
        return rng.choice([None, [], 'local', 5, {}, {'via': 'ai'}, {'via': 'Local'}, {'via': 1}])
    if pick < 4:
        value = {'via': 'local'}
        for key in ('scheduled', 'remoteRun', 'deviceId'):
            if rng.random() < 0.5:
                value[key] = flag(rng) if key != 'deviceId' else 'd'
        return value
    value = {'via': 'remote'}
    if rng.random() < 0.95:
        value['deviceId'] = rng.choice(['d', 'dev-1', '', units(200), units(201), units(200, EMOJI), units(201, EMOJI),
                                        5, None, 'é' * 150, '기기'])
    if rng.random() < 0.5:
        value['deviceName'] = rng.choice(['', 'PC', units(200), units(201), units(200, EMOJI), None, 3, ['x'], '집 컴퓨터'])
    if rng.random() < 0.6:
        value['ai'] = rng.choice([{}, None, [], 'x', 1, {'sessionTitle': 't'}, {'sessionTitle': units(120)},
                                  {'sessionTitle': units(121)}, {'sessionTitle': units(120, EMOJI)},
                                  {'sessionTitle': units(121, EMOJI)}, {'sessionTitle': 5}, {'sessionTitle': None},
                                  {'sessionTitle': '', 'x': 1}, {'other': 'y'}])
    if rng.random() < 0.2:
        value['scheduled'] = True
    if rng.random() < 0.2:
        rng_keys = list(value.items())
        rng.shuffle(rng_keys)
        value = dict(rng_keys)
    return value


def sender(rng):
    if rng.random() < 0.45:
        return root(rng)
    value = {'via': 'ai', 'sessionId': ident(rng), 'turnId': ident(rng), 'chainId': ident(rng),
             'chainCount': rng.choice([1, 2, 17, 999999, 1000000, 1000001, 0, -1, 1.5, '1', None, 10 ** 21, 2.0,
                                       12345678901234567890, 3]),
             'root': root(rng)}
    if rng.random() < 0.5:
        value['sessionTitle'] = rng.choice(['', 'title', units(500), units(501), units(500, EMOJI), units(501, EMOJI),
                                            None, 5, '세션 "제목"\n'])
    for key in ('sessionId', 'turnId', 'chainId', 'chainCount', 'root'):
        if rng.random() < 0.03:
            del value[key]
    if rng.random() < 0.3:
        items = list(value.items())
        rng.shuffle(items)
        value = dict(items)
    return value


def lean(rng):
    if rng.random() < 0.1:
        return some(rng)
    value = {}
    keys = ['__leanSnapshot', 'session', 'ok', 'sessionId', 'title', '1', '10', '01', 'a', '키', 'x"y']
    rng.shuffle(keys)
    for key in keys:
        if rng.random() < 0.4:
            value[key] = some(rng)
    if rng.random() < 0.8:
        value['__leanSnapshot'] = rng.choice([True, True, True, False, 'true', 1, None])
    if rng.random() < 0.8:
        value['session'] = rng.choice([None, {}, [], 'abc', 5, {'id': 'abc'}, {'id': ''}, {'id': 0}, {'id': 1},
                                       {'id': '0'}, {'id': False}, {'id': True}, {'id': None}, {'id': []},
                                       {'id': {}}, {'id': -0.0}, {'id': 0.5}, {'title': 'x'}, {'id': '세션'}])
    return value


def extra(rng):
    out = {}
    for _ in range(rng.randrange(3)):
        out[rng.choice(['outcome', 'a', 'b', 'nextStep', '키', 'k"\\'])] = some(rng)
    return out


def merge_case(rng, value=None, bytes_=None, attach=None):
    value = some(rng) if value is None else value
    attach = rng.random() < 0.6 if attach is None else attach
    size = len(json.dumps(value, ensure_ascii=False, separators=(',', ':')).encode())
    if bytes_ is None:
        bytes_ = rng.choice([0, 1, 10, 40, 41, 51, 60, 80, 100, 200, size - 1, size, size + 1, rng.randrange(size + 2)])
    if attach and isinstance(value, (str, list)) and bytes_ >= size // 2:
        # KD-5: a kept string / array is never spread (the Python size is close to, not equal to, the JS size).
        bytes_ = rng.randrange(max(1, size // 2))
    guide = rng.choice(['', 'Merge now.', 'say "hi"\n\t\\', '합치기 안내 ' + EMOJI, '\u0000\u001f\u007f', ' '])
    return dict(op='M', value=value, bytes=max(0, bytes_), extra=extra(rng), guide=guide, attach=attach)


def turn(rng):
    t = {'prompt': rng.choice([''] * 3 + [''.join(rng.choice(SPACES) for _ in range(rng.randrange(1, 4)))] * 3
                              + [rng.choice(SPACES) + rng.choice(NOT_SPACES) + rng.choice(SPACES), 'hi'])}
    if rng.random() < 0.6:
        t['delivery'] = {'items': []}
    if rng.random() < 0.3:
        t['attachments'] = [{} for _ in range(rng.randrange(3))]
    if rng.random() < 0.6:
        t['approvals'] = [{'kind': rng.choice(APPROVAL), 'status': rng.choice(STATUS)} for _ in range(rng.randrange(4))]
    if rng.random() < 0.6:
        steps = [{'noImage': rng.choice(NO_IMAGE)} if rng.random() < 0.6 else {} for _ in range(rng.randrange(4))]
        t['browser'] = {'steps': steps} if rng.random() < 0.9 else {}
    if rng.random() < 0.6:
        t['activity'] = [{'kind': rng.choice(ACTIVITY)} for _ in range(rng.randrange(4))]
    if rng.random() < 0.6:
        t['steers'] = [{'delivery': [{}] * rng.randrange(3)} if rng.random() < 0.7 else {} for _ in range(rng.randrange(4))]
    return t


def wire_text(rng):
    if rng.random() < 0.15:
        return rng.choice([None, [], 'k', 5, {}, {'key': ''}, {'key': 5}, {'args': {}}])
    value = {'key': rng.choice(['a.b', units(200), units(201), units(200, EMOJI), units(201, EMOJI), '키', 'x"y'])}
    if rng.random() < 0.6:
        value['args'] = rng.choice([None, [], 'x', 1, {}, {'a': 'x', 'b': 1}, {'a': 1.5, 'b': -3}, {'a': True},
                                    {'a': None}, {'a': []}, {'a': {}}, {'a': 'x', 'b': {'c': 1}}, {'n': 10 ** 21}])
    if rng.random() < 0.2:
        value['extra'] = some(rng)
    return value


def outcome(rng):
    if rng.random() < 0.08:
        return some(rng)
    value = {}
    if rng.random() < 0.9:
        value['message'] = rng.choice(['done', '', ' ', '　\n', '​', '﻿', ' x ', 5, None, ['m'], '완료'])
    if rng.random() < 0.9:
        value['messageI18n'] = wire_text(rng)
    if rng.random() < 0.4:
        value['conflicts'] = rng.choice([[], [1], [{}], 'x', {}, {'a': 1}, None, 0, [[]]])
    if rng.random() < 0.3:
        value['ok'] = True
    items = list(value.items())
    rng.shuffle(items)
    return dict(items)


def generate(seed, count):
    rng = random.Random(seed)
    cases = []
    # S: edges of readSentFrom / readRoot.
    for value in [None, [], 'ai', 1, {}, {'via': 'local'}, {'via': 'local', 'scheduled': True, 'remoteRun': True},
                  {'via': 'local', 'scheduled': 'true', 'remoteRun': 1}, {'via': 'remote'}, {'via': 'remote', 'deviceId': ''},
                  {'via': 'remote', 'deviceId': 'd'}, {'via': 'remote', 'deviceId': units(200, EMOJI)},
                  {'via': 'remote', 'deviceId': units(201, EMOJI)}, {'via': 'remote', 'deviceId': 'd', 'deviceName': None},
                  {'via': 'remote', 'deviceId': 'd', 'deviceName': units(200)},
                  {'via': 'remote', 'deviceId': 'd', 'deviceName': units(201)},
                  {'via': 'remote', 'deviceId': 'd', 'ai': {}}, {'via': 'remote', 'deviceId': 'd', 'ai': []},
                  {'via': 'remote', 'deviceId': 'd', 'ai': {'sessionTitle': units(120, EMOJI)}},
                  {'via': 'remote', 'deviceId': 'd', 'ai': {'sessionTitle': units(121, EMOJI)}},
                  {'via': 'remote', 'deviceId': 'd\\"\n', 'deviceName': '\u0000'}]:
        cases.append(dict(op='S', value=value))
    good = {'via': 'ai', 'sessionId': 's1', 'turnId': 't1', 'chainId': 'c1', 'chainCount': 1, 'root': {'via': 'local'}}
    edits = [{}, {'sessionId': 'a' * 128}, {'sessionId': 'a' * 129}, {'turnId': '_x'}, {'chainId': '-x'}, {'chainId': 'Az09_-'},
             {'sessionId': 'a b'}, {'turnId': 'é'}, {'chainId': ''}, {'chainCount': 0}, {'chainCount': 1000000},
             {'chainCount': 1000001}, {'chainCount': 1.5}, {'chainCount': '1'}, {'chainCount': None}, {'chainCount': -3},
             {'chainCount': 10 ** 21}, {'chainCount': 99999999999999999999}, {'sessionTitle': units(500, EMOJI)},
             {'sessionTitle': units(501, EMOJI)}, {'sessionTitle': None}, {'sessionTitle': ''}, {'root': None},
             {'root': {'via': 'ai'}}, {'root': {'via': 'remote', 'deviceId': 'pc', 'ai': {'sessionTitle': 'x'}}},
             {'root': {'via': 'local', 'scheduled': True}}, {'via': 'AI'}]
    for edit in edits:
        cases.append(dict(op='S', value={**good, **edit}))
    del_value = dict(good)
    del del_value['chainCount']
    cases.append(dict(op='S', value=del_value))
    # L: lean snapshots.
    for session in [None, {}, {'id': 'abc'}, {'id': ''}, {'id': 0}, {'id': 1}, {'id': '0'}, {'id': False}, {'id': []},
                    {'id': {}}, 'abc', []]:
        cases.append(dict(op='L', value={'__leanSnapshot': True, 'session': session, 'title': 't'}))
    for value in [None, [], 'x', {}, {'__leanSnapshot': False, 'a': 1}, {'__leanSnapshot': 1}, {'__leanSnapshot': True},
                  {'__leanSnapshot': True, 'ok': False, 'sessionId': 'z', 'session': {'id': 'y'}},
                  {'1': 'a', '__leanSnapshot': True, '01': 'b', 'b': {'c': [1, 2]}}]:
        cases.append(dict(op='L', value=value))
    # M: limits around the text size, both attach modes.
    value = {'items': ['α' * 30, 'b"c' * 10, EMOJI * 5], 'n': 1}
    size = len(json.dumps(value, ensure_ascii=False, separators=(',', ':')).encode())
    for bytes_ in [0, 1, 10, 40, 50, 51, 60, 100, size - 1, size, size + 1]:
        for attach in (False, True):
            cases.append(dict(op='M', value=value, bytes=bytes_, extra={}, guide='g "q"\n', attach=attach))
            cases.append(dict(op='M', value=value, bytes=bytes_, extra={'outcome': {'ok': False, 'message': '줄임'}},
                              guide=EMOJI, attach=attach))
    for value in [None, 5, True, {}, {'nextStep': 'old'}, 'text', ['a']]:
        cases.append(dict(op='M', value=value, bytes=1000 if not isinstance(value, (str, list)) else 1, extra={},
                          guide='guide', attach=True))
    # T: one flag at a time.
    base = {'prompt': '', 'delivery': {'items': []}}
    for edit in [{}, {'prompt': ' 　\n'}, {'prompt': '​'}, {'prompt': 'x'}, {'delivery': None}, {'attachments': []},
                 {'attachments': [{}]}, {'steers': []}, {'steers': [{}]}, {'steers': [{'delivery': []}]},
                 {'steers': [{'delivery': [{}]}, {'delivery': [{}, {}]}]},
                 {'approvals': [{'kind': 'browser-origin', 'status': 'accepted'}]},
                 {'approvals': [{'kind': 'browser-origin', 'status': 'pending'}, {'kind': 'command', 'status': 'accepted'}]},
                 {'browser': {'steps': [{}, {'noImage': 'user-tab'}, {'noImage': 'external'}]}}, {'browser': {}},
                 {'activity': [{'kind': 'web-search'}]}, {'activity': [{'kind': 'tool'}]}]:
        t = {**base, **edit}
        if t.get('delivery') is None:
            t.pop('delivery')
        cases.append(dict(op='T', turn=t))
    # O: outcome detail.
    good_o = {'message': 'm', 'messageI18n': {'key': 'a.b', 'args': {'n': 1, 's': 'x'}}}
    for edit in [{}, {'message': ' '}, {'message': '​'}, {'message': 5}, {'messageI18n': {'key': ''}},
                 {'messageI18n': {'key': units(200, EMOJI)}}, {'messageI18n': {'key': units(201, EMOJI)}},
                 {'messageI18n': {'key': 'k', 'args': None}}, {'messageI18n': {'key': 'k', 'args': []}},
                 {'messageI18n': {'key': 'k', 'args': {'a': True}}}, {'messageI18n': {'key': 'k', 'args': {}}},
                 {'conflicts': []}, {'conflicts': [0]}, {'conflicts': 'x'}, {'conflicts': {'a': 1}}]:
        cases.append(dict(op='O', value={**good_o, **edit}))
    for value in [None, [], 'm', {}]:
        cases.append(dict(op='O', value=value))
    fixed = len(cases)
    makers = [lambda: dict(op='S', value=sender(rng)), lambda: dict(op='L', value=lean(rng)), lambda: merge_case(rng),
              lambda: dict(op='T', turn=turn(rng)), lambda: dict(op='O', value=outcome(rng))]
    for _ in range(count):
        cases.append(rng.choice(makers)())
    return cases, fixed


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data])
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
    print(result.stderr.strip(), flush=True)
    wire = [row.split('\t')[0] + '\n' for row in rows]
    expected = [row.split('\t')[1] for row in rows]
    return cases, expected, wire


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    # (name, piece, unique source text, replacement)
    ('id_length', 'root', 'sp.pos - sp.offset > 128', 'sp.pos - sp.offset > 129'),
    ('id_dash', 'root', 'alnum(c) || c == 95 || c == 45', 'alnum(c) || c == 95'),
    ('id_upper', 'root', '(c >= 65 && c <= 90)', '(c >= 65 && c < 90)'),
    ('chain_max', 'root', 'CHAIN_COUNT_MAX: usize = 1000000;', 'CHAIN_COUNT_MAX: usize = 999999;'),
    ('chain_min', 'root', 'if n < 1 { return None; }', 'if n < 2 { return None; }'),
    ('device_empty', 'root', 'len(device_id) == 0 || !units_within', '!units_within'),
    ('device_name_cap', 'root', 'units_within(name, DEVICE_TEXT_MAX)', 'units_within(name, DEVICE_TEXT_MAX + 1)'),
    ('ai_title_cap', 'root', 'if units_within(t, REMOTE_AI_TITLE_MAX) { ai_title', 'if true { ai_title'),
    ('remote_run_key', 'root', 'get(text, doc, at, "remoteRun")', 'get(text, doc, at, "scheduled")'),
    ('session_title_cap', 'root', 'units_within(title, SESSION_TITLE_MAX)', 'units_within(title, SESSION_TITLE_MAX + 1)'),
    ('attachments', 'root', '\n    && turn.attachment_count == 0;', ';'),
    ('steer_delivery', 'root', '.delivery_count == 0 { return false; }', '.delivery_count == 1 { return false; }'),
    ('origin_status', 'root', 'ApprovalStatus::Accepted', 'ApprovalStatus::Pending'),
    ('step_external', 'root', 'Some(NoImage::External)', 'Some(NoImage::UserTab)'),
    ('web_search', 'root', 'ActivityKind::WebSearch {', 'ActivityKind::Tool {'),
    ('truthy_text', 'root', 'return e - s > 2;', 'return e - s > 1;'),
    ('truthy_zero', 'root', 'text[s] == 48', 'text[s] == 49'),
    ('lean_session', 'root', 'key_is(text, ks, ke, "session")', 'key_is(text, ks, ke, "sessions")'),
    ('open_empty', 'root', 'len(t) > 2 && t[0] == 123', 'len(t) > 1 && t[0] == 123'),
    ('wire_number', 'root', 'if k != 4 && k != 3 { return false; }', 'if k != 4 { return false; }'),
    ('wire_key_cap', 'root', 'WIRE_KEY_MAX: usize = 200;', 'WIRE_KEY_MAX: usize = 199;'),
    ('message_blank', 'root', 'trim_start(m, 0, usize(len(m))) < usize(len(m))', 'len(m) > 0'),
    ('conflicts_empty', 'root', 'doc.tape[6 * c + 3] > c + 1', 'doc.tape[6 * c + 3] >= c + 1'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        # The mutant lives in the work folder: the package paths are relative again from there (absolute paths are refused).
        manifest = json.loads((HERE / PIECES[piece]['manifest']).read_text(encoding='utf-8'))
        for dep in manifest['dependencies'].values():
            dep['path'] = os.path.relpath((HERE / dep['path']).resolve(), dest.resolve())
        (dest / 'pruv.json').write_text(json.dumps(manifest), encoding='utf-8')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.actsent-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
