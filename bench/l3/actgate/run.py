"""LMAP-VJ differential cases, mutation checks, and performance smoke."""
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
COMMIT = 'afb593333'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/app-actions.ts'
WIRE = 'src/shared/app-action-wire.ts'
# Exact Lair lines (path, first, last, sha256 of the lines joined with '\n').
RANGES = [
    (WIRE, 165, 165, '6058bbcf021f4c32c9b221aa273015915332c3e18bd7b6473b9ecf8588f7a39a'),
    (BACKEND, 218, 218, '0dac086a3f2c0ae2a17fb98ddf2ec4782fcd56a8c970e9352ec39f4adaa35fcc'),
    (BACKEND, 223, 226, '6f8684b35a1c6a2426dca31b3c894d1a935945b476bf0b45339b1233c066c64b'),
    (BACKEND, 233, 233, '4b2bededf0ba2e07eb4c36cac14036768e6a6d40347883dba291987c2271ba48'),
    (BACKEND, 238, 238, '9ff8a55fe40169a446153f5e4241058d868577d5ee6454e34b85d744fa57d89e'),
    (BACKEND, 298, 299, '1586dd5507e41f9ed1a66e15332ef92b7057b50187f361547b91228084ab0e66'),
    (BACKEND, 519, 519, '710eafd7c289503e3caf49f6a4207a0c6a5f6a54c24748cdc303744737392842'),
    (BACKEND, 878, 901, '726e402964e992d3ba9dc2e32cfceba71fc17191e65703ca17ebb78e20616967'),
    (BACKEND, 907, 910, '1bfb5b637de76e6736c7d236ac673097b0bb76d1fbc1e3a3fb869b04e66da445'),
]
# Class members (childRelation, paramProblem, instructInfo, chainCountOf) go in a class with `host`, `chains`, `limits`
# and `waitOrAbort` stubs; the chain step of claim (destructure .. the last limit check) is wrapped in `chainStep`, which
# returns the count it would store.
METHODS = [
    (BACKEND, 1444, 1458, 'bf3006b6cf71dbd07eb0ad86e32bf797b167ad25015abe5a583235ff4a28a184'),
    (BACKEND, 1464, 1502, '654529e7c9782ff9195c92fae25acaebddadf80c6ad45e9f644a4b58bbb530a5'),
    (BACKEND, 1508, 1534, '4ee1000b85d6c16b36e08fe70953952ac57613e3d83a7d0aad432465e2ea7b49'),
    (BACKEND, 1537, 1539, 'e717da7ca677efb51398906ef7713fde8f77facedbbbfdbb98bff58d79ad75c6'),
]
CHAIN_STEP = (BACKEND, 1554, 1571, '1f1e005eb27452591172157f7512ac45f6c42de8003250c67ff14b4e6f2d0289')
EXPORTS = 'export { describeArgs, clip, APP_FILLED, Oracle };'
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/actgate.rs'),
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

    def block(path, first, last, digest):
        if path not in files:
            files[path] = source(copy, path).split('\n')
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [block(*r) for r in RANGES]
    methods = [block(*r) for r in METHODS]
    step = block(*CHAIN_STEP)
    blocks.append('class Oracle {\n  host = {};\n  chains = new Map();\n  limits = new Map();\n  waitOrAbort(promise) { return promise; }\n'
                  + '\n'.join(methods)
                  + '\n  async chainStep(session, turn, info, args, language, signal, hide) {\n' + step
                  + '\n    return { go: chainCount };\n  }\n}')
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# ---------------------------------------------------------------- JS value helpers (host side of the entries)
def js_order(record):
    """Object.entries order: array-index keys ascending, then the rest in insertion order."""
    def index(key):
        return key.isdigit() and str(int(key)) == key and int(key) < 2 ** 32 - 1
    keys = list(record)
    return sorted((k for k in keys if index(k)), key=int) + [k for k in keys if not index(k)]


def js_kind(value):
    if value is None:
        return 0
    if isinstance(value, list):
        return 1
    if isinstance(value, bool):
        return 5
    if isinstance(value, int) or (isinstance(value, float) and value.is_integer()):
        return 2
    if isinstance(value, float):
        return 3
    if isinstance(value, str):
        return 4
    return 6


def js_eq(a, b):
    """=== on JSON primitives (objects never compare equal here: they are different objects)."""
    num = lambda v: isinstance(v, (int, float)) and not isinstance(v, bool)
    if num(a) and num(b):
        return a == b
    if isinstance(a, (dict, list)) or isinstance(b, (dict, list)):
        return False
    return type(a) is type(b) and a == b


