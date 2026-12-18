"""LMAP-WB differential cases, mutation checks, and performance smoke (Lair src/backend/github.ts watch schedule and log tail)."""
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
COMMIT = '9c8d6e0f8'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/github.ts'
# (path, first, last, sha256, wrapper before, wrapper after): the watchRound, startGithubWatch and readCheckLog pieces are
# statements inside larger functions, so the oracle wraps them in a small function with the same free names.
RANGES = [
    (BACKEND, 158, 160, '1e493fd6fec7ef27704306ad6cf738d13db23a64f8aef034bb1a3767d6701668', '', ''),
    (BACKEND, 531, 531, 'cdd2bc329dfccb576c72f17cef76cc10a36988f083eba289ec12f17d7f96bd24', '', ''),
    (BACKEND, 608, 616, 'be086923c7bef9b3061e4b593cdcb310588964f95e2f46af6ab1fa8c0d6400f7', '', ''),
    (BACKEND, 641, 641, '41c644843a209b0c97274463973624abc57769d9cf771910f5b15f963e0c6521', '', ''),
    (BACKEND, 643, 647, '108e98852b54782961c0d13c0b5d0dfe59744f6b747a0033cc16379306f5e752', '', ''),
    (BACKEND, 650, 662, 'b512800aef707b24e23b7438ebf60185aad5c2f281462732362bcd22e86b2461', '', ''),
    (BACKEND, 682, 687, '86be4c7524f0e4af9964bb37aa55614205c85a669ddbd39651c73e91291fc82c', '', ''),
    (BACKEND, 694, 707, 'c85b0afc94421627b9d666a09ac6e6471443e101f878f511ca0295cb9abc228f', '', ''),
    (BACKEND, 710, 714, 'd986fd6843edcf6771551801ddfa79804c89fa9a73ee53c1d7e56b2acf88b0af', '', ''),
    (BACKEND, 747, 751, '4d34cbb8282315956b89ebe9bb6ba99bfdbc0c9743deff5e66eddce84a1472b5',
     'function dueOf(current) {', '  return due;\n}'),
    (BACKEND, 758, 758, '67478513835a0f7485e0cf401aad92fbe0886d61abc35e52190de781393b326b',
     'function busyOf(pr, entry) {\n  for (let one = 0; one < 1; one++) {', '    return false;\n  }\n  return true;\n}'),
    (BACKEND, 763, 768, 'f61cb69b096bc13b813869bd0a68421da95d97aab4e9f59b315d5eed6a87ef46',
     'function onResult(current, key, result) {', '}'),
    (BACKEND, 789, 790, '1cc281fa65f1d98fbc4b8936c67a239b205a8545b81abbdbefb304d68684421d',
     'function bootOf(store, options) {', '  return due;\n}'),
    (BACKEND, 1317, 1317, '1b45633ebc767e68db3554b0f072370583a9c978a68847cd85b64f7463404b8d', '', ''),
    (BACKEND, 1382, 1383, '3a44d80bb427bd17eec14bbba8a0ba209dfcc2a58612da6291d037bd9155fabe',
     'function logText(ran, check) {', '  return whole;\n}'),
    (BACKEND, 1393, 1395, '101f249577369fb215f47eaf6dc02301232dc5c41fbb4b703a53cb932b9883c9',
     'function logTail(masked, check, hidden, ran) {', '}'),
]
EXPORTS = ('export { dueOf, watchArm, busyOf, onResult, bootOf, logText, logTail };\n'
           'export function setPaused(value) { ghPausedUntil = value; }\n'
           'export function getPaused() { return ghPausedUntil; }')
