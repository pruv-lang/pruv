"""LMAP-WI differential cases, mutation checks, and performance smoke (Lair src/backend/app-actions.ts compactParams /
shapeParam / withoutDocRefs, outcomeDetail and drawResultNotes)."""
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
COMMIT = 'f049c81ab'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
ACTIONS = 'src/backend/app-actions.ts'
WIRE = 'src/shared/i18n/wire.ts'
# (path, first, last, sha256, prefix, suffix): the judged lines.
RANGES = [
    (ACTIONS, 240, 242, '851e914ebd32f9cc97c214c08ff6dc8d523d72184f71e82bbba1fa3dca50f600', '', ''),  # PARAM_DEPTH*, PARAM_LIST_MAX
    (ACTIONS, 282, 282, '5cfd32890c03722d780fea517694f9b3b3fe84be9721d21b5ec6e66a0636ecab', '', ''),  # tx
    (ACTIONS, 298, 298, '3ff03caa9ecf60f23b7f37f72a1b36a0d50516a9ec10b88ba1135af322a3c7eb', '', ''),  # clip
    (ACTIONS, 299, 299, '087de5c8a6de64fcff5913d8fea87de4befb739f42125ba122098b41d46a5cd7', '', ''),  # isRecord
    (WIRE, 39, 46, '1c2dd68b0b31ac41fd216d21eef0867d2706216003959dfe76bb4a3b399073be', '', ''),       # isWireText
    (ACTIONS, 493, 495, '4936cdcaab64751e0ceb009d4de90a39d1ba88ea2795bbab67fd11ada0b0369b', '', ''),  # withoutDocRefs
    (ACTIONS, 498, 516, '197f00790c509e78d284012eb9bc518aab36f9732f3d73a67284ee69642bdbc5', '', ''),  # shapeParam
    (ACTIONS, 519, 519, '710eafd7c289503e3caf49f6a4207a0c6a5f6a54c24748cdc303744737392842', '', ''),  # APP_FILLED
    (ACTIONS, 692, 704, '58e65973141c1473f7ec679566a3132695730d9357536b36d4c2b5e5100f267d', '', ''),  # compactParams
    (ACTIONS, 957, 971, '048d3d7be96cc160a6af450f28c2de7cd24f9e69e3cd834fe10f9266a222b1a4', '', ''),  # outcomeDetail
    (ACTIONS, 974, 990, '1ce741d619a82fb8a93df51cdf0b82a26f2ff6aaf7ee45a3fc0b518f82756a88', '', '}'), # drawResultNotes
]
# Host stubs before the judged lines and the exports after them.
STUBS = '''type EngineLanguage = 'ko' | 'en';
interface WireText { key: string; args?: Record<string, string | number> }
let APP_ACTION_ARGS_ENGLISH: Record<string, string> = {};
let createExtra: Record<string, unknown> = {};
const CREATE_SESSION = 'request.create-session';
const createSessionParams = (_language: EngineLanguage): Record<string, unknown> => createExtra;
const wireLocal = (i18n: any, _given: string, _language: string): string => typeof i18n.args?.d === 'string' ? i18n.args.d : '';'''
GLUE = '''export function host(english: Record<string, string>, extra: Record<string, unknown>) {
  APP_ACTION_ARGS_ENGLISH = english;
  createExtra = extra;
}
export { compactParams, outcomeDetail, drawResultNotes };'''

PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/actshape.rs'),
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


CHARS = ['a', 'b', 'z', ' ', '/', '"', '\\', '\n', '\t', '\x01', '\x1f', '\x7f', 'é', '한', '\U0001f600',
         ' ', ' ', '﻿', '　', '\u0085', '{', ':', ',', '(', ')', '（', '）']
SPACES = [' ', '\t', '\n', '\r', ' ', ' ', ' ', '﻿', '　', ' ', ' ', ' ', ' ',
          ' ', '\x0b', '\x0c']