def js_str(value):
    if value is None:
        return ''
    if value is True:
        return 'true'
    if value is False:
        return 'false'
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    return str(value)


def js_json(value):
    return json.dumps(value, ensure_ascii=False, separators=(',', ':'))


# ---------------------------------------------------------------- cases
SELF = 's'
FIELDS = ['sessionId', 'text', 'requestId', 'targets', 'mode', 'action', 'count', 'flag', 'items', 'by', 'kind', 'appAction',
          'planStepToken', 'omitMissingFolders', 'name', '이름', 'a b', '1', '42', '0', 'value', 'expiresAt']
TYPES = ['string', 'number', 'integer', 'boolean', 'object', 'array', 'null']
NAMES_P = ['request.send', 'request.prepare-send', 'request.schedule-save', 'request.worktree-merge', 'x.y', 'app.find']
RELATION_NAMES = ['request.create-session', 'request.session-set-parent', 'request.session-detach-parent', 'request.session-children',
                  'history.list-children', 'request.send', 'x.y']
INSTRUCTING = ['request.send', 'request.prepare-send', 'request.repeat-turn', 'request.approve-plan', 'request.queue-send',
               'request.queue-resume', 'request.queue-edit', 'request.branch-create']
SPACES = [' ', '\t', '\n', ' ', '　', '﻿', ' ', ' ', '​', '\u0085', '᠎']
TEXTS = ['', 'x', 'a b', '  padded  ', '한국어 값', 'é', '😀', '中文', 'x' * 299, 'x' * 300, 'x' * 301, 'x' * 298 + '😀', 'x' * 299 + '😀',
         'x' * 300 + '😀', '😀' * 150, '😀' * 151, 'é' * 301, '"quoted"\\', 'line\nbreak', ' 　 ', ' t ']
KEYS_D = ['sessionId', 'sessionIds', 'expiresAt', 'text', 'apiKey', 'tabKey', 'setKey', 'paneKey', 'TABKEY', 'monkey', 'key', 'Key',
          'Authorization', 'PASSWORD', 'tokenCount', 'ſecret', 'Kkey', 'keys', 'credentials', 'secretive', 'k' * 60, 'k' * 61,
          'k' * 59 + '😀', 'k' * 60 + '😀', '이름', '1', '7', 'requestId', 'label', 'xpanekey', 'subkey', 'ta key', 'apikey']