# Two pieces: `tail` holds log_tail, whose result record rs/llvm refuses (LMAPWB-G1). The hand lane builds the one hand
# file once (piece `root`, every op); rs/llvm reports the tail piece as refused and its ops as not built.
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', ops='DKBYAT'),
    'tail': dict(root='tail/root.pruv', manifest='tail/pruv.json', ops='L', llvm_refused='small_int_unsupported'),
}
HAND = 'hand/ghsched.rs'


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

    def block(first, last, digest, before, after):
        text = '\n'.join(lines[first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{BACKEND}:{first}-{last} differs from Lair {COMMIT}')
        return '\n'.join(part for part in (before, text, after) if part)

    blocks = [block(*r[1:]) for r in RANGES]
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


STATES = 3
BUCKETS = 6
MS = 8_640_000_000_000_000
JSWS = [' ', '\t', '\n', '\x0b', '\x0c', '\r', '\xa0', ' ', *[chr(c) for c in range(0x2000, 0x200b)], ' ', ' ',
        ' ', ' ', '　', '﻿']
NOTWS = ['᠎', '​', '\x85', '‌', '⁠', '\x1f', '\x7f', '\x80']
ALPHA = list('abcdefghijklmnopqrstuvwxyz0123456789-_/.|') + ['é', '😀', '中', 'İ', '￿', '', ' ', 'A', 'Z']
NOW = [0, 1, 1_000, 60_000, 1_765_000_000_000, -1_000_000, MS - 600_000, -MS]
LAST = ['', 'junk', '2026-12-09T10:11:12Z', '1970-01-01T00:00:00Z', '1970-01-01T00:00:00.001Z', '+275760-09-13T00:00:00.000Z',
        '-271821-04-20T00:00:00.000Z', '2026-12-09', '2026-12-09T10:11:12+09:00']
FOLDERS = [None, '', '/a', '/b', '/a/', 'é/😀']
STAMPS = ['2026-12-09T10:11:12Z', '2026-12-09T10:11:12.345Z', '2026-12-09T10:11:12+09:00', '2026-12-09T10:11', '2026-12-09T:',
          '2026-13-45T99:99:99Z', '9999-12-31T23:59:59Z', '0000-01-01T00:00:00Z', '275760-09-13T00:00:00Z', '1970-01-01T00:00:00.000+00:00']


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n, alphabet=ALPHA):
        return ''.join(rng.choice(alphabet) for _ in range(n))

    def add(op, **fields):
        cases.append({'op': op, **fields})

    def rcheck():
        return [pick(['build', 'test', '', 'é']), pick([None, '', '1']), pick([None, '', '7']), rng.randrange(BUCKETS)]

    def entry(now, **kw):
        base = dict(retryAt=None, watchUntil=None, once=None, failures=0)
        base.update(kw)
        return base

    def rentry(now):
        if rng.random() < 0.25:
            return None
        return entry(now, retryAt=pick([None, None, now - 7, now + 9, now + 400, now + 70_000]),
                     watchUntil=pick([None, None, now - 1, now, now + 1]),
                     once=pick([None, None, now - 50_000, now, now + 501, now + 70_000, now + 200_000]),
                     failures=pick([0, 1, 4, 9]))

    def rpr(now):
        return dict(state=pick([0, 0, 0, 1, 2]), checks=[rcheck() for _ in range(rng.randrange(0, 4))], lastChecked=pick(LAST),
                    folder=pick(FOLDERS), entry=rentry(now))

    def rviewed(now):
        return [[f, pick([now, now - 299_999, now - 300_000, now + 5, -MS])] for f in FOLDERS[1:] if rng.random() < 0.4]

    # --- D due filter + watchArm delay
    add('D', prs=[], viewed=[], now=0, paused=0)
    for now in NOW:
        for d in (-1, 0, 1, 499, 500, 501, 59_999, 60_000, 60_001, 10**9):
            for paused in (0, now + d + 1, -MS):
                add('D', prs=[dict(state=0, checks=[], lastChecked='', folder=None, entry=entry(now, retryAt=now + d))],
                    viewed=[], now=now, paused=paused)
        for state in range(STATES):
            for bucket in range(BUCKETS):
                for last in LAST:
                    for until in (None, now, now + 1):
                        add('D', prs=[dict(state=state, checks=[['t', '1', '2', bucket]], lastChecked=last, folder='/a',
                                           entry=entry(now, watchUntil=until, once=pick([None, now + 59_000, now + 70_000])))],
                            viewed=pick([[], [['/a', now - 299_999]], [['/a', now - 300_000]]]), now=now, paused=0)
        # viewed lookups: empty folder never looked up even when the map has ''.
        for folder in FOLDERS:
            for at in (now, now - 299_999, now - 300_000, now + 5):
                add('D', prs=[dict(state=0, checks=[], lastChecked=LAST[2], folder=folder, entry=None)],
                    viewed=[['', at], ['/a', at], ['é/😀', at]], now=now, paused=0)
        # earliest of several, ties, and range walk between PRs (pending check of a neighbour must not count).
        add('D', prs=[dict(state=0, checks=[['p', None, None, 2]], lastChecked='', folder=None, entry=None),
                      dict(state=0, checks=[], lastChecked='', folder=None, entry=None),
                      dict(state=0, checks=[['q', None, None, 0]], lastChecked='', folder=None, entry=entry(now, once=now + 9))],
            viewed=[], now=now, paused=0)
        for _ in range(40):
            add('D', prs=[rpr(now) for _ in range(rng.randrange(0, 6))], viewed=rviewed(now), now=now,
                paused=pick([0, now, now + 100_000, -10**15]))

    # --- K watchKick
    for folder in FOLDERS[1:]:
        for now in NOW:
            add('K', prs=[f for f in FOLDERS], folder=folder, now=now)
    add('K', prs=[], folder='/a', now=5)
    add('K', prs=['/a', '/a', None, '/A'], folder='/a', now=5)

    # --- B boot
    for now in NOW:
        for boot in ('absent', None, 0, 1, -5, 2000, 10**12, -10**12):
            add('B', now=now, boot=boot)

    # --- Y busy skip
    for folder in FOLDERS:
        for refreshing in ([], ['/a'], ['', '/a', 'é/😀'], ['/b']):
            for now in (0, 1_765_000_000_000, -MS, MS - 600_000):
                add('Y', folder=folder, refreshing=refreshing, now=now,
                    entry=entry(now, retryAt=pick([None, 5]), watchUntil=pick([None, 6]), once=pick([None, 7]), failures=pick([0, 3])))

    # --- A result handling
    reasons = ['', 'boom', 'API rate limit exceeded', *[p + s for s in STAMPS for p in ('', 'resets at ', 'x9 ')]]
    for outcome in ('ok', 'rate', 'other'):
        for failures in (0, 1, 2, 3, 4, 5, 10, 10**9):
            for now in (0, 1_765_000_000_000, 1_765_270_000_000, -MS, MS - 600_000):
                for paused in (0, now - 1, now + 1, now + 600_000, 253_402_300_799_999, -10**15):
                    add('A', entry=entry(now, retryAt=pick([None, 1]), watchUntil=pick([None, 2]), once=pick([None, 3]), failures=failures),
                        outcome=outcome, reason=pick(reasons) if outcome == 'rate' else 'x', now=now, paused=paused)
    for reason in reasons:
        add('A', entry=entry(0, failures=1), outcome='rate', reason=reason, now=1_765_000_000_000, paused=0)
    add('A', entry=None, outcome='rate', reason='', now=0, paused=0)
    add('A', entry=None, outcome='other', reason='', now=0, paused=5)

    # --- T log text
    for stdout in ('', ' ', '\r\n', '\r\n\r\n', 'a\r\nb', '\r\r\n', '\r', '\n\r', 'a\r', 'a\r\n', '\r\na', '\r\n\r\na\r\n\r', 'x',
                   'é\r\n😀', '\r\n' * 50 + 'z'):
        add('T', stdout=stdout)
    for ws in JSWS + NOTWS:
        add('T', stdout=ws)
        add('T', stdout=ws + '\r\n' + ws)
        add('T', stdout=ws + 'a')

    # --- L log tail (20000 UTF-16 units)
    for value in ('', 'a', 'x' * 19_999, 'x' * 20_000, 'x' * 20_001, 'é' * 20_001, '中' * 20_001, '😀' * 10_000, '😀' * 10_001,
                  'x' + '😀' * 10_000, 'xxx' + '😀' * 10_000, 'x' * 19_999 + '😀', 'x' * 20_000 + '😀', '😀' + 'x' * 20_000,
                  '😀' + 'x' * 19_999, 'é😀' * 8000):
        add('L', masked=value, kd=any(ord(ch) > 0xFFFF for ch in value))

    fixed = len(cases)
    for _ in range(count):
        kind = rng.randrange(7)
        now = pick(NOW)
        if kind == 0:
            add('D', prs=[rpr(now) for _ in range(rng.randrange(0, 8))], viewed=rviewed(now), now=now,
                paused=pick([0, now, now + 100_000, -10**15]))
        elif kind == 1:
            add('K', prs=[pick(FOLDERS) for _ in range(rng.randrange(0, 6))], folder=pick(FOLDERS[1:]), now=now)
        elif kind == 2:
            add('B', now=now, boot=pick(['absent', None, rng.randrange(-10**6, 10**6)]))
        elif kind == 3:
            add('Y', folder=pick(FOLDERS), refreshing=[f for f in FOLDERS[1:] if rng.random() < 0.4], now=now,
                entry=rentry(now) or entry(now))
        elif kind == 4:
            add('A', entry=rentry(now), outcome=pick(['ok', 'rate', 'other']),
                reason=rtext(rng.randrange(0, 6)) + pick(STAMPS + ['']) + rtext(rng.randrange(0, 4), list('0123456789:.+-TZ ')),
                now=now, paused=pick([0, now, now + 700_000, -10**15]))
        elif kind == 5:
            add('T', stdout=''.join(pick(['\r', '\n', '\r\n', ' ', 'a', 'é', '　', '﻿']) for _ in range(rng.randrange(0, 12))))
        else:
            value = rtext(rng.randrange(19_990, 20_010), ['x', 'é', '😀', '中'])
            add('L', masked=value, kd=any(ord(ch) > 0xFFFF for ch in value))
    return cases, fixed


def harness_line(case, host):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def oint(value):
        return '~' if value is None else str(value)

    def entry(e):
        return ['~'] if e is None else ['E', oint(e['retryAt']), oint(e['watchUntil']), oint(e['once']), e['failures']]

    op = case['op']
    if op == 'D':
        lasts = [] if host == '-' else host.split(',')
        fields = [case['now'], case['paused'], len(case['viewed'])]
        for folder, at in case['viewed']:
            fields += [text(folder), at]
        fields.append(len(case['prs']))
        for i, (pr, last) in enumerate(zip(case['prs'], lasts)):
            fields += [text(f'k{i}'), pr['state'], opt(pr['folder']), last, *entry(pr['entry']), len(pr['checks'])]
            for name, run, job, bucket in pr['checks']:
                fields += [text(name), opt(run), opt(job), bucket]
    elif op == 'K':
        fields = [case['now'], text(case['folder']), len(case['prs']), *[opt(f) for f in case['prs']]]
    elif op == 'B':
        fields = [case['now'], '~' if case['boot'] in ('absent', None) else case['boot']]
    elif op == 'Y':
        fields = [host, case['now'], *entry(case['entry'])]
    elif op == 'A':
        kind = {'ok': 0, 'rate': 1, 'other': 2}[case['outcome']]
        fields = [kind, '~' if host == '.' else host, case['now'], case['paused'], *entry(case['entry'])]
    elif op == 'T':
        fields = [text(case['stdout'])]
    elif op == 'L':
        fields = [text(case['masked'])]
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
    solution = HERE / HAND
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = ['--cfg', 'piece_tail'] if piece == 'tail' else []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra += llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / 'harness.rs').read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm,piece_tail)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged, missing=''):
    """Each piece's runner answers its own ops and `?` for the rest; ops in `missing` have no built piece."""
    cases, expected, wire = judged
    answers = ['?'] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = [got if got != '?' else old for old, got in zip(answers, out)]
    skipped = sum(1 for case in cases if case['op'] in missing)
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers))
              if case['op'] not in missing and got != want]
    for i, case, want, got in errors[:3]:
        print(f'{name} case {i} {repr(case)[:240]}: expected {repr(want)[:240]}, got {repr(got)[:240]}')
    note = f' ({skipped} cases of ops {missing} not built: LMAPWB-G1)' if skipped else ''
    print(f'{name}: {len(cases) - skipped} cases, {len(errors)} differences{note}', flush=True)
    return bool(errors)


