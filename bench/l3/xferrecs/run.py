"""LMAP-XV runner: generated turns / delegations (fixed boundaries + random) judged by Node on the Lair source lines at
dc75b4738 (read by line range at run time, none committed); the host (this file) reads FieldVals, calls hand Rust and Pruv
through the harness and builds the output from the flags; both are compared with the judge on rs/rust and rs/llvm. Also
mutants of root.pruv, the structure check against hand, and smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LIB = HERE.parent / 'lib'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SRC = 'src/backend/transfer/records.ts'
CONTRACTS = 'src/shared/contracts.ts'
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000, help='random turns and as many random delegations')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {CONTRACTS} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'

# The judged source, never committed: (first line, last line, how the first line starts). records.ts 7-36 checks + pick +
# ENGINE + activityItem, 38-58 the small tables, 60-66 pickEach, 67-115 turn table + transferTurn, 117-203 the delegation
# tables, withTarget, transferDelegation; contracts.ts 466 is ENGINE_IDS.
DIGEST = {SRC: '385c4b97d2c884e8', CONTRACTS: '4c9c9c3cd892c12c'}
RANGES = [(7, 36, 'type Check'), (38, 58, 'const ATTACHMENT_FIELDS'), (60, 66, '/**'), (67, 115, '/**'), (117, 203, '/**')]
ENGINE_AT = (466, 466, 'export const ENGINE_IDS')
# normalizeTurnMemoryFields (common-memory-store.ts) stays in the host: the judge's copy makes it a no-op
EXTRA = 'const normalizeTurnMemoryFields = (_record: Record<string, unknown>): void => {};\n'


def source(rel):
    if args.lair_copy:
        data = (Path(args.lair_copy) / rel).read_bytes()
    else:
        data = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{rel}'], capture_output=True, check=True).stdout
    assert hashlib.sha256(data).hexdigest().startswith(DIGEST[rel]), rel
    return data.decode().split('\n')


def take(lines, first, last, opening):
    assert lines[first - 1].startswith(opening), (first, opening)
    return '\n'.join(lines[first - 1:last])


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    text = source(SRC)
    body = '\n\n'.join(take(text, *r) for r in RANGES)
    engine = take(source(CONTRACTS), *ENGINE_AT)
    (dst / 'records.ts').write_text(engine + '\n' + EXTRA + body + '\n')
    return dst, engine, body

# ---------------------------------------------------------------- tables, read from the copied lines
TABLES = ['ATTACHMENT', 'EXECUTION', 'TURN_DELIVERY', 'AUTO_CONTINUE', 'STEER', 'STEER_CUT', 'TURN', 'TARGET', 'REQUESTED',
          'DIRECT', 'PRIOR_USAGE', 'RUN', 'LAUNCH', 'CONTRACT', 'TIMES', 'DELEGATION']
T = {name: i for i, name in enumerate(TABLES)}
# the checks by their source spelling; `wrap(check)` forms are looked up as (wrap, check)
PLAIN = {'isString': 1, 'isNumber': 2, 'isBoolean': 3, 'isTrue': 4, 'isObject': 5}
WRAPPED = {('listOf', 'isString'): 7, ('listOf', 'isObject'): 8, ('listOf', 'activityItem'): 9, ('orNull', 'isString'): 10,
           ('orNull', 'isObject'): 11, ('orNull', 'isNumber'): 12}
# nested tables the host reads (field -> table, list?)
NESTED = {('TURN', 'execution'): ('EXECUTION', 0), ('TURN', 'attachments'): ('ATTACHMENT', 1), ('TURN', 'steers'): ('STEER', 1),
          ('TURN', 'delivery'): ('TURN_DELIVERY', 0), ('TURN', 'autoContinue'): ('AUTO_CONTINUE', 0),
          ('STEER', 'attachments'): ('ATTACHMENT', 1), ('STEER', 'cut'): ('STEER_CUT', 0),
          ('DELEGATION', 'requested'): ('REQUESTED', 0), ('DELEGATION', 'direct'): ('DIRECT', 0),
          ('DELEGATION', 'priorUsage'): ('PRIOR_USAGE', 1), ('DELEGATION', 'runs'): ('RUN', 1),
          ('REQUESTED', 'target'): ('TARGET', 0), ('DIRECT', 'target'): ('TARGET', 0), ('RUN', 'contract'): ('CONTRACT', 0),
          ('RUN', 'times'): ('TIMES', 0), ('RUN', 'launches'): ('LAUNCH', 1)}


def split_top(s):
    out, d, cur = [], 0, ''
    for ch in s:
        d += ch in '([{'
        d -= ch in ')]}'
        if ch == ',' and d == 0:
            out.append(cur); cur = ''
        else:
            cur += ch
    out.append(cur)
    return [x.strip() for x in out if x.strip()]


def quoted(s):
    return re.findall(r"'([^']*)'", s)


def read_tables(engine_line, text):
    """{table: [(field, spec word, oneOf values)]} from the copied lines: spec = check + 16 * required + 32 * oneOf size"""
    engines = quoted(engine_line)
    modes = quoted(re.search(r"const WORKER_MODE: Check = (oneOf\(\[.*?\]\));", text).group(1))
    tables = {}
    for name in TABLES:
        body = re.search(r'const %s_FIELDS: Fields = \{(.*?)\};' % name, text, re.S).group(1)
        # the required list the table is picked with: a literal or a *_REQUIRED constant
        req = re.search(r'\b%s_FIELDS, (\[[^\]]*\]|\w+_REQUIRED)\)' % name, text).group(1)
        req = quoted(req if req.startswith('[') else re.search(r'const %s = (\[.*?\]);' % req, text).group(1))
        rows = []
        for item in split_top(body):
            k, v = [x.strip() for x in item.split(':', 1)]
            wrapped = re.fullmatch(r'(\w+)\((\w+)\)', v)
            if v in PLAIN:
                code, vals = PLAIN[v], []
            elif wrapped and wrapped.groups() in WRAPPED:
                code, vals = WRAPPED[wrapped.groups()], []
            else:
                vals = engines if v == 'ENGINE' else modes if v == 'WORKER_MODE' else quoted(v)
                assert v in ('ENGINE', 'WORKER_MODE') or v.startswith('oneOf(['), v
                code = 6
            rows.append((k, code + 16 * (k in req) + 32 * len(vals), vals))
        assert set(req) <= {r[0] for r in rows}, name
        tables[name] = rows
    return tables


# ---------------------------------------------------------------- host: FieldVals (README.md "Entries")
SENT = ('@@undef', '@@nan', '@@inf', '@@-inf', '@@-0')


def is_str(v):
    return isinstance(v, str) and v not in SENT


def kind(v):
    if v == '@@undef':
        return 0
    if isinstance(v, str):
        return 3 if v in ('@@nan', '@@inf', '@@-inf') else 2 if v == '@@-0' else 1
    if isinstance(v, bool):
        return 4
    if isinstance(v, (int, float)):
        return 2
    return 5 if isinstance(v, dict) else 6 if isinstance(v, list) else 7


def is_activity(v):
    return isinstance(v, dict) and all(is_str(v.get(k)) for k in ('id', 'kind', 'status', 'title'))


def field(vals, v):
    """one FieldVal as the harness token kind.one_of.bits"""
    one_of = vals.index(v) if is_str(v) and v in vals else -1
    bits = int(v is True)
    if isinstance(v, list):
        bits += (2 * all(is_str(x) for x in v) + 4 * all(isinstance(x, dict) for x in v)
                 + 8 * all(is_activity(x) for x in v))
    return f'{kind(v)}.{one_of}.{bits}'


def read(name, rec):
    """the FieldVals of one record; a non-object comes as all-absent values"""
    return [field(vals, rec[f] if isinstance(rec, dict) and f in rec else '@@undef') for f, _, vals in TAB[name]]


def lst(xs):
    return ','.join(xs) if xs else '_'


def flags01(xs):
    return ''.join(map(str, xs)) if xs else '_'


def enc(v):
    if isinstance(v, dict):
        return '{' + ','.join(json.dumps(k, ensure_ascii=False) + ':' + enc(v[k]) for k in sorted(v)) + '}'
    if isinstance(v, list):
        return '[' + ','.join(enc(x) for x in v) + ']'
    return json.dumps(v, ensure_ascii=False)


class Need(Exception):
    pass


class Host:
    """builds the output of one case from the harness answers of one lane; an answer not yet asked raises Need"""

    def __init__(self, answers, lane):
        self.answers, self.lane, self.missing = answers, lane, set()

    def call(self, line):
        if line not in self.answers:
            self.missing.add(line)
            raise Need
        return self.answers[line][self.lane]

    def sub(self, name, rec, bits):
        assert len(bits) == len(TAB[name]), (name, bits)
        return {f: rec[f] for (f, _, _), k in zip(TAB[name], bits) if k == '1'}

    def group(self, text):
        keep, bits = text.split(':')
        return keep == '1', bits

    def mask(self, name, rec):
        r = self.call(' '.join(['M', str(T[name]), lst(read(name, rec))]))
        if r == 'N':
            return None
        assert r[0] == 'S', r
        return self.sub(name, rec, r[1:])

    def each_raw(self, name, items):
        r = self.call(' '.join(['E', str(T[name]), lst([v for x in items for v in read(name, x)])]))
        out = []
        for part in r.split(';') if r else []:
            i, bits = part.split(':')
            out.append((int(i), self.sub(name, items[int(i)], bits)))
        return out

    def each(self, name, items):
        return [x for _, x in self.each_raw(name, items)]

    def turn(self, v):
        nested = {f: v.get(f) if isinstance(v, dict) and isinstance(v.get(f), dict) else None
                  for f in ('execution', 'delivery', 'autoContinue')}
        parts = [read('TURN', v), read('EXECUTION', nested['execution']), read('TURN_DELIVERY', nested['delivery']),
                 read('AUTO_CONTINUE', nested['autoContinue'])]
        r = self.call(' '.join(['T'] + [lst(p) for p in parts])).split(' ')
        if r[0] == 'X':
            return 'ERR'
        assert r[0] == 'V' and len(r) == 6, r
        out = self.sub('TURN', v, r[1])
        if r[2][0] == '1':
            out['progress'] = ''
        if r[2][1] == '1':
            out['usage'] = None
        for (f, name), g in zip((('execution', 'EXECUTION'), ('delivery', 'TURN_DELIVERY'), ('autoContinue', 'AUTO_CONTINUE')), r[3:]):
            keep, bits = self.group(g)
            if keep:
                out[f] = self.sub(name, nested[f], bits)
            else:
                out.pop(f, None)
        if isinstance(out.get('attachments'), list):
            out['attachments'] = self.each('ATTACHMENT', out['attachments'])
        if isinstance(out.get('steers'), list):
            steers = self.each('STEER', out['steers'])
            for s in steers:
                if isinstance(s.get('attachments'), list):
                    s['attachments'] = self.each('ATTACHMENT', s['attachments'])
                cut = None if 'cut' not in s else self.mask('STEER_CUT', s['cut'])
                if cut is not None:
                    s['cut'] = cut
                else:
                    s.pop('cut', None)
            out['steers'] = steers
        return enc(out)

    def delegation(self, v):
        obj = lambda x, f: x.get(f) if isinstance(x, dict) and isinstance(x.get(f), dict) else None
        rq, dr = obj(v, 'requested'), obj(v, 'direct')
        rt, dt = obj(rq, 'target'), obj(dr, 'target')
        parts = [read('DELEGATION', v), read('REQUESTED', rq), read('TARGET', rt), read('DIRECT', dr), read('TARGET', dt)]
        r = self.call(' '.join(['D'] + [lst(p) for p in parts])).split(' ')
        if r[0] == 'X':
            return 'ERR'
        assert r[0] == 'V' and len(r) == 6, r
        out = self.sub('DELEGATION', v, r[1])
        for f, name, rec, trec, g, tg in (('requested', 'REQUESTED', rq, rt, r[2], r[3]), ('direct', 'DIRECT', dr, dt, r[4], r[5])):
            keep, bits = self.group(g)
            tkeep, tbits = self.group(tg)
            if keep:
                x = self.sub(name, rec, bits)
                if tkeep:
                    x['target'] = self.sub('TARGET', trec, tbits)
                else:
                    x.pop('target', None)
                out[f] = x
            else:
                out.pop(f, None)
        if isinstance(out.get('priorUsage'), list):
            out['priorUsage'] = self.each('PRIOR_USAGE', out['priorUsage'])
        if isinstance(out.get('runs'), list):
            runs = out['runs']
            kept = dict(self.each_raw('RUN', runs))
            ok = [[int(j in kept) for j in range(len(runs))], [], []]
            picked = {}
            for j in range(len(runs)):
                cs = self.mask('CONTRACT', kept[j]['contract']) if j in kept else None
                ts = self.mask('TIMES', kept[j]['times']) if j in kept else None
                ok[1].append(int(cs is not None)); ok[2].append(int(ts is not None))
                picked[j] = (cs, ts)
            out['runs'] = []
            kept_runs = self.call(' '.join(['K'] + [flags01(x) for x in ok]))
            for j in [int(x) for x in kept_runs.split(',')] if kept_runs else []:
                run = kept[j]
                run['contract'], run['times'] = picked[j]
                run['launches'] = self.each('LAUNCH', run['launches'])
                out['runs'].append(run)
        return enc(out)


# ---------------------------------------------------------------- cases
STRS = ['a', '', 'x y', '한글', '😀', 'codex', 'Codex', 'research', 'command', 'completed', 'reference', '0']
NUMS = [0, 1, -5, 2.5, '@@-0', 123456789, 0.1]
WRONG = [None, True, False, 0, '@@-0', 7, 1.5, -3, '@@nan', '@@inf', '@@-inf', 'a', '', {}, {'a': 1}, [], ['a'], [{}], [1],
         [None], '@@undef', [{'id': 'i', 'kind': 'k', 'status': 's', 'title': 't'}], [{'id': 'i', 'kind': 'k', 'status': 's'}],
         ['a', 1], [{}, 'a'], ['@@nan']]
ACT_OK = {'id': 'i', 'kind': 'k', 'status': 's', 'title': 't'}


def small_obj(r):
    return r.choice([{}, {'a': 1}, {'k': [1, 'x', None]}, {'n': '@@nan', 'u': '@@undef', 'z': '@@-0'}, {'b': {'c': True}}])


def right(r, table, f, word, vals, depth):
    code = word % 16
    sub = NESTED.get((table, f))
    if code == 1:
        return r.choice(STRS)
    if code == 2:
        return r.choice(NUMS)
    if code == 3:
        return r.random() < 0.5
    if code == 4:
        return True
    if code == 5:
        return record(r, sub[0], depth + 1) if sub and depth < 4 and r.random() < 0.85 else small_obj(r)
    if code == 6:
        return r.choice(vals) if r.random() < 0.92 else r.choice(['Codex', vals[0] + ' ', '', 'x'])
    if code == 7:
        return [r.choice(STRS) for _ in range(r.randint(0, 3))]
    if code == 8:
        if sub and depth < 4:
            xs = [record(r, sub[0], depth + 1) for _ in range(r.choice([0, 1, 2, 3, 4]))]
            if xs and r.random() < 0.08:
                xs.insert(r.randrange(len(xs)), r.choice([None, 'x', [], 3]))
            return xs
        return [small_obj(r) for _ in range(r.randint(0, 2))]
    if code == 9:
        xs = [dict(ACT_OK) for _ in range(r.randint(0, 3))]
        if xs and r.random() < 0.2:
            del xs[0][r.choice(['id', 'kind', 'status', 'title'])]
        return xs
    if code == 10:
        return None if r.random() < 0.4 else r.choice(STRS)
    if code == 11:
        return None if r.random() < 0.4 else (record(r, sub[0], depth + 1) if sub and depth < 4 else small_obj(r))
    return None if r.random() < 0.4 else r.choice(NUMS)


def record(r, table, depth=0, mode=None):
    """mode None: random; 'full': every field right; 'bare': required fields right only"""
    out = {}
    for f, word, vals in TAB[table]:
        req = word // 16 % 2 == 1
        k = r.random()
        if mode == 'full' or (mode == 'bare' and req):
            out[f] = right(r, table, f, word, vals, depth)
        elif mode == 'bare':
            continue
        elif req:
            if k < 0.97:
                out[f] = right(r, table, f, word, vals, depth)
            elif k < 0.99:
                out[f] = r.choice(WRONG)
        elif k < 0.4:
            out[f] = right(r, table, f, word, vals, depth)
        elif k < 0.52:
            out[f] = r.choice(WRONG)
    if r.random() < 0.2:
        out[r.choice(['account', 'pid', 'sentFrom', 'outputFolder'])] = r.choice(STRS + [3])
    keys = list(out)
    if r.random() < 0.3:
        r.shuffle(keys)
    return {k: out[k] for k in keys}


def edge(r, p, table):
    """boundaries: non-objects, empty, bare / full records, each required field absent / undefined / wrong in turn"""
    E = [{'p': p, 'v': v} for v in (None, [], 'x', 5, '@@undef', {}, {'id': 'a'})]
    for mode in ('bare', 'full'):
        for _ in range(5):
            E.append({'p': p, 'v': record(r, table, mode=mode)})
    for f, word, _ in TAB[table]:
        if word // 16 % 2 == 1:
            for bad in ('@@absent', '@@undef', None, 5):
                v = record(r, table, mode='full')
                if bad == '@@absent':
                    del v[f]
                else:
                    v[f] = bad
                E.append({'p': p, 'v': v})
    return E


# fixed cases (GAPS LMAPWXWY-T1): where each table sits in a turn / delegation
PATHS = {'TURN': ('T', ()), 'EXECUTION': ('T', ('execution',)), 'TURN_DELIVERY': ('T', ('delivery',)),
         'AUTO_CONTINUE': ('T', ('autoContinue',)), 'ATTACHMENT': ('T', ('attachments', 0)), 'STEER': ('T', ('steers', 0)),
         'STEER_CUT': ('T', ('steers', 0, 'cut')), 'DELEGATION': ('D', ()), 'REQUESTED': ('D', ('requested',)),
         'TARGET': ('D', ('requested', 'target')), 'DIRECT': ('D', ('direct',)), 'PRIOR_USAGE': ('D', ('priorUsage', 0)),
         'RUN': ('D', ('runs', 0)), 'CONTRACT': ('D', ('runs', 0, 'contract')), 'TIMES': ('D', ('runs', 0, 'times')),
         'LAUNCH': ('D', ('runs', 0, 'launches', 0))}


def nest(r, table, rec):
    """a full turn / delegation holding `rec` at the place of `table`"""
    p, path = PATHS[table]
    if not path:
        return {'p': p, 'v': rec}
    root = record(r, 'TURN' if p == 'T' else 'DELEGATION', mode='full')
    at, name = root, 'TURN' if p == 'T' else 'DELEGATION'
    for k, step in enumerate(path):
        last = k == len(path) - 1
        if isinstance(step, int):
            continue
        sub_table, is_list = NESTED[(name, step)]
        child = rec if last or (k == len(path) - 2 and isinstance(path[-1], int)) else record(r, sub_table, mode='full')
        at[step] = [child] if is_list else child
        at, name = child, sub_table
    return {'p': p, 'v': root}


CONTROL = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', 'Codex', 'codex ', 'codex\x00']


def fixed_cases(r):
    out = []
    for table in TABLES:
        rows = TAB[table]
        out.append(nest(r, table, {}))                                  # every field absent
        out.append(nest(r, table, {f: None for f, _, _ in rows}))       # every field null
        wrong = {1: 5, 2: 'x', 3: 'x', 4: False, 5: [], 6: 5, 7: [1], 8: ['a'], 9: [{}], 10: 5, 11: [], 12: 'x'}
        out.append(nest(r, table, {f: wrong[w % 16] for f, w, _ in rows}))
        full = record(r, table, mode='full')
        for f, w, _ in rows:
            if w % 16 in (7, 8, 9):
                full[f] = []
        out.append(nest(r, table, full))                                # every list empty
        for f, w, vals in rows:                                         # wrong kind in one field at a time
            v = record(r, table, mode='full'); v[f] = wrong[w % 16]
            out.append(nest(r, table, v))
            if w % 16 == 6:
                for s in CONTROL + [vals[0] + ' ', vals[0].upper(), vals[-1]]:
                    v = record(r, table, mode='full'); v[f] = s
                    out.append(nest(r, table, v))
    for table in ('TURN', 'DELEGATION'):
        for s in CONTROL:                                               # every text field holds the same odd text
            v = record(r, table, mode='full')
            for f, w, _ in TAB[table]:
                if w % 16 in (1, 10):
                    v[f] = s
                elif w % 16 == 7:
                    v[f] = [s, '']
            out.append(nest(r, table, v))
    # zero-run / zero-priorUsage / zero-steer
    for table, keys in (('TURN', ('steers', 'attachments')), ('DELEGATION', ('runs', 'priorUsage'))):
        for mode in ('bare', 'full'):
            v = record(r, table, mode=mode)
            for k in keys:
                v[k] = []
            out.append(nest(r, table, v))
    # the two new fields, in a record that passes and in one that fails a required field
    for table, f, values in (('TURN', 'autoCompactions', [[], [{}], [{'a': 1}, {}], [{}, 'x'], [None], {}, 'x', None, '@@undef']),
                             ('DELEGATION', 'startChoice', [{}, {'a': 1}, None, [], [{}], 'x', 5, True, '@@undef'])):
        for x in values:
            v = record(r, table, mode='full'); v[f] = x
            out.append(nest(r, table, v))
            v = record(r, table, mode='full'); v[f] = x; del v['id']
            out.append(nest(r, table, v))
    return out


def gen_cases():
    r = random.Random(args.seed)
    fixed = fixed_cases(r)
    cases = fixed + edge(r, 'T', 'TURN') + edge(r, 'D', 'DELEGATION')
    n_edge = len(cases) - len(fixed)
    for _ in range(args.random):
        cases.append({'p': 'T', 'v': record(r, 'TURN') if r.random() < 0.97 else r.choice(WRONG)})
        cases.append({'p': 'D', 'v': record(r, 'DELEGATION') if r.random() < 0.97 else r.choice(WRONG)})
    print(f'cases: {len(fixed)} fixed (LMAPWXWY-T1) + {n_edge} boundary + {2 * args.random} random')
    return cases


# raw harness lines outside what the host builds, compared hand vs Pruv: constants, an empty and a ragged pickEach list,
# a oneOf index at and past the list size, unequal run_keep lists. A record of the wrong length is the caller's
# precondition (README.md "Entries") and is not sent.
GUARDS = ['C', 'E 5 _', 'E 5 1.-1.0,1.-1.0,1.-1.0,1.-1.0', 'M 12 1.-1.0,1.-1.0', 'M 5 1.-1.0,0.-1.0,0.-1.0',
          'M 3 1.-1.0,2.-1.0', 'M 3 0.-1.0,2.-1.0', 'K 11 1 1', 'K _ _ _', 'K 101 111 110',
          # attachment mode (oneOf of 2) with index 1 and with index 2, one past the list
          'M 0 1.-1.0,1.-1.0,1.-1.0,1.1.0,2.-1.0,0.-1.0,1.-1.0,0.-1.0,0.-1.0',
          'M 0 1.-1.0,1.-1.0,1.-1.0,1.2.0,2.-1.0,0.-1.0,1.-1.0,0.-1.0,0.-1.0']


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--lib', str(LIB)])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/xferrecs.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    global TAB
    lair, engine, text = lair_copy()
    TAB = read_tables(engine, text)
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    err = sum(e == 'ERR' for e in expect)
    nest = {k: sum(f'"{k}":[{{' in e for e in expect) for k in ('steers', 'attachments', 'runs', 'launches', 'priorUsage')}
    nest.update({k: sum(f'"{k}":{{' in e for e in expect) for k in ('execution', 'cut', 'requested', 'direct', 'target', 'contract')})
    print(f'judged: {len(cases)} cases ({sum(x["p"] == "T" for x in cases)} turns), {err} ERR (transfer-invalid-record); '
          f'outputs holding a non-empty / kept nested part: {nest}')
    return cases, expect


def ask(exe, lines):
    path = WORK / 'lines.txt'
    path.write_text('\n'.join(lines) + '\n')
    p = subprocess.run([str(exe), 'cases', str(path)], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(lines)
    return {line: dict(zip(('hand', 'pruv'), x.split('\t'))) for line, x in zip(lines, got)}, None


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    """returns ((diffs, calls), err); diffs: (lane, case, want, got); guard lines compare hand with Pruv"""
    answers, err = ask(exe, GUARDS)
    if err:
        return None, err
    diffs = [('guard', {'line': l}, a['hand'], a['pruv']) for l, a in answers.items() if a['hand'] != a['pruv']]
    if 'pruv' in lanes:
        consts = [int(x) for x in answers['C']['pruv'].split(',')]
        want = [10, 4, 16] + [len(TAB[t]) for t in TABLES]
        if consts != want:
            diffs.append(('pruv', {'line': 'C'}, want, consts))
    for lane in lanes:
        got = [None] * len(cases)
        while True:
            hosts = []
            for i, cs in enumerate(cases):
                if got[i] is None:
                    h = Host(answers, lane)
                    try:
                        got[i] = h.turn(cs['v']) if cs['p'] == 'T' else h.delegation(cs['v'])
                    except Need:
                        hosts.append(h)
                    except (KeyError, IndexError, AssertionError, ValueError, TypeError) as e:
                        got[i] = f'HOST-FAIL {e!r}'  # an answer the host cannot read (only seen with mutants)
            missing = sorted(set().union(*(h.missing for h in hosts))) if hosts else []
            if not missing:
                break
            more, err = ask(exe, missing)
            if err:
                return None, err
            answers.update(more)
        diffs += [(lane, cs, want, v) for cs, want, v in zip(cases, expect, got) if v != want]
    return (diffs, len(answers)), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, calls = res
        print(f'rs/{backend}: {len(cases)} cases + {len(GUARDS)} guard lines ({calls} distinct calls), '
              f'{len(diffs)} unexplained differences')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', str(d[2])[:600], '\n   got', str(d[3])[:600], '\n   case', json.dumps(d[1], ensure_ascii=False)[:1200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('num_takes_nan', 'Check::IsNumber => { return v.kind == Kind::Num; }',
     'Check::IsNumber => { return v.kind == Kind::Num || v.kind == Kind::NonFinite; }'),
    ('true_any_bool', 'return v.kind == Kind::Bool && v.is_true;', 'return v.kind == Kind::Bool;'),
    ('oneof_le', 'm < n;', 'm <= n;'),
    ('oneof_no_kind', 'return v.kind == Kind::Str && m < n;', 'return m < n;'),
    ('list_obj_as_str', 'v.kind == Kind::Arr && v.all_obj', 'v.kind == Kind::Arr && v.all_str'),
    ('activity_as_obj', 'v.kind == Kind::Arr && v.all_act', 'v.kind == Kind::Arr && v.all_obj'),
    ('or_null_str', 'return v.kind == Kind::Null || v.kind == Kind::Str;', 'return v.kind == Kind::Str;'),
    ('required_type', 'if spec.required && !check_ok(spec.check, vec_get::<FieldVal>(fields, base + f))',
     'if spec.required && vec_get::<FieldVal>(fields, base + f).kind == Kind::Absent'),
    ('spec_required', '3 => { return req(Check::OneOf(2)); } // mode', '3 => { return opt(Check::OneOf(2)); } // mode'),
    ('flag_no_check', 'return check_ok(spec.check, vec_get::<FieldVal>(fields, f));',
     'return vec_get::<FieldVal>(fields, f).kind != Kind::Absent;'),
    ('mask_no_required', '  if !pick_ok(t, fields, 0, len(fields)) {\n    return None;', '  if false {\n    return None;'),
    ('each_index', 'Kept { index: index,', 'Kept { index: base,'),
    ('each_skip_last', 'while width <= len(fields) - base', 'while width < len(fields) - base'),
    ('progress_index', 'progress_default: !flag(Table::Turn, turn, 5),', 'progress_default: !flag(Table::Turn, turn, 4),'),
    ('execution_index', 'flag(Table::Turn, turn, 25)', 'flag(Table::Turn, turn, 24)'),
    ('group_keep_failed_required', 'let keep: bool = top && pick_ok(t, fields, 0, len(fields));', 'let keep: bool = top;'),
    ('direct_index', 'flag(Table::Delegation, delegation, 52)', 'flag(Table::Delegation, delegation, 53)'),
    ('target_index', 'flag(Table::Requested, requested, 0)', 'flag(Table::Requested, requested, 1)'),
    ('run_keep_times', ' && vec_get::<bool>(times_ok, i) {', ' {'),
    ('drop_auto_compactions', '_ => { return opt(Check::ListOfObject); } // autoCompactions',
     '_ => { return opt(Check::IsTrue); } // autoCompactions'),
    ('start_choice_string', '47 => { return opt(Check::IsObject); } // startChoice',
     '47 => { return opt(Check::IsString); } // startChoice'),
    ('oneof_size', '5 => { return req(Check::OneOf(10)); } // engine', '5 => { return req(Check::OneOf(9)); } // engine'),
    ('kept_index_counts_kept', '    base = base + width;\n    index = index + 1;',
     '    if pick_ok(t, fields, base, width) {\n      index = index + 1;\n    }\n    base = base + width;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / push spots)
def run_structure():
    """the same fns in the same order, and per fn the same count of loops, output pushes and helper calls"""
    hand = (HERE / 'hand/xferrecs.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        ends = [x for x in (src.find('\nfn ', i + 1), src.find('\npub fn ', i + 1)) if x > 0]
        return src[i:min(ends) if ends else len(src)]
    helpers = ('check_ok(', 'flag(', 'pick_ok(', 'keep_flags(', 'group(', 'no_group(', 'field_spec(', 'field_count(', 'req(',
               'opt(')
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        hb, rb = re.sub(r'//[^\n]*', '', hb[hb.index('{'):]), re.sub(r'//[^\n]*', '', rb[rb.index('{', rb.index(')')):])
        rb = re.sub(r'\n\s*(requires|ensures|invariant|decreases)[^\n]*', '', rb)
        h = (len(re.findall(r'\b(?:while|for) [\w(]', hb)), hb.count('.push('), *(len(re.findall(r'\b' + re.escape(x), hb)) for x in helpers))
        r = (len(re.findall(r'\bwhile ', rb)), rb.count('vec_push'), *(len(re.findall(r'\b' + re.escape(x), rb)) for x in helpers))
        if h != r:
            print(f'  {f}: hand loops/pushes/helper calls {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke, loaded)
CELLS = {'pick_each': 'L 100,000 attachments', 'turn_plan': 'M 1,000 chats x 200 turns', 'run_keep': 'L 100,000 runs'}


ALTERNATE = 5


def run_perf():
    head = subprocess.run(['git', '-C', str(REPO), 'merge-base', 'HEAD', 'main'], capture_output=True, text=True).stdout.strip()[:8]
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf smoke on main {head}, load {os.getloadavg()[0]:.1f} (median ns over {args.rounds} rounds, '
              f'{ALTERNATE} alternating process pairs; ratio = Pruv / hand)')
        for cell, size in CELLS.items():
            runs = {'hand': [], 'pruv': []}
            for _ in range(ALTERNATE):
                for lane in runs:
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, lane], capture_output=True, text=True, timeout=1800)
                    if p.returncode:
                        raise RuntimeError(f'{cell} {lane}: {p.stderr[-500:]}')
                    runs[lane].append(json.loads(p.stdout))
            h, s = (sorted(runs[k], key=lambda j: j['median_ns'])[ALTERNATE // 2] for k in ('hand', 'pruv'))
            print(f"  {cell:<9} {size:<26} pruv {s['median_ns']:>10} hand {h['median_ns']:>10} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']} "
                  f"peak heap {s['peak_heap']}/{h['peak_heap']}{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
