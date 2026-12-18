"""LMAP-TG differential cases, mutation checks, and performance smoke."""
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
import unicodedata

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = '6fc47362c'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/schedules.ts'
SHARED = 'src/shared/schedules.ts'
RANGES = [
    (SHARED, 7, 16, '75f2fe06351c3a26e579daba587590761c3feabadbc97865cedacc85c180719a'),
    (BACKEND, 14, 14, '9eb20a3eb9b5bc336e1abb9f1c4bb67fb540ae0c87b5d016cce4537943e18526'),
    (BACKEND, 16, 17, '6e66a9d9f02105eb50c20307ed875a302e7398b15013200d6b27a00935cbdd8d'),
    (BACKEND, 32, 33, 'bd2c6c1f89620b87a1a58318c1ef12f370b3d0a8d8287cde32f861e73d82c796'),
    (BACKEND, 36, 37, 'fed977a287b25141662089a02a23c8895a895ea327455627ac48727c08bf7a2e'),
    (BACKEND, 39, 39, 'fd68b2ffb02ab43c199871b490193d000145ee30bc16d471111063b639147f7c'),
    (BACKEND, 67, 75, 'beae8fbfefd7e1440f5bde36fded4d8ba3ad93fa0c9a2b2e3043ea3545102e38'),
    (BACKEND, 123, 152, '089ef7240adf49ee78f4c68c94eeaa9de0940a2d99a0aacfb5fce04cabf7507f'),
    (BACKEND, 317, 385, '11debfe799fa3371296a51ba536178a0d1106d290924f6bcf3146794e9b444a9'),
    (BACKEND, 495, 521, '25168a2178fdef0f77a06ad9ca6c91a78e71b2465edc0bbfa20407c51859761b'),
    (BACKEND, 540, 542, '7c49cff451452de792579e270c9819d360ca3f9485c9aa623b08c7d8aea08ba6'),
    (BACKEND, 548, 568, 'bcfb800edaa393ff764be4a007d32e80a437004d215c1fc9d00c69854b148891'),
    (BACKEND, 571, 574, 'd2889ee7592209bc22ccdb0722b0ece2fbf0fa88edfa19124eb8b523c8b45f85'),
    (BACKEND, 577, 582, '71d6964f5484d340c1519b5f819848497646b20799eadd657e0c99eab4f8adf6'),
    (BACKEND, 585, 588, '289223a5b616f88d5504c5b23277181195210b25728b30dd14a71edc435eb20f'),
    (BACKEND, 615, 624, 'd5d5941d7487e97196eae697178d97c7b4b6d15fd557d38a2f160f680779cd46'),
    (BACKEND, 705, 709, '2245f5079d9ba76ea1de3dc49e214054c8f65b508097ea60881871d5525dc257'),
]
W = 604_800_000
KINDS = ('hourly', 'daily', 'weekdays', 'weekly', 'once', 'github', 'every', 'other')
ONCE = re.compile(r'^(\d{4})-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])T([01]\d|2[0-3]):([0-5]\d)\Z', re.A)
ZONED = re.compile(r'^(\d{4})-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])T([01]\d|2[0-3]):([0-5]\d)'
                   r'(?::([0-5]\d)(?:\.(\d{1,3}))?)?(Z|[+-]([01]\d|2[0-3]):([0-5]\d))\Z', re.A)


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=600, **kwargs)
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
    blocks.append('export { checkGithubRepeat, checkLocalInput, onceMs };')
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


def days(y, m, d):
    # days since 1970-01-01 of the proleptic Gregorian date (month 1..12, day may exceed the month: it rolls over)
    y -= m <= 2
    era = y // 400
    yoe = y - era * 400
    doy = (153 * (m + (-3 if m > 2 else 9)) + 2) // 5
    doe = yoe * 365 + yoe // 4 - yoe // 100 + doy
    return era * 146097 + doe - 719468 + d - 1


def month_len(y, m):
    leap = y % 4 == 0 and (y % 100 != 0 or y % 400 == 0)
    return 29 if m == 2 and leap else [31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][m - 1]


def once_ms(text):
    found = isinstance(text, str) and ONCE.match(text)
    if not found:
        return None
    y, mo, d, h, mi = map(int, found.groups())
    if y < 100 or d > month_len(y, mo):
        return None
    return days(y, mo, d) * 86_400_000 + h * 3_600_000 + mi * 60_000


