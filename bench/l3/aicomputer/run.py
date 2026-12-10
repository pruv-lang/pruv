"""LMAP-EY runner (LMAP-AAG): generated cases (boundaries + random + fixed) judged by Node on Lair
src/desktop/targets/ai-computer-route.ts at the pinned commit, hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv on both back ends; structure check against the hand; smoke perf cells against hand (clip L,
resolve M over 200 computers, failure L).
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
The Lair checkout is $LAIR_REPO (default ~/Projects/lair)."""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
LAIR_FILES = ['src/desktop/targets/ai-computer-route.ts', 'src/shared/core-types.ts']
ROUTE, CORE = LAIR_FILES
# The judged lines of LAIR_COMMIT in judge order: (file, first line, last line, sha256 of the lines joined by '\n').
# judge.mjs cuts its pieces by these numbers after the hash check, so a different file cannot pass.
RANGES = [
    (CORE, 29, 29, '3f8a3b0b834ccd87da8a5600112e318bb2990686209b00845ded716bb0cde068'),     # AI_SENDER_FIELD
    (ROUTE, 28, 28, '578db52b094480c142368fb93f1069e02c806b45b84fabbc9ea7eefaaec22477'),   # NAMES_MAX
    (ROUTE, 29, 29, 'ea7c73ca718350c1b0a9486a69d334b0a07dfd666258e5879a106505f556d92f'),   # clip
    (ROUTE, 35, 37, '98c326a885f32f1e23d2a73c290795ae234be301be582228081023619bdac90b'),   # computerListForAi
    (ROUTE, 46, 53, '338aeb7b2ca340220e74d911787ff07954a760a9a354b5590db5e69a0d43b75d'),   # computerPageForAi
    (ROUTE, 63, 63, '0a40ab8b7b6d982d29a1fdda59e501f6a82a2609b32e4814fc9990f01ecdfe6d'),   # UNKNOWN_CODES
    (ROUTE, 65, 65, '2e2f24c84e353fc61e62361c6059d16ba90fbc9a5d40ac2e66fcff7c788e96cb'),   # NOT_SENT_CODES
    (ROUTE, 67, 114, 'c4636c5b15a6fea91974a57a768bafb4071351aa236aa2d3f0f09fb4ac8e4131'),  # createAiComputerRoute
]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--sizes', default='1000,100000', help='calls in the M (resolve) and L (clip, failure) perf cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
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


def check_ranges(lair):
    """every piece the judge runs is the pinned line range of a Lair file, by number + sha256."""
    total = 0
    for path, first, last, want in RANGES:
        block = '\n'.join((lair / path).read_text().split('\n')[first - 1:last])
        got = hashlib.sha256(block.encode()).hexdigest()
        assert got == want, (path, first, last, got)
        total += last - first + 1
    return len(RANGES), total


# ---------------------------------------------------------------- case generator
# Kinds: C clip, R resolve, P computerPageForAi, K call. "__undefined" stands for undefined.
CLIP_ALPHA = ['a', 'Z', ' ', ',', '(', 'é', '가', '😀', '…', '𝔸']
IDS = ['local', 'LOCAL', 'Local', 'h1', 'H1', 'host-1', 'host-2', 'abc', 'ABC', 'É1', 'é1', 'İ', 'i̇', 'ß', 'SS', '', ' h1',
       'K', 'K', 'ﬀ', 'Ω']
NAMES = ['Office', 'office', 'OFFICE', 'Desk', 'desk ', 'local', '맥', 'Éa', 'éa', 'h1', 'Shared', 'K', 'ǅ', '']
QUERY_PAD = ['', ' ', '\t', '\n', '\r\n', '\x0b', '\x0c', '\xa0', ' ', '﻿', '　', '​']
ODD = [None, '__undefined', 0, 1, True, False, [], {}, 1.5]
PHASES = ['connected', 'version-mismatch', 'revoked', 'connecting', 'Connected', '', 'idle']
CODES = ['disconnected', 'not-received', 'version-mismatch', 'unknown', 'timeout', 'rejected', 'other', 'Rejected', '',
         'denied']
