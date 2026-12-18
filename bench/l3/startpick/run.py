"""LMAP-VH differential cases, mutation checks, and performance smoke."""
import argparse
from datetime import datetime, timedelta, timezone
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
COMMIT = 'afb593333'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
# Exact Lair lines (path, first, last, sha256 of the lines joined with '\n').
RANGES = [
    ('src/logic/limit-now.ts', 3, 3, 'b0387da3fb841b53f812d313f7ab9aa9008dc86d5211fc201178e06b195248ab'),
    ('src/logic/limit-now.ts', 10, 23, '3d045f672521cbe27825ee207e10bf0130d455df72f9e34b85aab62a9d554b83'),
    ('src/logic/limit-now.ts', 47, 60, '51b5ae12fa6e30649ee353909ca059dc9bc41a11360f8bca22c78790131b9826'),
    ('src/shared/engine-model.ts', 35, 35, 'd2c860442f0f14212a30d6f0a24716b730d528b8371a4ba2951cd44871adc833'),
    ('src/logic/role-policy-core.ts', 97, 102, '3e980762d8d651ff2a1aa23d12766e0fcddca4dae0e07e03f260c0c2c6837d40'),
    ('src/logic/limit-scope.ts', 5, 22, 'ff6f3a97a509c07445f76ff1b38fc2507f41ca447464dc897573fa5ffc0361d4'),
    ('src/logic/listed-model.ts', 8, 23, 'cd77651850c0195c55258d5b32f31d3254e82d7599952fe17417898a9b0c89fc'),
    ('src/logic/start-pick.ts', 55, 190, '4dc566a9205c36942a1a16282af8201811d7697a6672e260ccaa4db3cac9fb81'),
    ('src/logic/start-engine-pick.ts', 6, 32, 'dc9ff30205364194075fe361444b125fd01008a654b0be9c8fae09127af01d0f'),
]
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/startpick.rs'),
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
    blocks = []
    for path, first, last, digest in RANGES:
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        blocks.append(text)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# ---------------------------------------------------------------- cases
NOW = 1_765_000_000_000
STALE = 1_800_000
STATES = ['ready', 'checking', 'usage-limit', 'error']
ENGINES = ['codex', 'claude', 'grok', 'agy', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
WIN_IDS = ['five-hour', 'weekly', 'grok-free', 'weekly-fable', 'w']
USED = [0, 0.0, -0.0, 1e-17, 2e-17, 5e-324, 7e-15, 50, 50.5, 99, 99.99999999999999, 100, 100.0, 100.00000000000001, 120, -5, 99.5, 1e300]
SCOPES = ['Fable', 'fable', 'FABLE 5', 'opus', 'Opus', 'claude-opus-5-5', 'Sonnet 5', 'sonnet', 'default', 'gpt-5.5', 'É', 'Ärger', 'ä',
          'opus[1m]', 'x[a]', 'K', 'İ', '']
REQ_IDS = ['claude-opus-5-5', 'claude-opus-5-5[1m]', 'claude-opus-5-5[1M]', 'opus', 'opus[1m]', 'sonnet', 'claude-sonnet-5-5',
           'claude-sonnet-4', 'claude-haiku-4-5-20251001', 'claude-opus-', 'claude-opus-4--5', 'claude-opus-4-x', 'claude-fable-5',
           'default', 'gpt-5.5', 'gpt-5.5[1m]', 'Fable', 'fable 5.2', 'ÄRGER', 'x[a]b]', 'x[a]', 'x[]', '[1m]', 'a]b[c]', 'claude-opus-5-5[1m]x']
REQ_LABELS = [None, 'Fable 5.2', 'Opus', 'Sonnet 5.5', 'äbc', '', 'GPT-5.5 Mini', 'Kelvin']
ENTRY_IDS = ['opus', 'sonnet', 'haiku', 'default', 'fable', 'gpt-5.5', 'claude-opus-5-5[1m]', 'gpt-5.5[1m]', 'ÄRGER', 'claude-opus-5-5',
             'claude-sonnet-5-5']
ENTRY_LABELS = ['Opus 5.5', 'Sonnet', 'Fable 5.2', 'ÄRGER', 'Default (Fable)', '', 'GPT-5.5', 'opus']
NAMES = ['Fable', 'Opus 5.5', 'sonnet 5', '', 'ärger']
EFFORTS = ['low', 'medium', 'high', 'max']
SPEEDS = ['fast', 'standard']
ACCOUNTS = [None, None, '', 'a@x', 'b', 'é', 'c@y']
TIER_IDS = ['claude-opus-5-5', 'sonnet', 'haiku', 'gpt-5.5-mini', 'gpt-5.5', 'fable', 'luna', 'grok-4', 'qwen-max', 'flash-lite', 'o4', '',
            'HAIKU', 'Opus', 'maxwell', 'haiKu', 'MİNİ', 'terra', 'ASTRA', 'smaller', 'ultra-fast', 'lite-1', 'split-7']
DEFNAMED = 'wireEngine.model.defaultNamed'


def iso(ms):
    t = datetime(1970, 1, 1, tzinfo=timezone.utc) + timedelta(milliseconds=ms)
    return t.strftime('%Y-%m-%dT%H:%M:%S') + f'.{ms % 1000:03d}Z'


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def add(op, **fields):
        cases.append({'op': op, **fields})

    def time_near(now, deltas):
        return iso(now + pick(deltas))

    def labelI18n():
        kind = rng.randrange(5)
        if kind == 0:
            return None
        if kind == 1:
            return {'key': DEFNAMED, 'args': {'name': pick(NAMES)}}
        if kind == 2:
            return {'key': DEFNAMED, 'args': {'name': 5}}
        if kind == 3:
            return {'key': DEFNAMED}
        return {'key': 'other.key', 'args': {'name': pick(NAMES)}}

    def entry():
        return {'id': pick(ENTRY_IDS), 'label': pick(ENTRY_LABELS), 'labelI18n': labelI18n(),
                'efforts': None if rng.random() < 0.4 else rng.sample(EFFORTS, rng.randrange(len(EFFORTS) + 1)),
                'speeds': None if rng.random() < 0.5 else rng.sample(SPEEDS, rng.randrange(len(SPEEDS) + 1))}

    def window(now):
        used = pick(USED)
        big = isinstance(used, (int, float)) and used < 100
        minutes = pick([None, None, 0, 1, 30, 300, 10080, -10, *([10**12, -10**12, 10**15] if big else [])])
        resets = pick(['absent', 'absent', '', 'junk', 'iso', 'iso', 'iso'])
        resets_at = None if resets == 'absent' else '' if resets == '' else 'never' if resets == 'junk' else \
            time_near(now, [-3_600_000, -1, 0, 1, 60_000, 7_200_000, 86_400_000])
        checked = 'soon' if rng.random() < 0.08 else time_near(now, [0, -1, -STALE + 1, -STALE, -STALE - 1, -3_600_000, 5000, -60_000, -18_000_000])
        scope = None if rng.random() < 0.55 else pick(SCOPES)
        return {'id': pick(WIN_IDS), 'usedPercent': used, 'minutes': minutes, 'resetsAt': resets_at, 'checkedAt': checked, 'scope': scope}

    def cand(now, preferred_bias):
        state = pick(STATES)
        limit = pick([None, None, '', 'never', 'iso', 'iso'])
        limit_resets = iso(now + pick([-60_000, 0, 1, 3_600_000, 86_400_000])) if limit == 'iso' else limit
        credits = None if rng.random() < 0.5 else {'unlimited': rng.random() < 0.3, 'hasCredits': rng.random() < 0.6}
        return {'account': pick(ACCOUNTS), 'state': state, 'limitResetsAt': limit_resets, 'noLimits': rng.random() < 0.06,
                'credits': credits, 'windows': [window(now) for _ in range(rng.randrange(5))],
                'models': None if rng.random() < 0.3 else [entry() for _ in range(rng.randrange(5))],
                'creditUse': rng.random() < 0.5, 'metered': rng.random() < 0.15, 'preferred': rng.random() < preferred_bias,
                'unusable': pick([None, None, False, True]) if rng.random() < 0.3 else None}

    def pick_case(op):
        now = NOW + rng.randrange(-5, 6) * 1000
        engine = pick(['claude', 'claude', 'codex', 'grok'])
        model = None if rng.random() < 0.15 else {'id': pick(REQ_IDS), 'label': pick(REQ_LABELS)}
        n = pick([0, 1, 1, 2, 2, 3, 3, 4, 5, 6])
        bias = pick([0.0, 0.2, 0.35, 0.6])
        add(op, engine=engine, model=model, effort=pick([None, '', 'high', 'max', 'xhigh', 'low']), speed=pick([None, '', 'fast', 'turbo']),
            checkSingle=rng.random() < 0.5, creditsAllowed=rng.random() < 0.6, now=now, candidates=[cand(now, bias) for _ in range(n)])

    # --- fixed grids
    for scope in SCOPES:
        for mid in REQ_IDS + ENTRY_IDS:
            for label in REQ_LABELS:
                add('S', scope=scope, model={'id': mid, 'label': label, 'labelI18n': None})
        for named in NAMES:
            add('S', scope=scope, model={'id': 'default', 'label': 'Default', 'labelI18n': {'key': DEFNAMED, 'args': {'name': named}}})
            add('S', scope=scope, model={'id': 'default', 'label': 'Default', 'labelI18n': {'key': 'x', 'args': {'name': named}}})
            add('S', scope=scope, model={'id': 'opus', 'label': 'Opus', 'labelI18n': {'key': DEFNAMED, 'args': {'name': named}}})
        add('S', scope=scope, model={'id': 'default', 'label': None, 'labelI18n': {'key': DEFNAMED, 'args': {'name': 5}}})
    listed_sets = [None, [], ['opus', 'sonnet', 'haiku'], ['sonnet'], ['claude-opus-5-5', 'opus'], ['opus[1m]', 'opus'], ['gpt-5.5', 'gpt-5.5[1m]'],
                   ['claude-sonnet-5-5', 'sonnet'], ['haiku', 'opus', 'opus'], ['claude-opus-5-5[1M]']]
    for engine in ('claude', 'codex'):
        for ids in listed_sets:
            for mid in REQ_IDS + ['claude-haiku-5', 'claude-sonnet-5-5[1m]', 'claude-haiku-4-5[1m]', 'claude-opus-5-5[1m][1m]', 'claude-opus-5\n']:
                add('L', engine=engine, models=None if ids is None else [{'id': i, 'label': i, 'labelI18n': None, 'efforts': None, 'speeds': None} for i in ids], id=mid)
    for tier in range(3):
        for default in TIER_IDS:
            add('K', tier=tier, defaultModel=default, ids=TIER_IDS)
            add('K', tier=tier, defaultModel=default, ids=[])
            add('T', tier=tier, defaultModel=default, ids=TIER_IDS)
            add('T', tier=tier, defaultModel=default, ids=[default, default, 'haiku', default])
    for engine in range(10):
        add('E', engine=engine, order=[], picks=[], tried=[])
        add('E', engine=engine, order=[[e, f'm{e}'] for e in range(10)], picks=[2] * 10, tried=[])
        add('E', engine=engine, order=[[1, 'a'], [1, 'b'], [2, 'c']], picks=[1, 2, 2], tried=[])
        add('E', engine=engine, order=[[1, 'a'], [1, 'b'], [2, 'c']], picks=[0, 2, 0], tried=[2])
    # Boundary pick cases: liveWindow at the stale edge, usedPercent at 100, one evidence window, an empty list.
    for edge in (-STALE + 1, -STALE, -STALE - 1):
        for used in (99.99999999999999, 100, 100.00000000000001):
            for op in ('P', 'A'):
                w = {'id': 'weekly', 'usedPercent': used, 'minutes': None, 'resetsAt': None, 'checkedAt': iso(NOW + edge), 'scope': None}
                add(op, engine='claude', model={'id': 'opus', 'label': 'Opus'}, effort=None, speed=None, checkSingle=True, creditsAllowed=True,
                    now=NOW, candidates=[{'account': 'a@x', 'state': 'ready', 'limitResetsAt': None, 'noLimits': False, 'credits': None,
                                          'windows': [w], 'models': None, 'creditUse': False, 'metered': False, 'preferred': True, 'unusable': None},
                                         {'account': None, 'state': 'ready', 'limitResetsAt': None, 'noLimits': False, 'credits': None,
                                          'windows': [], 'models': None, 'creditUse': False, 'metered': False, 'preferred': False, 'unusable': None}])
    # A 'default' request reads the listed entry's default-named name, not its label, for a scoped window.
    for scope in SCOPES:
        for named in NAMES:
            for label in ('Opus 5.5', 'Fable 5.2', 'Default'):
                w = {'id': 'weekly', 'usedPercent': 100, 'minutes': None, 'resetsAt': iso(NOW + 3_600_000), 'checkedAt': iso(NOW - 60_000), 'scope': scope}
                listed = [{'id': 'default', 'label': label, 'labelI18n': {'key': DEFNAMED, 'args': {'name': named}}, 'efforts': None, 'speeds': None}]
                add('P', engine='claude', model={'id': 'default', 'label': 'Default'}, effort=None, speed=None, checkSingle=True, creditsAllowed=False,
                    now=NOW, candidates=[{'account': 'a@x', 'state': 'ready', 'limitResetsAt': None, 'noLimits': False, 'credits': None,
                                          'windows': [w], 'models': listed, 'creditUse': False, 'metered': False, 'preferred': True, 'unusable': None},
                                         {'account': 'b', 'state': 'ready', 'limitResetsAt': None, 'noLimits': False, 'credits': None,
                                          'windows': [], 'models': listed, 'creditUse': False, 'metered': False, 'preferred': False, 'unusable': None}])
    for op in ('P', 'A'):
        add(op, engine='codex', model=None, effort=None, speed=None, checkSingle=False, creditsAllowed=False, now=NOW, candidates=[])
        add(op, engine='codex', model=None, effort=None, speed=None, checkSingle=True, creditsAllowed=False, now=NOW, candidates=[])
    fixed = len(cases)
    # --- random
    for _ in range(count):
        roll = rng.random()
        if roll < 0.5:
            pick_case('P')
        elif roll < 0.8:
            pick_case('A')
        elif roll < 0.86:
            m = {'id': pick(REQ_IDS + ENTRY_IDS), 'label': pick(REQ_LABELS), 'labelI18n': labelI18n()}
            add('S', scope=pick(SCOPES), model=m)
        elif roll < 0.92:
            n = rng.randrange(9)
            add('E', engine=rng.randrange(10), order=[[rng.randrange(10), pick(['m', 'x', '', 'é'])] for _ in range(n)],
                picks=[rng.randrange(3) for _ in range(n)], tried=[rng.randrange(10) for _ in range(rng.randrange(3))])
        else:
            ids = [pick(TIER_IDS) for _ in range(rng.randrange(7))]
            add(pick(['T', 'K']), tier=rng.randrange(3), defaultModel=pick(TIER_IDS), ids=ids)
    return cases, fixed


def parse_ms(text):
    """Date.parse for the strings generate() writes: its own ISO times, or junk (NaN)."""
    if not text:
        return None
    m = re.fullmatch(r'(\d{4})-(\d\d)-(\d\d)T(\d\d):(\d\d):(\d\d)\.(\d{3})Z', text)
    if not m:
        return None
    y, mo, d, h, mi, s, ms = map(int, m.groups())
    delta = datetime(y, mo, d, h, mi, s, tzinfo=timezone.utc) - datetime(1970, 1, 1, tzinfo=timezone.utc)
    return (delta.days * 86_400 + delta.seconds) * 1000 + ms


def named_of(entry_or_model):
    i18n = entry_or_model.get('labelI18n')
    if isinstance(i18n, dict) and i18n.get('key') == DEFNAMED and isinstance((i18n.get('args') or {}).get('name'), str):
        return i18n['args']['name']
    return None


def harness_line(case):
    def text(value):
        return value.encode().hex() or '-'

    def opt(value):
        return '~' if value is None else text(value)

    def oint(value):
        return '~' if value is None else str(value)

    def texts(values):
        return '~' if values is None else ' '.join(map(str, [len(values), *[text(v) for v in values]]))

    def model(m):
        return ' '.join([text(m['id']), text(m['label']), opt(named_of(m)), texts(m['efforts']), texts(m['speeds'])])

    def win(w):
        return ' '.join([text(w['id']), repr(float(w['usedPercent'])), oint(w['minutes']), str(int(bool(w['resetsAt']))),
                         oint(parse_ms(w['resetsAt'])), oint(parse_ms(w['checkedAt'])), opt(w['scope'] or None)])

    def cand(c):
        windows = [] if c['noLimits'] else c['windows']
        credits = not c['noLimits'] and bool(c['credits']) and (c['credits']['unlimited'] or c['credits']['hasCredits'])
        models = '~' if c['models'] is None else ' '.join([str(len(c['models'])), *[model(m) for m in c['models']]])
        return ' '.join([opt(c['account']), str(STATES.index(c['state'])), oint(parse_ms(c['limitResetsAt'])),
                         *[str(int(bool(x))) for x in (credits, c['creditUse'], c['metered'], c['preferred'], c['unusable'])],
                         str(len(windows)), *[win(w) for w in windows], models])

    op = case['op']
    if op in ('P', 'A'):
        m = case['model']
        fields = [int(case['engine'] == 'claude'), opt(m and m['id']), opt(m and m['label']), opt(case['effort'] or None),
                  opt(case['speed'] or None), int(case['checkSingle']), int(case['creditsAllowed']), case['now'],
                  len(case['candidates']), *[cand(c) for c in case['candidates']]]
    elif op == 'S':
        m = case['model']
        named = named_of(m) if m['id'] == 'default' else None
        fields = [text(case['scope']), text(m['id']), opt(named if named is not None else m['label'])]
    elif op == 'L':
        models = case['models'] or []
        fields = [int(case['engine'] == 'claude'), len(models), *[model(m) for m in models], text(case['id'])]
    elif op == 'E':
        fields = [case['engine'], len(case['order']), *[f'{e} {text(m)}' for e, m in case['order']],
                  len(case['picks']), *case['picks'], len(case['tried']), *case['tried']]
    elif op in ('T', 'K'):
        fields = [case['tier'], text(case['defaultModel']), len(case['ids']), *[text(i) for i in case['ids']]]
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
    if not backend:
        extra = ['--cfg', 'lane_hand']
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
    ('stale_ms', 'root', 'fn limit_stale_ms() -> i64 { return 1800000; }', 'fn limit_stale_ms() -> i64 { return 1799999; }'),
    ('stale_cmp', 'root', 'return now - checked <= limit_stale_ms();', 'return now - checked < limit_stale_ms();'),
    ('live_resets_cmp', 'root', '      Some(resets) => { return resets > now; },\n      None => { return false; },\n    }\n  }\n  match w.checked_at', '      Some(resets) => { return resets >= now; },\n      None => { return false; },\n    }\n  }\n  match w.checked_at'),
    ('full_key', 'root', 'fn full_key() -> i64 { return 4636737291354636288; }', 'fn full_key() -> i64 { return 4636737291354636287; }'),
    ('evidence_cmp', 'root', 'Some(end) => { return end > now; },', 'Some(end) => { return end >= now; },'),
    ('evidence_scale', 'root', 'return Some(checked + mm * 60000);', 'return Some(checked + mm * 6000);'),
    ('request_only_id', 'root', 'return "grok-free";', 'return "grok-fre";'),
    ('limited_state', 'root', '  if !is_usage_limit(c.state) {\n    return false;\n  }', '  if is_checking(c.state) {\n    return false;\n  }'),
    ('limited_resets', 'root', '    Some(resets) => { return resets > now; },\n    None => {},\n  }\n  let mut any', '    Some(resets) => { return resets >= now; },\n    None => {},\n  }\n  let mut any'),
    ('limited_none_any', 'root', '  return !any;', '  return any;'),
    ('limited_evidence_full', 'root', 'if is_request_only(w.id) && w.used >= full_key() && evidence_alive(w, now) {', 'if is_request_only(w.id) && evidence_alive(w, now) {'),
    ('tier_cheap_word', 'root', '"terra", "small", "lite"]', '"terra", "small", "lit"]'),
    ('tier_strong_word', 'root', '"ultra", "max"]', '"ultra", "maxx"]'),
    ('tier_order', 'root', '    if contains_fold(model, cheap_words[k]) {\n      return cheap();', '    if contains_fold(model, cheap_words[k]) {\n      return mid();'),
    ('lower_z', 'root', 'if b >= 65 && b <= 90 {\n    return b + 32;', 'if b >= 65 && b <= 89 {\n    return b + 32;'),
    ('eq_fold_nofold', 'root', 'if lower(i64(p)) != lower(i64(q)) {', 'if i64(p) != i64(q) {'),
    ('strip_close', 'root', '  if b[n - 1] != 93 {\n    return n;', '  if b[n - 1] != 91 {\n    return n;'),
    ('strip_inner', 'root', '    if b[i] == 93 {\n      from = i + 1;', '    if b[i] == 93 {\n      from = i;'),
    ('strip_open', 'root', '    if b[j] == 91 {\n      return j;', '    if b[j] == 91 {\n      return j + 1;'),
    ('label_prefix', 'root', '  if len(scope) > len(label) {\n    return false;\n  }\n  return eq_fold(label, usize(len(scope)), scope);', '  if len(scope) >= len(label) {\n    return false;\n  }\n  return eq_fold(label, usize(len(scope)), scope);'),
    ('scope_no_label', 'root', '    Some(l) => { return label_starts(l, scope); },\n    None => { return false; },\n  }\n}\n\nfn is_default', '    Some(l) => { return label_starts(l, scope); },\n    None => { return true; },\n  }\n}\n\nfn is_default'),
    ('applies_unscoped', 'root', '    None => { return true; },\n    Some(scope) => {', '    None => { return false; },\n    Some(scope) => {'),
    ('applies_no_model', 'root', '        None => { return false; },\n        Some(id) => {\n          if id_matches(scope, id) {', '        None => { return true; },\n        Some(id) => {\n          if id_matches(scope, id) {'),
    ('applies_named', 'root', '                  Some(name) => { return label_starts(name, scope); },', '                  Some(name) => { return label_starts(e.label, scope); },'),
    ('applies_default_none', 'root', '              if is_default(id) {\n                return false;\n              }', '              if is_default(id) {\n                return true;\n              }'),
    ('applies_req_label', 'root', '                Some(l) => { return label_starts(l, scope); },\n                None => { return false; },\n              }\n            },', '                Some(l) => { return false; },\n                None => { return false; },\n              }\n            },'),
    ('default_word', 'root', 'return string_eq(id, "default");', 'return string_eq(id, "defaults");'),
    ('fallback_id', 'root', 'if string_eq(id, "claude-sonnet-5-5") {', 'if string_eq(id, "claude-sonnet-5-6") {'),
    ('fallback_target', 'root', 'match exact_index(models, "sonnet") {', 'match exact_index(models, "opus") {'),
    ('family_prefix', 'root', 'b[5] == 101 && b[6] == 45', 'b[5] == 101 && b[6] == 95'),
    ('family_dash', 'root', '    if n > at && b[at] == 45 {', '    if n >= at && b[at] == 45 {'),
    ('family_run_end', 'root', '        if run > 0 { return Some(k); }', '        if run >= 0 { return Some(k); }'),
    ('family_double_dash', 'root', '            if c == 45 && run > 0 {', '            if c == 45 {'),
    ('family_word_map', 'root', 'if k == 1 { return "sonnet"; }', 'if k == 1 { return "haiku"; }'),
    ('ends_1m_case', 'root', '(b[n - 2] == 109 || b[n - 2] == 77)', '(b[n - 2] == 109)'),
    ('listed_claude_only', 'root', '  if !claude || !ends_1m(id) {', '  if !ends_1m(id) {'),
    ('lacks_entry', 'root', '    None => { return true; },\n    Some(k) => {\n      if k >= len(c.models) { return true; }', '    None => { return false; },\n    Some(k) => {\n      if k >= len(c.models) { return true; }'),
    ('lacks_effort', 'root', 'if e.has_efforts && !has_value(e.efforts, want) { return true; }', 'if !has_value(e.efforts, want) { return true; }'),
    ('lacks_speed', 'root', 'if e.has_speeds && !has_value(e.speeds, want) { return true; }', 'if e.has_speeds && has_value(e.speeds, want) { return true; }'),
    ('lacks_models', 'root', '  if !c.has_models {\n    return false;\n  }', '  if !c.has_models {\n    return true;\n  }'),
    ('rate_request_only', 'root', 'if !is_request_only(w.id) && applies(', 'if applies('),
    ('rate_max', 'root', '      if w.used > max_used {\n        max_used = w.used;', '      if w.used < max_used {\n        max_used = w.used;'),
    ('rate_full', 'root', '      if w.used >= full_key() {\n        match first_full {', '      if w.used > full_key() {\n        match first_full {'),
    ('rate_scoped_all', 'root', '          None => { full_scoped = false; },', '          None => {},'),
    ('rate_unknown_time', 'root', '          None => { unknown_time = true; },\n        }\n      }\n    }\n    k = k + 1;', '          None => {},\n        }\n      }\n    }\n    k = k + 1;'),
    ('later_max', 'root', '      if v > x { return Some(v); }', '      if v < x { return Some(v); }'),
    ('block_limit_resets', 'root', '            if resets > now {\n              time = later(time, resets);', '            if resets >= now {\n              time = later(time, resets);'),
    ('block_evidence_full', 'root', 'if is_request_only(w.id) && w.used >= full_key() {\n          match evidence_end(w) {', 'if is_request_only(w.id) {\n          match evidence_end(w) {'),
    ('block_pushed', 'root', '      if !pushed {\n        unknown_time = true;', '      if pushed {\n        unknown_time = true;'),
    ('block_scoped', 'root', 'let scoped: bool = !account_blocked && full_scoped;', 'let scoped: bool = full_scoped;'),
    ('block_scope_index', 'root', 'scope: first_full, reset_at: reset_at });', 'scope: None, reset_at: reset_at });'),
    ('excluded_metered', 'root', 'excluded: c.unusable || no_model || (c.metered && !c.preferred),', 'excluded: c.unusable || no_model || c.metered,'),
    ('credit_needs_block', 'root', 'credit: blocked && credits_allowed && c.credit_use && c.credits,', 'credit: credits_allowed && c.credit_use && c.credits,'),
    ('credit_allowed', 'root', 'credit: blocked && credits_allowed && c.credit_use && c.credits,', 'credit: blocked && c.credit_use && c.credits,'),
    ('unknown_checking', 'root', 'let unknown: bool = !blocked && (is_checking(c.state) || applied == 0);', 'let unknown: bool = !blocked && applied == 0;'),
    ('single_shortcut', 'root', 'if !require_available && !check_single && n <= 1 {', 'if !require_available && !check_single && n < 1 {'),
    ('preferred_unusable', 'root', 'if c.preferred && (!require_available || !c.unusable) {', 'if c.preferred {'),
    ('preferred_unusable_return', 'root', '        if c.unusable {\n          return Some', '        if !c.unusable {\n          return Some'),
    ('first_block_only_first', 'root', 'if i == 0 { first_block = Some(', 'if i == 1 { first_block = Some('),
    ('any_blocked_excluded', 'root', '        if !r.excluded {\n          any_blocked = true;', '        if true {\n          any_blocked = true;'),
    ('min_reset', 'root', 'Some(t) => { if t < min_reset { min_reset = t; } },', 'Some(t) => { if t > min_reset { min_reset = t; } },'),
    ('all_known', 'root', '            None => { all_known = false; },', '            None => {},'),
    ('first_credit_first', 'root', '              None => { first_credit = Some(i); },\n              Some(f) => {},', '              None => { first_credit = Some(i); },\n              Some(f) => { first_credit = Some(i); },'),
    ('login_first_unknown', 'root', 'Some(b) => { if login_before(cands, i, b) { best_unknown = Some(i); } },', 'Some(b) => {},'),
    ('room_dir', 'root', 'if r.max_used < best_max || (r.max_used == best_max && login_before(cands, i, b)) {', 'if r.max_used > best_max || (r.max_used == best_max && login_before(cands, i, b)) {'),
    ('room_tie', 'root', 'if r.max_used < best_max || (r.max_used == best_max && login_before(cands, i, b)) {', 'if r.max_used < best_max {'),
    ('login_before_dir', 'root', 'return !has_account(vec_get::<Cand>(cands, i)) && has_account(vec_get::<Cand>(cands, b));', 'return has_account(vec_get::<Cand>(cands, i)) && !has_account(vec_get::<Cand>(cands, b));'),
    ('mine_free_model', 'root', 'let mut mine_free: bool = !mine_no_model;', 'let mut mine_free: bool = true;'),
    ('mine_credit_model', 'root', 'let mine_credit: bool = mine_seen && mine_credit_raw && !mine_no_model;', 'let mine_credit: bool = mine_seen && mine_credit_raw;'),
    ('order_credit_before_unknown', 'root', '          Some(f) => { chosen = first_credit; on_credit = true; },\n          None => { chosen = best_unknown; },', '          Some(f) => { chosen = best_unknown; on_credit = false; },\n          None => { chosen = best_unknown; },'),
    ('mine_credit_keep', 'root', '      if mine_credit && mine_at < n {\n        return Some', '      if false && mine_at < n {\n        return Some'),
    ('fallback_mine', 'root', '        at = mine_at;\n        fallback = mine_block;', '        fallback = mine_block;'),
    ('require_none', 'root', 'if require_available { return None; }', 'if false { return None; }'),
    ('all_known_reset', 'root', 'if all_known { reset_at = Some(min_reset); }', 'if true { reset_at = Some(min_reset); }'),
    ('credit_flag', 'root', 'switched: None, credit: on_credit, blocked: false,', 'switched: None, credit: false, blocked: false,'),
    ('switched_reason', 'root', '            reason = b.reason;', '            reason = Reason::Limit;'),
    ('switched_credit', 'root', 'reason: reason, scope: move scope, credit: on_credit };', 'reason: reason, scope: move scope, credit: false };'),
    ('engine_own', 'root', 'let seen: bool = e == own || in_tried(tried, e) || seen_before(order, i, e);', 'let seen: bool = in_tried(tried, e) || seen_before(order, i, e);'),
    ('engine_tried', 'root', 'let seen: bool = e == own || in_tried(tried, e) || seen_before(order, i, e);', 'let seen: bool = e == own || seen_before(order, i, e);'),
    ('engine_seen', 'root', 'let seen: bool = e == own || in_tried(tried, e) || seen_before(order, i, e);', 'let seen: bool = e == own || in_tried(tried, e);'),
    ('engine_open', 'root', '    StepPick::Open => { return true; },', '    StepPick::Blocked => { return true; },'),
    ('tier_lead_dup', 'root', '!(lead && string_eq(vec_get::<String>(ids, i), default_model))', '!string_eq(vec_get::<String>(ids, i), default_model)'),
    ('tier_lead', 'root', '  if lead {\n    out = vec_push', '  if !lead {\n    out = vec_push'),
    ('pick_tier_default', 'root', '  if tier_of(default_model) == want {\n    return Some(string_from(default_model));', '  if tier_of(default_model) != want {\n    return Some(string_from(default_model));'),
    ('minutes_cap', 'root', 'if mm > minutes_cap() { mm = minutes_cap(); }', 'if mm > minutes_cap() { mm = 0; }'),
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
    with TemporaryDirectory(dir=HERE, prefix='.startpick-') as directory:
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
