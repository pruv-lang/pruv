"""LMAP-VB differential cases, mutation checks, and performance smoke (Lair src/backend/github.ts)."""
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
COMMIT = 'eaaf5fab3'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/github.ts'
RANGES = [
    (BACKEND, 420, 420, '22bed89535689939acffef1bcf1115b944ac3bceca9aea94f5c13fa0a0ebfdd1'),
    (BACKEND, 531, 532, '368ff635f88184e8c37cff14eddfc30bd8ce0df50801c02b85a7fa5e077b01a7'),
    (BACKEND, 535, 538, '553ae9f8ebedd1679176954ab6d7b81d12ac059c8583e493769689e40159d1ff'),
    (BACKEND, 564, 567, '9c37c2b1118579b51eb23bc2fc988ca0534f33186b86678fc1d122ae55e78144'),
    (BACKEND, 608, 616, 'be086923c7bef9b3061e4b593cdcb310588964f95e2f46af6ab1fa8c0d6400f7'),
    (BACKEND, 650, 662, 'b512800aef707b24e23b7438ebf60185aad5c2f281462732362bcd22e86b2461'),
    (BACKEND, 665, 673, '7616a7d272d7ad016871a8e461cc29e1dfe29e1089a18df5fb27e8b69ea17cda'),
    (BACKEND, 710, 714, 'd986fd6843edcf6771551801ddfa79804c89fa9a73ee53c1d7e56b2acf88b0af'),
    (BACKEND, 812, 812, '00f27308f59b86112dbc93558f7a79395cd2563af9eeff872960f05a5e950208'),
    (BACKEND, 1028, 1028, '85f49ca3416071c2dc1ec5af55dd6af2a1b7e4c311c4b0e67c584603461bf884'),
    (BACKEND, 1097, 1104, 'ac07e9b92e48355e35905c908e620fd1e8664bc59271e2de0049c1976957a530'),
    (BACKEND, 1106, 1106, 'ccf04126a9e8661de084f508ab862c7a32c88a77dd5cf10eb666bde4467c607b'),
    (BACKEND, 1318, 1318, 'f35616c73fd22d2331ea762a9fb4a19df759165f461bf231b2d888e4235c4e83'),
    (BACKEND, 1349, 1360, 'b0e4a9cc0389cd581f71c2ff5a3c89817b4f678536745fcfea7f1a3ccce16a43'),
    (BACKEND, 1401, 1404, '199cbbbff8194fc62d887d703d708522570040b0b25a3ca3ca2f72211e7158dc'),
]
EXPORTS = ('export { prDiffers, nextCheck, watchNote, latest, branchTitle, checkCreateInput, escapeRe, '
           'maskRegistered, cut };')
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/ghwatch.rs'),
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
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


STATES = 3
SUMMARIES = 7
BUCKETS = 6
# JS String.prototype.trim whitespace and near misses.
JSWS = [' ', '\t', '\n', '\x0b', '\x0c', '\r', '\xa0', ' ', *[chr(c) for c in range(0x2000, 0x200b)], ' ', ' ',
        ' ', ' ', '　', '﻿']
NOTWS = ['᠎', '​', '\u0085', '‌', '⁠', '\x1f', '\x7f', '\x80']
ALPHA = list('abcdefghijklmnopqrstuvwxyz0123456789-_/.|') + ['é', '😀', '中', 'İ', '￿', '', ' ', 'A', 'Z']
NOW = [0, 1, 1_000, 59_999, 60_000, 299_999, 300_000, 1_765_000_000_000, -1_000_000, 8_640_000_000_000_000 - 600_000,
       -8_640_000_000_000_000]
STAMPS = ['2026-12-09T10:11:12Z', '2026-12-09T10:11:12.345Z', '2026-12-09T10:11:12+09:00', '2026-12-09T10:11:12-0530',
          '2026-12-09T10:11:12+09', '2026-12-09T10:11:12+9:00', '2026-12-09T10:11', '2026-12-09T1', '2026-12-09T:', '2026-12-09T.',
          '2026-12-09T', '2026-12-09 10:11:12Z', '2026-13-45T99:99:99Z', '2026-1-09T10:11:12Z', '20261-12-09T10:11:12Z',
          '2026-12-09T10:11:12+09:0', '2026-12-09T10:11:12+0900x', '2026-12-09T10:11:12z', '2026-12-09T10:11:12+09:00:00',
          '9999-12-31T23:59:59Z', '0000-01-01T00:00:00Z', '275760-09-13T00:00:00Z', '2026-12-09T10:11:12-', '2026-12-09T10::12',
          '2026-12-09T10:11:12...', '2026-12-09T10:11:12+0', '1970-01-01T00:00:00.000+00:00']
