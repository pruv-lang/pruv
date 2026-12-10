"""LMAP-EA runner: generated cases (boundaries + mutated valid shapes) judged by Node on the Lair approval shapes at
38275d93, hand Rust and Pruv compared on rs/rust and rs/llvm (answers pieces on rs/rust only); mutants of the Pruv
sources; smoke perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '38275d93'
LAIR_FILES = ['src/backend/approval-shapes.ts', 'src/logic/elicitation.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500, help='random cases per piece')
ap.add_argument('--mutant', help='run only the mutants whose name holds this text')
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--sizes', default='1000,100000', help='perf M and L call counts')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- Lair copy and cuts
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every line the judge runs is a line of a Lair copy, and each piece is a run of consecutive lines."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


# ---------------------------------------------------------------- JSON values and the host reading
class _Absent:
    pass


class _NonFin:
    pass


ABSENT = _Absent()
NONFIN = _NonFin()  # written as 1e400 (JSON.parse gives Infinity)
SAFE = 2 ** 53 - 1


def js(v):
    """JSON text of a value as the judge will parse it."""
    if v is NONFIN:
        return '1e400'
    if v is None:
        return 'null'
    if isinstance(v, bool):
        return 'true' if v else 'false'
    if isinstance(v, (int, float)):
        return repr(v) if isinstance(v, float) else str(v)
    if isinstance(v, str):
        return json.dumps(v)
    if isinstance(v, list):
        return '[' + ','.join(js(x) for x in v) + ']'
    return '{' + ','.join(json.dumps(k) + ':' + js(x) for k, x in v.items()) + '}'


def kind(v):
    """Host kind code (README): 0 absent .. 9 other."""
    if v is ABSENT:
        return 0
    if v is NONFIN:
        return 5
    if v is None:
        return 9
    if isinstance(v, bool):
        return 6
    if isinstance(v, int):
        return 2 if abs(v) <= SAFE else 3
    if isinstance(v, float):
        if not v.is_integer():
            return 4
        return 2 if abs(v) <= SAFE else 3
    if isinstance(v, str):
        return 1
    if isinstance(v, list):
        return 7
    return 8


def truthy(v):
    if v is ABSENT or v is None:
        return False
    if isinstance(v, bool):
        return v
    if isinstance(v, (int, float)):
        return v != 0
    if isinstance(v, str):
        return v != ''
    return True


def hx(s):
    return 'x' + (s if isinstance(s, str) else '').encode('utf-8').hex()


def kt(v):
    return [kind(v), hx(v)]


def kv(v):
    return [kind(v), int(v) if kind(v) == 2 else 0]


def kts(v):
    v = v if isinstance(v, list) else []
    return [len(v)] + [t for x in v for t in kt(x)]


RAW_BITS = {'type': 1, 'title': 2, 'description': 4, 'default': 8, 'minimum': 16, 'maximum': 32, 'minItems': 64,
            'maxItems': 128, 'items': 256, 'oneOf': 512, 'enum': 1024, 'enumNames': 2048, 'minLength': 4096,
            'maxLength': 8192, 'format': 16384}
TOP_BITS = {'$schema': 1, 'type': 2, 'properties': 4, 'required': 8}
ITEM_BITS = {'anyOf': 1, 'type': 2, 'enum': 4}
OPT_BITS = {'const': 1, 'title': 2}


def mask(d, bits):
    if not isinstance(d, dict):
        return 0
    other = max(bits.values()) * 2
    return sum({bits.get(k, other) for k in d}) if len({bits.get(k, other) for k in d}) == len(set(d) & set(bits)) + (
        1 if set(d) - set(bits) else 0) else 0


def keymask(d, bits):
    if not isinstance(d, dict):
        return 0
    other = max(bits.values()) * 2
    m = 0
    for k in d:
        m |= bits.get(k, other)
    return m


def opts(v):
    v = v if isinstance(v, list) else []
    out = [len(v)]
    for o in v:
        d = o if isinstance(o, dict) else {}
        out += [kind(o), keymask(o, OPT_BITS)] + kt(d.get('const', ABSENT)) + kt(d.get('title', ABSENT))
    return out


def field_tokens(name, raw):
    r = raw if isinstance(raw, dict) else {}
    gt = lambda k: r.get(k, ABSENT)
    t = [hx(name), kind(raw)] + kt(gt('title')) + kt(gt('description')) + kt(gt('type')) + [keymask(r, RAW_BITS)]
    t += kt(gt('default')) + kts(gt('default')) + [kind(gt('minimum')), kind(gt('maximum'))]
    t += kv(gt('minItems')) + kv(gt('maxItems')) + kv(gt('minLength')) + kv(gt('maxLength')) + kt(gt('format'))
    items = gt('items')
    it = items if isinstance(items, dict) else {}
    t += [kind(items), keymask(it, ITEM_BITS)] + kt(it.get('type', ABSENT))
    t += [kind(it.get('anyOf', ABSENT))] + opts(it.get('anyOf')) + [kind(it.get('enum', ABSENT))] + kts(it.get('enum'))
    t += [kind(gt('oneOf'))] + opts(gt('oneOf')) + [kind(gt('enum'))] + kts(gt('enum'))
    t += [kind(gt('enumNames'))] + kts(gt('enumNames'))
    return t


STORED_TYPES = {'boolean': 1, 'number': 2, 'integer': 3, 'multiselect': 4, 'string': 5, 'select': 6}


def stored_tokens(f):
    gt = lambda k: f.get(k, ABSENT)
    has = ((1 if truthy(gt('description')) else 0) | (2 if 'default' in f else 0) | (4 if 'minimum' in f else 0)
           | (8 if 'maximum' in f else 0) | (16 if 'minItems' in f else 0) | (32 if 'maxItems' in f else 0)
           | (64 if truthy(gt('format')) else 0) | (128 if 'minLength' in f else 0) | (256 if 'maxLength' in f else 0))
    ty = STORED_TYPES.get(gt('type'), 0) if isinstance(gt('type'), str) else 0
    options = gt('options') if isinstance(gt('options'), list) else []
    t = [hx(f['name']), ty, has] + kt(gt('label')) + kt(gt('description')) + kt(gt('default')) + kts(gt('default'))
    t += [len(options)] + [x for o in options for x in kt(o.get('value', ABSENT)) + kt(o.get('label', ABSENT))]
    t += kv(gt('minItems')) + kv(gt('maxItems')) + kv(gt('minLength')) + kv(gt('maxLength')) + kt(gt('format'))
    t += [kind(gt('minimum')), kind(gt('maximum'))]
    return t


def host_line(cs):
    """The harness line for a case, or None when the host refuses before the call (the answer is then false)."""
    p = cs['p']
    v = cs['val']
    if p == 'Q':
        if not isinstance(v, list):
            return None
        q, h, multi, starts, labels, descs = [], [], [], [0], [], []
        for item in v:
            if not isinstance(item, dict):
                return None
            qq, hh, mm, oo = (item.get(k, ABSENT) for k in ('question', 'header', 'multiSelect', 'options'))
            if not (isinstance(qq, str) and isinstance(hh, str) and isinstance(mm, bool) and isinstance(oo, list)):
                return None
            q.append(qq); h.append(hh); multi.append(int(mm))
            for o in oo:
                if not (isinstance(o, dict) and isinstance(o.get('label'), str) and isinstance(o.get('description'), str)):
                    return None
                labels.append(o['label']); descs.append(o['description'])
            starts.append(len(labels))
        t = ['Q', len(q)] + [hx(x) for x in q] + [len(h)] + [hx(x) for x in h] + [len(multi)] + multi
        t += [len(starts)] + starts + [len(labels)] + [hx(x) for x in labels] + [len(descs)] + [hx(x) for x in descs]
    elif p == 'A':
        if not isinstance(v, dict) or not all(isinstance(x, str) for x in v.values()):
            return None
        t = ['A', len(cs['q'])] + [hx(x) for x in cs['q']] + [len(v)] + [x for k, a in v.items() for x in (hx(k), hx(a))]
    elif p == 'S':
        a, b = cs['a'] or {}, cs['b'] or {}
        t = ['S', len(a)] + [x for k, y in a.items() for x in (hx(k), hx(y))]
        t += [len(b)] + [x for k, y in b.items() for x in (hx(k), hx(y))]
    elif p == 'N':
        t = ['N', hx(v)]
    elif p == 'P':
        s = v if isinstance(v, dict) else {}
        props = s.get('properties', ABSENT)
        fields = list(props.items()) if isinstance(props, dict) else []
        t = ['P', kind(v), keymask(s, TOP_BITS)] + kt(s.get('type', ABSENT)) + [kind(props)] + kt(s.get('$schema', ABSENT))
        t += [kind(s.get('required', ABSENT))] + kts(s.get('required')) + [len(fields)]
        for name, raw in fields:
            t += field_tokens(name, raw)
    else:  # E
        d = v if isinstance(v, dict) else {}
        fl = d.get('fields', ABSENT)
        t = ['E', kind(v)] + kt(d.get('serverName', ABSENT)) + kt(d.get('message', ABSENT)) + kt(d.get('mode', ABSENT))
        t += [kind(fl), len(fl) if isinstance(fl, list) else 0] + kt(d.get('url', ABSENT)) + kt(d.get('elicitationId', ABSENT))
        fl = fl if isinstance(fl, list) else []
        dedup = {}
        for f in fl:  # Object.fromEntries: the last field of a name wins, at the first one's place
            dedup[f['name']] = f
        req = [f['name'] for f in fl if truthy(f.get('required', ABSENT))]
        t += [len(req)] + [hx(x) for x in req] + [len(dedup)]
        for f in dedup.values():
            t += stored_tokens(f)
    return ' '.join(str(x) for x in t)


# ---------------------------------------------------------------- case generation
TEXTS = ['', ' ', 'a', 'Abc def', '\t\n\r\x0b\x0c', ' ', '　', '﻿', ' ', ' a ', '한글', '😀', 'é', 'é',
         '__proto__', 'constructor', 'prototype', 'toString', 'email', 'date', 'date-time', 'uri', 'x\x00y', 'x\x7fy',
         'x\x1fy', 'x\x80y', 'Email', 'object', 'string', 'boolean', 'number', 'integer', 'array']
NUMS = [0, 1, -1, 2.5, 3.0, 1e20, 2 ** 53, 2 ** 53 - 1, -(2 ** 53), NONFIN, 10, 100]
JUNK = [None, True, False, 0, 1, -1, 2.5, NONFIN, 2 ** 60, '', 'x', [], ['x'], {}, {'a': 1}]


def units_text(n, ch='a'):
    w = len(ch.encode('utf-16-le')) // 2
    return ch * (n // w) + 'b' * (n % w)


def near(r, limit):
    return units_text(r.choice([limit, limit + 1, limit - 1, 0, 1]), r.choice(['a', '한', '😀', 'é']))


def junk(r):
    return r.choice(JUNK + [r.choice(TEXTS)])


def question(r, i):
    opts = [{'label': r.choice(['A', 'B', 'yes', '네', f'o{j}']) + str(j), 'description': r.choice(['', 'why', '설명'])}
            for j in range(r.randint(2, 4))]
    return {'question': f'Q{i} ' + r.choice(['what?', '무엇을?', '😀']), 'header': r.choice(['', 'Head', '머리']),
            'options': opts, 'multiSelect': r.random() < 0.5}


def mutate_any(r, v, depth=0):
    """A random edit of a JSON value: replace a leaf or member, drop / add a key, or edit a list."""
    if isinstance(v, dict) and v and depth < 4 and r.random() < 0.8:
        k = r.choice(list(v))
        roll = r.random()
        w = dict(v)
        if roll < 0.15:
            del w[k]
        elif roll < 0.25:
            w[r.choice(['extra', 'type', 'title', 'default', 'format', 'const', 'anyOf', 'enum', 'oneOf', '$schema'])] = junk(r)
        else:
            w[k] = mutate_any(r, v[k], depth + 1)
        return w
    if isinstance(v, list) and v and depth < 4 and r.random() < 0.8:
        w = list(v)
        roll = r.random()
        i = r.randrange(len(w))
        if roll < 0.2:
            del w[i]
        elif roll < 0.4:
            w.append(w[i])
        else:
            w[i] = mutate_any(r, w[i], depth + 1)
        return w
    if isinstance(v, str) and r.random() < 0.5:
        return r.choice([near(r, r.choice([60, 200, 500, 1000, 2000, 4000, 4096])), r.choice(TEXTS), v + ' ', ' ' * len(v)])
    return junk(r) if r.random() < 0.6 else r.choice(NUMS)


def q_cases(r):
    out = []
    base = [question(r, i) for i in range(3)]
    for n in range(0, 6):
        out.append([question(r, i) for i in range(n)])
    for lim, key in [(2000, 'question'), (60, 'header')]:
        for ch in ['a', '한', '😀']:
            for d in (-1, 0, 1):
                q = question(r, 0); q[key] = units_text(lim + d, ch); out.append([q])
    for lim, key in [(200, 'label'), (1000, 'description')]:
        for ch in ['a', '😀']:
            for d in (0, 1):
                q = question(r, 0); q['options'][0][key] = units_text(lim + d, ch); out.append([q])
    for t in TEXTS[:10]:
        q = question(r, 0); q['question'] = t; out.append([q])
        q = question(r, 0); q['options'][1]['label'] = t; out.append([q])
    dup = question(r, 0); out.append([dup, dict(dup)])
    for _ in range(args.random):
        v = [question(r, i) for i in range(r.randint(1, 4))]
        if r.random() < 0.8:
            v = mutate_any(r, v)
        if r.random() < 0.1:
            v = r.choice([v, [v[0], v[0]] if isinstance(v, list) and v else v])
        out.append(v)
    out += [None, {}, 'x', [None], [[]]]
    return [{'p': 'Q', 'val': v} for v in out]


def a_cases(r):
    out = []
    for _ in range(args.random):
        n = r.randint(0, 4)
        q = [r.choice(['Q a', 'Q b', '질문', '__proto__', 'constructor', 'é', 'é', '']) + str(i) for i in range(n)]
        if n >= 2 and r.random() < 0.1:
            q[1] = q[0]  # duplicated questions (KD-3)
        v = {x: r.choice(['yes', ' ', '', ' ', units_text(4000), units_text(4001), '답', units_text(4000, '😀') + 'x'])
             for x in q}
        roll = r.random()
        if roll < 0.15 and v:
            del v[r.choice(list(v))]
        elif roll < 0.3:
            v['extra'] = 'x'
        elif roll < 0.4 and v:
            v[r.choice(list(v))] = junk(r)
        elif roll < 0.45:
            v = junk(r)
        elif roll < 0.5 and n >= 2 and q[0] == q[1]:
            v['other'] = r.choice([5, 'x', None])
        out.append({'p': 'A', 'q': q, 'val': v})
    # KD-3: duplicated questions leave room for an extra key whose answer TS never reads
    for extra in (5, None, True, ['x'], 'x'):
        out.append({'p': 'A', 'q': ['Q', 'Q'], 'val': {'Q': 'yes', 'other': extra}})
    return out


def s_cases(r):
    out = []
    keys = ['a', 'b', 'B', 'é', 'é', '한', '😀', '__proto__', '1', '10', '2', 'ä', 'ä']
    for _ in range(args.random):
        a = {k: r.choice(['x', 'y', '']) for k in r.sample(keys, r.randint(0, 4))}
        roll = r.random()
        if roll < 0.4:
            b = dict(reversed(list(a.items())))
        elif roll < 0.6:
            b = {k: r.choice(['x', 'y', '']) for k in r.sample(keys, r.randint(0, 4))}
        elif roll < 0.8 and a:
            b = dict(a); b[r.choice(list(a))] = 'z'
        else:
            # KD-2: keys that localeCompare calls equal, laid out in other orders
            a = {'é': 'x', 'é': 'y'}
            b = r.choice([{'é': 'y', 'é': 'x'}, {'é': 'x', 'é': 'y'}, {'ä': '1', 'ä': '2'}])
            if r.random() < 0.5:
                a = {'ä': '2', 'ä': '1'}
        out.append({'p': 'S', 'a': r.choice([a, a, a, None]) if not a else a, 'b': b if b or r.random() < 0.5 else None,
                    'val': None})
    return out


def n_cases(r):
    t = ['', 'a', units_text(200), units_text(201), units_text(200, '😀'), units_text(201, '😀') + 'x', units_text(199, '😀'),
         units_text(200, '한'), units_text(201, '한'), '__proto__', 'constructor', 'prototype', '__proto', 'Constructor']
    t += [f'a{chr(i)}b' for i in range(0, 130)] + [chr(i) for i in range(0, 128)]
    for _ in range(args.random):
        t.append(''.join(r.choice(['a', ' ', '한', '😀', '\x1f', '\x7f', '\x80', '_', 'é', 'proto']) for _ in range(r.randint(0, 8))))
    return [{'p': 'N', 'val': x} for x in t]


def options_list(r, n, record):
    vals = [f'v{i}' for i in range(n)]
    return [{'const': v, 'title': r.choice([v.upper(), '', '라벨'])} for v in vals] if record else vals


def valid_field(r):
    ty = r.choice(['boolean', 'number', 'integer', 'array', 'array', 'string', 'select', 'enum'])
    f = {}
    if r.random() < 0.5:
        f['title'] = r.choice(['Title', '', '제목'])
    if r.random() < 0.4:
        f['description'] = r.choice(['desc', ''])
    if ty == 'boolean':
        f['type'] = 'boolean'
        if r.random() < 0.5:
            f['default'] = r.random() < 0.5
    elif ty in ('number', 'integer'):
        f['type'] = ty
        for k in ('minimum', 'maximum', 'default'):
            if r.random() < 0.4:
                f[k] = r.choice([0, 5, -3] if ty == 'integer' else [0, 2.5, -1, 7])
    elif ty == 'array':
        f['type'] = 'array'
        n = r.choice([1, 2, 3, 100])
        if r.random() < 0.6:
            f['items'] = {'anyOf': options_list(r, n, True)}
            vals = [o['const'] for o in f['items']['anyOf']]
        else:
            f['items'] = {'type': 'string', 'enum': options_list(r, n, False)}
            vals = f['items']['enum']
        for k in ('minItems', 'maxItems'):
            if r.random() < 0.3:
                f[k] = r.choice([0, 1, 3])
        if r.random() < 0.4:
            f['default'] = r.sample(vals, min(len(vals), r.randint(0, 2)))
    elif ty in ('select', 'enum'):
        f['type'] = 'string'
        n = r.choice([1, 2, 3, 100])
        if ty == 'select':
            f['oneOf'] = options_list(r, n, True)
            vals = [o['const'] for o in f['oneOf']]
        else:
            f['enum'] = options_list(r, n, False)
            vals = f['enum']
            if r.random() < 0.4:
                f['enumNames'] = [v.upper() for v in vals]
        if r.random() < 0.4:
            f['default'] = r.choice(vals)
    else:
        f['type'] = 'string'
        if r.random() < 0.4:
            f['format'] = r.choice(['email', 'date', 'date-time'])
        for k in ('minLength', 'maxLength'):
            if r.random() < 0.3:
                f[k] = r.choice([0, 1, 10])
        if r.random() < 0.3:
            f['default'] = r.choice(['', 'x', units_text(4000)])
    return f


def valid_schema(r, n=None):
    n = r.randint(0, 4) if n is None else n
    names = r.sample(['a', 'b', 'name', '이름', '😀', 'x y', '1', '0', 'toString', 'hasOwnProperty'], min(n, 10))
    s = {'type': 'object', 'properties': {k: valid_field(r) for k in names}}
    if r.random() < 0.5 and names:
        s['required'] = r.sample(names, r.randint(0, len(names)))
    if r.random() < 0.3:
        s['$schema'] = 'https://json-schema.org/draft/2020-12/schema'
    return s


def p_cases(r):
    out = [None, [], 'x', {}, {'type': 'object'}, {'type': 'object', 'properties': {}},
           {'type': 'object', 'properties': {}, 'required': []}, {'type': 'object', 'properties': [], 'required': []},
           {'type': 'object', 'properties': {}, '$schema': units_text(500)}, {'type': 'object', 'properties': {}, '$schema': units_text(501)},
           {'type': 'object', 'properties': {f'f{i}': {'type': 'boolean'} for i in range(50)}},
           {'type': 'object', 'properties': {f'f{i}': {'type': 'boolean'} for i in range(51)}}]
    for nm in ['__proto__', 'constructor', 'prototype', '', units_text(200), units_text(201), 'a\x1fb', 'a\x7f', units_text(200, '😀')]:
        out.append({'type': 'object', 'properties': {nm: {'type': 'boolean'}}})
    for fmt in ['email', 'date', 'date-time', 'uri', 'Email', '', None, 5]:
        out.append({'type': 'object', 'properties': {'f': {'type': 'string', 'format': fmt}}})
    for n in (0, 1, 100, 101):
        for kind_ in ('anyOf', 'enum', 'oneOf', 'senum'):
            if kind_ == 'anyOf':
                fld = {'type': 'array', 'items': {'anyOf': options_list(r, n, True)}}
            elif kind_ == 'enum':
                fld = {'type': 'array', 'items': {'type': 'string', 'enum': options_list(r, n, False)}}
            elif kind_ == 'oneOf':
                fld = {'type': 'string', 'oneOf': options_list(r, n, True)}
            else:
                fld = {'type': 'string', 'enum': options_list(r, n, False)}
            out.append({'type': 'object', 'properties': {'f': fld}})
    for lim in (500, 501):
        out.append({'type': 'object', 'properties': {'f': {'type': 'string', 'title': units_text(lim, '😀')}}})
        out.append({'type': 'object', 'properties': {'f': {'type': 'string', 'oneOf': [{'const': units_text(lim), 'title': 'x'}]}}})
        out.append({'type': 'object', 'properties': {'f': {'type': 'string', 'enum': ['a'], 'enumNames': [units_text(lim)]}}})
    for lim in (4000, 4001):
        out.append({'type': 'object', 'properties': {'f': {'type': 'string', 'description': units_text(lim)}}})
        out.append({'type': 'object', 'properties': {'f': {'type': 'string', 'default': units_text(lim, '😀')}}})
    for num in NUMS + [None, 'x', True]:
        for ty in ('number', 'integer'):
            for k in ('minimum', 'maximum', 'default'):
                out.append({'type': 'object', 'properties': {'f': {'type': ty, k: num}}})
        for k in ('minItems', 'maxItems'):
            out.append({'type': 'object', 'properties': {'f': {'type': 'array', 'items': {'enum': ['a'], 'type': 'string'}, k: num}}})
        for k in ('minLength', 'maxLength'):
            out.append({'type': 'object', 'properties': {'f': {'type': 'string', k: num}}})
    one = lambda fld: {'type': 'object', 'properties': {'f': fld}}
    anyof = {'anyOf': [{'const': 'a', 'title': 'A'}, {'const': 'b', 'title': 'B'}]}
    out += [one({'type': 'boolean', 'extra': 1}), one({'type': 'boolean', 'minimum': 1}), one({'type': 'boolean', 'default': 'x'}),
            one({'type': 'boolean', 'default': None}), one({'type': 'array', 'items': anyof, 'format': 'email'}),
            one({'type': 'array'}), one({'type': 'array', 'items': []}), one({'type': 'array', 'items': {}}),
            one({'type': 'array', 'items': {'type': 'number', 'enum': ['a']}}),
            one({'type': 'array', 'items': {'anyOf': [{'const': 'a', 'title': 'A'}, {'const': 'a', 'title': 'B'}]}}),
            one({'type': 'array', 'items': {'type': 'string', 'enum': ['a', 'a']}}),
            one({'type': 'string', 'enum': ['a', 'b', 'a']}),
            one({'type': 'array', 'items': anyof, 'default': ['a', 'a']}), one({'type': 'array', 'items': anyof, 'default': ['c']}),
            one({'type': 'array', 'items': anyof, 'default': 'a'}), one({'type': 'array', 'items': anyof, 'default': ['a', 'b']}),
            one({'type': 'string', 'oneOf': anyof['anyOf'], 'minLength': 1}), one({'type': 'string', 'enum': ['a'], 'format': 'date'}),
            one({'type': 'string', 'enum': ['a'], 'enumNames': ['A', 'B']}), one({'type': 'string', 'oneOf': anyof['anyOf'], 'default': 'c'}),
            one({'type': 'string', 'items': anyof}), one({'type': 'string', 'minimum': 1})]
    for _ in range(args.random * 2):
        s = valid_schema(r)
        for _ in range(r.choice([0, 1, 1, 1, 2, 3])):
            s = mutate_any(r, s)
        out.append(s)
    return [{'p': 'P', 'val': v} for v in out]


def stored_field(r):
    ty = r.choice(['boolean', 'number', 'integer', 'multiselect', 'string', 'select', 'other'])
    f = {'name': r.choice(['a', 'b', 'c', '이름', '__proto__', '', units_text(201)]), 'type': ty,
         'label': r.choice(['Label', '', ' ', '라벨', units_text(500), units_text(501), ABSENT, None, 5])}
    if r.random() < 0.5:
        f['required'] = r.choice([True, False, 1, 0, '', 'x', None, [], {}])
    if r.random() < 0.4:
        f['description'] = r.choice(['', 'desc', units_text(4000), units_text(4001), 0, 5, None])
    if ty in ('number', 'integer'):
        for k in ('minimum', 'maximum', 'default'):
            if r.random() < 0.4:
                f[k] = r.choice(NUMS + [None, 'x'])
    elif ty in ('multiselect', 'select'):
        n = r.choice([0, 1, 2, 3, 100, 101])
        f['options'] = [{'value': r.choice([f'v{i}', f'v{i}', 5, None, units_text(501)]) if r.random() < 0.1 else f'v{i}',
                         'label': r.choice(['L', '', None, 5, units_text(501)]) if r.random() < 0.1 else f'L{i}'} for i in range(n)]
        if r.random() < 0.1 and n:
            f['options'].append(dict(f['options'][0]))
        vals = [o['value'] for o in f['options']]
        if ty == 'multiselect':
            for k in ('minItems', 'maxItems'):
                if r.random() < 0.3:
                    f[k] = r.choice([0, 2, -1, 2.5, None])
            if r.random() < 0.4:
                f['default'] = r.choice([r.sample(vals, min(len(vals), 2)), ['zz'], 'v0', [vals[0], vals[0]] if vals else []])
        elif r.random() < 0.4:
            f['default'] = r.choice(vals + ['zz', None, 5]) if vals else 'zz'
    elif ty == 'boolean':
        if r.random() < 0.4:
            f['default'] = r.choice([True, False, 'x', None])
    else:
        if r.random() < 0.4:
            f['format'] = r.choice(['email', 'date', 'uri', '', 'date-time', None, 5])
        for k in ('minLength', 'maxLength'):
            if r.random() < 0.3:
                f[k] = r.choice([0, 3, -1, 2.5, None])
        if r.random() < 0.3:
            f['default'] = r.choice(['', 'x', units_text(4001), 5, None])
    if f['label'] is ABSENT:
        del f['label']
    return f


def e_cases(r):
    out = [None, [], {}, {'serverName': 's', 'message': 'm', 'mode': 'unsupported'},
           {'serverName': '', 'message': 'm', 'mode': 'unsupported'}, {'serverName': 's', 'message': 'm', 'mode': 'other'}]
    for lim in (200, 201):
        out.append({'serverName': units_text(lim, '😀'), 'message': 'm', 'mode': 'unsupported'})
    for lim in (4000, 4001):
        out.append({'serverName': 's', 'message': units_text(lim), 'mode': 'unsupported'})
    for lim in (4096, 4097):
        out.append({'serverName': 's', 'message': 'm', 'mode': 'url', 'url': units_text(lim), 'elicitationId': 'i'})
    for lim in (500, 501):
        out.append({'serverName': 's', 'message': 'm', 'mode': 'url', 'url': 'u', 'elicitationId': units_text(lim)})
    out.append({'serverName': 's', 'message': 'm', 'mode': 'url', 'url': '', 'elicitationId': 'i'})
    out.append({'serverName': 's', 'message': 'm', 'mode': 'url', 'url': 'u'})
    for n in (50, 51):
        out.append({'serverName': 's', 'message': 'm', 'mode': 'form', 'fields': [{'name': f'f{i}', 'type': 'boolean'} for i in range(n)]})
        # n fields but only 50 names: the fields count check alone refuses 51
        out.append({'serverName': 's', 'message': 'm', 'mode': 'form',
                    'fields': [{'name': f'f{min(i, 49)}', 'type': 'boolean'} for i in range(n)]})
    for _ in range(args.random * 2):
        mode = r.choice(['form', 'form', 'form', 'url', 'unsupported', 'x'])
        v = {'serverName': r.choice(['srv', 'srv', '', units_text(201)]), 'message': r.choice(['m', '', units_text(4001)]),
             'mode': mode}
        if mode == 'url':
            v['url'] = r.choice(['https://a', '', None])
            v['elicitationId'] = r.choice(['id', '', units_text(501), None])
        else:
            v['fields'] = [stored_field(r) for _ in range(r.randint(0, 4))]
        if r.random() < 0.15:
            k = r.choice(list(v))
            v[k] = junk(r) if k != 'fields' else r.choice([None, 'x', {}])
        out.append(v)
    return [{'p': 'E', 'val': v} for v in out]


def gen_cases():
    r = random.Random(args.seed)
    cases = q_cases(r) + a_cases(r) + s_cases(r) + n_cases(r) + p_cases(r) + e_cases(r)
    for cs in cases:
        if cs['p'] in ('Q', 'A', 'N', 'P', 'E'):
            cs['v'] = js(cs['val'])
        if cs['p'] == 'S':
            cs['a_'] = None if cs['a'] is None else js(cs['a'])
            cs['b_'] = None if cs['b'] is None else js(cs['b'])
    return cases


def judge_json(cases):
    out = []
    for cs in cases:
        j = {'p': cs['p']}
        if 'v' in cs:
            j['v'] = cs['v']
        if cs['p'] == 'A':
            j['q'] = cs['q']
        if cs['p'] == 'S':
            if cs['a_'] is not None:
                j['a'] = cs['a_']
            if cs['b_'] is not None:
                j['b'] = cs['b_']
        out.append(j)
    return out


def node(lair, path, spec=False):
    cmd = ['node', str(HERE / 'judge.mjs'), str(lair), str(path)] + (['--spec'] if spec else [])
    p = subprocess.run(cmd, capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return p.stdout.splitlines()


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(judge_json(cases)))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copies at {LAIR_COMMIT}')
    ts = node(lair, WORK / 'cases.json')
    sp = node(lair, WORK / 'cases.json', spec=True)
    assert len(ts) == len(cases) == len(sp)
    lines_ = [host_line(cs) for cs in cases]
    (WORK / 'cases.txt').write_text('\n'.join(x if x is not None else 'N x' for x in lines_) + '\n')
    for cs, l, t, s in zip(cases, lines_, ts, sp):
        cs['host'] = l is not None
        cs['ts'] = t
        cs['spec'] = s
    return cases


def answer(cs, code):
    """The port's answer for a case from the harness code (host refusals are false)."""
    if not cs['host']:
        return 'false'
    if cs['p'] == 'P':
        return 'ok' if code == '0' else 'undef'
    if cs['p'] == 'E':
        return 'true' if code == '0' else 'false'
    return code