IDS = ['s', 'a', 'b', 'c', 'gone', 'i' * 320, '😀' * 160, '']
TITLES = [None, '', '   ', 'Title', '  padded  ', '제목', '　t　', 't' * 301, 'x' * 299 + '😀', '😀' * 151, '﻿ ']
COUNTS = [0, 1, 2, 5, 98, 99, 100, 101, 102, 200]


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return values[rng.randrange(len(values))]

    def text():
        if rng.random() < 0.25:
            return ''.join(pick(['a', 'é', '😀', pick(SPACES), '中']) for _ in range(rng.randrange(6)))
        return pick(TEXTS)

    def value():
        return pick([lambda: None, lambda: [text() for _ in range(rng.randrange(3))], lambda: rng.randrange(-3, 50),
                     lambda: 1.5, text, lambda: pick([True, False]), lambda: {'token': 'x', 'n': rng.randrange(3)}])()

    def args_of(fields, undef_p=0.15):
        args, undef = {}, []
        for field in fields:
            if rng.random() < undef_p:
                undef.append(field)
                args[field] = None
            else:
                args[field] = value()
        return args, undef

    def prop():
        roll = rng.random()
        if roll < 0.08:
            return pick(['x', None, 5, ['string']])
        raw = {}
        r = rng.random()
        if r < 0.45:
            raw['type'] = pick(TYPES + ['unknown', 'Integer'])
        elif r < 0.75:
            raw['type'] = [pick(TYPES + ['unknown', 5, None, True]) for _ in range(rng.randrange(4))]
        elif r < 0.85:
            raw['type'] = pick([5, None, {'a': 1}])
        if rng.random() < 0.3:
            raw['enum'] = [pick(['a', 'b', '값', 1, 2, True, None, 3.5]) for _ in range(rng.randrange(4))]
        return raw

    def param_case(name=None):
        fields = rng.sample(FIELDS, rng.randrange(0, 8))
        properties = {f: prop() for f in rng.sample(FIELDS, rng.randrange(0, 10))}
        params = {'properties': properties}
        if rng.random() < 0.85:
            params['required'] = rng.sample(FIELDS, rng.randrange(0, 4))
        if rng.random() < 0.5:
            params['variants'] = [{'when': {pick(FIELDS): pick(['a', 'x', 1, True, None, 'apply'])} if rng.random() < 0.8 else {},
                                   'required': rng.sample(FIELDS, rng.randrange(0, 3))} for _ in range(rng.randrange(4))]
        args, undef = args_of(fields)
        # Make some variant conditions hold.
        for variant in params.get('variants', []):
            for key, want in variant['when'].items():
                if rng.random() < 0.5 and key not in undef:
                    args[key] = want
        return dict(op='P', name=name or pick(NAMES_P), params=params, args=args, undef=undef, lang=pick(['ko', 'en']))

    def relation_case():
        sessions = {i: pick([None, 's', 'b', 'x']) for i in rng.sample(['a', 'b', 'c', 's'], rng.randrange(5))}
        args, undef = {}, []
        for key, pool in (('parentSessionId', ['s', 'a', 5, None, '']), ('sessionId', ['s', 'a', 'b', 'c', 'zz', 7, None])):
            roll = rng.random()
            if roll < 0.25:
                continue
            if roll < 0.3:
                undef.append(key)
                args[key] = None
            else:
                args[key] = pick(pool)
        name = pick(RELATION_NAMES)
        if name == 'request.session-set-parent' and rng.random() < 0.5:
            args['parentSessionId'] = SELF
            undef = [k for k in undef if k != 'parentSessionId']
        return dict(op='R', name=name, self=SELF, args=args, undef=undef, sessions=sessions)

    def instruct_case():
        flags = lambda: {'temporary': rng.random() < 0.2, 'runAs': rng.random() < 0.2}
        args = {}
        if rng.random() < 0.8:
            args['input'] = pick([None, 'x', [], {}, {'send': {}}, {'send': 'x'}, {'send': None}, {'send': []}, {'text': 'a'},
                                  {'send': {'text': 'b'}}])
        if rng.random() < 0.8:
            args['sessionId'] = pick(['s', 'a', 'b', 'gone', 5])
        return dict(op='I', name=pick(INSTRUCTING + ['request.create-session', 'x.y']), self=SELF, selfFlags=flags(), args=args,
                    undef=[], sessions={i: flags() for i in rng.sample(['a', 'b'], rng.randrange(3))}, remote=rng.random() < 0.25,
                    origin=pick([None, 'user', 'ai', 'ai']))

    def chain_case():
        opt = lambda: None if rng.random() < 0.3 else pick(COUNTS)
        return dict(op='C', stored=opt(), fromAi=rng.random() < 0.6, fromCount=pick(COUNTS), limit=opt(), auto=rng.random() < 0.3,
                    hasTarget=rng.random() < 0.8, accepted=rng.random() < 0.6, closed=rng.random() < 0.2, stored2=opt(), limit2=opt())

    def describe_case():
        keys = rng.sample(KEYS_D, rng.randrange(0, 7))
        args, undef = {}, []
        for key in keys:
            roll = rng.random()
            if roll < 0.1:
                undef.append(key)
                args[key] = None
            elif key in ('sessionId', 'sessionIds') and roll < 0.8:
                args[key] = pick(IDS) if rng.random() < 0.4 else [pick(IDS + [5, None]) for _ in range(rng.randrange(5))]
            elif key == 'expiresAt' and roll < 0.8:
                args[key] = pick(['2026-12-09T10:00:00Z', 'soon', '', 'bad'])
            else:
                args[key] = value()
        titles = {i: pick(TITLES) for i in IDS if rng.random() < 0.6}
        labels = {k: pick(['wire.label.' + k[:5], '']) for k in keys if rng.random() < 0.3}
        expiry = {v: pick(['12월 9일 19:00', '']) for v in ['2026-12-09T10:00:00Z', 'soon', ''] if rng.random() < 0.6}
        skip = [k for k in keys if rng.random() < 0.1] + (['requestId'] if rng.random() < 0.5 else [])
        return dict(op='D', self=SELF, args=args, undef=undef, titles=titles, labels=labels, expiry=expiry, skip=skip)

    # Fixed boundary cases.
    for name in INSTRUCTING:
        for origin in (None, 'user', 'ai'):
            cases.append(dict(op='I', name=name, self=SELF, selfFlags={'temporary': False, 'runAs': False},
                              args={'input': {'send': {}}, 'sessionId': 'a'}, undef=[], sessions={'a': {'temporary': False, 'runAs': False}},
                              remote=False, origin=origin))
    for stored in (None, 98, 99, 100, 101):
        for auto in (False, True):
            for target in (False, True):
                cases.append(dict(op='C', stored=stored, fromAi=False, fromCount=0, limit=None, auto=auto, hasTarget=target,
                                  accepted=True, closed=False, stored2=None, limit2=200))
    for key in KEYS_D:
        cases.append(dict(op='D', self=SELF, args={key: 'v'}, undef=[], titles={}, labels={}, expiry={}, skip=[]))
    for value_text in TEXTS:
        cases.append(dict(op='D', self=SELF, args={'text': value_text, 'sessionIds': ['a', 's', 'b'], 'sessionId': 'b'}, undef=[],
                          titles={'a': value_text, 'b': ' ' + value_text}, labels={'text': 'wire.label.text'}, expiry={}, skip=[]))
    for name in NAMES_P:
        for lang in ('ko', 'en'):
            cases.append(dict(op='P', name=name, params={'properties': {'mode': {'type': 'string', 'enum': ['a', 'b', 3]}, 'count': {'type': ['integer', 'null']}},
                                                         'required': ['requestId', 'mode']}, args={}, undef=[], lang=lang))
            cases.append(dict(op='P', name=name, params={'properties': {'count': {'type': ['number', 'null']}}, 'required': []},
                              args={'count': 'x'}, undef=[], lang=lang))
    fixed = len(cases)
    makers = [param_case, relation_case, instruct_case, chain_case, describe_case]
    for i in range(count):
        cases.append(makers[i % len(makers)]())
    return cases, fixed


