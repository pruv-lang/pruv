"""LMAP-UW differential cases, mutation checks, and performance smoke."""
import argparse
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = '8abc683d7'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/app-actions.ts'
RANGES = [
    (BACKEND, 260, 268, '0b662d3e0f8de764b399b5cf9c1a8a6bc8678b5b723be32e6c6d7901670e4cfe'),
    (BACKEND, 270, 270, 'ef7a3e93541c720772284369fdb7fecfcf47e600c6abcb063cafed864af3f334'),
    (BACKEND, 273, 273, 'eaa55b3d1fbc7bbffa7dcf0f65a72ce72e3324a13fd77937c54e59132225f177'),
    (BACKEND, 275, 275, '26eec1d029e6e952be00eafa7bcc52b2d59d295f351b7b522a7837e51b54b2b2'),
    (BACKEND, 278, 280, 'fb3f75c9465a5e9d990f839b90776b495eec3807a7e493aecc144f5a52b1c4ce'),
    (BACKEND, 282, 282, '5cfd32890c03722d780fea517694f9b3b3fe84be9721d21b5ec6e66a0636ecab'),
    (BACKEND, 298, 299, '1586dd5507e41f9ed1a66e15332ef92b7057b50187f361547b91228084ab0e66'),
    (BACKEND, 756, 760, '76a11640b908301d83bf87d6782ec4e3e29433a7def54109ff5eee9a35d2aadc'),
    (BACKEND, 913, 929, '58db69b353ccee139c01f67bd3a725fe4eab85913def6f86bc00de34e3da2713'),
    (BACKEND, 934, 944, 'b4f5bfa9ea140ba3077c35396501b77e856e28d7007e2d4a430ab05d9d3c1299'),
    (BACKEND, 947, 949, '3d1ae74926517a11281ed63c2bc77e426f412ef5999f76e111be97679e36b6e8'),
    (BACKEND, 957, 965, '58e307f1712cfcb28083924f87cfd6b2e6a048f9d336b7b3de2daf0dd743be1f'),
    (BACKEND, 968, 971, '6cc3301c6e21425482c1ef85fd9be2c8a2d34b89279ffb264a9821ce962b0fb0'),
]
# Two class methods (effectOf, needsApprovalCard) are wrapped in a class; `this.host` is a stub.
METHODS = [
    (BACKEND, 1303, 1307, 'b262ababc11db2cb6eae7f515cda8929c416095c25ed12c0d16801ec52b4e4d3'),
    (BACKEND, 1310, 1320, '691bd2c548174dc6dac462210cc614e2cfe5b28750368090ac828843d9d4d425'),
]
EXPORTS = ('export { nearActionNames, isIrreversible, clip, clipBytes, dupMaterial, outcomeLabel, outcomeLine, outcomeDetail, Oracle };')
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/actionpick.rs'),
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
    lines = source(copy, BACKEND).split('\n')

    def block(first, last, digest):
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r[1:]) for r in RANGES]
    methods = [block(*r[1:]) for r in METHODS]
    blocks.append('class Oracle {\n  host = { session: () => undefined };\n' + '\n'.join(methods) + '\n}')
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


NAMES = ['request.send', 'request.prepare-send', 'request.queue-edit', 'request.queue-send', 'request.queue-resume',
         'request.repeat-turn', 'request.approve-plan', 'request.branch-create', 'request.respond-approval', 'notes.note-save',
         'notes.note-delete', 'boards.board-delete-cards', 'app.list-restore-leftovers', 'app.remote-device-revoke-all',
         'app.remote-device-list', 'changes.merge-worktree', 'screen.open-settings', 'comments.comment-add', 'Request.Shout',
         'bridge.searchSessions', 'project-files.read-file', 'a.b', 'x.queue_send_later', 'history.rewind-to-turn']