MUTANTS = [
    ('due_le', 'root', 'Some(at) => { if at <= now { out', 'Some(at) => { if at < now { out'),
    ('sleep_max', 'root', 'if e >= now + 60000 { return Some(60000); }', 'if e >= now + 50000 { return Some(50000); }'),
    ('sleep_min', 'root', 'if e <= now + 500 { return Some(500); }', 'if e <= now + 499 { return Some(499); }'),
    ('sleep_earliest', 'root', 'Some(e) => { if at < e { earliest = Some(at); } },', 'Some(e) => { if at > e { earliest = Some(at); } },'),
    ('kick_eq', 'root', 'if string_eq(f, folder) {', 'if !string_eq(f, folder) {'),
    ('boot_default', 'root', 'None => { return now + 2000; }', 'None => { return now + 3000; }'),
    ('done_once', 'root', 'once: None, failures: 0 }, paused: paused', 'once: entry.once, failures: 0 }, paused: paused'),
    ('done_retry', 'root', 'Entry { retry_at: None, watch_until: entry.watch_until, once: None', 'Entry { retry_at: entry.retry_at, watch_until: entry.watch_until, once: None'),
    ('rate_failures', 'root', 'failures: entry.failures + 1 }, paused: next', 'failures: entry.failures }, paused: next'),
    ('rate_max', 'root', 'if until > paused { next = until; }', 'next = until;'),
    ('rate_once', 'root', 'once: Some(next), failures', 'once: Some(until), failures'),
    ('backoff_slot', 'root', 'if failures - 1 < 4 { slot = failures - 1; }', 'if failures < 4 { slot = failures; }'),
    ('backoff_table', 'root', 'if i == 2 { return 240000; }', 'if i == 2 { return 200000; }'),
    ('other_once', 'root', 'once: entry.once, failures: failures }', 'once: None, failures: failures }'),
    ('viewed_empty', 'root', 'if len(folder) > 0 {', 'if len(folder) >= 0 {'),
    ('pending_range', 'root', 'if count < n - start { hi = start + count; }', ''),
    ('cadence_viewed', 'root', 'cadence = Some(last + 180000);', 'cadence = Some(last + 60000);'),
    ('paused_max', 'root', 'Some(a) => { if a > paused { return Some(a); } return Some(paused); },', 'Some(a) => { return Some(a); },'),
    ('log_blank', 'root', 'if trim_start(stdout, 0, n) == n { return None; }', ''),
    ('log_crlf', 'root', 'if b[i] == 13 && b[i + 1] == 10 {', 'if b[i] == 13 && b[i + 1] == 13 {'),
    ('trim_nbsp', 'root', '&& a == 194 && b[i + 1] == 160 { return 2; }', '&& a == 194 && b[i + 1] == 161 { return 2; }'),
    ('tail_dropped', 'tail', 'let dropped: usize = total - 20000;', 'let dropped: usize = total - 19999;'),
    ('tail_seen_astral', 'tail', 'if c >= 240 { seen = seen + 2; }', 'if c >= 240 { seen = seen + 1; }'),
    ('units_astral', 'tail', 'if c >= 240 { count = count + 2; }', 'if c >= 240 { count = count + 1; }'),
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
            other = 'DKBYAT' if piece == 'tail' else 'L'
            killed = compare({piece: exe}, name, judged, missing=other)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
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

    if not rows['hand'] or any(not set(cells) <= set(rows['hand']) for cells in rows.values()):
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<16} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            if cell not in rows[lane]:
                columns.append(f'{lane}=not built (LMAPWB-G1)')
                continue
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
    with TemporaryDirectory(dir=HERE, prefix='.ghsched-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {'all': build(work, 'hand', g2, 'root')[0]}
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
                built, missing = {}, ''
                for piece, spec in PIECES.items():
                    exe, error = build(work, backend, g2, piece, backend)
                    if error and backend == 'llvm' and spec.get('llvm_refused') and spec['llvm_refused'] in json.dumps(error):
                        print(f'{lane}/{piece}: refused as recorded (LMAPWB-G1, {spec["llvm_refused"]})', flush=True)
                        missing += spec['ops']
                        continue
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    if backend == 'llvm' and spec.get('llvm_refused'):
                        print(f'{lane}/{piece}: LMAPWB-G1 no longer reproduces; the piece built', flush=True)
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged, missing)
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