LAST = ['', 'junk', '2026-12-09T10:11:12Z', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00.001Z', '+275760-09-13T00:00:00.000Z',
        '-271821-04-20T00:00:00.000Z', '2026-12-09', '2026-12-09T10:11:12+09:00']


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
        return any(any(ord(ch) > 0xFFFF for ch in t) for t in texts if isinstance(t, str))

    def rcheck(names=None):
        name = pick(names or ['build', 'lint', 'test (linux)', 'test (mac)', '', 'b|c', 'é', '😀', '￿', 'a\nb']) if rng.random() < 0.8 \
            else rtext(rng.randrange(0, 8))
        run = None if rng.random() < 0.2 else pick(['', '1', '12', '999', rtext(rng.randrange(0, 4), list('0123456789'))])
        job = None if rng.random() < 0.2 else pick(['', '7', '77', '1234', rtext(rng.randrange(0, 4), list('0123456789'))])
        return [name, run, job, rng.randrange(BUCKETS)]

    def rchecks(lo=0, hi=6, names=None):
        return [rcheck(names) for _ in range(rng.randrange(lo, hi))]

    def snap(**kw):
        base = dict(state=0, summary=5, head='abc', draft=False, review='')
        base.update(kw)
        return base

    # --- P prDiffers
    a = snap()
    add('P', before=None, after=a)
    add('P', before=a, after=a)
    for field, values in (('state', [1, 2]), ('summary', list(range(7))), ('head', ['', 'abd', 'ab', 'abcd', 'é']), ('draft', [True]),
                          ('review', ['APPROVED', 'CHANGES_REQUESTED', 'REVIEW_REQUIRED', ' '])):
        for value in values:
            add('P', before=a, after=snap(**{field: value}))
            add('P', before=snap(**{field: value}), after=a)

    # --- N nextCheck
    pending = [['t', '1', '2', 2]]
    passed = [['t', '1', '2', 0]]
    for state in range(STATES):
        for checks in ([], pending, passed, passed + pending):
            for retry in (None, 5, -5, 10**15):
                for until in (None, 0, 1_000, 2_000):
                    for once in (None, 0, 61_000, 10**12):
                        for viewed, folder in ((None, True), (700_000, True), (700_000, False), (1_000_000 - 300_000, True),
                                               (1_000_000 - 299_999, True)):
                            for paused in (0, 1_000_000):
                                add('N', state=state, checks=checks, lastChecked=pick(LAST[:4]), retryAt=retry, watchUntil=until, once=once,
                                    viewed=viewed, folder=folder, folderEmpty=rng.random() < 0.5, now=1_000 if until else 1_000_000, paused=paused)
    for last in LAST:
        for now in NOW:
            for viewed in (None, now, now - 299_999, now - 300_000, now + 5):
                add('N', state=0, checks=passed, lastChecked=last, retryAt=None, watchUntil=None, once=None, viewed=viewed, folder=True,
                    folderEmpty=False, now=now, paused=0)
            add('N', state=0, checks=pending, lastChecked=last, retryAt=None, watchUntil=None, once=now, viewed=None, folder=False,
                folderEmpty=False, now=now, paused=-10**15)

    # --- W watchNote
    for state in range(STATES):
        for checks in ([], pending, passed, [['a', None, None, 0]], [['a', None, '', 0]]):
            for before in (None, dict(head='abc', checks=checks), dict(head='xyz', checks=checks), dict(head='abc', checks=[]),
                           dict(head='abc', checks=[['b', '1', '9', 0]])):
                for until in (None, 5, 10**15):
                    for now in (0, 1_765_000_000_000, -1_000):
                        add('W', state=state, head='abc', checks=checks, before=before, watchUntil=until, now=now)
    jobs = [['a', '1', '1', 0], ['b', '1', '2', 0], ['c', '1', '', 0], ['d', '1', None, 0]]
    for k in range(16):
        before_checks = [j for i, j in enumerate(jobs) if k >> i & 1]
        for after in (jobs, jobs[:2], [['z', '1', '3', 0]], [['z', None, '2', 2]], [['z', '9', '', 0]]):
            add('W', state=0, head='h', checks=after, before=dict(head='h', checks=before_checks), watchUntil=pick([None, 7]), now=100)

    # --- R rateLimitPause
    prefixes = ['', 'API rate limit exceeded; resets at ', 'x', '1', '12345-', 'é', '😀 ', '2026-12-09T', '2026-12-09T10:11:12Z ']
    for stamp in STAMPS:
        for prefix in prefixes:
            for now in (0, 1_765_000_000_000, 1_765_270_000_000, 8_640_000_000_000_000 - 600_000):
                add('R', reason=prefix + stamp + pick(['', ' then', 'Z', '0', '+09:00']), now=now)
    for reason in ('', 'rate limit', '2026', '2026-12-09', 'a2026-12-09T1b', '12026-12-09T10:00:00Z', '2026-12-09T10:00:00Z2027-01-01T00:00:00Z'):
        add('R', reason=reason, now=1_000)

    # --- E checkEventKey parts
    add('E', checks=[], kd=False)
    for n in range(1, 6):
        for _ in range(30):
            checks = rchecks(n, n + 1)
            add('E', checks=checks, kd=astral(*[c[0] for c in checks]))
    add('E', checks=[['b', None, None, 0], ['a', None, None, 1], ['a', '', '', 2], ['a', '1', None, 3], ['a|', None, None, 4], ['a', '0', '0', 5]], kd=False)
    add('E', checks=[['￿', '1', '1', 0], ['😀', '1', '1', 0], ['', '1', '1', 0], ['é', '1', '1', 0]], kd=True)

    # --- L latest
    add('L', stamps=[], kd=False)
    for values in ([''], ['', ''], ['a'], ['b', 'a', 'c'], ['2026-01-01', '2025-12-31', ''], [5, None, '1'], [None], [True, 'x'],
                   ['😀', '￿'], ['', '😀', 'z'], ['a', 'ab', 'a\x00'], ['Z', 'a', 'é']):
        add('L', stamps=values, kd=astral(*values))

    # --- B branchTitle, X escapeRe
    branches = ['', 'main', 'feature/add-thing', 'user/feature/add_new--thing', 'a/b/', '/', '-', '__', '-a-', '_a_', 'a-_-b', ' a ', '-- a --',
                'x/ - a - ', 'x/　-a-　', 'x/﻿_a_﻿', 'é-é', '😀_😀', 'a\tb', 'feat/A__B', 'a/b-c_d e-f', 'x/᠎-a',
                'x/​-a', 'x/-\xa0-a-\xa0-', 'trailing-', '-leading']
    for b in branches:
        add('B', branch=b)
    for ws in JSWS + NOTWS:
        add('B', branch='x/' + ws + '-a' + ws + 'b-' + ws)
        add('B', branch=ws + '_' + ws)
    escapes = ['', 'a', '.*+?^${}()|[]\\', 'a.b', '\\\\', 'é.😀', 'x' * 100, '-/', '#', '&', 'a$1']
    for v in escapes:
        add('X', value=v)

    # --- C checkCreateInput
    titles = [None, 5, '', ' ', 'Title', '  Title  ', 'a\nb', 'a\rb', 'a\x00b', 'x' * 256, 'x' * 257, ' ' + 'x' * 256 + ' ', 'é' * 256,
              'é' * 257, '😀' * 128, '😀' * 129, 'x' * 255 + '😀', '﻿T﻿', '　T　', '᠎T', '\x85T', 'T\n', '\nT', '\x00']
    for title in titles:
        add('C', title=title, body='b', draft=False, session=None, exists=None)
    for ws in JSWS + NOTWS:
        add('C', title=ws + 'T' + ws, body='', draft=True, session=None, exists=None)
        add('C', title=ws, body='', draft=True, session=None, exists=None)
    bodies = [None, 5, '', 'b', 'x' * 65536, 'x' * 65537, '😀' * 32768, '😀' * 32769, 'a\x00', '\x00', 'é' * 65536, 'é' * 65537]
    for body in bodies:
        add('C', title='T', body=body, draft=True, session=None, exists=None)
    for draft in (True, False, 'x', None):
        for session in (None, 's', ''):
            for exists in (None, True, False):
                add('C', title='T', body='b', draft=draft, session=session, exists=exists)

    # --- M maskRegistered
    texts = ['', 'plain', 'KEY', 'a KEY b', 'KEY\nplain', 'plain\nKEY SECRET', 'x@y KEY\nKEY', '\n', 'KEY\n', '\nKEY', 'a\n\nKEY\n',
             'SECRET only', '@ only\nKEY', 'KEYKEY\nKEY KEY', 'é KEY 😀\n中', 'KE\nY', '[k] already', 'KEY\r\nKEY']
    for text in texts:
        add('M', text=text)

    # --- U cut
    for value in ('', 'a', 'x' * 3999, 'x' * 4000, 'x' * 4001, 'é' * 4000, 'é' * 4001, '😀' * 2000, '😀' * 2001, 'x' * 3999 + '😀',
                  'x' * 3998 + '😀', 'x' * 3998 + '😀y', 5, None, '中' * 5000):
        add('U', value=value, kd=astral(value))

    fixed = len(cases)
    for _ in range(count):
        kind = rng.randrange(10)
        if kind == 0:
            b = snap(state=rng.randrange(3), summary=rng.randrange(7), head=pick(['a', 'b', '']), draft=rng.random() < 0.5,
                     review=pick(['', 'APPROVED']))
            c = dict(b)
            field = pick(['state', 'summary', 'head', 'draft', 'review', None])
            if field:
                c[field] = snap(state=rng.randrange(3), summary=rng.randrange(7), head=pick(['a', 'b', '']), draft=rng.random() < 0.5,
                                review=pick(['', 'APPROVED']))[field]
            add('P', before=None if rng.random() < 0.1 else b, after=c)
        elif kind == 1:
            now = pick([1_000_000, 0, 10**12, -10**9])
            add('N', state=rng.randrange(3), checks=rchecks(), lastChecked=pick(LAST), retryAt=pick([None, None, now - 7, now + 9]),
                watchUntil=pick([None, now - 1, now, now + 1]), once=pick([None, None, now - 50_000, now + 70_000, now + 200_000]),
                viewed=pick([None, now, now - 299_999, now - 300_000, now - 1_000_000]), folder=rng.random() < 0.7,
                folderEmpty=rng.random() < 0.5, now=now, paused=pick([0, now, now + 100_000, -10**15]))
        elif kind == 2:
            after = rchecks()
            before = None if rng.random() < 0.2 else dict(head=pick(['h', 'h', 'g']), checks=rchecks() if rng.random() < 0.5 else after[:])
            add('W', state=pick([0, 0, 0, 1, 2]), head='h', checks=after, before=before, watchUntil=pick([None, 5]), now=pick([0, 10**12]))
        elif kind == 3:
            reason = rtext(rng.randrange(0, 10)) + pick(STAMPS + ['']) + rtext(rng.randrange(0, 6), list('0123456789:.+-TZ '))
            add('R', reason=reason, now=pick([0, 1_765_000_000_000, 1_765_270_000_000]))
        elif kind == 4:
            checks = rchecks(0, 12, names=['a', 'b', 'ab', 'a|b', 'é', '😀', '￿', '', 'B', ''])
            add('E', checks=checks, kd=astral(*[c[0] for c in checks]))
        elif kind == 5:
            values = [pick(['', None, 5, '2026-01-01T00:00:00Z', '2025-12-31T23:59:59Z', rtext(rng.randrange(0, 5))]) for _ in range(rng.randrange(0, 8))]
            add('L', stamps=values, kd=astral(*values))
        elif kind == 6:
            add('B', branch=rtext(rng.randrange(0, 20), ALPHA + JSWS[:6] + ['-', '_', '-', '_', '/']))
            add('X', value=rtext(rng.randrange(0, 20), ALPHA + list('.*+?^${}()|[]\\')))
        elif kind == 7:
            add('C', title=pick([None, rtext(rng.randrange(0, 12), ALPHA + JSWS[:8] + ['\n', '\x00'])]),
                body=pick([None, '', rtext(rng.randrange(0, 12), ALPHA + ['\x00'])]), draft=pick([True, True, False, 'x']),
                session=pick([None, 's']), exists=pick([None, True, False]))
        elif kind == 8:
            text = '\n'.join(rtext(rng.randrange(0, 8), ALPHA + ['KEY', 'SECRET', '@', 'K', 'E', 'Y']) for _ in range(rng.randrange(1, 6)))
            add('M', text=text)
        else:
            value = rtext(rng.randrange(3990, 4010), ['x', 'é', '😀', '中'])
            add('U', value=value, kd=astral(value))
    return cases, fixed


