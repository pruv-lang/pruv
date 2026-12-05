"""LMAP-FK runner: generated cases (boundaries + random) judged by Node on the Lair source at d4ba65e3
(src/backend/turn-diff.ts l9-202 and the constants of src/shared/turn-diff.ts l7, l9, l11, l17, l36, l39, l41 with a
stub for the imported types and createHash), hand Rust and Pruv compared on rs/rust and rs/llvm (applyKnownDiff /
diffSessionState / diffSessionRecords through the host of harness.rs over known_ok / diff_sent / record_diff /
apply_plan; diffSnapshot through snapshot_known_ok / snapshot_sent / fields_omitted / order_sent and the same turn /
record part; the constants); mutants of root.pruv; a structure check; perf smoke cells against hand (diff_sent on
100,000 turns vs 100,000 known (L); known_ok on 1,000 entries x 1,000 calls (L); snapshot_sent on 5,000 sessions x 200
calls (M)).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'd4ba65e3'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help='a folder holding the SOURCES files at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/turndiff.rs'

# The judged lines at LAIR_COMMIT per file: (line count, [(first line, last line, sha256 prefix of the lines joined by
# '\n' plus a final '\n', the first line's start)]). Each range is asserted by number, text and hash.
SOURCES = {
    'src/shared/turn-diff.ts': (123, [
        (7, 7, 'b143f195c6fd9467', 'export const TURN_DIFF_KNOWN_MAX'),
        (9, 9, '9f704e4f70ebbfd5', 'export const TURN_DIFF_TEXT_MAX'),
        (11, 11, '173f3271f24287dc', 'export const TURN_DIFF_SIG_LENGTH'),
        (17, 17, '2becf5d606eaca00', 'export const RECORD_DIFF_KNOWN_MAX'),
        (36, 36, '5a6d68c92921b750', 'export const SNAPSHOT_DIFF_FIELDS'),
        (39, 39, '1f7132e605f70ffd', 'export const SNAPSHOT_KNOWN_SESSIONS_MAX'),
        (41, 41, '4fc63c6518a96760', 'export const SNAPSHOT_KNOWN_TEXT_MAX'),
    ]),
    'src/backend/turn-diff.ts': (203, [
        (9, 202, 'cc9ad37e1a8498be', '/** 요청 하나의 지문.'),
    ]),
}

# The imports (backend l1-7) are not copied: this stub (not Lair lines) names the imported types and gives a fake
# createHash (judge.mjs header). harness.rs's host turnSignature is the same function of the item.
STUB = r'''type Session = any; type SessionState = any; type SessionSummary = any; type Snapshot = any; type SigFn = any;
type RecordDiffKnown = any; type SnapshotKnown = any; type TurnDiffKnown = any; type SnapshotDiffField = any;
const createHash = (_alg: string) => {
  let text = '';
  const h = {
    update(t: string) { text = t; return h; },
    digest(_enc: string): string {
      const v = JSON.parse(text);
      if (Array.isArray(v)) return 'O' + v.join('/');
      return v && typeof v === 'object' && typeof v.sig === 'string' ? v.sig : 'X';
    },
  };
  return h;
};
'''


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, (n, ranges) in SOURCES.items():
        lines = source_text(f).split('\n')
        assert len(lines) == n, (f, len(lines))
        for a, b, h, first in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert lines[a - 1].startswith(first), (f, a, lines[a - 1][:60])
            assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b, hashlib.sha256((w + '\n').encode()).hexdigest()[:16])
            parts.append(w)
            count += b - a + 1
    print(f'source: {count} lines in {sum(len(r) for _, r in SOURCES.values())} ranges of {len(SOURCES)} files match '
          f'{LAIR_COMMIT} (number, first line, hash)')
    (dst / 'lair.ts').write_text(STUB + '\n' + '\n\n'.join(parts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
class Undef:
    pass


U = Undef()


def fx(s):
    """a text: `-` '', else the hex of its UTF-8 bytes"""
    return s.encode('utf-8').hex() or '-'


def units(s):
    return sum(2 if ord(ch) > 0xFFFF else 1 for ch in s)


def tbl(v):
    """a known table (turns, one records column): U absent, N null, X not a plain object, O n (kind key value)*"""
    if v is U:
        return ['U']
    if v is None:
        return ['N']
    if isinstance(v, dict):
        out = ['O', str(len(v))]
        for k, x in v.items():
            out += ['0', fx(k), fx(x)] if isinstance(x, str) else ['1', fx(k), '-']
        return out
    return ['X']


def arr(v):
    """a records array: U not an array, A n (is_text id sig)*"""
    if not isinstance(v, list):
        return ['U']
    out = ['A', str(len(v))]
    for it in v:
        if isinstance(it, dict) and isinstance(it.get('id'), str):
            out += ['1', fx(it['id']), fx(it['sig'])]
        else:
            out += ['0', '-', '-']
    return out


def recs(v):
    if v is U:
        return ['U']
    if isinstance(v, dict):
        return ['O'] + tbl(v.get('delegations', U)) + tbl(v.get('compactions', U))
    return ['X']


def session_tokens(s):
    out = [str(len(s['turns']))]
    for t in s['turns']:
        out += [fx(t['id']), fx(t['sig'])]
    return out + arr(s.get('delegations', U)) + arr(s.get('compactions', U))


def put(d, k, v):
    if v is not U:
        d[k] = v


def D(session, known, records):
    j = {'state': {} if session is None else {'session': session}}
    put(j, 'known', known)
    put(j, 'records', records)
    toks = ['0'] if session is None else ['1'] + session_tokens(session)
    toks += tbl(known) + recs(records)
    return ' '.join(['D', json.dumps(j).encode().hex()] + toks)


def sig_kind(v):
    """a known sig: 0 absent, 1 text, 2 other"""
    return ['0', '-'] if v is U else ['1', fx(v)] if isinstance(v, str) else ['2', '-']


def S(sessions, fields, session, known):
    snap = {'sessions': sessions}
    for name, f in zip(['engines', 'engine', 'worktrees'], fields):
        put(snap, name, U if f is U else {'sig': f})
    put(snap, 'session', session)
    j = {'snap': snap}
    put(j, 'known', known)
    if isinstance(sessions, list):
        toks = ['A', str(len(sessions))] + [x for s in sessions for x in (fx(s['id']), fx(s['sig']))]
    else:
        toks = ['X']
    toks += [x for f in fields for x in (['0', '-'] if f is U else ['1', fx(f)])]
    toks += ['0'] if session is U else ['1'] + session_tokens(session)
    if isinstance(known, dict):
        toks.append('O')
        ss = known.get('sessions', U)
        if ss is U:
            toks.append('0')
        elif isinstance(ss, list):
            toks += ['1', str(len(ss))] + [x for e in ss for x in (['0', fx(e)] if isinstance(e, str) else ['1', '-'])]
        else:
            toks.append('2')
        toks += sig_kind(known.get('sessionOrder', U))
        fs = known.get('fields', U)
        if fs is U:
            toks.append('0')
        elif isinstance(fs, dict):
            toks.append('1')
            for name in ['engines', 'engine', 'worktrees']:
                toks += sig_kind(fs.get(name, U))
        else:
            toks.append('2')
        toks += tbl(known.get('turns', U)) + recs(known.get('records', U))
    else:
        toks.append('X')
    return ' '.join(['S', json.dumps(j).encode().hex()] + toks)


IDS = ['t1', 't2', 't3', '__proto__', 'constructor', 'toString', '', '장면', 'a😀', 'hasOwnProperty', 't1 ']
SIGS = ['a', 'b', 'c', '']
OTHER = [None, 0, 1, True, [], {}, ['a'], {'sig': 'a'}]


def long_text(r, n, over):
    """a text of n (+1 when over) UTF-16 units in one of five scripts (`ÿ` is C3 BF: the last continuation byte)"""
    pick = r.randrange(5)
    if pick == 0:
        s = 'k' * n
    elif pick == 1:
        s = '장' * n
    elif pick == 2:
        s = '😀' * (n // 2) + 'x' * (n % 2)
    elif pick == 3:
        s = 'x' * (n - 2) + '😀'
    else:
        s = 'ÿ' * n
    return s + ('y' if over else '')


def gen_cases():
    r = random.Random(args.seed)
    cases = ['K']

    def turns(n):
        return [{'id': r.choice(IDS), 'sig': r.choice(SIGS)} for _ in range(n)]

    def table(n):
        t = {}
        for _ in range(n):
            t[r.choice(IDS + ['x', 'y'])] = r.choice(SIGS) if r.random() < 0.95 else r.choice(OTHER)
        return t

    def items(n):
        out = []
        for _ in range(n):
            p = r.random()
            if p < 0.04:
                out.append(None)
            elif p < 0.08:
                out.append({'id': r.choice([5, None, ['t1']]), 'sig': 'a'})
            elif p < 0.1:
                out.append({'sig': 'a'})
            else:
                out.append({'id': r.choice(IDS), 'sig': r.choice(SIGS)})
        return out

    def session(n=None):
        s = {'turns': turns(r.randint(0, 6) if n is None else n)}
        for k in ('delegations', 'compactions'):
            p = r.random()
            if p < 0.7:
                s[k] = items(r.randint(0, 5))
            elif p < 0.8:
                s[k] = r.choice([None, 'x', {}])
        return s

    def known_value():
        p = r.random()
        return U if p < 0.08 else None if p < 0.14 else r.choice(OTHER[1:]) if p < 0.2 else table(r.randint(0, 6))

    def records_value():
        p = r.random()
        if p < 0.25:
            return U
        if p < 0.32:
            return r.choice([None, [], 'x', 3])
        out = {}
        for k in ('delegations', 'compactions'):
            q = r.random()
            if q < 0.75:
                out[k] = table(r.randint(0, 6))
            elif q < 0.85:
                out[k] = r.choice([None, [], 'x'])
        return out

    # applyKnownDiff: the sizes at the bound, the text bound in four scripts, then random
    base = {'turns': [{'id': 't1', 'sig': 'a'}, {'id': 't2', 'sig': 'b'}, {'id': '__proto__', 'sig': 'a'}],
            'delegations': [{'id': 't1', 'sig': 'a'}, {'id': '__proto__', 'sig': 'b'}], 'compactions': []}
    for known in [U, None, {}, [], 'x', 0, False, {'t1': 'a', '__proto__': 'a'}, {'t1': 'a', 't2': 'z'},
                  {'t1': 'a', 't2': 5}, {'t1': None}]:
        for records in [U, None, {}, {'delegations': {'t1': 'a', '__proto__': 'b'}}, {'compactions': {}},
                        {'delegations': []}, {'delegations': {'t1': 'a'}, 'compactions': {'x': 'y'}}]:
            cases.append(D(base, known, records))
            cases.append(D(None, known, records))
    for n, mx in ((999, 1000), (1000, 1000), (1001, 1000)):
        big = {f'k{i}': 'a' for i in range(n - 1)}
        big['t1'] = 'a'
        cases.append(D(base, big, U))
    for n in (4999, 5000, 5001):
        big = {f'k{i}': 'a' for i in range(n - 1)}
        big['t1'] = 'a'
        cases.append(D(base, {'t1': 'a'}, {'delegations': big, 'compactions': big}))
    for over in (False, True):
        for _ in range(8):
            for where in range(4):
                t = long_text(r, 128, over)
                known = {'t1': 'a', 't2': 'b'}
                recs_ = {'delegations': {'t1': 'a'}}
                if where == 0:
                    known[t] = 'a'
                elif where == 1:
                    known['t3'] = t
                elif where == 2:
                    recs_['delegations'][t] = 'a'
                else:
                    recs_['delegations']['t2'] = t
                cases.append(D(base, known, recs_))
    for _ in range(args.random):
        cases.append(D(session() if r.random() < 0.9 else None, known_value(), records_value()))

    # diffSnapshot
    def sitems(n):
        return [{'id': f's{r.randrange(6)}', 'sig': r.choice(SIGS + ['d', 'e'])} for _ in range(n)]

    def order_sig(ss):
        return ('O' + '/'.join(s['id'] for s in ss))[:22]

    def fields():
        return [U if r.random() < 0.3 else r.choice(SIGS) for _ in range(3)]

    def snap_known(ss):
        if r.random() < 0.08:
            return r.choice([U, None, [], 'x'])
        k = {}
        p = r.random()
        if p < 0.6:
            k['sessions'] = [r.choice(SIGS + ['d', 'e']) for _ in range(r.randint(0, 5))]
            if r.random() < 0.05:
                k['sessions'].append(r.choice([None, 1, long_text(r, 64, r.random() < 0.5)]))
        elif p < 0.65:
            k['sessions'] = r.choice([None, 'a', {}])
        p = r.random()
        if p < 0.5:
            k['sessionOrder'] = order_sig(ss)
        elif p < 0.7:
            k['sessionOrder'] = r.choice(['O', 'x', order_sig(ss) + 'z', long_text(r, 64, r.random() < 0.5)])
        elif p < 0.75:
            k['sessionOrder'] = r.choice([None, 3, []])
        p = r.random()
        if p < 0.6:
            f = {}
            for name in ['engines', 'engine', 'worktrees', 'other']:
                q = r.random()
                if q < 0.6:
                    f[name] = r.choice(SIGS)
                elif q < 0.65:
                    f[name] = r.choice([None, 1, long_text(r, 64, r.random() < 0.5)])
            k['fields'] = f
        elif p < 0.65:
            k['fields'] = r.choice([None, [], 'x'])
        if r.random() < 0.6:
            k['turns'] = known_value()
            if k['turns'] is U:
                del k['turns']
        if r.random() < 0.5:
            v = records_value()
            if v is not U:
                k['records'] = v
        return k

    for known in [U, None, {}, {'sessions': []}, {'sessions': ['a', 'b']}, {'sessions': 'a'}, {'sessionOrder': 'Os0/s1'},
                  {'sessionOrder': 5}, {'fields': {'engines': 'a', 'engine': 'b', 'worktrees': 'c'}},
                  {'fields': {'engine': None}}, {'fields': []}, {'turns': None}, {'turns': {'t1': 'a', '__proto__': 'a'}},
                  {'turns': {}, 'records': None}, {'turns': {}, 'records': {'delegations': {'t1': 'a'}}},
                  {'records': {}}]:
        for sessions in ([{'id': 's0', 'sig': 'a'}, {'id': 's1', 'sig': 'b'}], [], None, 'x'):
            cases.append(S(sessions, ['a', U, 'c'], base, known))
            cases.append(S(sessions, [U, U, U], U, known))
    for n in (4999, 5000, 5001):
        cases.append(S([{'id': 's0', 'sig': 'a'}], ['a', 'b', 'c'], U, {'sessions': ['a'] * n}))
    for over in (False, True):
        for _ in range(8):
            t = long_text(r, 64, over)
            for k in ({'sessions': ['a', t]}, {'sessionOrder': t}, {'fields': {'engine': t}}):
                cases.append(S([{'id': 's0', 'sig': 'a'}], ['a', 'b', 'c'], U, k))
    for _ in range(args.random):
        ss = sitems(r.randint(0, 6))
        cases.append(S(ss if r.random() < 0.97 else r.choice([None, 'x', {}]), fields(),
                       session() if r.random() < 0.6 else U, snap_known(ss)))
    return cases


OUT_LLVM = '''impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }
fn sol_iv(v: &[i64]) -> sol::pruv_owned::PruvOwned<i64> { sol::pruv_owned::PruvOwned::from_slice(v) }
fn sol_bv(v: &[bool]) -> sol::pruv_owned::PruvOwned<bool> { sol::pruv_owned::PruvOwned::from_slice(v) }'''
OUT_RUST = '''fn sol_iv(v: &[i64]) -> Vec<i64> { v.to_vec() }
fn sol_bv(v: &[bool]) -> Vec<bool> { v.to_vec() }'''


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'turndiff', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    lines = p.stdout.split('\n')[:-1]
    assert len(lines) == len(cases), (len(lines), len(cases))
    ts = [x.split('|')[0] for x in lines]
    expect = [x.split('|')[1] for x in lines]
    assert not any('BAD' in x for x in lines), 'judge saw an unexpected TS shape'
    kd = [cs for cs, t, e in zip(cases, ts, expect) if t != e]
    print(f'judge: {len(cases)} cases, {len(kd)} where the spec column differs from the TS (KD-1)')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:120], want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        k = cs.split(' ')[0]
        per[k] = per.get(k, 0) + 1
    print('judge results:', len(set(expect)), 'distinct texts')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for d in diffs[:8]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# (name, old text in root.pruv, new text): each must be rejected by the verifier or change some judged case.
MUTANTS = [
    ('known_max', '  return 1000;', '  return 1001;'),
    ('text_max', '  return 128;', '  return 129;'),
    ('record_max', '  ensures result == 5000\n{\n  return 5000;\n}\n\n// SNAPSHOT_DIFF_FIELDS',
     '  ensures result == 5000\n{\n  return 4999;\n}\n\n// SNAPSHOT_DIFF_FIELDS'),
    ('sessions_max', 'if len(session_kinds) > snapshot_known_sessions_max()', 'if len(session_kinds) >= snapshot_known_sessions_max()'),
    ('sig_text_max', '  return 64;', '  return 65;'),
    ('units_cont', 'if x < 128 || x >= 192 {', 'if x < 128 || x >= 191 {'),
    ('units_astral', '    if x >= 240 {\n      n = n + 1;', '    if x >= 241 {\n      n = n + 1;'),
    ('units_ge', '  return n > max;', '  return n >= max;'),
    ('known_count_ge', '  if len(kinds) > max_count {', '  if len(kinds) >= max_count {'),
    ('known_kind', 'if vec_get::<i64>(kinds, i) != 0 ||', 'if vec_get::<i64>(kinds, i) > 1 ||'),
    ('known_value_unchecked', ' || units_over(vec_get::<String>(values, i), max_text) {', ' {'),
    ('diff_sig_ignored', '      Some(v) => {\n        if !string_eq(v, vec_get::<String>(sigs, i)) {\n          out = vec_push::<i64>(move out, i);\n        }\n      },\n      None => { out = vec_push::<i64>(move out, i); }\n    }\n    i = i + 1;\n  }\n  return move out;\n}\n\n// diffRecordArray',
     '      Some(v) => {\n      },\n      None => { out = vec_push::<i64>(move out, i); }\n    }\n    i = i + 1;\n  }\n  return move out;\n}\n\n// diffRecordArray'),
    ('diff_key_value_swap', 'table = map_insert::<String, String>(move table, own(vec_get::<String>(known_keys, k)), own(vec_get::<String>(known_values, k)));\n    k = k + 1;\n  }\n  let mut out: Vec<i64> = vec_new::<i64>();\n  let mut i',
     'table = map_insert::<String, String>(move table, own(vec_get::<String>(known_values, k)), own(vec_get::<String>(known_keys, k)));\n    k = k + 1;\n  }\n  let mut out: Vec<i64> = vec_new::<i64>();\n  let mut i'),
    ('record_status', '      whole = vec_push::<i64>(move whole, 0);', '      whole = vec_push::<i64>(move whole, 1);'),
    ('record_none_kept', '      None => { out = vec_push::<i64>(move out, i); }\n    }\n    i = i + 1;\n  }\n  return move out;\n}\n\n// applyKnownDiff',
     '      None => { }\n    }\n    i = i + 1;\n  }\n  return move out;\n}\n\n// applyKnownDiff'),
    ('plan_records', '  if !records_given {\n    return 1;', '  if records_given {\n    return 1;'),
    ('plan_session', 'if !known_given || !has_session {', 'if !known_given {'),
    ('snapshot_order_kind', '  if order_kind == 2 {\n    return false;', '  if order_kind == 3 {\n    return false;'),
    ('snapshot_field_absent', 'if vec_get::<i64>(field_kinds, j) != 0 && ', 'if '),
    ('snapshot_session_text', 'sig_text_ok(vec_get::<i64>(session_kinds, i) == 0,', 'sig_text_ok(true,'),
    ('snapshot_sent_inverted', 'if !set_contains::<String>(set, vec_get::<String>(sigs, i)) {', 'if set_contains::<String>(set, vec_get::<String>(sigs, i)) {'),
    ('omit_known_present', 'vec_get::<bool>(present, i) && vec_get::<bool>(known_present, i) && ', 'vec_get::<bool>(present, i) && '),
    ('order_given', 'return !known_given || !string_eq(known, sig);', 'return !string_eq(known, sig);'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