NOT_SPACES = ['\u0085', '​', '᠎', 'x']
NAMES = ['request.send', 'request.prepare-send', 'request.schedule-save', 'request.create-session', 'work.other',
         'note.save', 'request.send ', 'Request.send', '']
KEYS = ['description', 'properties', 'type', 'items', 'enum', 'required', 'default', 'oneOf', 'additionalProperties',
        'minimum', 'format', 'requestId', 'name', 'x']
PROPS = ['requestId', 'description', 'properties', 'enum', 'items', 'type', 'name', 'text', 'sessionId', 'limit', 'x한',
         'a"b', 'tags', 'create', 'requestid', 'RequestId']
DOC_REFS = ['(같은 문서 §3)', '(docs/guide.md)', '（같은 문서 참고）', '( docs/x )', '(같은 문서 (a) b)', '(docs/open', '(docs/a）',
            ' (같은 문서)', '  (docs/x)  ', '(docs/ĳ)', '(docs/한)', '(같은 문서 )', '(docs/)', '(docs/a)(docs/b)', '( 같은 문서)',
            '(다른 문서)', '(docs)']
WORDS = ['한 줄 설명', 'the session id', '대화 이름', 'list of files', '응답', 'x', 'a b', '값']
HOLES = ['constructor', 'toString', 'hasOwnProperty', 'valueOf', '__defineGetter__', 'isPrototypeOf', 'length']


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def rtext(n):
        return ''.join(pick(CHARS) for _ in range(n))

    def pad(n):
        return ''.join(pick(SPACES) for _ in range(n))

    def ptext(n):
        # Text with no characters a clip could split (no emoji), for the exact-length cells.
        return ''.join(pick(['a', 'é', '한', ' ', 'b', '/', '"']) for _ in range(n))

    def etext(n):
        # Text with astral characters: a clip that would split a pair is dropped by the judge (KD-3).
        return ''.join(pick(['a', 'a', '\U0001f600', '\U0001f680', 'é', ' ', '한']) for _ in range(n))

    def desc():
        r = rng.random()
        if r > 0.85:
            return etext(pick([20, 60, 100, 110, 118, 119, 120, 121, 125, 140, 200]))
        if r < 0.1:
            return pick(HOLES)
        if r < 0.25:
            return pick(WORDS)
        n = pick([0, 3, 20, 60, 100, 110, 115, 118, 119, 120, 121, 122, 125, 140, 200])
        base = ptext(n)
        parts = [base]
        for _ in range(rng.randrange(0, 3)):
            at = rng.randrange(0, len(parts[-1]) + 1)
            ref = pick(DOC_REFS)
            parts[-1] = parts[-1][:at] + pick(['', ' ', '  ', pad(2)]) + ref + parts[-1][at:]
        text = parts[-1]
        if rng.random() < 0.15:
            text = rtext(rng.randrange(0, 8)) + text
        return text

    def scalar():
        return pick([None, True, False, 0, 1, -5, 7, 2147483648, 9007199254740993, 1.5, -0.25, 1e21, 1e-7, '', 'x', rtext(5), 'é한',
                     '\U0001f600'])

    def val(d):
        r = rng.random()
        if r < 0.5 or d <= 0:
            return scalar()
        if r < 0.75:
            return [val(d - 1) for _ in range(rng.randrange(0, 4))]
        return {pick(['a', 'b', 'c', 'description', 'name', 'k1']): val(d - 1) for _ in range(rng.randrange(0, 4))}

    def listing(make, n):
        return [make() for _ in range(n)]

    budget = [0]

    def schema(d):
        budget[0] -= 1
        if d < 0 or budget[0] < 0:
            return pick([{}, {'type': 'string', 'description': desc()}, scalar()])
        s = {}
        for key in rng.sample(KEYS, rng.randrange(0, 8)):
            if key == 'type':
                s[key] = pick(['string', 'object', 'array', 'number', 'boolean', ['string', 'null']])
            elif key == 'description':
                s[key] = pick([desc(), desc(), desc(), '', None, 5, ['x'], {'k': 1}, [{'a': 1}]])
            elif key == 'properties':
                s[key] = pick([props(d - 1), props(d - 1), props(d - 1), {}, [], 'x', None, [schema(d - 1)], [1, 2]])
            elif key == 'items':
                s[key] = pick([schema(d - 1), schema(d - 1), [schema(d - 1), 1], [1, 2], 'x'])
            elif key == 'enum':
                n = pick([0, 2, 5, 39, 40, 41, 45, 60])
                s[key] = pick([[pick(['a', 'b', 'c한', 1, None, 2.5]) for _ in range(n)],
                               [{'v': i} for i in range(min(n, 6))] + [pick(['a', 5]) for _ in range(max(0, n - 6))]])
            elif key == 'required':
                s[key] = [pick(PROPS) for _ in range(pick([0, 1, 3, 40, 41, 50]))]
            elif key == 'default':
                s[key] = val(2)
            elif key == 'oneOf':
                n = pick([0, 1, 3, 39, 40, 41, 50])
                s[key] = [pick([schema(d - 1), schema(d - 1), 1, 'x', None]) if n < 10 else pick([{'t': i}, 'x', i]) for i in range(n)]
            elif key == 'additionalProperties':
                s[key] = pick([True, False, schema(d - 1)])
            elif key == 'x':
                s[key] = pick([val(3), [[1, 2], [3]], [[{'a': 1}]], [{'a': 1}, [{'b': 2}]], [None, {'c': {'description': desc()}}]])
            else:
                s[key] = scalar()
        if d <= 0 and rng.random() < 0.6:
            s.pop('properties', None)
        return s

    def props(d):
        out = {}
        for name in rng.sample(PROPS, rng.randrange(0, 6)):
            out[name] = schema(d) if rng.random() < 0.85 else pick([scalar(), [], {}, [schema(d)]])
        return out

    def chain(kind, n):
        """A schema nested `n` deep through `properties` (kind 0), `items` objects (1), oneOf arrays (2) or plain objects (3)."""
        node = {'type': 'string', 'description': desc()}
        for i in range(n):
            if kind == 0:
                node = {'type': 'object', 'description': desc(), 'properties': {'a': node, 'description': {'description': 'inner'}}}
            elif kind == 1:
                node = {'description': desc(), 'items': node}
            elif kind == 2:
                node = {'description': desc(), 'oneOf': [node, 1]}
            else:
                node = {'description': desc(), 'nested': node}
        return node

    def entry_params(d):
        params = {}
        if rng.random() < 0.97:
            params['properties'] = props(d)
        else:
            params['properties'] = {}
        if rng.random() < 0.7:
            params['required'] = [pick(PROPS) for _ in range(pick([0, 1, 2, 3]))] if rng.random() < 0.9 else [pick(PROPS), 5, None, 'requestId', {'a': 1}]
        if rng.random() < 0.5:
            params['variants'] = pick([[], [{'when': 'a'}], [{'name': desc(), 'x': [1, 2]}, 5, 'v'], [None]])
        if rng.random() < 0.2:
            params['other'] = val(2)
        return {key: params[key] for key in rng.sample(list(params), len(params))}

    def collect(value, out):
        if isinstance(value, dict):
            for k, v in value.items():
                if k == 'description' and isinstance(v, str) and v:
                    out.append(v)
                collect(v, out)
        elif isinstance(value, list):
            for v in value:
                collect(v, out)
        return out

    def english_for(params, bias):
        table = {}
        for text in collect(params, []):
            r = rng.random()
            if r < bias:
                table[text] = pick([text + ' (en)', ptext(rng.randrange(0, 150)), pick(WORDS), '', desc(), pick(DOC_REFS)])
        for _ in range(rng.randrange(0, 3)):
            table[desc()] = desc()
        if rng.random() < 0.15:
            table[''] = 'empty key'
        return table

    def extra_members():
        names = rng.sample(['sessionId', 'tags', 'create', 'folder', 'text', 'requestId', 'name', 'k한', 'a b'], rng.randrange(0, 4))
        return {name: pick([{'type': 'string', 'description': desc()}, scalar(), [1, 2], {'nested': {'description': desc()}}]) for name in names}

    def p_case(name, params, english, lang, depth, variants, create):
        budget[0] = 0
        cases.append({'op': 'P', 'name': name, 'params': params, 'english': english, 'lang': lang, 'depth': depth,
                      'variants': variants, 'create': create})

    # compactParams: the fixed cases
    base = {'properties': {'a': {'type': 'string', 'description': 'a ' + DOC_REFS[0]}, 'requestId': {'type': 'string'}},
            'required': ['a', 'requestId'], 'variants': [{'x': 1}]}
    for name in NAMES:
        for lang in ('K', 'E'):
            for variants in (True, False):
                p_case(name, base, {'a ' + DOC_REFS[0]: 'English a (docs/en.md)'}, lang, 3, variants, None)
    p_case('request.send', {'properties': {'requestId': {'type': 'string'}}, 'required': ['requestId']}, {}, 'K', 3, True, None)
    p_case('request.send', {'properties': {}, 'required': []}, {}, 'K', 3, True, None)
    p_case('request.send', {'properties': {'requestId': {}}, 'required': ['x', 'requestId'], 'variants': []}, {}, 'E', 12, True, None)
    p_case('request.send', {'properties': {'requestId': {}}, 'required': ['requestId', 5, None]}, {}, 'E', 12, True, None)
    p_case('x', {'properties': {}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {}, 'variants': [1]}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'a': 1, 'b': None, 'c': [], 'd': {}, 'e': 'str', 'f': [{}]}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'p': {'description': ''}}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'p': {'description': {'description': 'x'}}}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'description': {'type': 'string', 'description': 'inner'}}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'properties': {'type': 'object', 'properties': {'z': {}}}}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'p': {'properties': [{'a': 1}], 'type': 'object'}}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'p': {'properties': 'x', 'enum': [1, 2], 'default': [1, {'a': {'description': 'd'}}]}}}, {}, 'K', 3, True, None)
    p_case('x', {'properties': {'p': {'description': 'constructor'}}}, {}, 'E', 3, True, None)
    p_case('x', {'properties': {'p': {'description': 'constructor'}}}, {'constructor': 'mapped'}, 'E', 3, True, None)
    p_case('x', {'properties': {'p': {'description': 'toString'}}}, {'toString': 'mapped ts'}, 'E', 3, True, None)
    p_case('x', {'properties': {'p': {'description': 'a'}}}, {'a': ''}, 'E', 3, True, None)
    p_case('x', {'properties': {'p': {'description': 'a'}}}, {'a': ' (docs/x) '}, 'E', 3, True, None)
    p_case('x', {'properties': {'p': {'description': 'a'}}}, {'a': ' (docs/x) '}, 'K', 3, True, None)
    for lang in ('K', 'E'):
        for n in range(115, 126):
            for fill in ['a', 'é', '한', 'a\U0001f600', 'é\U0001f680a']:
                text = fill * n
                p_case('x', {'properties': {'p': {'description': text}}}, {text: text}, lang, 3, True, None)
        for ref_at in (0, 50, 118, 119, 120):
            text = 'a' * 125
            text = text[:ref_at] + ' (docs/guide.md)' + text[ref_at:]
            p_case('x', {'properties': {'p': {'description': text}}}, {}, lang, 3, True, None)
    for n in (38, 39, 40, 41, 42, 80):
        p_case('x', {'properties': {'p': {'enum': list(range(n)), 'tags': list(range(n)), 'oneOf': [{'a': i} for i in range(n)],
                                           'x': [[i] for i in range(n)], 'y': [i if i % 2 else {'description': 'd%d' % i} for i in range(n)]}}},
               {}, 'K', 3, True, None)
        p_case('x', {'properties': {'p': {'items': [{'a': i} for i in range(n)]}}, 'required': [str(i) for i in range(n)]}, {}, 'K', 0, True, None)
    for depth in range(0, 13):
        for kind in range(4):
            for n in (0, 1, 2, 3, 4, 5, 11, 12, 13, 14):
                p_case('x', {'properties': {'p': chain(kind, n)}}, {}, pick(['K', 'E']), depth, True, None)
    for depth in range(0, 13):
        p_case('x', {'properties': {'p': {'properties': {'q': {'properties': {'r': {'type': 'string'}}}}}}}, {}, 'K', depth, True, None)
    # create-session members replace in place or append
    create = {'sessionId': {'type': 'string', 'description': 'new ' + DOC_REFS[1]}, 'tags': [1, 2], 'z한': {'a': 1}}
    for name in ('request.create-session', 'request.send', 'x'):
        for existing in ({'sessionId': {'description': 'old'}}, {'tags': {}, 'a': {}}, {'z한': 1, 'sessionId': 2}, {}, {'a': {}}):
            p_case(name, {'properties': existing}, {}, 'K', 3, True, create)
    p_case('request.create-session', {'properties': {'a': 1}}, {}, 'E', 3, True, {})
    p_case('request.create-session', {'properties': {'a': 1}}, {}, 'E', 3, True, None)
    p_case('request.create-session', {'properties': {}}, {}, 'E', 3, False, create)
    p_case('request.create-session', {'properties': {'requestId': {}}, 'required': ['requestId']}, {}, 'E', 3, True, {'requestId': {'t': 1}})

    # outcomeDetail: the fixed cases
    def d_case(result, lang='K'):
        cases.append({'op': 'D', 'result': result, 'lang': lang})

    for result in [None, 5, 'text', True, [], [1], {}, {'message': ''}, {'message': ' '}, {'message': 'x'}, {'error': 'e'},
                   {'reason': 'r'}, {'message': 5, 'error': 'e'}, {'message': '', 'error': 'e'}, {'message': None, 'error': 5, 'reason': 'r'},
                   {'error': 'e', 'message': 'm'}, {'reason': 'r', 'error': 'e'}, {'message': '  ', 'error': 'e', 'reason': 'r'},
                   {'conflicts': []}, {'conflicts': [1]}, {'conflicts': 'x'}, {'conflicts': {}}, {'conflicts': None},
                   {'conflicts': [1, 2, 3]}, {'message': 'm', 'conflicts': [1, 2]}, {'message': ' ', 'conflicts': [1]},
                   {'message': 5, 'conflicts': [[]]}, {'conflicts': list(range(100))}, {'conflicts': list(range(1000))},
                   {'message': 'a   b\t\nc', 'x': 1}, {'message': '  a b　 ', }, {'message': 'a\u0085b'},
                   {'message': 'a​b'}, {'message': 'a᠎b  c'}, {'message': '﻿a﻿'}]:
        for lang in ('K', 'E'):
            d_case(result, lang)
    for n in range(155, 165):
        for fill in ['a', 'é', '한', 'a\U0001f600', 'é\U0001f680a']:
            for lead in ['', ' ', ' \n']:
                d_case({'message': lead + fill * n + lead}, pick(['K', 'E']))
                d_case({'message': lead + fill * n, 'conflicts': [1, 2]}, pick(['K', 'E']))
    for n in (158, 159, 160, 161, 162):
        for gap in (1, 2, 3):
            word = 'a' * 40 + ' ' * gap
            text = (word * 8)[:n + (gap - 1) * 7]
            d_case({'reason': text}, 'E')

    # drawResultNotes: the fixed cases
    def wire_text(text, extra=False):
        args = {'d': text}
        if extra:
            args.update({'n': pick([1, 2.5, -3]), 's': 'x'})
        return pick([{'key': 'wireWork.some.key', 'args': args}, {'args': args, 'key': 'k'}])

    def n_case(result):
        cases.append({'op': 'N', 'result': result})

    for result in [None, 5, 'text', True, [], [{'noteI18n': 1}], {}, {'a': 1}, {'note': 'n'}, {'noteI18n': 'x'}, {'noteI18n': {'key': ''}},
                   {'noteI18n': {'key': 5}}, {'noteI18n': {'key': 'k', 'args': []}}, {'noteI18n': {'key': 'k', 'args': {'a': None}}},
                   {'noteI18n': {'key': 'k' * 201}}, {'noteI18n': {'key': 'k' * 200, 'args': {'d': 'ok'}}}, {'noteI18n': [wire_text('x')]},
                   {'noteI18n': None, 'note': 'n'}, {'noteI18n': {'key': 'k'}}, {'noteI18n': {'key': 'k', 'args': {}}},
                   {'noteI18n': {'key': 'k', 'args': {'d': 'a', 'z': [1]}}}]:
        n_case(result)
    for note in (None, '', 'n', '한', 'a"b'):
        for notice in (None, '', 'c', 'x\ny'):
            for shape in range(8):
                result = {}
                order = ['ok', 'note', 'noteI18n', 'x', 'notice', 'noticeI18n', 'y']
                if shape & 1:
                    order = order[::-1]
                for key in order:
                    if key == 'ok':
                        result[key] = True
                    elif key == 'note' and not shape & 2:
                        result[key] = 'given note'
                    elif key == 'notice' and not shape & 4:
                        result[key] = 'given notice'
                    elif key == 'noteI18n' and note is not None:
                        result[key] = wire_text(note)
                    elif key == 'noticeI18n' and notice is not None:
                        result[key] = wire_text(notice, True)
                    elif key in ('x', 'y'):
                        result[key] = {'note': 1, 'noteI18n': 2}
                n_case(result)
    for note, notice in [('a', 'b'), ('', ''), ('a', None), (None, 'b')]:
        n_case({'noticeI18n': wire_text(notice) if notice is not None else 0, 'noteI18n': wire_text(note) if note is not None else 0})
        n_case({'noteI18n': wire_text(note) if note is not None else 0, 'notice': 5, 'note': None,
                'noticeI18n': wire_text(notice) if notice is not None else 0})

    fixed = len(cases)

    # random cases
    def random_p():
        name = pick(NAMES + NAMES[:4] * 3)
        budget[0] = pick([20, 80, 300])
        params = entry_params(rng.randrange(0, 7))
        if rng.random() < 0.15:
            params['properties']['chained'] = chain(rng.randrange(0, 4), rng.randrange(1, 16))
        english = english_for(params, pick([0.0, 0.5, 0.9]))
        create = extra_members() if name == 'request.create-session' and rng.random() < 0.85 else None
        p_case(name, params, english, pick(['K', 'E']), pick([3, 12, 3, rng.randrange(0, 13)]), rng.random() < 0.7, create)

    def random_d():
        result = {}
        for key in rng.sample(['message', 'error', 'reason', 'conflicts', 'x', 'ok'], rng.randrange(0, 6)):
            if key in ('message', 'error', 'reason'):
                n = pick([0, 1, 4, 30, 100, 158, 159, 160, 161, 162, 250, 400])
                text = pick([ptext(n), etext(n), pad(rng.randrange(0, 5)) + ptext(n) + pad(rng.randrange(0, 5)),
                             ''.join(pick(['a', 'b', ' ', '  ', '\t', '\n', ' ', '　', '\u0085', '​', '한']) for _ in range(n)),
                             '', pad(4), None, 5, True, ['m'], {'m': 1}])
                result[key] = text
            elif key == 'conflicts':
                result[key] = pick([[], [1], [{'f': 'a'}, 'b'], list(range(rng.randrange(0, 30))), 'x', None, {}, 0, [[], []]])
            else:
                result[key] = val(2)
        d_case(result if rng.random() < 0.93 else pick([None, 5, 'text', [result], True]), pick(['K', 'E']))

    def random_n():
        result = {}
        for key in rng.sample(['note', 'noteI18n', 'notice', 'noticeI18n', 'ok', 'data', 'x'], rng.randrange(0, 8)):
            if key == 'note' or key == 'notice':
                result[key] = pick([rtext(rng.randrange(0, 10)), '', None, 5, ['n'], 'given'])
            elif key == 'noteI18n' or key == 'noticeI18n':
                result[key] = pick([wire_text(rtext(rng.randrange(0, 10)), rng.random() < 0.3), wire_text(''), wire_text('t'), 'x', None, 5,
                                    {'key': ''}, {'key': 'k', 'args': {'x': None}}, [1], {}, {'key': 'k', 'args': 'a'}])
            else:
                result[key] = val(2)
        n_case(result if rng.random() < 0.95 else pick([None, 5, 'text', [result], True]))

    for _ in range(count):
        r = rng.random()
        if r < 0.45:
            random_p()
        elif r < 0.75:
            random_d()
        else:
            random_n()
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
    kept = [(case, row) for case, row in zip(cases, rows) if row != '-']
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; '
          f'{len(cases) - len(kept)} outside the domain (a clip splits a surrogate pair, KD-3), {len(kept)} judged', flush=True)
    wire = [row.split('\t')[0] + '\n' for _, row in kept]
    expected = [row.split('\t')[1] for _, row in kept]
    return [case for case, _ in kept], expected, wire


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
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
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
    kinds = {op: sum(1 for c in cases if c['op'] == op) for op in 'PDN'}
    print(f'{name}: {len(cases)} cases (P {kinds["P"]}, D {kinds["D"]}, N {kinds["N"]}), {len(errors)} differences', flush=True)
    return bool(errors)