RAWS = ['request.snd', 'request.queue_sned', 'Request.Queue-Send', 'notes.save-note', 'foo', '', '.', 'a.b', 'a.bc', 'a.bcd', 'a.bcdef',
        'request.', 'request.send', 'request.sendlater', 'notes.note-del', 'board.board-delete', 'app.remote-device', 'app.deviceremote',
        'changes.merge', 'screen.open', 'REQUEST.QUEUE-SEND', 'x.queue-send-later', 'history.rewind', 'request.abcde', 'request.abcdef-zzz',
        'request.queue-resume-now', 'Request.shout', 'request.SHOUT', 'x.y.z.queue', 'request..queue--send', 'request.q.u.e.u.e']
NON_ASCII_RAWS = ['request.İnput', 'request.queue-sënd', 'request.Keue', 'request.😀send', 'notes.note-dé', 'é.send', 'request.queue-ſend',
                  'request.ı', 'a.bcdé', 'app.remote-devıce']
JSWS = [' ', '\t', '\n', '\x0b', '\x0c', '\r', ' ', ' ', *[chr(c) for c in range(0x2000, 0x200b)], ' ', ' ',
        ' ', ' ', '　', '﻿']
NOTWS = ['᠎', '​', '\u0085', '‌', '⁠', '\x1f', '\x7f', '\u0080']
DUPS = ['', ' ', 'a', ' a ', ' x ', 'a\0b', '﻿x', 'é', '😀', 'turn-1', ' turn 1 ', '\n\tx\r', 'x' * 50]
OUTCOME_TEXTS = [None, '', ' ', '  \n ', 'ok', ' a  b\t\nc ', 'x' * 159, 'x' * 160, 'x' * 161, 'x' * 300, 'é' * 160, 'é' * 161,
                 'x' * 158 + '😀', 'x' * 159 + '😀', 'x' * 159 + '😀y', '😀' * 80, '😀' * 81, 'a  b', 'a b', 'a​b᠎',
                 '﻿', '　z　', 'z' * 140 + ' ' * 40 + 'z' * 40]
CLIP_VALUES = ['', 'a', 'ab', 'abc', 'abcdef', 'é', 'éé', 'ééé', '😀', '😀😀', 'a😀', 'a😀b', 'ab😀', 'ab😀c', 'x😀y😀z', '中文字', '中😀文',
               'x' * 299, 'x' * 300, 'x' * 301, 'x' * 298 + '😀', 'x' * 299 + '😀', 'x' * 160, 'x' * 161, '�', '��']
BYTE_TEXTS = ['', 'a', 'abc', 'é', 'éé', 'ééé', '中', '中文', '中文字', '😀', '😀😀', 'a😀', 'ab😀c', '�', '��', 'a�', 'a��b',
              'ab�', 'é�', '😀�', '�😀', 'x����y', '�' * 5, 'a' * 100, 'é' * 100, '中' * 100, '😀' * 100]