# ---------------------------------------------------------------- build and compare
def build(backend, src, ans_src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    ans_rs = ''
    if backend == 'llvm':
        extra, err = g.build_llvm_objects(built['ll'], 'askshape', str(out))
        if err:
            raise RuntimeError(err)
        extra += ['--cfg', 'noans']
    else:
        ad = out / 'ans'
        ad.mkdir(exist_ok=True)
        ab = g.compile_pruv('rs', str(ans_src), str(ad), 'rust', ['--manifest', str(Path(ans_src).parent / 'pruv.json')])
        if ab['rc']:
            return None, ab['errors'] or ab['stderr']
        ans_rs = ab['rs']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs']).replace('@ANS@', ans_rs)
                       .replace('@HAND@', str(HERE / 'hand' / 'askshape.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def compare(exe, cases, lanes=('hand', 'pruv'), backend='rust'):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(cases):
        return None, f'runner printed {len(got)} lines for {len(cases)} cases'
    diffs, kd, skipped = [], {}, 0
    for cs, line in zip(cases, got):
        h, s = line.split('|')
        if h == '-' and cs['host']:
            skipped += 1
            continue
        res = {'hand': answer(cs, h), 'pruv': answer(cs, s)}
        if h != s and cs['host'] and 'pruv' in lanes and 'hand' in lanes:
            diffs.append(('code', cs['p'], h, s, cs.get('v', '')[:160]))
        for lane in lanes:
            if res[lane] == cs['ts']:
                continue
            if res[lane] == cs['spec']:
                if lane == 'pruv':  # counted once per case
                    kd[cs['p']] = kd.get(cs['p'], 0) + 1
                continue
            diffs.append((lane, cs['p'], cs['ts'], res[lane], (cs.get('v') or json.dumps([cs.get('a'), cs.get('b')], ensure_ascii=False))[:200]))
    return (diffs, kd, skipped), None


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    host = sum(1 for cs in cases if not cs['host'])
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', HERE / 'answers' / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err)
            continue
        res, err = compare(exe, cases, backend=backend)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, skipped = res
        print(f'rs/{backend}: {len(cases)} cases {by_piece} ({host} refused by the host), {skipped} answer-map cases '
              f'not run (rs/rust only), {len(diffs)} unexplained differences; differing from TS but equal to the spec '
              f'judge (KD rows): {kd}')
        for d in diffs[:15]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
# (name, file, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('q_count_5', 'root.pruv', [('if n < 1 || n > 4 {\n    return false;', 'if n < 1 || n > 5 {\n    return false;', 1)]),
    ('q_len_2001', 'root.pruv', [('units(vec_get::<String>(questions, i)) > 2000', 'units(vec_get::<String>(questions, i)) > 2001', 1)]),
    ('q_no_seen', 'root.pruv', [('    if set_contains::<String>(seen, q) {\n      return false;', '    if false {\n      return false;', 1)]),
    ('q_header_61', 'root.pruv', [('units(vec_get::<String>(headers, i)) > 60', 'units(vec_get::<String>(headers, i)) > 61', 1)]),
    ('q_options_1', 'root.pruv', [('if to - from < 2 || to - from > 4 {', 'if to - from < 1 || to - from > 4 {', 1)]),
    ('q_label_blank', 'root.pruv', [('if blank(vec_get::<String>(labels, j)) ||', 'if', 1)]),
    ('q_desc_1001', 'root.pruv', [('units(vec_get::<String>(descriptions, j)) > 1000', 'units(vec_get::<String>(descriptions, j)) > 1001', 1)]),
    ('blank_no_tab', 'root.pruv', [('if c != 32 && (c < 9 || c > 13) {', 'if c != 32 && (c < 10 || c > 13) {', 1)]),
    ('units_4byte_1', 'root.pruv', [('  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;', 1)]),
    ('name_del_ok', 'root.pruv', [('if c < 32 || c == 127 {', 'if c < 32 {', 1)]),
    ('name_201', 'root.pruv', [('if n < 1 || n > 200 {', 'if n < 1 || n > 201 {', 1)]),
    ('name_reserved_2', 'root.pruv', [('  while i < 3\n    invariant 0 <= i && i <= 3\n    decreases 3 - i', '  while i < 2\n    invariant 0 <= i && i <= 2\n    decreases 2 - i', 1)]),
    ('head_top_any', 'root.pruv', [('if top_keys / 16 != 0 {', 'if top_keys / 32 != 0 {', 1)]),
    ('head_fields_51', 'root.pruv', [('if n_names > elicitation_fields() {', 'if n_names > elicitation_fields() + 1 {', 1)]),
    ('req_no_member', 'root.pruv', [('    if !set_contains::<String>(known, r) {\n      return 8;', '    if false {\n      return 8;', 1)]),
    ('title_501', 'root.pruv', [('if title_kind != 0 && !short_text(title_kind, title, 500) {', 'if title_kind != 0 && !short_text(title_kind, title, 501) {', 1)]),
    ('bool_any_default', 'root.pruv', [('if default_kind != 0 && default_kind != 6 {', 'if default_kind == 1 {', 1)]),
    ('number_keys_text', 'root.pruv', [('if !only_keys(keys, allowed(1)) {', 'if !only_keys(keys, allowed(5)) {', 1)]),
    ('int_frac_ok', 'root.pruv', [('if ty == 3 && (min_kind == 4 || max_kind == 4 || default_kind == 4) {', 'if ty == 3 && (min_kind == 4 || max_kind == 4) {', 1)]),
    ('finite_nonfin', 'root.pruv', [('  return kind == 2 || kind == 3 || kind == 4;', '  return kind == 2 || kind == 3 || kind == 4 || kind == 5;', 1)]),
    ('anyof_extra_key', 'root.pruv', [('if anyof_kind == 7 && only_keys(items_keys, 1) {', 'if anyof_kind == 7 && only_keys(items_keys, 3) {', 1)]),
    ('options_101', 'root.pruv', [('if n < 1 || n > elicitation_options() {', 'if n < 1 || n > elicitation_options() + 1 {', 1)]),
    ('options_no_dup', 'root.pruv', [('      return 42;', '      return 0;', 1)]),
    ('opt_title_free', 'root.pruv', [('&& short_text(title_kinds[i], vec_get::<String>(titles, i), 500);', ';', 1)]),
    ('count_neg', 'root.pruv', [('  return kind == 2 && v >= 0;', '  return kind == 2 && v >= -1;', 1)]),
    ('multi_default_dup', 'root.pruv', [('      return 45;', '      return 0;', 1)]),
    ('enum_names_len', 'root.pruv', [('if names_kind != 7 || len(titles) != n_enum {', 'if names_kind != 7 {', 1)]),
    ('select_default_any', 'root.pruv', [('  return 52;\n}', '  return 0;\n}', 1)]),
    ('format_uri', 'root.pruv', [('|| string_eq(f, "date-time");', '|| string_eq(f, "date-time") || string_eq(f, "uri");', 1)]),
    ('text_default_any', 'root.pruv', [('if default_kind != 0 && !short_text(default_kind, default_text, elicitation_text()) {', 'if default_kind != 0 && default_kind != 1 {', 1)]),
    ('server_empty', 'root.pruv', [('if !short_text(server_kind, server, 200) || len(server) == 0 {', 'if !short_text(server_kind, server, 200) {', 1)]),
    ('form_fields_51', 'root.pruv', [('if fields_kind != 7 || n_fields > elicitation_fields() {', 'if fields_kind != 7 || n_fields > 51 {', 1)]),
    ('url_id_free', 'root.pruv', [('    if !short_text(id_kind, id, 500) {\n      return 65;', '    if false {\n      return 65;', 1)]),
    ('schema_no_desc', 'root.pruv', [('  if has % 2 == 1 {\n    keys = keys + 4;', '  if has % 2 == 2 {\n    keys = keys + 4;', 1)]),
    ('schema_select_type', 'root.pruv', [('  return 5;\n}\n\n// `fieldSchema` keys', '  return 4;\n}\n\n// `fieldSchema` keys', 1)]),
    ('ans_len', 'answers/root.pruv', [('if len(answers) != len(questions) {', 'if len(answers) < len(questions) {', 1)]),
    ('ans_4001', 'answers/root.pruv', [('units(v) > 4000', 'units(v) > 4001', 1)]),
    ('same_value_free', 'answers/root.pruv', [('if !string_eq(x, y) {', 'if false {', 1)]),
]


def run_mutants(cases):
    mdir = WORK / 'mutants'
    (mdir / 'answers').mkdir(parents=True, exist_ok=True)
    results = []
    for name, file, edits in MUTANTS:
        if args.mutant and args.mutant not in name:
            continue
        for f in ('root.pruv', 'pruv.json', 'answers/root.pruv', 'answers/pruv.json'):
            (mdir / f).write_text((HERE / f).read_text())
        m = (HERE / file).read_text()
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / file).write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', mdir / 'answers' / 'root.pruv', f'mut_{name}')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, lanes=('pruv',))
            status = ('detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED')
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    m, l = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', HERE / 'answers' / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), m, l], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = dict(line.split() for line in p.stdout.splitlines())
        print(f'rs/{backend} perf, smoke (loaded host), median ns over {args.rounds} rounds, ratio = Pruv / hand')
        for k, v in rows.items():
            if k.endswith('_pruv'):
                h = float(rows[k[:-5] + '_hand'])
                print(f'  {k[:-5]}: hand {h:.0f} pruv {float(v):.0f} ratio {float(v) / h:.2f}')


if __name__ == '__main__':
    bad = False
    if args.only in (None, 'cases', 'mutants'):
        cases = judged_cases()
        if args.only in (None, 'cases'):
            bad |= run_cases(cases)
        if args.only in (None, 'mutants'):
            bad |= run_mutants(cases)
    if args.only in (None, 'perf'):
        run_perf()
    sys.exit(1 if bad else 0)