MUTANTS = [
    ('list_low', 'root', 'const PARAM_LIST_MAX: i64 = 40;', 'const PARAM_LIST_MAX: i64 = 39;'),
    ('list_high', 'root', 'const PARAM_LIST_MAX: i64 = 40;', 'const PARAM_LIST_MAX: i64 = 41;'),
    ('desc_clip_low', 'root', 'return clip(string_to_str(plain), 120);', 'return clip(string_to_str(plain), 119);'),
    ('desc_clip_high', 'root', 'return clip(string_to_str(plain), 120);', 'return clip(string_to_str(plain), 121);'),
    ('desc_empty', 'root', 'doc.tape[6 * v + 2] - doc.tape[6 * v + 1] > 2 { return 1; }', 'doc.tape[6 * v + 2] - doc.tape[6 * v + 1] > 1 { return 1; }'),
    ('props_depth', 'root', 'if depth > 0 { return 2; }', 'if depth > 1 { return 2; }'),
    ('nested_depth', 'root', 'if depth > 0 { return 3; }', 'if depth > 1 { return 3; }'),
    ('enum_cut', 'root', 'if kind == 5 && !key_is(text, ks, ke, "enum") { return 4; }', 'if kind == 5 { return 4; }'),
    ('enum_name', 'root', 'if kind == 5 && !key_is(text, ks, ke, "enum") { return 4; }', 'if kind == 5 && !key_is(text, ks, ke, "enums") { return 4; }'),
    ('holds_record', 'root', 'if doc.tape[6 * j] == 6 { return true; }', 'if doc.tape[6 * j] == 4 { return true; }'),
    ('props_key', 'root', 'if kind == 6 && key_is(text, ks, ke, "properties") {', 'if kind == 6 && key_is(text, ks, ke, "property") {'),
    ('desc_key', 'root', 'if key_is(text, ks, ke, "description") {\n    if kind == 4', 'if key_is(text, ks, ke, "descriptions") {\n    if kind == 4'),
    ('lang_miss', 'root', '        None => { return clip_described(string_to_str(value)); }\n      }\n    }',
     '        None => { return string_new(); }\n      }\n    }'),
    ('list_array_depth', 'root', 'out = shape_node(move out, text, doc, j, depth, english, lang);', 'out = put_raw(move out, text, doc, j);'),
    ('hidden_send', 'root', 'string_eq(name, "request.send")', 'string_eq(name, "request.sent")'),
    ('hidden_prepare', 'root', 'string_eq(name, "request.prepare-send")', 'string_eq(name, "request.prepare_send")'),
    ('hidden_schedule', 'root', 'string_eq(name, "request.schedule-save")', 'string_eq(name, "request.schedule_save")'),
    ('hidden_prop', 'root', 'if !(hide && key_is(params, ks, ke, "requestId")) {', 'if !(hide && key_is(params, ks, ke, "requestid")) {'),
    ('hidden_required', 'root', 'doc.tape[6 * r] == 4 && key_is(params, doc.tape[6 * r + 1], doc.tape[6 * r + 2], "requestId");',
     'doc.tape[6 * r] == 4 && key_is(params, doc.tape[6 * r + 1], doc.tape[6 * r + 2], "requestID");'),
    ('required_empty', 'root', 'if len(kept) > 0 {\n      out = put(move out, ",\\"required\\":[");', 'if len(kept) >= 0 {\n      out = put(move out, ",\\"required\\":[");'),
    ('variants_empty', 'root', 'elements_end(doc, w) > w + 1', 'elements_end(doc, w) >= w + 1'),
    ('variants_flag', 'root', '  if variants {\n    let w: i64', '  if !variants {\n    let w: i64'),
    ('create_replace', 'root', 'if rep >= 0 {\n        out = put_raw(move out, extra, edoc, rep);', 'if rep >= 100000000 {\n        out = put_raw(move out, extra, edoc, rep);'),
    ('create_append', 'root', 'if !present(hide, params, doc, props, string_to_str(kname)) {', 'if true {'),
    ('detail_message', 'root', 'member(text, doc, 0, "message");', 'member(text, doc, 0, "messages");'),
    ('detail_error', 'root', 'member(text, doc, 0, "error");', 'member(text, doc, 0, "errors");'),
    ('detail_reason', 'root', 'member(text, doc, 0, "reason");', 'member(text, doc, 0, "reasons");'),
    ('detail_clip_low', 'root', 'detail = clip(string_to_str(squeezed), 160);', 'detail = clip(string_to_str(squeezed), 159);'),
    ('detail_clip_high', 'root', 'detail = clip(string_to_str(squeezed), 160);', 'detail = clip(string_to_str(squeezed), 161);'),
    ('squeeze_char', 'root', 'out = string_push_char(move out, 32);\n    copied = run;\n    i = run;', 'out = string_push_char(move out, 9);\n    copied = run;\n    i = run;'),
    ('squeeze_wide', 'root', 'let w: usize = space_width(text, i, false);\n    if w == 0 { i = i + 1; continue; }\n    let run: usize = trim_start(text, i, hi, false);',
     'let w: usize = space_width(text, i, true);\n    if w == 0 { i = i + 1; continue; }\n    let run: usize = trim_start(text, i, hi, true);'),
    ('conflicts_empty', 'root', 'elements_end(doc, c) > c + 1 {', 'elements_end(doc, c) >= c + 1 {'),
    ('conflicts_ko', 'root', 'detail = put(move detail, "충돌 파일 ");', 'detail = put(move detail, "충돌 파일");'),
    ('conflicts_en', 'root', 'detail = put(move detail, " conflicting files");', 'detail = put(move detail, " conflicting file");'),
    ('conflicts_join', 'root', 'detail = put(move detail, " · ");', 'detail = put(move detail, " - ");'),
    ('note_key', 'root', 'key_is(result, ks, ke, "noteI18n")', 'key_is(result, ks, ke, "noteI18N")'),
    ('notice_key', 'root', 'key_is(result, ks, ke, "noticeI18n")', 'key_is(result, ks, ke, "noticeI18N")'),
    ('notice_append', 'root', 'out = put(move out, "\\"notice\\":");', 'out = put(move out, "\\"notices\\":");'),
    ('note_in_place', 'root', 'if has_note && key_is(result, ks, ke, "note") {', 'if has_note && key_is(result, ks, ke, "notes") {'),
]


def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site, found {original.count(before)}')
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
    with TemporaryDirectory(dir=HERE, prefix='.actshape-') as directory:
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