ALPHA = list('abcdefghijklmnopqrstuvwxyz0123456789-.._ ') + ['é', '😀', ' ', 'İ', 'K', '�', ' ', 'A', 'B', 'Q']


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n, alphabet=ALPHA):
        return ''.join(rng.choice(alphabet) for _ in range(n))

    def add(op, **fields):
        cases.append({'op': op, **fields})

    def astral(*texts):
        return any(any(ord(ch) > 0xFFFF for ch in t) for t in texts if t)

    def non_ascii(*texts):
        return any(any(ord(ch) > 127 for ch in t) for t in texts if t)

    # --- N nearActionNames
    for raw in RAWS:
        for max_ in (0, 1, 2, 3, 5, 1000):
            add('N', catalog=NAMES, raw=raw, max=max_, kd=False)
    for raw in NON_ASCII_RAWS:
        for max_ in (3, 1000):
            add('N', catalog=NAMES, raw=raw, max=max_, kd=True)
    for sub in ([], NAMES[:1], NAMES[::-1], NAMES[::3], ['a.bcd', 'a.bcd', 'a.bcdx', 'a.bc', 'A.bcd']):
        for raw in ('a.bcd', 'request.queue-send', 'a.b'):
            add('N', catalog=sub, raw=raw, max=3, kd=False)
    add('N', catalog=['request.ünput-send', 'request.Keue', 'request.İnput', 'request.😀send', 'request.send', 'request.s😀end'],
        raw='request.input-send', max=1000, kd=True)
    add('N', catalog=['x.😀😀😀', 'x.é', 'x.ab', 'x.abc😀', 'x.abc'], raw='x.abc', max=1000, kd=True)

    for raw in ('a.queue', 'a.sender', 'a.helpers', 'a.helper', 'a.hel', 'A.Queue', 'a.queuein'):
        add('N', catalog=['a.queuing', 'a.sending', 'a.helper', 'b.queued', 'a.helpers'], raw=raw, max=3, kd=False)
    for raw in ('a.zzz', 'a.abz', 'a.ZZZ', 'A.zoo', 'a.zoo-zzz', 'a.zzzzz', 'a.ZZZZZ'):
        add('N', catalog=['a.zzz', 'a.zoo', 'a.zz', 'a.abz', 'a.ZZZ', 'a.ZZZZ', 'a.zzzz'], raw=raw, max=5, kd=False)
    wide = ['a.abc-n%02d' % i for i in range(25)]
    add('N', catalog=wide, raw='a.abc', max=25, kd=False)
    add('N', catalog=wide, raw='a.abc-n', max=7, kd=False)
    add('N', catalog=['a.abc-def%02d' % i if i % 2 == 0 else 'a.abc-xxx%02d' % i for i in range(26)], raw='a.abc-def', max=26, kd=False)
    for catalog in (['a.abcxx', 'a.abc😀'], ['a.abc😀', 'a.abcxx'], ['x.abc中中', 'x.abc😀', 'x.abcéé'], ['a.abc', 'a.abc😀', 'a.abcxx', 'a.abcx']):
        add('N', catalog=catalog, raw=catalog[0].split('.')[0] + '.abc', max=3, kd=True)

    # --- I isIrreversible
    words = ['delete', 'remove', 'discard', 'restore', 'merge', 'clean', 'purge', 'clear', 'reset', 'overwrite']
    kinds = ['', '-', 'x', 'undo', 'undo-delete', 'undone-delete', 'undo-x-delete', 'a--delete', 'delete-', '-delete', 'Delete', 'DELETE-x',
             'deletex', 'xdelete', 'x-delete-y', 'delete-remove', 'list-delete-all', 'merge-undo', 'undomerge', 'unde', 'und', 'delet', 'é-delete',
             'delete-é', 'app-clear-x', 'cleanup', 'clean-up', 'reset-', 'x-reset', 'overwrite-all']
    kinds += words + [f'x-{w}-y' for w in words] + [f'undo-{w}' for w in words] + [f'{w}-undo' for w in words]
    for kind in kinds:
        for name in ('request.x', 'app.remote-device-revoke-all', 'app.remote-device-revoke-all2', 'App.remote-device-revoke-all', ''):
            for pair in (False, True):
                add('I', name=name, kind=kind, pair=pair)

    # --- C clip
    for value in CLIP_VALUES:
        for max_ in (0, 1, 2, 3, 4, 5, 6, 7, 160, 300):
            add('C', value=value, max=max_, kd=astral(value))
    for n in range(0, 9):
        for max_ in range(0, 9):
            for filler in ('a', 'é', '😀', '中'):
                v = filler * n
                add('C', value=v, max=max_, kd=astral(v))

    # --- B clipBytes
    for text in BYTE_TEXTS:
        n = len(text.encode())
        for bytes_ in sorted({0, 1, 2, 3, 4, 5, 6, 7, 8, n - 4, n - 3, n - 2, n - 1, n, n + 1} - {-4, -3, -2, -1}):
            if bytes_ >= 0:
                add('B', text=text, bytes=bytes_)

    # --- D dupMaterial
    dup_names = ['request.send', 'request.prepare-send', 'request.queue-edit', 'request.repeat-turn', 'request.approve-plan',
                 'request.queue-send', 'request.queue-resume', 'request.branch-create', 'request.other', '', 'Request.send']
    for name in dup_names:
        for text in DUPS[:8]:
            for item in (None, '', ' i ', 'item'):
                add('D', name=name, text=text, itemId=item, turnId=text, planTurnId=item, atTurnId=text, inputKind='record',
                    inputText=text, sendKind='record', sendText=item, sendExtra=text, junk=False)
        for input_kind in ('none', 'array', 'null', 'string', 'record'):
            for send_kind in ('none', 'array', 'string', 'record'):
                for junk in (False, True):
                    add('D', name=name, text='t', itemId='i', turnId='u', planTurnId='p', atTurnId='a', inputKind=input_kind,
                        inputText=' it ', sendKind=send_kind, sendText=' st ', sendExtra=' se ', junk=junk)
                    add('D', name=name, text=None, itemId=None, turnId=None, planTurnId=None, atTurnId=None, inputKind=input_kind,
                        inputText=None, sendKind=send_kind, sendText=None, sendExtra=None, junk=junk)
    for ws in JSWS + NOTWS:
        add('D', name='request.send', text=ws + 'x' + ws, itemId=ws, turnId='', planTurnId='', atTurnId='', inputKind='none',
            inputText=None, sendKind='none', sendText=None, sendExtra=None, junk=False)
        add('D', name='request.send', text=ws, itemId='i', turnId='', planTurnId='', atTurnId='', inputKind='none',
            inputText=None, sendKind='none', sendText=None, sendExtra=None, junk=False)
        add('D', name='request.queue-send', text='', itemId=ws, turnId='', planTurnId='', atTurnId='', inputKind='none',
            inputText=None, sendKind='none', sendText=None, sendExtra=None, junk=False)

    # --- O / L outcome text
    for outcome in range(7):
        for lang in ('ko', 'en'):
            add('L', outcome=outcome, lang=lang)
    def outcome_case(outcome, lang, message, error, reason, record='record', conflicts_kind='absent', conflicts=0, junk=False):
        add('O', outcome=outcome, lang=lang, message=message, error=error, reason=reason, recordKind=record, conflictsKind=conflicts_kind,
            conflicts=conflicts, junk=junk, kd=astral(message, error, reason))
    for outcome in range(7):
        for lang in ('ko', 'en'):
            for text in OUTCOME_TEXTS:
                outcome_case(outcome, lang, text, None, None)
                outcome_case(outcome, lang, None, text, 'r')
                outcome_case(outcome, lang, None, None, text)
            for conflicts_kind, n in (('absent', 0), ('empty', 0), ('object', 0), ('list', 1), ('list', 2), ('list', 12), ('list', 123456)):
                outcome_case(outcome, lang, 'm', None, None, conflicts_kind=conflicts_kind, conflicts=n)
                outcome_case(outcome, lang, None, None, None, conflicts_kind=conflicts_kind, conflicts=n)
            for record in ('null', 'array', 'string'):
                outcome_case(outcome, lang, 'm', 'e', 'r', record=record, conflicts_kind='list', conflicts=3)
    for ws in JSWS + NOTWS:
        outcome_case(5, 'ko', 'a' + ws + ws + 'b', None, None)
        outcome_case(2, 'en', ' ' + ws + 'a' + ws + 'b' + ws + ' ', None, None)
    for message in (None, '', ' ', 'm'):
        for error in (None, '', ' ', 'e'):
            for reason in (None, '', ' ', 'r'):
                for junk in (False, True):
                    outcome_case(rng.randrange(7), pick(('ko', 'en')), message, error, reason, junk=junk)
    for length in range(140, 175):
        for conflicts in (0, 1, 15):
            for lang in ('ko', 'en'):
                outcome_case(5, lang, 'x' * length, None, None, conflicts_kind='list' if conflicts else 'absent', conflicts=conflicts)
                outcome_case(2, lang, 'é' * length, None, None, conflicts_kind='list' if conflicts else 'absent', conflicts=conflicts)
    for length in range(280, 305):
        outcome_case(2, 'ko', ('가' * length)[:length], None, None, conflicts_kind='list', conflicts=3)

    # --- E effectOf, K needsApprovalCard
    for grade in range(6):
        for table in range(4):
            add('E', grade=grade, table=table)
    scenarios = ('approve', 'question', 'elicitation', 'tool', 'other', 'none', 'nosession', 'nosession_turn', 'plain')
    for scenario in scenarios:
        for effect in range(4):
            for grade in range(6):
                for auto in (False, True):
                    for cardless in (False, True):
                        for remote in (False, True):
                            for mode in range(3):
                                add('K', scenario=scenario, effect=effect, grade=grade, auto=auto, cardless=cardless, remote=remote, mode=mode)

    fixed = len(cases)
    for _ in range(count):
        kind = rng.randrange(7)
        if kind == 0:
            catalog = [pick(NAMES + [rtext(rng.randrange(3, 12)) + '.' + rtext(rng.randrange(3, 14)) for _ in range(6)])
                       for _ in range(rng.randrange(0, 30))]
            raw = pick(RAWS + NON_ASCII_RAWS + [pick(NAMES), pick(NAMES).upper(), pick(NAMES)[:rng.randrange(4, 12)]]) if rng.random() < 0.7 else rtext(rng.randrange(0, 24))
            add('N', catalog=catalog, raw=raw, max=pick([0, 1, 2, 3, 3, 3, 5, 100]), kd=non_ascii(raw, *catalog))
        elif kind == 1:
            kind_text = '-'.join(pick(words + ['x', 'undo', 'a', '', 'Delete']) for _ in range(rng.randrange(0, 4)))
            add('I', name=pick(NAMES), kind=kind_text, pair=rng.random() < 0.4)
        elif kind == 2:
            value = rtext(rng.randrange(0, 60))
            add('C', value=value, max=rng.randrange(0, 70), kd=astral(value))
        elif kind == 3:
            text = rtext(rng.randrange(0, 40))
            add('B', text=text, bytes=rng.randrange(0, len(text.encode()) + 4))
        elif kind == 4:
            def rv():
                return None if rng.random() < 0.25 else pick(DUPS + [rtext(rng.randrange(0, 8))])
            add('D', name=pick(dup_names), text=rv(), itemId=rv(), turnId=rv(), planTurnId=rv(), atTurnId=rv(),
                inputKind=pick(['none', 'array', 'null', 'string', 'record', 'record', 'record']), inputText=rv(),
                sendKind=pick(['none', 'array', 'string', 'record', 'record']), sendText=rv(), sendExtra=rv(), junk=rng.random() < 0.3)
        elif kind == 5:
            def rm():
                return None if rng.random() < 0.3 else rtext(rng.randrange(0, 200), ALPHA + [' ', '\n', '\t', ' '])
            outcome_case(rng.randrange(7), pick(('ko', 'en')), rm(), rm(), rm(), record=pick(['record'] * 6 + ['null', 'array', 'string']),
                         conflicts_kind=pick(['absent', 'empty', 'list', 'list', 'object']), conflicts=rng.randrange(0, 40), junk=rng.random() < 0.3)
        else:
            add('K', scenario=pick(scenarios), effect=rng.randrange(4), grade=rng.randrange(6), auto=rng.random() < 0.3, cardless=rng.random() < 0.3,
                remote=rng.random() < 0.3, mode=rng.randrange(3))
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    op = case['op']
    if op == 'N':
        fields = [len(case['catalog']), *[text(n) for n in case['catalog']], text(case['raw']), case['max']]
    elif op == 'I':
        fields = [text(case['name']), text(case['kind']), int(case['pair'])]
    elif op == 'C':
        fields = [text(case['value']), case['max']]
    elif op == 'B':
        fields = [text(case['text']), case['bytes']]
    elif op == 'D':
        rec = case['inputKind'] == 'record'
        send = rec and case['sendKind'] == 'record'
        fields = [text(case['name']), opt(case['text']), opt(case['itemId']), opt(case['turnId']), opt(case['planTurnId']), opt(case['atTurnId']),
                  opt(case['inputText'] if rec else None), opt(case['sendText'] if send else None), opt(case['sendExtra'] if send else None)]
    elif op in ('O', 'L'):
        outcome, lang = case['outcome'], 0 if case['lang'] == 'ko' else 1
        if op == 'L':
            fields = [outcome, lang]
        else:
            rec = case['recordKind'] == 'record'
            conflicts = case['conflicts'] if rec and case['conflictsKind'] == 'list' else 0
            fields = [outcome, lang, opt(case['message'] if rec else None), opt(case['error'] if rec else None),
                      opt(case['reason'] if rec else None), conflicts]
    elif op == 'E':
        fields = [case['grade'], case['table']]
    elif op == 'K':
        fields = [int(case['scenario'] == 'approve'), int(case['scenario'] in ('question', 'elicitation')), int(case['auto']), case['effect'],
                  case['grade'], int(case['cardless']), int(case['remote']), case['mode']]
    else:
        raise RuntimeError(op)
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'], env={**os.environ, 'TZ': 'UTC'})
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, [harness_line(case) for case in cases]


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
    extra = []
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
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
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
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
    ('word_no_z', 'root', '(97 <= c && c <= 122) || (65', '(97 <= c && c < 122) || (65'),
    ('word_min_len', 'root', 'if i - start >= 3 {', 'if i - start >= 2 {'),
    ('no_fold_compare', 'root', 'if fold(p) != fold(q) {', 'if p != q {'),
    ('prefix_len5', 'root', '&& w.hi - w.lo >= 5 {', '&& w.hi - w.lo >= 6 {'),
    ('prefix_len_cut', 'root', 'contains_fold(name, raw, w.lo, w.lo + 4)', 'contains_fold(name, raw, w.lo, w.lo + 3)'),
    ('area_dot', 'root', 'if dc != 46 { return false; }', 'if dc != 47 { return false; }'),
    ('area_bonus', 'root', 'if in_area(name, raw, dot) { score = score + 1; }', 'if in_area(name, raw, dot) { score = score + 2; }'),
    ('score_floor', 'root', 'if score >= 2 { hits', 'if score >= 1 { hits'),
    ('sort_units_dir', 'root', 'if a.units < b.units { return -1; }', 'if a.units > b.units { return -1; }'),
    ('sort_score_dir', 'root', 'if a.score > b.score { return -1; }', 'if a.score < b.score { return -1; }'),
    ('astral_units', 'root', 'if c >= 240 { units = units + 2; } else { units = units + 1; }\n    }\n    i = i + 1;\n  }\n  return units;', 'if c >= 240 { units = units + 1; } else { units = units + 1; }\n    }\n    i = i + 1;\n  }\n  return units;'),
    ('max_cut', 'root', 'while k < usize(len(hits)) && k < max', 'while k < usize(len(hits)) && k <= max'),
    ('score_weight', 'root', 'let mut score: usize = found * 2;', 'let mut score: usize = found;'),
    ('fold_upper', 'root', 'if 65 <= c && c <= 90 { return c + 32; }', 'if 65 <= c && c <= 89 { return c + 32; }'),
    ('irr_overwrite', 'root', '\n    || bytes_eq(kind, lo, hi, "overwrite");', ';'),
    ('irr_purge', 'root', 'bytes_eq(kind, lo, hi, "purge")', 'bytes_eq(kind, lo, hi, "purg")'),
    ('irr_undo', 'root', 'bytes_eq(kind, 0, 4, "undo")', 'bytes_eq(kind, 0, 4, "undx")'),
    ('irr_pair', 'root', 'return !reversible_pair;', 'return true;'),
    ('irr_undo_len', 'root', 'usize(len(kind)) >= 4 && bytes_eq', 'usize(len(kind)) >= 12 && bytes_eq'),
    ('irr_split', 'root', 'cut = c == 45;', 'cut = c == 95;'),
    ('irr_name', 'root', '"app.remote-device-revoke-all"', '"app.remote-device-revoke-al"'),
    ('irr_start', 'root', '      start = i + 1;\n    }\n    i = i + 1;\n  }\n  return false;', '      start = i;\n    }\n    i = i + 1;\n  }\n  return false;'),
    ('clip_cut', 'root', 'if max > 0 { cut = max - 1; }', 'if max > 0 { cut = max; }'),
    ('clip_mark', 'root', 'string_push_char(move done, 8230)', 'string_push_char(move done, 8231)'),
    ('bytes_eq_len', 'root', 'if n <= bytes { return string_from(text); }', 'if n < bytes { return string_from(text); }'),
    ('bytes_fffd_lead', 'root', 'if !(a == 239 &&', 'if !(a == 238 &&'),
    ('bytes_fffd_tail', 'root', 'm == 191 && c == 189 &&', 'm == 191 && c == 188 &&'),
    ('bytes_backoff', 'root', '    end = end - 1;\n  }\n  // The TS', '    end = end - 2;\n  }\n  // The TS'),
    ('dup_resume', 'root', 'string_from("resume")', 'string_from("resumed")'),
    ('dup_blank_field', 'root', 'if field_blank(args, 0) { return None; }', 'if field_blank(args, 1) { return None; }'),
    ('dup_extra_field', 'root', 'out = push_field(move out, args, 7);', 'out = push_field(move out, args, 6);'),
    ('dup_item_first', 'root', 'let mut out: String = push_field(string_new(), args, 1);', 'let mut out: String = push_field(string_new(), args, 2);'),
    ('dup_trim_start', 'root', 'let end: usize = trim_end(value, start, n, false);\n  return string_push_str(move out, subview(value, start, end));', 'let end: usize = trim_end(value, start, n, false);\n  return string_push_str(move out, subview(value, 0, end));'),
    ('dup_prepare_name', 'root', '"request.prepare-send"', '"request.prepare-sends"'),
    ('dup_turn_field', 'root', 'return Some(push_field(string_new(), args, 2));', 'return Some(push_field(string_new(), args, 3));'),
    ('dup_plan_field', 'root', 'if field_blank(args, 3) { return None; }', 'if field_blank(args, 2) { return None; }'),
    ('label_done', 'root', 'string_from("완료했습니다")', 'string_from("완료했어요")'),
    ('label_en_blocked', 'root', '"Conditions were not met; nothing changed"', '"Conditions were not met"'),
    ('blank_error', 'root', 'Some(e) => { return trim_range_empty(e, false); },', 'Some(e) => { return true; },'),
    ('message_clip', 'root', 'string_to_str(squeezed), 160)', 'string_to_str(squeezed), 159)'),
    ('conflict_ko', 'root', '"충돌 파일 "', '"충돌 파일"'),
    ('conflict_en', 'root', '" conflicting files"', '" conflicting file"'),
    ('conflict_zero', 'root', 'if d.conflicts > 0 {', 'if d.conflicts >= 0 {'),
    ('joiner_detail', 'root', 'if has_message { out = string_push_str(move out, " · "); }', 'if has_message { out = string_push_str(move out, " , "); }'),
    ('joiner_line', 'root', 'line = string_push_str(move line, " · ");', 'line = string_push_str(move line, " - ");'),
    ('squeeze_char', 'root', 'if !in_space { out = string_push_char(move out, 32); in_space = true; }', 'if !in_space { out = string_push_char(move out, 9); in_space = true; }'),
    ('jsspace_bom', 'root', 'v == 65279', 'v == 65278'),
    ('effect_setting', 'root', 'Grade::Setting => { return Effect::Low; }', 'Grade::Setting => { return Effect::Closed; }'),
    ('effect_view', 'root', 'Grade::View => { return Effect::Low; },', 'Grade::View => { return Effect::Read; },'),
    ('card_question', 'root', 'if facts.approve_plan || facts.question { return true; }', 'if facts.approve_plan { return true; }'),
    ('card_remote', 'root', '|| facts.cardless || facts.remote_computer;', '|| facts.cardless;'),
    ('card_low', 'root', '(workspace && effect_is(facts.effect, Effect::Low))', '(workspace && effect_is(facts.effect, Effect::Change))'),
    ('card_view', 'root', '|| grade_is_view(facts.grade)', '|| false'),
    ('card_workspace', 'root', 'Mode::Workspace => { workspace = true; },', 'Mode::Workspace => { workspace = false; },'),
    ('card_auto', 'root', 'let skipped: bool = facts.auto_approve || effect_is', 'let skipped: bool = effect_is'),
    ('card_cardless', 'root', '|| facts.cardless || facts.remote_computer;', '|| facts.remote_computer;'),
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
        shutil.copyfile(HERE / PIECES[piece]['manifest'], dest / 'pruv.json')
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
        columns = [f'{cell:<24} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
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
    with TemporaryDirectory(dir=HERE, prefix='.actionpick-') as directory:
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