KEYS = ['aiSender', 'AiSender', 'text', 'sessionId', 'aisender', 'aiSender ', 'x', '가']


def clip_text(r):
    k = r.random()
    if k < 0.5:  # near the cap: n units of one char plus a tail
        base = r.choice(['a', '가', '😀', 'é'])
        units = 2 if base == '😀' else 1
        n = r.randint(495, 503) // units
        return r.choice(['', 'b', 'bb']) + base * n + ''.join(r.choice(CLIP_ALPHA) for _ in range(r.randint(0, 4)))
    if k < 0.65:  # exactly across 499 / 500 / 501 with a pair at the edge
        return 'a' * r.randint(496, 501) + '😀' * r.randint(0, 3)
    return ''.join(r.choice(CLIP_ALPHA) for _ in range(r.randint(0, 700)))


def gen_list(r):
    rows = [['local', r.choice(['이 맥', 'local', 'Office'])]] if r.random() < 0.9 else []
    for _ in range(r.randint(0, 6)):
        rows.append([r.choice(IDS) if r.random() < 0.8 else f'host-{r.randint(1, 9)}', r.choice(NAMES)])
    return rows


def gen_query(r, rows):
    k = r.random()
    if k < 0.08:
        return r.choice(ODD)
    if k < 0.75 and rows:
        id_, name = r.choice(rows)
        core = id_ if r.random() < 0.5 else name
        core = ''.join(ch.upper() if r.random() < 0.3 else ch for ch in core)
    else:
        core = r.choice(IDS + NAMES + ['nobody', 'local', 'LoCaL'])
    return r.choice(QUERY_PAD) + core + r.choice(QUERY_PAD)


def gen_first(r):
    if r.random() < 0.15:
        return r.choice([None, 'text', 3, True, ['aiSender']])
    ks = r.sample(KEYS, r.randint(0, 4))
    if r.random() < 0.5 and 'aiSender' not in ks:
        ks.insert(r.randint(0, len(ks)), 'aiSender')
    return {k: r.choice([1, 'v', None, False]) for k in ks}


def gen_call(r):
    conn = None if r.random() < 0.1 else {'phase': r.choice(PHASES[:3] * 3 + PHASES), 'participant': r.random() < 0.5}
    t = r.random()
    thr = None if t < 0.25 else '__nullerr' if t < 0.3 else {} if t < 0.35 else {'code': r.choice(ODD)} if t < 0.45 \
        else {'code': r.choice(CODES)}
    return {'k': 'K', 'conn': conn, 'thr': thr, 'mutate': r.random() < 0.5, 'first': gen_first(r)}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # Fixed boundaries.
    for s in ['', 'a' * 500, 'a' * 501, 'a' * 499 + '😀', 'a' * 498 + '😀', 'a' * 498 + '😀b', 'a' * 497 + '😀😀',
              '가' * 500, '가' * 501, '😀' * 250, '😀' * 251, 'a' + '😀' * 250, 'é' * 501]:
        cases.append({'k': 'C', 's': s})
    base = [['local', '이 맥'], ['h1', 'Office'], ['h2', 'Desk'], ['h3', 'office']]
    for q in ['__undefined', None, 3, {}, '', '  ', 'local', ' LOCAL\t', 'h1', 'H1 ', 'desk', 'office', 'nobody', '\xa0h1',
              'É1', 'locaL ']:
        cases.append({'k': 'R', 'q': q, 'list': base})
    cases.append({'k': 'R', 'q': 'x', 'list': [['local', 'x']]})
    cases.append({'k': 'R', 'q': 'local', 'list': [['h1', 'local']]})
    for off in ['__undefined', None, 0, 1, 2, 3, 4, 5, -1, 1.5, 2 ** 53, 2 ** 53 - 1, '1', True, -0.0]:
        cases.append({'k': 'P', 'ids': ['local', 'h1', 'h2', 'local'], 'sup': [True, True, False, False], 'off': off})
    cases.append({'k': 'P', 'ids': [], 'sup': [], 'off': 1})
    for phase in [None] + PHASES:
        for thr in [None, '__nullerr', {}, {'code': 7}] + [{'code': x} for x in CODES]:
            for mutate in (False, True):
                cases.append({'k': 'K', 'conn': None if phase is None else {'phase': phase, 'participant': True}, 'thr': thr,
                              'mutate': mutate, 'first': {'aiSender': 1, 'text': 't'}})
    # Random.
    for _ in range(args.random):
        k = r.random()
        if k < 0.25:
            cases.append({'k': 'C', 's': clip_text(r)})
        elif k < 0.6:
            rows = gen_list(r)
            cases.append({'k': 'R', 'q': gen_query(r, rows), 'list': rows})
        elif k < 0.75:
            ids = [r.choice(['local', 'h1', 'h2', 'LOCAL', 'x']) for _ in range(r.randint(0, 8))]
            off = r.choice(ODD + [r.randint(-3, 10)] * 6)
            cases.append({'k': 'P', 'ids': ids, 'sup': [r.random() < 0.6 for _ in ids], 'off': off})
        else:
            cases.append(gen_call(r))
    return cases