def harness_line(case, filled):
    def text(value):
        return value.encode('utf-8').hex() if value else '-'

    def opt(value):
        return '~' if value is None else text(value)

    def strings(values):
        return [len(values), *[text(v) for v in values]]

    def onum(value):
        return '~' if value is None else value

    def live(record, undef):
        return {k: v for k, v in record.items() if k not in undef}

    op = case['op']
    if op == 'P':
        params, undef = case['params'], set(case['undef'])
        args = case['args']
        required = [f for f in params.get('required', [])]
        variants = []
        for variant in params.get('variants', []):
            matches = all(key in args and key not in undef and js_eq(args[key], want) for key, want in variant['when'].items())
            variants.append((matches, variant['required']))
        props = []
        for field, raw in params['properties'].items():
            if not isinstance(raw, dict):
                continue
            kind = raw.get('type')
            types = [kind] if isinstance(kind, str) else [t for t in kind if isinstance(t, str)] if isinstance(kind, list) else []
            declared = kind if isinstance(kind, str) else '|'.join(js_str(t) for t in kind) if isinstance(kind, list) else 'required'
            enum = raw.get('enum')
            values = '·'.join(js_str(v) for v in enum if isinstance(v, (str, int, float)) and not isinstance(v, bool)) if isinstance(enum, list) else ''
            props.append((field, types, declared, values))
        fields = [1 if case['lang'] == 'ko' else 0, *strings(required), len(variants)]
        for matches, req in variants:
            fields += [int(matches), *strings(req)]
        fields.append(len(props))
        for field, types, declared, values in props:
            fields += [text(field), *strings(types), text(declared), text(values)]
        order = js_order(args)
        fields.append(len(order))
        for key in order:
            fields += [text(key), 7 if key in undef else js_kind(args[key])]
        fields += strings(filled.get(case['name'], []))
    elif op == 'R':
        acts = {'request.create-session': 0, 'request.session-set-parent': 1, 'request.session-detach-parent': 2,
                'request.session-children': 3, 'history.list-children': 3}
        args = live(case['args'], case['undef'])
        parent = args.get('parentSessionId')
        session = args.get('sessionId')
        owner = case['sessions'].get(session) if isinstance(session, str) else None
        fields = [acts.get(case['name'], 4), text(case['self']), int('parentSessionId' in args),
                  opt(parent if isinstance(parent, str) else None), opt(session if isinstance(session, str) else None), opt(owner)]
    elif op == 'I':
        args = case['args']
        record = lambda v: isinstance(v, dict)
        target_id = args['sessionId'] if isinstance(args.get('sessionId'), str) else case['self']
        target = case['selfFlags'] if target_id == case['self'] else case['sessions'].get(target_id)
        found = target is not None
        flags = target or {'temporary': False, 'runAs': False}
        fields = [text(case['name']), int(record(args.get('input'))), int(record(args.get('input')) and record(args['input'].get('send'))),
                  int(case['remote']), int(found), int(flags['temporary']), int(flags['runAs']),
                  {None: 0, 'user': 1, 'ai': 2}[case['origin']]]
    elif op == 'C':
        fields = [onum(case['stored']), int(case['fromAi']), case['fromCount'], onum(case['limit']), int(case['auto']), int(case['hasTarget']),
                  int(case['accepted']), int(case['closed']), onum(case['stored2']), onum(case['limit2'])]
    else:
        args, undef = case['args'], set(case['undef'])
        order = js_order(args)
        fields = [text(case['self']), *strings(case['skip']), len(order)]
        for key in order:
            value = args[key]
            label = case['labels'].get(key) or None
            if key in undef:
                fields += [text(key), opt(label), 0, '-', 0, '~']
                continue
            val = 1 if isinstance(value, str) else 2 if isinstance(value, list) else 3
            shown = value if isinstance(value, str) else js_json(value)
            ids = ([value] if isinstance(value, str) else [v for v in value if isinstance(v, str)]) \
                if key in ('sessionId', 'sessionIds') and val in (1, 2) else []
            expiry = (case['expiry'].get(value) or None) if isinstance(value, str) else None
            fields += [text(key), opt(label), val, text(shown), len(ids)]
            for i in ids:
                fields += [text(i), opt(case['titles'].get(i))]
            fields.append(opt(expiry))
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    empty = work / 'empty.json'
    empty.write_text('[]', encoding='utf-8')
    filled = json.loads(command(['node', HERE / 'judge.mjs', pinned, empty, '--filled']).stdout)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'], env={**os.environ, 'TZ': 'UTC'})
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {result.stderr.strip()} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, [harness_line(case, filled) for case in cases]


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
    ('stripped_name', 'root', '"participant", "by", "byDevice"', '"participant", "byX", "byDevice"'),
    ('skip_ignored', 'root', 'if !listed(skip, vec_get::<String>(required, i)) && !stripped', 'if !stripped'),
    ('variant_no_break', 'root', '      break;\n    }\n    v = v + 1;', '    }\n    v = v + 1;'),
    ('integer_not_number', 'root', '|| (is_integer(kind) && string_eq(vec_get::<String>(types, i), "number"))', '|| false'),
    ('unknown_type_checked', 'root', 'return !all_known;', 'return false;'),
    ('types_comma', 'root', 'push_text(move out, "|")', 'push_text(move out, ",")'),
    ('values_key_swap', 'root', 'key: Key::RequiredArgsFieldValues, values', 'key: Key::RequiredArgsField, values'),
    ('owner_flip', 'root', 'if !string_eq(o, self_id) { return Relation { deny: Some(Deny::AttachOnlyFree)', 'if string_eq(o, self_id) { return Relation { deny: Some(Deny::AttachOnlyFree)'),
    ('foreign_owner', 'root', 'foreign = !string_eq(s, self_id) && !same(owner, self_id);', 'foreign = !string_eq(s, self_id);'),
    ('parent_by_ai_off', 'root', '    parent_by_ai = true;', '    parent_by_ai = false;'),
    ('closed_remote', 'root', 'if !remote && (temporary || run_as)', 'if (temporary || run_as)'),
    ('branch_send', 'root', '(input_record && send_record)', 'input_record'),
    ('origin_swap', 'root', 'Origin::Ai => { return Instruct::SendAi; }', 'Origin::Ai => { return Instruct::SendTurn; }'),
    ('chain_ge', 'root', 'if count > lim {', 'if count >= lim {'),
    ('chain_ask_count', 'root', 'return Chain::Ask(count - 1, lim);', 'return Chain::Ask(count, lim);'),
    ('count_min', 'root', 'if kept >= sent { return kept; }', 'if kept >= sent { return sent; }'),
    ('pane_key', 'root', '|| (at >= 4 && fold_at(b, at - 4, "pane"))', '|| false'),
    ('no_fold', 'root', 'if 65 <= c && c <= 90 { c = c + 32; }', ''),
    ('title_blank', 'root', 'if end > start {', 'if end >= start {'),
    ('no_this_chat', 'root', 'if listed_self(ids, self_id) {', 'if false {'),
    ('label_61', 'root', 'push_clipped(move label, arg.key, 60)', 'push_clipped(move label, arg.key, 61)'),
    ('expiry_key', 'root', 'string_eq(arg.key, "expiresAt") && arg.val == Val::Text', 'string_eq(arg.key, "expiresAT") && arg.val == Val::Text'),
    ('clip_cut', 'root', 'if max > 0 { cut = max - 1; }', 'if max > 0 { cut = max; }'),
    ('skip_args', 'root', 'if listed(skip, arg.key) || arg.val == Val::Absent { continue; }', 'if arg.val == Val::Absent { continue; }'),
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
    with TemporaryDirectory(dir=HERE, prefix='.actgate-') as directory:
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