def until_ms(value):
    if not isinstance(value, str):
        return None
    found = ZONED.match(value)
    if not found:
        return once_ms(value)
    y, mo, d, h, mi, sec, frac, zone, zh, zm = found.groups()
    ms = days(int(y), int(mo), int(d)) * 86_400_000 + int(h) * 3_600_000 + int(mi) * 60_000
    ms += int(sec or 0) * 1000 + int((frac or '').ljust(3, '0') or 0)
    if zone != 'Z':
        ms -= (1 if zone[0] == '+' else -1) * (int(zh) * 60 + int(zm)) * 60_000
    return ms


COMMANDS = ['', ' ', 'echo hi', 'a\tb', 'a\nb', 'a\x00b', 'a\x7fb', 'a\u0085b', 'a\u009fb', 'a b', 'a b',
            'a b', 'é' * 2000, 'é' * 2001, '😀' * 1000, '😀' * 1001, 'x' * 2000, 'x' * 2001, '  x  ',
            '　x　', '﻿x', 'x\x0b', 'x\x0c', ' x\n', '\n', '\t', '\tx\t', 'x\ry', 'a\u0080b', 'Âb',
            ' x ', '᠎x', '​x', ' x', ' x ', ' ' + 'x' * 1999 + ' ', '　' + 'x' * 2001,
            '😀' * 999 + 'ab', '😀' * 999 + 'abc', 'a\u0009\u0009b', 'a\x1fb', 'a\x08b', 'a\x0eb', 'aĀb', '\u009f',
            '\x85', ' \x85 ', '\u00a0x\u00a0', '\u00a0', 'x\u00a1', '\u00a1x', '\u00a0\u00a0\u00a0', '\u00a0' + 'x' * 2000 + '\u00a0']
LOGINS = ['octo', 'Octo', 'a-b', 'bot[bot]', ' x ', '', '-', 'a_b', 'x' * 39, 'x' * 40, 'a[bot]', '[bot]', 'é',
          'a b', 'a[BOT]', '　octo', 'a[bot', 'a]', '\u00a0octo\u00a0', '\u00a1', '0', 'x' * 39 + '[bot]', 'OCTO', 'octo\n', 'a\u0085']
LABELS = ['a', ' a ', '', 'x' * 50, 'x' * 51, 'a\nb', 'a\x7fb', '　', 'a\u0085', '😀' * 25, '😀' * 26, 'é', ' ' + 'x' * 50 + ' ',
          'a\tb', 'a b', 'A', 'b', 'a b']
BRANCHES = ['main', '  ', ' a ', 'x' * 100, 'x' * 101, '😀' * 50, '😀' * 51, 'a\nb', 'a\x7fb', 'a\u0085b', 'a\tb', 'a b',
            '　', ' ' + 'x' * 100, 'release/1', '', '﻿']
WHENS = ['done', '', '  ', 'x' * 500, 'x' * 501, '😀' * 250, '😀' * 251, '\x00\x00\x00', 'a\x00b', '\t', '\n', '　', 'é',
         ' x ', '\x85a', ' a\x01 ', ' ' + 'x' * 500 + ' ', '\x01' + 'x' * 500, 'x' * 499 + '\x01', '\x01x\x01',
         'a\x0bb', '\u00a0x\u00a0', '\u00a0', '\u00a1x', '\x0b', '\x0c', '᠎', '﻿x', '\x7f', '\u009f', 'x\u0085', '\u0085' + 'x' * 501, ' \x00' + 'y' * 500]
ONCES = ['2030-01-01T00:00', '2028-02-29T10:00', '2027-02-29T10:00', '0099-12-31T23:59', '0100-01-01T00:00',
         '2030-13-01T00:00', '2030-01-32T00:00', '2030-01-01T24:00', '2030-04-31T10:00', '2100-02-29T00:00',
         '2000-02-29T23:59', '1900-02-29T00:00', '0400-02-29T00:00', '0100-02-29T00:00', '2030-01-01T10:60',
         '2030-01-01 10:00', '2030-01-01T10:00:00', '2030-1-1T10:00', '2030-01-01T10:00\n', '٢٠٣٠-01-01T10:00',
         '2030-01-01T1:00', '', '9999-12-31T23:59', '0000-01-01T00:00', '2030-06-30T23:59', '2030-06-31T00:00',
         '2030-09-31T00:00', '2030-11-31T00:00', '2030-02-30T00:00', '2024-02-30T00:00', '2024-02-29T00:00',
         '2030-01-01T00:00 ', ' 2030-01-01T00:00', '2030-01-01t00:00', '2030-00-10T00:00', '2030-01-00T00:00',
         '2030-12-31T23:59', '1970-01-01T00:00', '2026-12-08T01:00']