# ---------------------------------------------------------------- fixed cases: inputs the random generator does not
# make. Counted apart from the boundary + random cases above.
def fixed_cases():
    out = []
    base = [['local', '이 맥'], ['h1', 'Office'], ['ab', 'Desk']]

    def k(phase='connected', code=None, first=None, participant=True, mutate=False):
        return {'k': 'K', 'conn': {'phase': phase, 'participant': participant},
                'thr': None if code is None else {'code': code}, 'mutate': mutate,
                'first': {'aiSender': 1, 'text': 't'} if first is None else first}
    # every C0 byte at the start / middle / end of the query, an id, a name, the phase, the code and a key
    for b in range(32):
        ch = chr(b)
        for t in (ch + 'ab', 'a' + ch + 'b', 'ab' + ch):
            out.append({'k': 'R', 'q': t, 'list': base})
            out.append({'k': 'R', 'q': t, 'list': [['local', 'x'], [t, 'n']]})
            out.append({'k': 'R', 'q': 'ab', 'list': [['h1', t]]})
            out.append(k(phase=t))
            out.append(k(code=t, mutate=bool(b % 2)))
            out.append(k(first={t: 1, 'aiSender': 2}, participant=bool(b % 2)))
    # empty row list, one row, a row whose id and name both match, two rows that match
    for q in ['ab', 'AB', ' ab ', 'x', 'local', '']:
        for rows in ([], [['ab', 'n']], [['ab', 'AB']], [['ab', 'n'], ['x', 'Ab']], [['local', 'ab']]):
            out.append({'k': 'R', 'q': q, 'list': rows})
    # ids at the 499 / 500 / 501 unit cut
    for n in (499, 500, 501):
        for s in ('h' * n, 'h' * (n - 2) + '😀', '가' * n):
            out.append({'k': 'C', 's': s})
            out.append({'k': 'R', 'q': s, 'list': [[s, 'n']]})
    # offsets at the edges (i64::MIN is not a JS safe integer, so the lowest value a host can pass is -(2^53 - 1))
    ids = ['local', 'h1', 'h2']
    for off in [-(2 ** 53 - 1), -1, 0, len(ids) - 1, len(ids), len(ids) + 1, 2 ** 53 - 1]:
        out.append({'k': 'P', 'ids': ids, 'sup': [True, True, False], 'off': off})
        out.append({'k': 'P', 'ids': [], 'sup': [], 'off': off})
    # no keys, only the sender key
    for participant in (False, True):
        for first in ({}, {'aiSender': 1}):
            out.append(k(first=first, participant=participant))
    return out


OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn utf8(&self) -> &[u8] { self.as_slice() } }'


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'aicomputer', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'aicomputer.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if built['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    diffs = []
    for i, (e, line) in enumerate(zip(expect, p.stdout.splitlines())):
        h, s = line.split('|')
        for lane, got in (('hand', h), ('pruv', s)):
            if lane in lanes and got != e:
                diffs.append((lane, i, e, got))
    return diffs, None