def harness_line(case, host):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def oint(value):
        return '~' if value is None else str(value)

    def checks(items):
        out = [len(items)]
        for name, run, job, bucket in items:
            out += [text(name), opt(run), opt(job), bucket]
        return out

    def snap(s):
        return [s['state'], s['summary'], text(s['head']), int(s['draft']), text(s['review'])]

    op = case['op']
    if op == 'P':
        fields = (['~'] if case['before'] is None else snap(case['before'])) + snap(case['after'])
    elif op == 'N':
        viewed = case['viewed'] if case['folder'] else None
        fields = [case['state'], *checks(case['checks']), host, oint(case['retryAt']), oint(case['watchUntil']), oint(case['once']),
                  oint(viewed), case['now'], case['paused']]
    elif op == 'W':
        before = case['before']
        fields = [case['state'], text(case['head']), *checks(case['checks'])]
        fields += ['~'] if before is None else [text(before['head']), *checks(before['checks'])]
        fields += [oint(case['watchUntil']), case['now']]
    elif op == 'R':
        fields = [text(case['reason']), host, case['now']]
    elif op == 'E':
        fields = checks(case['checks'])
    elif op == 'L':
        values = [v if isinstance(v, str) else '' for v in case['stamps']]
        fields = [len(values), *[text(v) for v in values]]
    elif op == 'B':
        fields = [text(case['branch'])]
    elif op == 'X':
        fields = [text(case['value'])]
    elif op == 'C':
        title = case['title'] if isinstance(case['title'], str) else None
        body = case['body'] if isinstance(case['body'], str) else None
        exists = None if case['session'] is None else ('1' if case['exists'] is True else '0')
        fields = [opt(title), opt(body), int(isinstance(case['draft'], bool)), oint(exists)]
    elif op == 'M':
        value = case['text']
        rows = []
        for line in value.split('\n'):
            rows += [text(line.replace('KEY', '[k]')), int('SECRET' in line or '@' in line)]
        fields = [text(value), int(value.replace('KEY', '[k]') != value), len(rows) // 2, *rows]
    elif op == 'U':
        fields = [text(case['value'] if isinstance(case['value'], str) else '')]
    else:
        raise RuntimeError(op)
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'], env={**os.environ, 'TZ': 'UTC'})
    rows = result.stdout.splitlines()
    if len(rows) != len(cases):
        raise RuntimeError(f'Node produced {len(rows)} answers for {len(cases)} cases')
    hosts, expected = zip(*(row.split('\t', 1) for row in rows))
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, list(expected), [harness_line(case, host) for case, host in zip(cases, hosts)]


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
    ('differs_review', 'root', '|| b.is_draft != after.is_draft || !string_eq(b.review, after.review);', '|| b.is_draft != after.is_draft;'),
    ('differs_none', 'root', '    None => { return true; },\n    Some(b) => {', '    None => { return false; },\n    Some(b) => {'),
    ('pending_bucket', 'root', 'bucket == Bucket::Pending { return true; }', 'bucket == Bucket::Fail { return true; }'),
    ('new_work_head', 'root', 'if !string_eq(before.head_oid, after.head_oid) { return true; }', ''),
    ('new_work_empty_job', 'root', 'if len(job) > 0 && !set_contains', 'if !set_contains'),
    ('cadence_pending', 'root', 'cadence = Some(last + 60000);', 'cadence = Some(last + 60001);'),
    ('cadence_viewed', 'root', 'cadence = Some(last + 180000);', 'cadence = Some(last + 60000);'),
    ('viewed_window', 'root', 'if viewed > now - 300000 {', 'if viewed >= now - 300000 {'),
    ('watching_strict', 'root', 'Some(until) => { watching = now < until; },', 'Some(until) => { watching = now <= until; },'),
    ('once_min', 'root', 'Some(o) => { if o < c { at = Some(o); } else { at = Some(c); } },', 'Some(o) => { at = Some(c); },'),
    ('paused_max', 'root', 'Some(a) => { if a > paused { return Some(a); } return Some(paused); },', 'Some(a) => { return Some(a); },'),
    ('retry_first', 'root', 'Some(retry) => { at = Some(retry); },', 'Some(retry) => { at = None; },'),
    ('note_arm', 'root', 'return Note::Arm(now + 300000);', 'return Note::Arm(now + 60000);'),
    ('note_clear_empty', 'root', 'if watching && !is_pending(checks) && len(checks) > 0 {', 'if watching && !is_pending(checks) {'),
    ('stamp_zone', 'root', 'if j < n && b[j] == 90 { return Some(j + 1); }', 'if j < n && b[j] == 90 { return Some(j); }'),
    ('stamp_colon_zone', 'root', 'b[j + 3] == 58 && digit(t, j + 4)', 'b[j + 3] == 46 && digit(t, j + 4)'),
    ('stamp_t', 'root', '&& b[i + 10] == 84)', '&& b[i + 10] == 32)'),
    ('stamp_body_dot', 'root', 'c == 58 || c == 46) { break; }', 'c == 58) { break; }'),
    ('pause_future', 'root', 'Some(a) => { if a > now { return a; } },', 'Some(a) => { return a; },'),
    ('pause_ten_min', 'root', 'return now + 600000;', 'return now + 60000;'),
    ('title_256', 'root', 'units_over(t, lo, hi, 256)', 'units_over(t, lo, hi, 255)'),
    ('title_cr', 'root', 'if c == 13 || c == 10 || c == 0 { return true; }', 'if c == 10 || c == 0 { return true; }'),
    ('body_nul', 'root', '|| has_nul(text) { return Err(CreateBad::Body); }', ' { return Err(CreateBad::Body); }'),
    ('session_check', 'root', 'Some(e) => { if !e { return Err(CreateBad::Session); } },', 'Some(e) => {},'),
    ('event_sep', 'root', '  row = string_push_char(move row, 124);\n  match c.run_id', '  row = string_push_char(move row, 47);\n  match c.run_id'),
    ('event_sort', 'root', 'vec_sort_by::<String>(inout rows, by_row);', ''),
    ('event_bucket', 'root', 'Bucket::Skip => { row = string_push_str(move row, "skip"); },', 'Bucket::Skip => { row = string_push_str(move row, "skipped"); },'),
    ('title_slash', 'root', 'if b[i] == 47 { lo = i + 1; }', 'if b[i] == 47 { lo = i; }'),
    ('title_dash', 'root', 'fn dash(c: u8) -> bool { return c == 45 || c == 95; }', 'fn dash(c: u8) -> bool { return c == 45; }'),
    ('escape_bracket', 'root', '|| c == 124 || c == 91 || c == 93 || c == 92;', '|| c == 124 || c == 91 || c == 92;'),
    ('latest_order', 'root', 'vec_get::<String>(stamps, x)) > 0 { best = Some(i); }', 'vec_get::<String>(stamps, x)) < 0 { best = Some(i); }'),
    ('latest_empty', 'root', 'if len(vec_get::<String>(stamps, i)) > 0 {', 'if len(vec_get::<String>(stamps, i)) >= 0 {'),
    ('mask_whole', 'root', 'if row.whole { out = string_push_str(move out, "<redacted>"); }', 'if row.whole { out = string_push_str(move out, "<masked>"); }'),
    ('mask_changed', 'root', 'if !changed { return Masked', 'if changed { return Masked'),
    ('cut_4000', 'root', 'if !units_over(value, 0, n, 4000) {', 'if !units_over(value, 0, n, 3999) {'),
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
    with TemporaryDirectory(dir=HERE, prefix='.ghwatch-') as directory:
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