ZONES = ['2030-01-01T10:00Z', '2030-01-01T10:00:30Z', '2030-01-01T10:00:30.5Z', '2030-01-01T10:00:30.123Z',
         '2030-01-01T10:00+09:00', '2030-01-01T10:00-23:59', '2030-02-31T10:00Z', '2030-04-31T10:00:00+01:00',
         '2024-02-30T10:00Z', '0000-01-01T00:00Z', '0001-01-01T00:00+01:00', '9999-12-31T23:59:59.999Z',
         '9999-12-31T23:59-23:59', '2030-01-01T10:00:60Z', '2030-01-01T10:00:30.1234Z', '2030-01-01T10:00+24:00',
         '2030-01-01T10:00+0900', '2030-01-01T10:00:30.Z', '2030-01-01T24:00Z', '2030-01-01T10:00z',
         '2030-01-01T10:00Z\n', '0099-01-01T00:00Z', '1969-12-31T23:59:59.001Z', '2030-12-31T23:59:59Z']
TIMES = ['09:30', '24:00', '9:30', '09:60', '00:00', '23:59', '', '09:30\n', '٠٩:٣٠', '09:3', '09-30', ' 09:30', '12:00:00',
         '19:59', '20:00', '00:59', '01:00', '23:60']


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def add(op, *args):
        cases.append({'input': [op, *args]})

    def pick(values):
        return rng.choice(values)

    def stamp():
        return pick([rng.randrange(0, 3_000_000_000_000), rng.randrange(1_700_000_000_000, 1_900_000_000_000),
                     rng.randrange(0, 2_000_000), W + rng.randrange(0, 4000), 1_800_000_000_000])

    # --- P pickRun: boundary-directed
    def pick_case(near=None):
        now = stamp() if near is None else near
        kind = rng.randrange(5)
        if kind == 0:
            next_at = now + pick([1, 2, 1000, 0])
        elif kind == 1:
            next_at = now - W - pick([1, 2, 1000, 10 ** 9])
        elif kind == 2:
            next_at = now - W + pick([-1, 0, 1])
        else:
            next_at = now - rng.randrange(0, W)
        from_ = max(next_at, now - W) - 1
        n = pick([0, 1, 1, 2, 3, 4, 6, 9, 30])
        if next_at > now:
            n = rng.randrange(0, 3)
        span = now - from_
        pool = set()
        while len(pool) < n and span > 0:
            pool.add(from_ + 1 + rng.randrange(0, span) if rng.random() < 0.6 else
                     pick([now, now - 1, now - 180_000, now - 180_001, now - 179_999, from_ + 1, from_ + 2]))
            if len(pool) >= span:
                break
        due = sorted(v for v in pool if from_ < v <= now)
        chosen = due[-1] if due else now
        anchors = [now - 180_000, now - 180_001, now - 179_999, chosen - 1, chosen, chosen + 1, now, now + 1,
                   chosen - 180_000, chosen + 180_000] + [v for v in due] + [v + 1 for v in due] + [v - 1 for v in due]
        opt = lambda: pick([None, None, pick(anchors), rng.randrange(0, now + 1) if now > 0 else 0])
        boot = pick(anchors + [now + 1000, now - 3600_000, 0])
        add('P', due, next_at, now, opt(), boot, opt())

    for _ in range(60):
        pick_case()
    # explicit order cases: app-off first and not-checked first
    base = 1_800_000_000_000
    for last in (base - 5000, base - 100, base - 1000, None):
        for boot in (base - 3000, base - 900, base + 5):
            due = [base - 5000 + 700 * i for i in range(7)] + [base - 200]
            add('P', due, due[0], base, None, boot, last)
    # --- U / L / K / G / S fixed grids
    for at in ONCES:
        add('U', at)
    for command in COMMANDS:
        for timeout in (None, 60, 0, 3601):
            add('L', command, timeout)
        for raw in (0, 1, 2):
            for github in (False, True):
                add('K', raw, github, command)
    for login in LOGINS:
        add('G', {'event': 'checks-failed', 'authors': [login]})
    for n in (0, 1, 19, 20, 21):
        add('G', {'event': 'pr-opened', 'authors': ['a'] * n})
    for label in LABELS:
        add('G', {'event': 'issue-labeled', 'labels': [label]})
    for n in (0, 1, 10, 11):
        add('G', {'event': 'issue-labeled', 'labels': ['a'] * n})
    for branch in BRANCHES:
        for event in ('pr-opened', 'issue-labeled', 'checks-failed'):
            add('G', {'event': event, 'branch': branch})
    for text in WHENS:
        add('S', {'when': unicodedata.normalize('NFC', text)})
    for flags in range(64):
        add('Y', *[bool(flags >> i & 1) for i in range(6)])
    for done in (False, True):
        for reason in range(5):
            for once in (False, True):
                add('D', done, reason, once)
    for kind in range(4):
        for ms in (0, 1, 1_800_000_000_000, -1, 8_000_000_000_000_000):
            for now in (0, ms, ms - 1, ms + 1, 1_800_000_000_000):
                add('N', kind, ms, now)
    for maxr in (None, 0, 1, 5):
        for started in (None, 0, 1, 4, 5, 6):
            add('R', maxr, started)
    for n in list(range(0, 36)) + [60]:
        ids = list(range(100, 100 + n))
        for live in [None, 0, 1, 28, 29, 30, 31, n - 1, 59]:
            flags = [[i, 1 if i == live else 0] for i in ids]
            add('T', [[a, b] for a, b in flags])
        add('T', [[i, 1] for i in ids])
        add('T', [[i, int(i % 7 == 0)] for i in ids])
    for kind in range(8):
        for object_ in (True, False):
            for time in TIMES[:6] + [None]:
                add('C', kind, object_, {'time': time, 'minute': 5, 'day': 3, 'seconds': 10}, 1000)
    for minute in (None, -1, 0, 59, 60, 1.5, '5', True, 30, 100):
        add('C', 0, True, {'minute': minute}, 5)
    for day in (None, -1, 0, 6, 7, 1.5, '3', True):
        for time in ('09:30', None, '99:99'):
            add('C', 3, True, {'day': day, 'time': time}, 5)
    for seconds in (None, 0, 1, 86400, 86401, -5, 1.5, '5', True):
        add('C', 6, True, {'seconds': seconds}, 5)
    for at in ONCES + [None, 5, True]:
        base_ms = once_ms(at)
        for now in ([base_ms - 1, base_ms, base_ms + 1] if base_ms is not None else [1000]):
            add('C', 4, True, {'at': at}, now)
    fixed = len(cases)

    def make_text(pool):
        return pick(pool) if rng.random() < 0.8 else ''.join(pick('aé😀 \t\n\x00\x7f\x85　 xyz-_[]') for _ in range(rng.randrange(0, 12)))

    for _ in range(count):
        op = rng.choice('PPPPUUCCCCCLLKGGGGSSSSNT')
        if op == 'P':
            pick_case()
        elif op == 'U':
            text = pick(ONCES)
            roll = rng.random()
            if roll < 0.6 and text:
                at = rng.randrange(len(text))
                text = text[:at] + pick(['0', '9', '-', 'T', ':', ' ', 'a', '٣', '\n', '2', '1', '3']) + text[at + 1:]
            elif roll < 0.8:
                y, m, d = rng.randrange(0, 10000), rng.randrange(1, 13), rng.randrange(1, 32)
                text = f'{y:04d}-{m:02d}-{d:02d}T{rng.randrange(24):02d}:{rng.randrange(60):02d}'
            add('U', text)
        elif op == 'C':
            kind = rng.randrange(8)
            fields = {}
            if rng.random() < 0.8:
                fields['minute'] = pick([None, -1, 0, 5, 59, 60, 1.5, '5', True, rng.randrange(-5, 80)])
            if rng.random() < 0.8:
                fields['time'] = pick(TIMES + [None, 5, True])
            if rng.random() < 0.8:
                fields['day'] = pick([None, -1, 0, 3, 6, 7, 1.5, '3', True])
            if rng.random() < 0.8:
                fields['at'] = pick(ONCES + [None, 5])
            if rng.random() < 0.8:
                fields['seconds'] = pick([None, 0, 1, 86400, 86401, -5, 1.5, '5', True, rng.randrange(-3, 90000)])
            at_ms = once_ms(fields.get('at'))
            now = pick([stamp(), 1000, at_ms - 1 if at_ms is not None else 5, at_ms if at_ms is not None else 6,
                        at_ms + 1 if at_ms is not None else 7])
            add('C', kind, rng.random() < 0.9, fields, now)
        elif op == 'L':
            add('L', make_text(COMMANDS), pick([None, 1, 60, 3600, 0, 3601, -1, 1.5, 'x', True, rng.randrange(-3, 4000)]))
        elif op == 'K':
            add('K', rng.randrange(3), rng.random() < 0.2, make_text(COMMANDS))
        elif op == 'G':
            value = {}
            event = pick(['pr-opened', 'checks-failed', 'issue-labeled', 'issue-labeled', 'x', None, 5, 'MISSING'])
            if event != 'MISSING':
                value['event'] = event
            if rng.random() < 0.5:
                value['branch'] = pick(BRANCHES + [None, 5, True])
            if rng.random() < 0.6:
                roll = rng.random()
                value['labels'] = (None if roll < 0.05 else 'x' if roll < 0.1 else
                                   [pick(LABELS + [5, None]) for _ in range(pick([0, 1, 2, 3, 10, 11, 12]))])
            if rng.random() < 0.6:
                roll = rng.random()
                value['authors'] = (None if roll < 0.05 else 'x' if roll < 0.1 else
                                    [pick(LOGINS + [5, None]) for _ in range(pick([0, 1, 2, 3, 19, 20, 21]))])
            if rng.random() < 0.4:
                value['drafts'] = pick([True, False, None, 1, 'x'])
            if rng.random() < 0.4:
                value['anyone'] = pick([True, False, None, 1, 'x'])
            add('G', value)
        elif op == 'S':
            roll = rng.random()
            if roll < 0.06:
                add('S', pick([None, 'x', [], 5, True]))
                continue
            value = {}
            if rng.random() < 0.5:
                value['maxRuns'] = pick([None, 1, 999, 0, 1000, 1.5, '5', True, -3, rng.randrange(-2, 1100)])
            if rng.random() < 0.5:
                value['until'] = pick([None, '', 'garbage', 5, True, *ZONES, *ONCES])
            if rng.random() < 0.5:
                value['when'] = pick([None, 5, *[unicodedata.normalize('NFC', w) for w in WHENS]])
            add('S', value)
        elif op == 'N':
            kind = rng.randrange(4)
            ms = pick([stamp(), -stamp(), 8_000_000_000_000_000, -8_000_000_000_000_000, 0])
            add('N', kind, ms, pick([stamp(), ms, ms - 1, ms + 1, -stamp()]))
        else:
            n = rng.randrange(0, 70)
            live = pick([-1, rng.randrange(0, 70), 29, 30, 31])
            add('T', [[1000 + i, int(i == live or (i > 31 and rng.random() < 0.03))] for i in range(n)])
    return cases, fixed


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def integer(value):
        return isinstance(value, int) and not isinstance(value, bool)

    def opt_int(value):
        return str(value) if integer(value) else '~'

    def string(value):
        return opt(value if isinstance(value, str) else None)

    op, *args = case['input']
    if op == 'P':
        due, next_at, now, prev, boot, last = args
        fields = [len(due), *due, next_at, now, opt_int(prev), boot, opt_int(last)]
    elif op == 'U':
        fields = [text(args[0])]
    elif op == 'C':
        kind, object_, v, now = args
        at = v.get('at')
        fields = [kind, int(object_), opt_int(v.get('minute')), string(v.get('time')), opt_int(v.get('day')),
                  opt_int(once_ms(at) if kind == 4 else None), opt_int(v.get('seconds')), now]
    elif op == 'L':
        command, timeout = args
        fields = [text(command), opt_int(timeout), int(timeout is not None and not integer(timeout))]
    elif op == 'K':
        fields = [args[0], int(args[1]), text(args[2])]
    elif op == 'G':
        v, = args
        event = v.get('event')
        event_id = {'pr-opened': 1, 'checks-failed': 2, 'issue-labeled': 3}.get(event, 0) if isinstance(event, str) else 0
        branch = v.get('branch')
        has_branch = 'branch' in v and branch != ''
        branch_bad = has_branch and not isinstance(branch, str)
        fields = [event_id, opt(branch if has_branch and isinstance(branch, str) else None), int(branch_bad)]
        for name in ('labels', 'authors'):
            if name not in v:
                fields += [0, 0]
            elif not isinstance(v[name], list):
                fields += [1, 0]
            else:
                fields += [2, len(v[name]), *[text(item if isinstance(item, str) else '') for item in v[name]]]
        for name in ('drafts', 'anyone'):
            flag = v.get(name, 'MISSING')
            fields.append(0 if flag == 'MISSING' else 1 if flag is False else 2 if flag is True else 3)
    elif op == 'S':
        v, = args
        if v is None:
            fields = [0, '~', 0, 0, '~', '~']
        elif not isinstance(v, dict):
            fields = [1, '~', 0, 0, '~', '~']
        else:
            maxr = v.get('maxRuns')
            until = v.get('until')
            when = v.get('when')
            fields = [2, opt_int(maxr), int(maxr is not None and not integer(maxr)),
                      int(until is not None), opt_int(until_ms(until)),
                      '~' if when is None else text(when if isinstance(when, str) else '')]
    elif op == 'Y':
        fields = [int(a) for a in args]
    elif op == 'D':
        fields = [int(args[0]), args[1], int(args[2])]
    elif op == 'N':
        kind, ms, now = args
        fields = [str(ms) if kind == 3 else '~', now]
    elif op == 'T':
        runs, = args
        fields = [len(runs)] + [x for run in runs for x in run]
    elif op == 'R':
        fields = [opt_int(args[0]), opt_int(args[1])]
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    expected = command(['node', HERE / 'judge.mjs', pinned, data], env={**os.environ, 'TZ': 'UTC'}).stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}', flush=True)
    return cases, expected, ''.join(map(harness_line, cases))


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, backend=None, source_path=HERE / 'root.pruv'):
    dest = work / name
    dest.mkdir()
    extra = []
    solution = HERE / 'hand/schedpick.rs'
    if backend:
        result = g2.compile_pruv('rs', str(source_path), str(dest), backend, [
            '--manifest', str(source_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen',
                                            rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', harness, '-o', runner, *extra])
    return runner, None


def compare(exe, name, judged):
    cases, expected, wire = judged
    answers = command([exe, 'cases'], input=wire).stdout.splitlines()
    if len(answers) != len(cases):
        raise RuntimeError(f'{name}: {len(answers)} output lines for {len(cases)} cases')
    errors = [(i, case['input'], want, got)
              for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('pick_future', 'if next_at > now {', 'if next_at >= now {'),
    ('pick_window', 'if next_at < now - 604800000 {', 'if next_at <= now - 604800000 {'),
    ('pick_ontime_strict', 'chosen > prev && prev >= now - 180000', 'chosen >= prev && prev >= now - 180000'),
    ('pick_gap', 'chosen > prev && prev >= now - 180000', 'chosen > prev && prev > now - 180000'),
    ('pick_noprev', 'else { on_time = chosen >= now - 180000; }', 'else { on_time = chosen > now - 180000; }'),
    ('pick_off_boot', 'at < boot_at && has_last && at > last', 'at <= boot_at && has_last && at > last'),
    ('pick_off_last', 'at < boot_at && has_last && at > last', 'at < boot_at && has_last && at >= last'),
    ('pick_order', 'if app_n == 0 && not_n == 0 { app_first = true; }', ''),
    ('pick_prev_fallback', 'None => { has_prev = has_last; prev = last; }', 'None => {}'),
    ('pick_chosen', 'let chosen: i64 = vec_get::<i64>(due, n - 1);', 'let chosen: i64 = vec_get::<i64>(due, 0);'),
    ('once_year', 'if year < 100 { return None; }', ''),
    ('once_leap', 'year % 100 != 0 || year % 400 == 0', 'year % 100 != 0'),
    ('once_thirty', 'month == 4 || month == 6 || month == 9 || month == 11', 'month == 4 || month == 6 || month == 9'),
    ('once_minute', 'digit(at, 14) > 5', 'digit(at, 14) > 6'),
    ('time_hour', 'h0 == 50 && h1 <= 51', 'h0 == 50 && h1 <= 52'),
    ('time_minute', 'hour && m0 <= 53', 'hour && m0 <= 54'),
    ('repeat_past', 'if ms <= now { return RepeatCheck::OncePast; }', 'if ms < now { return RepeatCheck::OncePast; }'),
    ('repeat_every', '1 <= s && s <= 86400', '1 <= s && s <= 86401'),
    ('repeat_minute', 'if 0 <= m && m <= 59 { return RepeatCheck::Good; }', 'if 0 <= m && m <= 60 { return RepeatCheck::Good; }'),
    ('space_nbsp', 'a == 194 && b[i + 1] == 160', 'a == 194 && b[i + 1] == 161'),
    ('space_c1', 'if 128 <= n1 && n1 <= 159 { return 2; }', 'if 128 <= n1 && n1 <= 158 { return 2; }'),
    ('units_astral', 'if c >= 240 { units = units + 2; }', 'if c >= 240 { units = units + 1; }'),
    ('command_cap', 'trim_over(command, false, 2000)', 'trim_over(command, false, 2001)'),
    ('control_tab', 'if !(tab_ok && c == 9) { return true; }', 'if true { return true; }'),
    ('control_c1', 'c == 194 && i + 1 < n', 'c == 195 && i + 1 < n'),
    ('control_ls', 'd == 128 && (e == 168 || e == 169)', 'd == 128 && e == 168'),
    ('login_bot', 'b[hi - 5] == 91', 'b[hi - 5] == 92'),
    ('login_len', 'core < 1 || core > 39', 'core < 1 || core > 40'),
    ('github_branch_cap', 'units_over(text, 0, usize(len(text)), 100)', 'units_over(text, 0, usize(len(text)), 101)'),
    ('github_labels_max', 'n < 1 || n > 10 {', 'n < 1 || n > 11 {'),
    ('github_label_cap', 'trim_over(item, false, 50)', 'trim_over(item, false, 51)'),
    ('github_actors', 'authors_kind != Field::List || n > 20', 'authors_kind != Field::List || n > 21'),
    ('stop_runs', 'if r < 1 || r > 999 {', 'if r < 1 || r > 1000 {'),
    ('stop_when_cap', 'trim_over(text, true, 500)', 'trim_over(text, true, 501)'),
    ('stop_when_wide', 'trim_range_empty(text, true) || trim_over(text, true, 500)', 'trim_range_empty(text, false) || trim_over(text, true, 500)'),
    ('trim_runs_live', 'if live >= 30 && live < n { stop = 29; }', 'if live > 30 && live < n { stop = 29; }'),
    ('done_once', 'if done && repeat_once {', 'if repeat_once {'),
    ('until_edge', 'return now >= at;', 'return now > at;'),
    ('same_terminal', '&& !terminal &&', '&& terminal &&'),
    ('precheck_github', 'if repeat_github { return PrecheckCheck::RepeatOnly; }', ''),
    ('local_timeout', 'Some(s) => { if s < 1 || s > 3600 { return LocalCheck::Timeout; } },', 'Some(s) => { if s < 1 || s > 3601 { return LocalCheck::Timeout; } },'),
]


def mutants(work, g2, judged, selected):
    original = (HERE / 'root.pruv').read_text(encoding='utf-8')
    failed = False
    for name, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / 'pruv.json', dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare(exe, name, judged)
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
            result = command([*clock, executables[lane], 'smoke', args.rounds])
            for line in result.stdout.splitlines():
                row = json.loads(line)
                rows[lane].setdefault(row['cell'], []).append(row)
            if clock:
                pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                match = re.search(pattern, result.stderr)
                if not match:
                    raise RuntimeError(f'{lane}: max RSS was unavailable')
                rss[lane].append(int(match[1]) * (1024 if linux else 1))

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps),
                statistics.median(rep['allocs'] for rep in reps),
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
    with TemporaryDirectory(dir=HERE, prefix='.schedpick-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'], _ = build(work, 'hand', g2)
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
                exe, error = build(work, backend, g2, backend)
                if error:
                    print(f'{lane}: compile/verify failed {error}', flush=True)
                    failed = True
                    continue
                executables[lane] = exe
                if run_cases or (run_mutants and backend == 'rust'):
                    failed |= compare(exe, lane, judged)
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