def judged_cases():
    base, fixed = gen_cases(), fixed_cases()
    cases = base + fixed
    print(f'cases: {len(base)} boundary + random, {len(fixed)} fixed')
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_ranges(lair)
    print(f'source: {lines} lines in {pieces} ranges match {LAIR_COMMIT} by number + sha256')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json'),
                        json.dumps([r[:3] for r in RANGES])], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[3] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kd, base_kd = {}, {}
    for i, row in enumerate(rows):
        if row[2] != '-' and i < len(base):
            base_kd[row[2]] = base_kd.get(row[2], 0) + 1
        assert row[2] != 'UNKNOWN', ('spec and lair differ without a KD', row[:3])
        if row[2] != '-':
            kd[row[2]] = kd.get(row[2], 0) + 1
    kinds = {}
    for cs, e in zip(cases, expect):
        kinds.setdefault(cs['k'], [0, set()])
        kinds[cs['k']][0] += 1
        kinds[cs['k']][1].add(e.split(';')[0] if cs['k'] != 'C' else 'clipped' if len(e) < 2 * len(cs['s'].encode()) + 1 else 'whole')
    print('judge: ' + ', '.join(f'{k} {n} (answers {sorted(a)})' for k, (n, a) in kinds.items()))
    print(f'judge: known differences (spec != lair): {kd or "none"}; in the boundary + random cases: {base_kd}')
    return cases, expect, kd


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect, kd):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            failed = True; show_err(err)
            continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences vs lair: {kd or "none"}')
        for d in diffs[:12]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
MUTANTS = [
    ('clip-at-500', [
        ('units + size > names_max() - 1',
         'units + size > names_max()', 1),
    ]),
    ('clip-keeps-pair-half', [
        ('if size != 0 && cut == n && units + size > names_max() - 1 {',
         'if size != 0 && cut == n && units + 1 > names_max() - 1 {', 1),
    ]),
    ('resolve-no-trim-end', [
        ('while b > a && is_ws(u8(q[b - 1]))',
         'while false && b > a && is_ws(u8(q[b - 1]))', 1),
    ]),
    ('resolve-case-sensitive', [
        ('  if c >= 65 && c <= 90 {\n    return c + 32;',
         '  if false {\n    return c + 32;', 1),
        ('ensures (c >= 65 && c <= 90) ==> result == c + 32\n  ensures !(c >= 65 && c <= 90) ==> result == c',
         'ensures result == c', 1),
    ]),
    ('resolve-keeps-local-row', [
        ('if !is_here(id) && (',
         'if (', 1),
    ]),
    ('resolve-first-of-many', [
        ('Some(_) => { return Pick::Ambiguous; }',
         'Some(_) => {}', 1),
    ]),
    ('resolve-last-of-many', [
        ('Some(_) => { return Pick::Ambiguous; }',
         'Some(_) => { found = Some(i); }', 1),
    ]),
    ('page-no-cap', [
        ('  if from < total {\n    return from;\n  }\n  return total;',
         '  return from;', 1),
        ('usize(some_val(offset)) >= total) ==> result == total',
         'usize(some_val(offset)) >= total) ==> result == usize(some_val(offset))', 1),
    ]),
    ('page-clamp-turned', [
        ('  if from < total {',
         '  if from > total {', 1),
    ]),
    ('unconfirmed-without-mutate', [
        ('if mutate && unknown_code(t)',
         'if unknown_code(t)', 1),
        ('&& !mutate) ==> result == Failure::Rethrow',
         '&& !mutate) ==> result == Failure::Unconfirmed', 1),
    ]),
    ('revoked-as-disconnected', [
        ('Some(Phase::Revoked) => { return Failure::RemoteDenied; }',
         'Some(Phase::Revoked) => { return Failure::ComputerDisconnected; }', 1),
        ('Phase::Revoked) ==> result == Failure::RemoteDenied',
         'Phase::Revoked) ==> result == Failure::ComputerDisconnected', 1),
    ]),
    ('not-received-sent', [
        ('return t == Thrown::Disconnected || t == Thrown::NotReceived;',
         'return t == Thrown::Disconnected;', 1),
        ('ensures result == (t == Thrown::Disconnected || t == Thrown::NotReceived)',
         'ensures result == (t == Thrown::Disconnected)', 1),
        ('(is_some(thrown) && (some_val(thrown) == Thrown::Disconnected || some_val(thrown) == Thrown::NotReceived))',
         '(is_some(thrown) && (some_val(thrown) == Thrown::Disconnected))', 1),
        ('(is_some(thrown) && (some_val(thrown) == Thrown::OtherText || some_val(thrown) == Thrown::NotText))',
         '(is_some(thrown) && (some_val(thrown) == Thrown::OtherText || some_val(thrown) == Thrown::NotText || some_val(thrown) == Thrown::NotReceived))', 1),
    ]),
    ('sender-keeps-all', [
        ('if !participant || !string_eq(vec_get::<String>(keys, i), "aiSender") {',
         'if true {', 1),
    ]),
    ('sender-drops-first', [
        ('if !participant || !string_eq(vec_get::<String>(keys, i), "aiSender") {',
         'if i > 0 && (!participant || !string_eq(vec_get::<String>(keys, i), "aiSender")) {', 1),
    ]),
]


