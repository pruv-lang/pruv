"""LMAP-UV differential cases, mutation checks, and performance smoke."""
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
BACKEND = 'src/backend/schedules.ts'
SHARED = 'src/shared/schedules.ts'
RANGES = [
    (SHARED, 11, 13, '1b2f9681e9246fed4de33c491895b8c67cb1802c556d2c1e9a98c97b61433e9a'),
    (BACKEND, 34, 34, '596ddeaec3e343f43a5ecabb9b658fd703cb8f9b73b91b37763868cc6fb00b80'),
    (BACKEND, 38, 38, 'd098bd390f5acd3d9597fb771c1b8d23714818052575682460e7e536e2211c1c'),
    (BACKEND, 40, 41, 'fce5107bcc20272caa2e57ad5cb6cb28a70430895e82235a18d028e040a477e1'),
    (BACKEND, 44, 44, 'c749d502506f7f7a40c8b22d783cece60aa33bbf7071e25689d35d1c4c88cb2c'),
    (BACKEND, 48, 48, '434fe2fb297d9bce1d9a51a8515022644422510d0315d3abba1656e1069e769e'),
    (BACKEND, 177, 196, 'b6c7c8646ee457748a3d51cac7645057cc5d94fee27d2a7ce353be8193653712'),
    (BACKEND, 199, 199, '2b92ce5ebea1a62d92171190fb40d8db1df9b7208896b732e1ac44b7ca588872'),
    (BACKEND, 212, 214, 'fbaaa128544bc78b4766813366f7911b30276ee03afb18b189991a3ebb555b62'),
    (BACKEND, 489, 491, 'b22afaaa48a2d16ccf8611ff95c31808e3093ba4bba77e3f3db34efe12ad46af'),
    (BACKEND, 493, 496, 'a04bfff3d5e8e40730562b19302c659bd329bbcd34421c4d8fbb8b08f4baa715'),
    (BACKEND, 499, 506, '6ea49dc7479af78a594ec196fb9474a98de492ec11a402af26b454b30e68f6d9'),
    (BACKEND, 509, 513, '40dab77a065026cb7adb825d2743b2e56af5e5c391ae1982ed981102666eb77a'),
    (BACKEND, 519, 544, '7649bd293a4f7463684f1995a3065388ace0c76c8c3be74d72d197643c2e4f71'),
    (BACKEND, 622, 625, 'd2889ee7592209bc22ccdb0722b0ece2fbf0fa88edfa19124eb8b523c8b45f85'),
    (BACKEND, 645, 649, '9011d00ca01febd5ca8b9cf94fb15be98f038e6803fe4c0aedef960242c069a1'),
    (BACKEND, 652, 660, '1e078910afdb8fa952a65a3acda7b3a70acdb541b75cf5762c3f97cce5ac6735'),
    (BACKEND, 681, 684, '4dff74c85c595de0d5c054f4ce830b57923f92df9c9c51b3340659c5b2cb7961'),
    (BACKEND, 687, 705, '9d8f08dadee0c419118b170baf73b476036bac3222a6fd3c3d03dbfbd0d3e3da'),
    (BACKEND, 714, 719, '76680a8f2960b44178897944c1cc118682c3f6502ce88053644e7e6f824d9749'),
    (BACKEND, 722, 723, 'cc76cd5e0a92fe83ad4a5be6a042e7d61147ea82da1d7d1e7a47ef506e59b550'),
    (BACKEND, 726, 729, '114e5abd0439d00b5ab0fd8b63ff7b185131cefdd104a0667138072c2494ca40'),
    (BACKEND, 735, 753, '830da093da50024a79b1fd170ea9012aafdb68b19d84a46d46ebac095e5b8adb'),
    (BACKEND, 762, 773, 'cbeb1d26815a95624d027d6ee18ac2a0d98ec3d094ffdd88d02d47f65266d236'),
]
EXPORTS = 'export { checkNotifyParent, checkScriptTrigger, describeStop };'
# Pieces: the root runner covers every op but C; the clip runner covers C (clippedTaskOutput).
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/schedtext.rs'),
    'clip': dict(root='clip/root.pruv', manifest='clip/pruv.json', harness='clipharness.rs', hand='hand/clip.rs'),
}
KINDS = ('every', 'daily', 'weekdays', 'weekly', 'hourly', 'once', 'github')
CASE_ASCII_ONLY = re.compile(r'^[\x00-\x7f]*$')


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
    blocks = []
    for path, first, last, digest in RANGES:
        lines = files.setdefault(path, source(copy, path).split('\n'))
        block = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(block.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(block)
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


COMMANDS = ['', ' ', 'echo hi', 'a\tb', 'a\nb', 'a\x00b', 'a\x7fb', 'a\u0085b', 'a\u009fb', 'a b', 'a b',
            'é' * 2000, 'é' * 2001, '😀' * 1000, '😀' * 1001, 'x' * 2000, 'x' * 2001, '  x  ', '　x　', '﻿x', 'x\x0b',
            'x\x0c', ' x\n', '\n', '\t', '\tx\t', 'x\ry', 'a\u0080b', 'Âb', ' x ', ' ', '᠎x', '​x',
            ' ' + 'x' * 1999 + ' ', '　' + 'x' * 2001, '😀' * 999 + 'ab', '😀' * 999 + 'abc', 'a\x1fb', 'a\x08b', 'aĀb',
            '\x85', ' \x85 ', 'x¡', '¡x']
IDS = ['a', 'x' * 200, 'x' * 201, '😀' * 100, '😀' * 101, '😀' * 99 + 'ab', 'a\nb', 'a\x7fb', 'a\u0085b', 'a\u009fb',
       'a b', 'a b', 'é', ' ', 'a b', 'a\x00b', 'a\x1fb', 'a b', 'é' * 200, 'é' * 201]
CWDS = ['/abs', 'rel', ' /abs ', '/a\x00b', '/', '', ' ', '/' + 'x' * 8191, '/' + 'x' * 8192, '😀' * 4096, '😀' * 4097, ' /x',
        '/x ', 'é', '/é', ' ' + '/' + 'x' * 8191 + ' ', '/a\nb', '　/x　']
MODELS = ['', ' ', 'gpt', 'x' * 128, 'x' * 129, '😀' * 64, '😀' * 65, ' ', ' x ', '　', 'é' * 128, 'é' * 129, '\n', '﻿',
          '᠎', '\u0085', 'a' * 127 + '😀']
JSWS = [' ', '\t', '\n', '\x0b', '\x0c', '\r', '\u00a0', '\u1680', *[chr(c) for c in range(0x2000, 0x200b)], '\u2028', '\u2029',
        '\u202f', '\u205f', '\u3000', '\ufeff']
NOTWS = ['\u180e', '\u200b', '\u0085', '\u200c', '\u2060', '\x1f', '\x7f', '\u0080']
COMMANDS += [ch + 'x' + ch for ch in JSWS + NOTWS] + ['x' + ch + 'y' for ch in JSWS + NOTWS] + [ch * 3 for ch in JSWS]
MODELS += [ch for ch in JSWS + NOTWS] + [ch + 'x' + ch for ch in JSWS + NOTWS]
CWDS += [ch + '/x' + ch for ch in JSWS + NOTWS] + [ch for ch in JSWS + NOTWS]
WHENS = ['done', '', '  ', 'x' * 120, 'x' * 121, 'x' * 119 + '😀' + 'y', 'x' * 118 + '😀' + 'y', '😀' * 60, '😀' * 61,
         'a  b\tc\n d', ' a ', ' a b', 'a b', 'a﻿b', 'a᠎b', 'a\u0085b', 'a b', 'a　b',
         *['a' + ch + 'b' for ch in JSWS + NOTWS], *['a' + ch + ch + 'b' for ch in JSWS], 'a' + ' ' * 200 + 'b', ('ab ' * 80), 'é' * 121, 'é' * 120, '\x00', '😀 😀 😀']
UNTILS = ['', 'garbage', '2030-01-01T00:00:00.000Z', '2030-01-01T00:00', 'é', '😀', 'x' * 100]
ONCES = ['2030-01-01T00:00', '2028-02-29T10:00', '2027-02-29T10:00', '0099-12-31T23:59', '2030-13-01T00:00', '2030-01-32T00:00',
         '2030-01-01T24:00', '2030-04-31T10:00', '2030-01-01T10:60', '2030-01-01 10:00', '2030-01-01T10:00:00', '2030-1-1T10:00',
         '2030-01-01T10:00\n', '٢٠٣٠-01-01T10:00', '', '9999-12-31T23:59', '2030-12-31T23:59', '2030-06-09T07:05',
         '2030-10-10T10:10', '2030-11-11T11:11', '2030-12-01T00:01', '2030-00-10T00:00', '2030-01-00T00:00']
TIMES = ['09:30', '24:00', '', '00:00', 'é', '😀', '9:30', '23:59']
LABELS = ['bug', 'Bug', 'BUG', 'p1', 'a b', 'A B', 'é', 'É', 'ǅ', 'İ', 'ß', 'ẞ', '😀', 'x' * 30, 'Σ', 'ς', '']
LOGINS = ['octo', 'Octo', 'OCTO', 'a-b', 'A-B', 'bot[bot]', 'BOT[BOT]', 'é', 'É']
BRANCHES = [None, '', 'main', 'Main', 'release/1', 'é', ' main']
TITLES = ['', 'plain', 'a"b', 'a\\b', 'a<b', '</github-event>', 'a\nb', 'a\tb', 'a\x00b', 'a\x1fb', 'a\x7fb', 'a\u0085b', 'a b',
          'a b', 'é', '😀', '😀' * 100, '😀' * 101, 'x' * 199, 'x' * 200, 'x' * 201, 'x' * 300, 'a b', 'a\rb', 'a\bb', 'a\fb',
          '<<<', '</', 'é' * 201]
OIDS = ['', '0123456789abcdef', '0123456', '012345', 'abcdef0', '😀😀😀😀', '😀😀😀a', 'abcdef😀', 'abcde😀f', 'é' * 8, 'a\nbcdefg', '<<<<<<<<']
PRECHECKS = ['', 'plain', 'x<precheck-output>y', '</precheck-output>', '<PRECHECK-OUTPUT', '</Precheck-Output', '<precheck-outputs',
             '<precheck-outpu', '<<precheck-output', '< precheck-output', '<precheck-output<precheck-output', 'é<precheck-output',
             '😀</precheck-output>😀', '<', '</', '</p', '<precheck', 'a\n<precheck-output>\nb', '<K>', '<precheck-outpuıt',
             'x' * 3980 + '<precheck-output', 'é' * 4000, '😀' * 2000]


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def add(op, **fields):
        if op == 'T' and fields.get('shaped'):
            # a text slot with '' is the Empty slot (the host maps an empty string to Presence::Empty)
            for name in ('session', 'schedule', 'cwd'):
                if fields[name][0] == 'text' and fields[name][1] == '':
                    fields[name] = ['empty', '']
        cases.append({'op': op, **fields})

    def repeat(kind=None, **over):
        kind = rng.randrange(7) if kind is None else kind
        value = {'kind': kind, 'seconds': pick([1, 60, 3600, 86400, 86401, 0, 10 ** 12]), 'time': pick(TIMES),
                 'day': pick([None, -1, 0, 1, 3, 6, 7, 100]), 'minute': pick([0, 1, 5, 9, 10, 11, 30, 59, 60, 999]),
                 'at': pick(ONCES), 'event': rng.randrange(3), 'branch': pick(BRANCHES),
                 'labels': [pick(LABELS) for _ in range(pick([0, 0, 1, 2, 3]))],
                 'authors': [pick(LOGINS) for _ in range(pick([0, 0, 1, 2, 3]))],
                 'drafts': rng.random() < 0.3, 'anyone': rng.random() < 0.3}
        value.update(over)
        return value

    # --- R repeat_text
    for kind in range(7):
        for event in range(3):
            for branch in (None, '', 'main', 'é'):
                for labels in ([], ['a'], ['a', 'B'], ['é', '']):
                    add('R', repeat=repeat(kind, event=event, branch=branch, labels=labels))
    for day in (None, -1, 0, 1, 2, 3, 4, 5, 6, 7):
        for time in TIMES:
            add('R', repeat=repeat(3, day=day, time=time))
    for minute in (0, 1, 9, 10, 11, 59, 60, 123456789):
        add('R', repeat=repeat(4, minute=minute))
    for seconds in (1, 9, 10, 59, 60, 86400, 86401, 0, 999999999999):
        add('R', repeat=repeat(0, seconds=seconds))
    for at in ONCES:
        add('R', repeat=repeat(5, at=at))
    # --- M check_model
    for slot in ('missing', 'text', 'other'):
        for text in MODELS:
            for allow in (False, True):
                add('M', slot=slot, text=text, allow=allow)
    # --- A / N
    for flags in range(8):
        add('A', any=bool(flags & 1), auto=bool(flags & 2), same=bool(flags & 4))
    for notify in ('unset', 'bool', 'other'):
        for same in (False, True):
            add('N', notify=notify, same=same)
    # --- T check_trigger
    SLOTS = ('undefined', 'empty', 'text', 'other')

    def trigger(**over):
        value = {'shaped': True, 'source': rng.randrange(5), 'session': [pick(SLOTS), pick(IDS)], 'schedule': [pick(SLOTS), pick(IDS)],
                 'command': [rng.random() < 0.85, pick(COMMANDS)], 'cwd': [pick(SLOTS), pick(CWDS)], 'abs': rng.random() < 0.7}
        value.update(over)
        return value

    add('T', **trigger(shaped=False))
    for source in range(5):
        for slot in SLOTS:
            for text in IDS:
                add('T', **trigger(source=source, session=[slot, text], schedule=[slot, text], abs=True))
    for text in COMMANDS:
        for flag in (True, False):
            for slot in SLOTS:
                add('T', **trigger(source=3, command=[flag, text], cwd=[slot, '/x'], abs=True))
    for slot in SLOTS:
        for text in CWDS:
            for abs_ in (False, True):
                add('T', **trigger(source=3, command=[True, 'run'], cwd=[slot, text], abs=abs_))
    # --- S stop_context_due
    for has_when in (False, True):
        for has_run in (False, True):
            for turn_same in (False, True):
                for run_gen in (None, 0, 1, 2):
                    for item_gen in (0, 1, 2):
                        for done in (False, True):
                            add('S', hasWhen=has_when, hasRun=has_run, turnSame=turn_same, runGen=run_gen, itemGen=item_gen,
                                itemUndef=False, done=done)
    for run_gen in (None, 0, 1):
        add('S', hasWhen=True, hasRun=True, turnSame=True, runGen=run_gen, itemGen=0, itemUndef=True, done=False)
    # --- D describe_stop, K skip_text
    def astral(*texts):
        return any(ord(ch) > 0xFFFF for text in texts if text for ch in text)

    for max_runs in (None, 0, 1, 5, 999, 1000, 9007199254740991):
        for until in (None, *UNTILS):
            for when in (None, *WHENS):
                if rng.random() < 0.12 or (max_runs, until) in ((None, None), (5, '2030-01-01T00:00:00.000Z')):
                    add('D', maxRuns=max_runs, until=until, when=when, kd=astral(when))
    for reason in range(10):
        add('K', reason=reason)

    def pair(a, b):
        kd = any(not CASE_ASCII_ONLY.match(item) for r in (a, b) for item in r['labels'] + r['authors'])
        add('Q', a=a, b=b, kd=kd)

    # --- Q same_trigger: equal as multisets with case / order changes, then one-edit mutations
    for _ in range(300):
        a = repeat(6)
        b = dict(a)
        b['labels'] = [item.swapcase() if rng.random() < 0.5 else item for item in rng.sample(a['labels'], len(a['labels']))]
        b['authors'] = [item.upper() if rng.random() < 0.5 else item for item in rng.sample(a['authors'], len(a['authors']))]
        if rng.random() < 0.3:
            b['branch'] = '' if a['branch'] in (None, '') else a['branch']
        edit = rng.randrange(9)
        if edit == 0:
            b['event'] = (b['event'] + 1) % 3
        elif edit == 1:
            b['branch'] = pick(BRANCHES)
        elif edit == 2 and b['labels']:
            b['labels'][0] = pick(LABELS)
        elif edit == 3:
            b['labels'] = b['labels'] + [pick(LABELS)]
        elif edit == 4:
            b['authors'] = b['authors'][:-1] if b['authors'] else [pick(LOGINS)]
        elif edit == 5:
            b['drafts'] = not b['drafts']
        elif edit == 6:
            b['anyone'] = not b['anyone']
        elif edit == 7:
            b['kind'] = pick([0, 1, 5, 6])
        pair(a, b)
    for branch_a in BRANCHES:
        for branch_b in BRANCHES:
            base = repeat(6, event=1, branch=branch_a, labels=['a'], authors=['b'])
            pair(base, dict(base, branch=branch_b))
    for kind_a in (5, 6):
        for kind_b in (5, 6):
            pair(repeat(kind_a), repeat(kind_b))
    pair(repeat(6, labels=['a', 'a', 'b'], authors=[]), repeat(6, labels=['a', 'b', 'b'], authors=[], event=0, branch=None))
    base = repeat(6, labels=['a', 'a', 'b'], authors=['x', 'y'], drafts=True, anyone=False, event=2, branch=None)
    pair(base, dict(base, labels=['b', 'A', 'a'], authors=['Y', 'X']))
    pair(base, dict(base, labels=['b', 'a', 'b']))
    pair(base, dict(base, labels=['a', 'b']))
    # --- E event_prompt
    def info(**over):
        value = {'kind': pick(['pull_request', 'issues', 'x' * 30, 'x' * 31, '😀' * 30, '😀' * 31, '']), 'repo': pick(TITLES),
                 'number': pick([0, 1, -1, 123, 9007199254740991, -9007199254740991, 9007199254740992, -9007199254740992, 2 ** 62]),
                 'title': pick(TITLES), 'url': pick(TITLES + ['https://github.com/o/r/pull/1', 'u' * 300, 'u' * 301]),
                 'actor': pick(['', 'octo', 'x' * 100, 'x' * 101, '😀' * 101, 'a"b']), 'baseBranch': pick(['', 'main', 'x' * 101, '😀' * 101]),
                 'headBranch': pick(['', 'feature/1', 'x' * 100, 'a\nb', '😀' * 100]), 'headOid': pick(OIDS),
                 'label': pick(['', 'bug', 'x' * 50, 'x' * 51, '😀' * 51, '<b>']), 'ready': rng.random() < 0.4, 'at': pick(TITLES + ['2026-12-09T10:00:00Z', 't' * 40, 't' * 41])}
        value.update(over)
        return value

    def event_case(value):
        add('E', info=value, kd=split_pair(value['headOid']))

    def split_pair(text):
        units = 0
        for ch in text:
            width = 2 if ord(ch) > 0xFFFF else 1
            if units < 7 < units + width:
                return True
            units += width
        return False

    for number in (0, 1, -1, 9007199254740991, -9007199254740991, 9007199254740992, -9007199254740992, 2 ** 62, -2 ** 62):
        event_case(info(number=number))
    for oid in OIDS:
        event_case(info(headOid=oid))
    for title in TITLES:
        event_case(info(title=title))
    for _ in range(250):
        event_case(info())
    # --- P precheck_prompt_text
    for body in PRECHECKS:
        add('P', body=body)
    # --- C clipped_task_output
    def filler(n, unit):
        return (unit * (n // len(unit) + 1))[:n] if unit else ''

    def mixed(units):
        out = []
        total = 0
        while total < units:
            ch = pick(['a', 'é', '😀', 'b', '中', 'z'])
            width = 2 if ord(ch) > 0xFFFF else 1
            if total + width > units:
                break
            out.append(ch)
            total += width
        return ''.join(out)

    for length in (0, 1, 3999, 4000, 4001, 4002, 5000, 8000, 12000):
        for unit in ('x', 'é', '😀', 'ab😀'):
            text = filler(length, unit)
            for tail in (0, 1, 1200, 3999, 4000):
                for notice in (False, True):
                    for collected in (None, '', 'tail', filler(tail, 'q'), filler(tail + 3, 'é'), filler(5000, '😀')):
                        if rng.random() < 0.08:
                            add('C', text=text, tail=tail, notice=notice, collected=collected)
    for _ in range(count // 20):
        add('C', text=mixed(pick([0, 100, 3990, 4000, 4010, 6000])), tail=pick([0, 1200, 1, 4000, 2000]), notice=rng.random() < 0.5,
            collected=pick([None, None, '', mixed(pick([3, 1200, 1500, 5000]))]))
    fixed = len(cases)
    # --- random mix
    for _ in range(count):
        op = rng.choice('RRRMTTTTTTQQQQEEEDDPCCSN')
        if op == 'R':
            add('R', repeat=repeat())
        elif op == 'M':
            add('M', slot=pick(['missing', 'text', 'text', 'other']), text=pick(MODELS + [mixed(rng.randrange(0, 140))]), allow=rng.random() < 0.5)
        elif op == 'T':
            add('T', **trigger(source=pick([0, 1, 2, 3, 3, 3, 4]), command=[rng.random() < 0.9, pick(COMMANDS + [mixed(rng.randrange(0, 2100))])]))
        elif op == 'Q':
            a = repeat(6)
            b = dict(a, labels=[item.swapcase() for item in reversed(a['labels'])], authors=list(reversed(a['authors'])))
            if rng.random() < 0.3:
                b = repeat(6, event=a['event'], branch=a['branch'])
            pair(a, b)
        elif op == 'E':
            event_case(info(title=mixed(rng.randrange(0, 260)), headOid=mixed(rng.randrange(0, 12))))
        elif op == 'D':
            when = pick([None, mixed(rng.randrange(0, 200)), *WHENS])
            add('D', maxRuns=pick([None, 1, 999, 12345]), until=pick([None, *UNTILS]), when=when, kd=astral(when))
        elif op == 'P':
            body = pick(PRECHECKS + [mixed(rng.randrange(0, 80)) + pick(['<precheck-output', '</PRECHECK-output', '<', '']) + mixed(rng.randrange(0, 80))])
            add('P', body=body)
        elif op == 'C':
            add('C', text=mixed(pick([0, 50, 3990, 4000, 4010])), tail=pick([0, 1200, 1]), notice=rng.random() < 0.5,
                collected=pick([None, None, '', mixed(pick([3, 1200, 1500]))]))
        elif op == 'S':
            add('S', hasWhen=rng.random() < 0.8, hasRun=rng.random() < 0.8, turnSame=rng.random() < 0.8, runGen=pick([None, 0, 1, 2]),
                itemGen=pick([0, 1, 2]), itemUndef=rng.random() < 0.2, done=rng.random() < 0.2)
        else:
            add('N', notify=pick(['unset', 'bool', 'other']), same=rng.random() < 0.5)
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def strings(values):
        return [len(values), *[text(v) for v in values]]

    def repeat_fields(r):
        return [r['kind'], r['seconds'], text(r['time']), '~' if r['day'] is None else r['day'], r['minute'], text(r['at']), r['event'],
                opt(r['branch']), *strings(r['labels']), *strings(r['authors']), int(r['drafts']), int(r['anyone'])]

    def presence(slot):
        return ('undefined', 'empty', 'text', 'other').index(slot[0])

    op = case['op']
    if op == 'R':
        fields = repeat_fields(case['repeat'])
    elif op == 'M':
        fields = [('missing', 'text', 'other').index(case['slot']), text(case['text']), int(case['allow'])]
    elif op == 'A':
        fields = [int(case['any']), int(case['auto']), int(case['same'])]
    elif op == 'N':
        fields = [('unset', 'bool', 'other').index(case['notify']), int(case['same'])]
    elif op == 'T':
        fields = [int(case['shaped']), case['source'], presence(case['session']), text(case['session'][1]), presence(case['schedule']),
                  text(case['schedule'][1]), int(case['command'][0]), text(case['command'][1]), presence(case['cwd']),
                  text(case['cwd'][1]), int(case['abs'])]
    elif op == 'S':
        fields = [int(case['hasWhen']), int(case['hasRun']), int(case['turnSame']), '~' if case['runGen'] is None else case['runGen'],
                  0 if case['itemUndef'] else case['itemGen'], int(case['done'])]
    elif op == 'D':
        fields = ['~' if case['maxRuns'] is None else case['maxRuns'], opt(case['until']), opt(case['when'])]
    elif op == 'Q':
        fields = repeat_fields(case['a']) + repeat_fields(case['b'])
    elif op == 'E':
        i = case['info']
        fields = [text(i['kind']), text(i['repo']), i['number'], text(i['title']), text(i['url']), text(i['actor']), text(i['baseBranch']),
                  text(i['headBranch']), text(i['headOid']), text(i['label']), int(i['ready']), text(i['at'])]
    elif op == 'P':
        fields = [text(case['body'])]
    elif op == 'K':
        fields = [case['reason']]
    elif op == 'C':
        fields = [text(case['text']), case['tail'], int(case['notice']), opt(case['collected'])]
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
    """exes maps a piece name to its runner; the C cases go to the clip runner and the others to the root runner."""
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        index = [i for i, case in enumerate(cases) if (case['op'] == 'C') == (piece == 'clip')]
        out = command([exe, 'cases'], input=''.join(wire[i] for i in index)).stdout.splitlines()
        if len(out) != len(index):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(index)} cases')
        for i, got in zip(index, out):
            answers[i] = got
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers))
              if got is not None and got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    count = sum(1 for got in answers if got is not None)
    print(f'{name}: {count} cases, {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('weekly_range', 'root', 'if 0 <= d && d <= 6 {', 'if 0 <= d && d <= 7 {'),
    ('weekly_low', 'root', 'if 0 <= d && d <= 6 {', 'if 1 <= d && d <= 6 {'),
    ('hourly_single', 'root', 'if repeat.minute < 10 {', 'if repeat.minute <= 10 {'),
    ('once_time_pad', 'root', 'string_push_int_pad(string_new(), i64(found.hour), 2)', 'string_push_int_pad(string_new(), i64(found.hour), 1)'),
    ('once_len', 'root', 'if len(at) != 16 { return None; }', ''),
    ('once_dash', 'root', 'byte_is(at, 7, 45)', 'byte_is(at, 7, 46)'),
    ('once_minute', 'root', 'minute_tens > 5', 'minute_tens > 6'),
    ('once_hour', 'root', 'hour > 23', 'hour > 24'),
    ('once_day', 'root', 'day > 31', 'day > 32'),
    ('once_month', 'root', 'month < 1 ||', 'month < 0 ||'),
    ('detail_sep', 'root', 'string_push_str(move extra, ", ")', 'string_push_str(move extra, ",")'),
    ('detail_checks_branch', 'root', 'Event::ChecksFailed => {\n      match repeat.branch { Some(b) => { extra = string_push_str(move extra, b); }, None => {} }\n    }',
     'Event::ChecksFailed => {}'),
    ('same_event', 'root', 'if a.event != b.event { return false; }', ''),
    ('same_branch_empty', 'root', 'None => { return len(x) == 0; }', 'None => { return false; }'),
    ('same_flags', 'root', 'return a.drafts == b.drafts && a.anyone == b.anyone;', 'return a.drafts == b.drafts;'),
    ('same_fold', 'root', 'if 65 <= p && p <= 90 { p = p + 32; }', ''),
    ('same_authors', 'root', 'if eq_fold(x, vec_get::<String>(b.authors, j)) { in_b = in_b + 1; }', ''),
    ('same_kind', 'root', 'match b.kind { Kind::Github => {}, _ => { return false; } }', ''),
    ('trigger_id_cap', 'root', 'units_over(text, 0, n, 200)', 'units_over(text, 0, n, 201)'),
    ('trigger_command_cap', 'root', 'trim_over(t.command, false, 2000)', 'trim_over(t.command, false, 2001)'),
    ('trigger_cwd_cap', 'root', 'units_over(t.cwd, start, end, 8192)', 'units_over(t.cwd, start, end, 8193)'),
    ('trigger_nul', 'root', ' || has_nul(t.cwd, start, end)', ''),
    ('trigger_absolute', 'root', ' || !t.cwd_absolute', ''),
    ('trigger_tab', 'root', 'trim_control(t.command, false, true)', 'trim_control(t.command, false, false)'),
    ('trigger_session_empty', 'root', 'Presence::Empty => { return Trigger { source: Source::Delegation, id: None, command: string_from(""), cwd: None, bad: None }; },',
     'Presence::Empty => { return trigger_bad(Source::Delegation, TriggerBad::SessionId); },'),
    ('model_cap', 'root', 'units_over(text, 0, usize(len(text)), 128)', 'units_over(text, 0, usize(len(text)), 129)'),
    ('model_trim', 'root', 'if trim_range_empty(text, false) {', 'if len(text) == 0 {'),
    ('model_other', 'root', 'Slot::Other => { return ModelVerdict::Bad; },', 'Slot::Other => { return ModelVerdict::Keep; },'),
    ('engine_account', 'root', 'return !(engine_any && !account_auto);', 'return !(engine_any && account_auto);'),
    ('engine_chat', 'root', 'return !(engine_any && chat_same);', 'return !chat_same;'),
    ('notify_same', 'root', 'if !chat_same { return NotifyVerdict::NeedsSameChat; }', ''),
    ('stop_gen', 'root', 'Some(g) => { return g == item_gen; },', 'Some(g) => { return g <= item_gen; },'),
    ('stop_done', 'root', 'if !has_when || !has_run || !turn_same || done { return false; }', 'if !has_when || !has_run || !turn_same { return false; }'),
    ('skip_text', 'root', '"이전 실행이 아직 도는 중이야"', '"이전 실행이 아직 도는 중이야."'),
    ('clip_value_cap', 'root', 'if units_over(text, 0, n, max) {', 'if units_over(text, 0, n, max + 1) {'),
    ('clip_ellipsis', 'root', 'string_push_char(move out, 8230)', 'string_push_char(move out, 8229)'),
    ('prefix_pair', 'root', 'if units + w > cap { return cut; }', 'if units + w >= cap { return cut; }'),
    ('space_nbsp', 'root', 'a == 194 && b[i + 1] == 160', 'a == 194 && b[i + 1] == 161'),
    ('space_ls', 'root', '|| c == 168 || c == 169 || c == 175', '|| c == 168 || c == 175'),
    ('control_ls', 'root', 'd == 128 && (e == 168 || e == 169)', 'd == 128 && e == 168'),
    ('control_del', 'root', '} else if c == 127 {', '} else if c == 128 {'),
    ('units_astral', 'root', 'if c >= 240 { units = units + 2; } else { units = units + 1; }', 'units = units + 1;'),
    ('squeeze_nnbsp', 'root', 'v == 8232 || v == 8233 || v == 8239 || v == 8287', 'v == 8232 || v == 8233 || v == 8287'),
    ('squeeze_bom', 'root', '|| v == 12288 || v == 65279;', '|| v == 12288;'),
    ('squeeze_collapse', 'root', 'if !in_space { out = string_push_char(move out, 32); in_space = true; }', 'out = string_push_char(move out, 32); in_space = true;'),
    ('stop_when_cap', 'root', 'string_to_str(squeezed), 120)', 'string_to_str(squeezed), 121)'),
    ('stop_until', 'root', 'kind: StopKind::Until, count: 0, text: string_from(u)', 'kind: StopKind::Until, count: 0, text: string_new()'),
    ('quote_lt', 'root', r'else if v == 60 { o = string_push_str(move o, "\\u003c"); }', 'else if v == 60 { o = string_push_char(move o, c); }'),
    ('quote_2028', 'root', r'else if v == 8232 { o = string_push_str(move o, "\\u2028"); }', 'else if v == 8232 { o = string_push_char(move o, c); }'),
    ('quote_control', 'root', 'else if v < 32 {', 'else if v < 31 {'),
    ('quote_max', 'root', 'if count == max { break; }', 'if count > max { break; }'),
    ('quote_hex', 'root', 'return 87 + d;', 'return 55 + d;'),
    ('number_safe', 'root', 'number > 9007199254740991 ||', 'number > 9007199254740992 ||'),
    ('event_title_cap', 'root', r'push_field(move out, "\n제목: ", info.title, 200)', r'push_field(move out, "\n제목: ", info.title, 201)'),
    ('event_oid_units', 'root', 'units_prefix(text, 7)', 'units_prefix(text, 8)'),
    ('event_label_cap', 'root', r'info.label, 50)', r'info.label, 51)'),
    ('event_ready', 'root', 'if info.ready {', 'if !info.ready {'),
    ('event_optional', 'root', 'if len(value) == 0 { return move out; }\n  return push_field(move out, label, value, max);', 'return push_field(move out, label, value, max);'),
    ('precheck_slash', 'root', 'if j < n && b[j] == 47 { j = j + 1; }', ''),
    ('precheck_fold', 'root', 'if 65 <= c && c <= 90 { c = c + 32; }', ''),
    ('precheck_literal', 'root', 'starts_fold(text, j, "precheck-output")', 'starts_fold(text, j, "precheck-outpu")'),
    ('clip_notice', 'clip', 'if !has_notice && !has_collected && fits {', 'if !has_collected && fits {'),
    ('clip_total', 'clip', 'if total <= 4000 {', 'if total < 4000 {'),
    ('clip_back_zero', 'clip', 'if tail == 0 || tail >= end_total {', 'if tail >= end_total {'),
    ('clip_over_count', 'clip', 'tail: move back, count: total - 4000 }', 'tail: move back, count: total - 4001 }'),
    ('clip_tail_zero', 'clip', 'if tail > 0 {', 'if tail > 1 {'),
    ('clip_collected_count', 'clip', '(total - head_n) + (end_total - back_n)', '(total - head_n)'),
    ('clip_head_min', 'clip', 'if head_n > total { head_n = total; }', ''),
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
    with TemporaryDirectory(dir=HERE, prefix='.schedtext-') as directory:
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