def run_mutants(expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for (_, backend), (name, edits) in [(b, m) for b in c.PAIRS for m in MUTANTS]:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build(backend, mdir / 'root.pruv', f'mut_{backend}_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'backend': backend, 'mutant': name, 'status': status})
        print(f'rs/{backend} mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds of n calls; ratio = Pruv / hand)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<8} calls={n:<7} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak bytes {j['peak_bytes']}/{h['peak_bytes']} {ok}")


def check_structure():
    """the same types (with their variants) and fns in the same order, and per fn the same count of loops, of fresh
    owned values and of pushes."""
    strip = lambda p: re.sub(r'//.*', '', p.read_text())
    hand, root = strip(HERE / 'hand/aicomputer.rs'), strip(HERE / 'root.pruv')

    def types(src):
        # Pruv names enum payload fields and has no `pub` on struct fields
        return [(k, n, re.findall(r'\w+', re.sub(r'\(\w+: ', '(', body.replace('pub ', '')))) for k, n, body in
                re.findall(r'^(?:pub )?(struct|enum) (\w+)\s*\{(.*?)\}', src, re.M | re.S)]
    ht, rt = types(hand), types(root)
    names = lambda src: re.findall(r'^(?:pub )?fn (\w+)', src, re.M)
    hf, rf = names(hand), names(root)
    diffs = (ht != rt) + (hf != rf)
    print(f'structure: {len(ht)}/{len(rt)} types, {len(hf)}/{len(rf)} fns (hand/root), type / fn diff {diffs}')

    def body(src, name):
        return re.search(r'^(?:pub )?fn ' + name + r'\b.*?^}', src, re.M | re.S).group(0)
    for f in [f for f in hf if f in rf]:
        hb, rb = body(hand, f), body(root, f)
        rb = rb[rb.index('\n{') + 1:]   # contracts are not code
        h = (len(re.findall(r'\b(?:while|for) ', hb)), len(re.findall(r'String::from\(|::with_capacity\(|Vec::new\(', hb)),
             len(re.findall(r'\.push(?:_str)?\(', hb)))
        r = (len(re.findall(r'\b(?:while|for) ', rb)), len(re.findall(r'\bstring_from\(|_with_capacity\(|\bvec_new::', rb)),
             len(re.findall(r'\bstring_push_(?:str|char)\(|\bvec_push::', rb)))
        if h != r:
            print(f'  {f}: hand loops/owned values/pushes {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


failed = check_structure() if args.only in (None, 'structure') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, kd = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
