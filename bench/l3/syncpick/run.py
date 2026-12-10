#!/usr/bin/env python3
"""LMAP-UT runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of src/backend/sync-engine.ts at
f332d96f1 (LMAP-O form, see assemble.py), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the fn
structure against hand; smoke perf cells (time, allocations, peak heap) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, json, os, random, re, shutil, statistics, subprocess, sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
sys.path.insert(0, str(HERE))
from llvm_lto import bench_link_args
import assemble

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = 'f332d96f1'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files of assemble.FILES at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)


# ---------------------------------------------------------------- the Lair copy and the judge pieces
def lair_copy():
    dst = WORK / 'lair'
    shutil.rmtree(dst, ignore_errors=True)
    if args.lair_copy:
        shutil.copytree(Path(args.lair_copy).resolve(), dst)
    else:
        assemble.fetch(LAIR, COMMIT, dst)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    gate, pieces, count = assemble.build(lair)
    src = (lair / assemble.FILE).read_text().split('\n')
    for piece in pieces:
        assert any(src[i:i + len(piece)] == piece for i in range(len(src))), f'judge piece is not a run of Lair lines: {piece[0]}'
    return len(pieces), count


# ---------------------------------------------------------------- cases
DEVS = ['a', 'b', 'c', 'dev1', 'dev2', 'laptop', 'z9', 'phone-1']
NUMS = [0, 1, 2, 3, 5, 9, 100, 2 ** 31, 2 ** 32, 2 ** 53 - 3, 2 ** 53 - 2]  # a counter at 2^53-1 would bump past a safe integer (README: domain)
HASHES = ['h1', 'h2', 'h3', 'aa', 'ab', 'b', '0f', 'zz', '']
STAMPS = ['', '2026-12-01T00:00:00.000Z', '2026-12-02T00:00:00.000Z', '2026-12-01T00:00:00.001Z', '2025-01-01', '9']
TEXTS = ['', 'x', 'hello', '한글 제목', '😀', 'a (충돌 사본 · b)', 'multi\nline', ' lead', 'trail ', 'é' * 5]


def vv_of(r, devs=None, lo=0, hi=5):
    names = r.sample(devs or DEVS, r.randint(lo, min(hi, len(devs or DEVS))))
    return [[d, r.choice(NUMS)] for d in names]


def related(r, rel):
    """(l, r) version vectors: equal / r below l / l below r / concurrent"""
    base = vv_of(r, lo=0, hi=5)
    l = [list(x) for x in base]
    rr = [list(x) for x in base]
    r.shuffle(rr)
    if rel == 'eq':
        return l, rr
    def bump(v, only_new=False):
        v = [list(x) for x in v]
        if v and r.random() < 0.7:
            k = r.randrange(len(v))
            v[k][1] = min(v[k][1] + r.randint(1, 3), 2 ** 53 - 2)
        else:
            free = [d for d in DEVS if d not in [x[0] for x in v]]
            if free:
                v.append([r.choice(free), r.randint(1, 4)])
        return v
    if rel == 'rle':
        return bump(l), rr if r.random() < 0.5 else l  # r <= l
    if rel == 'lle':
        return l, bump(rr)
    return bump(l), bump(rr)


def consider_case(rng, **kw):
    c = {'k': 'C', 'l': [], 'r': [], 'row': None, 'sess': True, 'ok': True, 'busy': False, 'lpresent': True, 'ldel': False, 'lhash': 'h1', 'lupd': '2026-12-01T00:00:00.000Z',
         'me': 'a', 'rdel': False, 'rupd': '2026-12-01T00:00:00.000Z', 'ihash': 'h2'}
    c.update(kw)
    return c


def gen_consider(r, out):
    rels = ['eq', 'rle', 'lle', 'conc']
    for sess in (True, False):
        for ok in (True, False):
            for busy in (False, True):
                for lpresent in (True, False):
                    for ldel in (False, True):
                        for rdel in (False, True):
                            for row in (None, 'h1', 'h2'):
                                for lhash in (None, 'h1', 'h2'):
                                    for ihash in ('h1', 'h2', 'h3'):
                                        for rel in rels:
                                            l, rv = related(r, rel)
                                            if row is None:
                                                l = []
                                            out.append(consider_case(None, l=l, r=rv, row=row, sess=sess, ok=ok, busy=busy, lpresent=lpresent, ldel=ldel, rdel=rdel, lhash=lhash,
                                                                     ihash=ihash, lupd=r.choice(STAMPS) if r.random() < 0.8 else None, rupd=r.choice(STAMPS), me=r.choice(['a', 'dev9', 'laptop'])))
    for lupd in (None, '') + tuple(STAMPS):
        for rupd in STAMPS:
            for lh, ih in (('h1', 'h2'), ('h2', 'h1'), ('h1', 'h1x'), ('', 'h1'), (None, 'h1'), (None, '')):
                for row in (None, 'h1'):
                    for rel in ('lle', 'conc'):
                        l, rv = related(r, rel)
                        out.append(consider_case(None, l=[] if row is None else l, r=rv, row=row, lhash=lh, ihash=ih, lupd=lupd, rupd=rupd))
    for _ in range(args.random):
        l, rv = related(r, r.choice(rels))
        row = r.choice([None, 'h1', 'h2', 'h3'])
        out.append(consider_case(None, l=[] if row is None else l, r=rv, row=row, sess=r.random() < 0.7, ok=r.random() < 0.9, busy=r.random() < 0.2, lpresent=r.random() < 0.8,
                                 ldel=r.random() < 0.3, rdel=r.random() < 0.3, lhash=r.choice([None] + HASHES), ihash=r.choice(HASHES), lupd=r.choice([None] + STAMPS),
                                 rupd=r.choice(STAMPS), me=r.choice(DEVS + ['dev9'])))


def gen_item(r, out):
    for kind in ('session', 'folder'):
        for ikind in ('session', 'folder'):
            for iid in ('i1', 'i2'):
                for devok in (True, False):
                    for shape in range(7):
                        for ihash, ehash in (('H', 'H'), ('H', 'x'), ('x', 'x'), ('x', 'H')):
                            for rel in ('eq', 'conc', 'lle'):
                                ivv, evv = related(r, rel)
                                if not devok and not ivv:
                                    ivv = [['a', 1]]  # vvValid is true for an empty vector whatever validDeviceId says (README: domain)
                                out.append({'k': 'I', 'kind': kind, 'ikind': ikind, 'id': 'i1', 'iid': iid, 'devok': devok, 'ivv': ivv, 'evv': evv, 'ihash': ihash, 'ehash': ehash, 'shape': shape})
    for _ in range(args.random):
        ivv, evv = related(r, r.choice(['eq', 'rle', 'lle', 'conc']))
        devok = r.random() < 0.9 or not ivv
        out.append({'k': 'I', 'kind': 'session', 'ikind': 'session', 'id': 'i1', 'iid': 'i1', 'devok': devok, 'ivv': ivv, 'evv': evv,
                    'ihash': r.choice(['H', 'x']), 'ehash': r.choice(['H', 'x']), 'shape': r.choice([0, 4, 4, 0, 1, 2, 3, 5, 6])})


def gen_needs(r, out):
    ids = ['t1', 't2', 't3', 't4', '8f14e45f-ceea-467a-9575-1234567890ab', '가']
    texts = [None, '', 'a', 'b', '한글']
    def turns(n):
        return [{'id': r.choice(ids), 'prompt': r.choice(texts), 'reply': r.choice(texts)} for _ in range(n)]
    for hasw in (True, False):
        out.append({'k': 'N', 'hasw': hasw, 'loser': [], 'winner': [], 'tomb': []})
        out.append({'k': 'N', 'hasw': hasw, 'loser': [], 'winner': turns(2), 'tomb': ids[:2]})
        out.append({'k': 'N', 'hasw': hasw, 'loser': [{'id': 't1', 'prompt': 'a', 'reply': None}], 'winner': [{'id': 't1', 'prompt': 'a', 'reply': None}], 'tomb': ['t1']})
        out.append({'k': 'N', 'hasw': hasw, 'loser': [{'id': 't1', 'prompt': 'a', 'reply': None}], 'winner': [{'id': 't1', 'prompt': 'a', 'reply': ''}], 'tomb': ['t1']})
        out.append({'k': 'N', 'hasw': hasw, 'loser': [{'id': 't1', 'prompt': None, 'reply': None}], 'winner': [{'id': 't1', 'prompt': '', 'reply': None}], 'tomb': []})
        # a repeated winner id: the last turn is the one compared
        out.append({'k': 'N', 'hasw': hasw, 'loser': [{'id': 't1', 'prompt': 'b', 'reply': 'b'}],
                    'winner': [{'id': 't1', 'prompt': 'a', 'reply': 'a'}, {'id': 't1', 'prompt': 'b', 'reply': 'b'}], 'tomb': []})
        out.append({'k': 'N', 'hasw': hasw, 'loser': [{'id': 't1', 'prompt': 'a', 'reply': 'a'}],
                    'winner': [{'id': 't1', 'prompt': 'a', 'reply': 'a'}, {'id': 't1', 'prompt': 'b', 'reply': 'b'}], 'tomb': ['t1']})
    for _ in range(args.random):
        hasw = r.random() < 0.6
        loser = turns(r.randint(0, 5))
        if hasw and r.random() < 0.6:
            winner = [dict(t) for t in loser] + turns(r.randint(0, 2))
            if winner and r.random() < 0.4:
                winner[r.randrange(len(winner))] = turns(1)[0]
            r.shuffle(winner)
        else:
            winner = turns(r.randint(0, 5))
        tomb = [t['id'] for t in loser if r.random() < 0.7] + r.sample(ids, r.randint(0, 2))
        out.append({'k': 'N', 'hasw': hasw, 'loser': loser, 'winner': winner, 'tomb': tomb})
    # long lists, the hash lookups
    for n in (50, 400):
        big = [{'id': f'{i:08x}', 'prompt': 'p%d' % i, 'reply': 'r%d' % i} for i in range(n)]
        out.append({'k': 'N', 'hasw': True, 'loser': big, 'winner': big[::-1], 'tomb': []})
        changed = [dict(t) for t in big]
        changed[n - 1]['reply'] = 'changed'
        out.append({'k': 'N', 'hasw': True, 'loser': big, 'winner': changed, 'tomb': []})
        out.append({'k': 'N', 'hasw': False, 'loser': big, 'winner': [], 'tomb': [t['id'] for t in big]})
        out.append({'k': 'N', 'hasw': False, 'loser': big, 'winner': [], 'tomb': [t['id'] for t in big[1:]]})


def gen_picks(r, out):
    for t in TEXTS:
        for owner in [None, '', 'x', '노트북', 'a b', '😀']:
            out.append({'k': 'Y', 'title': t, 'owner': owner})
    keys = [[], ['theme'], ['theme', 'model', 'language'], ['model', 'model']]
    for key in ('theme', 'model', 'nope', ''):
        for id_ in ('theme', 'model', 'nope', ''):
            for ks in keys:
                out.append({'k': 'M', 'key': key, 'id': id_, 'keys': ks})
    for s in (0, 1, 5):
        for d in (0, 1, 3):
            for rec in (True, False):
                out.append({'k': 'Z', 'skipped': s, 'deferred': d, 'rec': rec})
    for lang in (None, 'en', 'ko', '', 'EN', 'en ', 'en-US'):
        out.append({'k': 'L', 'lang': lang})
    for bits in range(64):
        f = [bool(bits >> i & 1) for i in range(6)]
        out.append({'k': 'K', 'own': f[0], 'acc': f[1], 'thr': f[2], 'itemRestart': f[3], 'ownRestart': f[4], 'docs': f[5]})
    roots = [None, 'r1', 'r2']
    for own in (True, False):
        for oroot in roots:
            for nroot in roots:
                for oat in roots:
                    for nat in roots:
                        for so in (True, False):
                            for cp in (True, False):
                                out.append({'k': 'B', 'own': own, 'oroot': oroot, 'nroot': nroot, 'oat': oat, 'nat': nat, 'so': so, 'cp': cp})
    for text in (True, False):
        for known in (True, False):
            out.append({'k': 'F', 'text': text, 'known': known})
    for me in (True, False):
        for origin in (None, '/o', 'rel'):
            for pp in ('/p', 'rel', ''):
                for existing in (True, False):
                    for prior in (True, False):
                        for pk in (None, '/k', 'rel'):
                            for ap in (None, 'never'):
                                for sb in (None, 'workspace-write'):
                                    out.append({'k': 'E', 'me': me, 'origin': origin, 'pp': pp, 'existing': existing, 'prior': prior, 'pk': pk, 'ap': ap, 'sb': sb})
    for has in (True, False):
        for kmode in ('copy', 'reference'):
            for rkind in ('copy', 'reference'):
                for kname in ('a.txt', 'b.txt'):
                    for sname in ('a.txt', 'b.txt'):
                        for rsha in (None, '', 's1'):
                            for ksha in (None, 's1', 's2'):
                                out.append({'k': 'A', 'has': has, 'kmode': kmode, 'rkind': rkind, 'kname': kname, 'sname': sname, 'rsha': rsha, 'ksha': ksha})
    for conflict in (True, False):
        for existing in (True, False):
            for seen_text in (True, False):
                if seen_text and not existing:
                    continue
                for updated in ('2026-12-01T00:00:00.000Z', ''):
                    out.append({'k': 'S', 'conflict': conflict, 'existing': existing, 'seenText': seen_text, 'updated': updated})


def gen_cases():
    r = random.Random(args.seed)
    out = []
    for g in (gen_consider, gen_item, gen_needs, gen_picks):
        g(r, out)
    return out


# ---------------------------------------------------------------- judging
def run_node(lair, cases):
    (WORK / 'cases.json').write_text(json.dumps(cases))
    p = subprocess.run(['node', '--no-warnings', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return [x.split('\t') for x in p.stdout.split('\n')[:-1]], p.stderr.strip()


def judged_cases():
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {COMMIT}')
    cases = gen_cases()
    rows, note = run_node(lair, cases)
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(x[1] for x in rows) + '\n')
    expect = [x[0] for x in rows]
    kinds = {}
    for case in cases:
        kinds[case['k']] = kinds.get(case['k'], 0) + 1
    print(f'judge: {len(cases)} cases by kind {dict(sorted(kinds.items()))}' + (f' ({note})' if note else ''))
    return cases, expect


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    """-> (exe, None) or (None, compile error json)"""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        p = command(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        p = command(a + ['--emit', 'rs', '-o', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)[-1500:]
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe, None


def build_backend(backend):
    return build(backend, f'rs_{backend}')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(expect):
        return None, f'{len(got)} answers for {len(expect)} cases'
    diffs = []
    for i, (e, line) in enumerate(zip(expect, got)):
        h, s = line.split('\t')
        for lane, ans in (('hand', h), ('pruv', s)):
            if lane in lanes and ans != e:
                diffs.append((lane, i, e, ans))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by} (hand and Pruv judged against spec)')
        for d in diffs[:6]:
            print('  DIFF', d[0], d[1], 'want', d[2][:100], 'got', d[3][:100], json.dumps(cases[d[1]], ensure_ascii=False)[:160])
        failed |= bool(diffs)
    return failed



# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('vv_get_default_one', [('  return 0;\n}\n\nfn vv_has', '  return 1;\n}\n\nfn vv_has', 1)]),
    ('vv_leq_strict', [('if e.n > vv_get(b, e.device) { return false; }', 'if e.n >= vv_get(b, e.device) { return false; }', 1)]),
    ('vv_equal_or', [('return vv_leq(a, b) && vv_leq(b, a);', 'return vv_leq(a, b) || vv_leq(b, a);', 1)]),
    ('merge_min', [('    if other > n { n = other; }', '    if other < n { n = other; }', 1)]),
    ('merge_b_only_inverted', [('    if !vv_has(a, e.device) {', '    if vv_has(a, e.device) {', 1)]),
    ('bump_step_two', [('if n < 9007199254740991 { n = n + 1; }', 'if n < 9007199254740991 { n = n + 2; }', 1)]),
    ('bump_new_two', [('Ver { device: own(me), n: 1 }', 'Ver { device: own(me), n: 2 }', 1)]),
    ('item_kind_ignored', [('if !string_eq(item_kind, kind) || !string_eq(item_id, id) || !vv_ok { return false; }', 'if !string_eq(item_id, id) || !vv_ok { return false; }', 1)]),
    ('item_vv_ok_ignored', [('if !string_eq(item_kind, kind) || !string_eq(item_id, id) || !vv_ok { return false; }', 'if !string_eq(item_kind, kind) || !string_eq(item_id, id) { return false; }', 1)]),
    ('item_hash_ignored', [('if !vv_equal(item_vv, entry_vv) || !string_eq(item_hash, entry_hash) { return false; }', 'if !vv_equal(item_vv, entry_vv) { return false; }', 1)]),
    ('item_vv_equal_one_way', [('if !vv_equal(item_vv, entry_vv) || !string_eq', 'if !vv_leq(item_vv, entry_vv) || !string_eq', 1)]),
    ('consider_defer_any_kind', [('if is_session && busy {', 'if busy {', 1)]),
    ('consider_ignore_reversed', [('if vv_leq(r, l) { return plan(Step::Ignore', 'if vv_leq(l, r) { return plan(Step::Ignore', 1)]),
    ('consider_unsent_without_row', [('local.present && (!has_row || !opt_same(local.hash, row_hash))', 'local.present && (has_row && !opt_same(local.hash, row_hash))', 1)]),
    ('consider_apply_without_row', [('if !unsent && has_row && vv_leq(l, r) {', 'if !unsent && vv_leq(l, r) {', 1)]),
    ('consider_join_as_apply', [('if opt_is(local.hash, item_hash) { return plan(Step::Join', 'if opt_is(local.hash, item_hash) { return plan(Step::ApplyRemote', 1)]),
    ('wins_deleted_flipped', [('    remote_wins = remote_deleted;', '    remote_wins = !remote_deleted;', 1)]),
    ('wins_first_meet_local', [('  } else if !has_row && !local.deleted {\n    remote_wins = true;', '  } else if !has_row && !local.deleted {\n    remote_wins = false;', 1)]),
    ('wins_updated_older', [('remote_wins = cmp_or_empty(remote_updated, local.updated) > 0;', 'remote_wins = cmp_or_empty(remote_updated, local.updated) < 0;', 1)]),
    ('wins_hash_smaller', [('remote_wins = cmp_or_empty(item_hash, local.hash) > 0;', 'remote_wins = cmp_or_empty(item_hash, local.hash) < 0;', 1)]),
    ('wins_updated_ties_skipped', [('} else if !or_empty_is(local.updated, remote_updated) {', '} else if false {', 1)]),
    ('merged_without_bump', [('    merged = vv_merge(bumped, r);', '    merged = vv_merge(l, r);', 1)]),
    ('loser_local_unbumped', [('if is_session && remote_wins { loser_vv = vv_copy(bumped); }', 'if is_session && remote_wins { loser_vv = vv_copy(l); }', 1)]),
    ('loser_remote_is_local', [('if is_session && !remote_wins { loser_vv = vv_copy(r); }', 'if is_session && !remote_wins { loser_vv = vv_copy(l); }', 1)]),
    ('needs_known_inverted', [('if !known_has(known, vec_get::<TurnText>(loser, i)) { return Some(CopyWhy::DeletedElsewhere); }', 'if known_has(known, vec_get::<TurnText>(loser, i)) { return Some(CopyWhy::DeletedElsewhere); }', 1)]),
    ('needs_prompt_ignored', [('return opt_same(a.prompt, b.prompt) && opt_same(a.reply, b.reply);', 'return opt_same(a.reply, b.reply);', 1)]),
    ('needs_reply_ignored', [('return opt_same(a.prompt, b.prompt) && opt_same(a.reply, b.reply);', 'return opt_same(a.prompt, b.prompt);', 1)]),
    ('needs_missing_ok', [('None => { return Some(CopyWhy::Diverged); },', 'None => {},', 1)]),
    ('needs_first_duplicate', [('own(vec_get::<TurnText>(winner, w).id), i64(w))', 'own(vec_get::<TurnText>(winner, w).id), i64(0))', 1)]),
    ('copy_title_sep', [('out = add(move out, " (충돌 사본 · ");', 'out = add(move out, " (충돌 사본 ");', 1)]),
    ('copy_name_empty_kept', [('if len(o) > 0 { return own(o); }', 'if len(o) >= 0 { return own(o); }', 1)]),
    ('title_key_empty_named', [('if len(o) > 0 { return TitleKey::Named; }', 'if len(o) >= 0 { return TitleKey::Named; }', 1)]),
    ('copy_default_name', [('return own("다른 기기");', 'return own("다른기기");', 1)]),
    ('setting_key_not_id', [('if !string_eq(key, id) { return false; }', 'if false { return false; }', 1)]),
    ('reconcile_ignores_deferred', [('return skipped == 0 && deferred == 0 && reconciling;', 'return skipped == 0 && reconciling;', 1)]),
    ('instruction_other', [('return opt_is(lang, "en");', 'return opt_is(lang, "ko");', 1)]),
    ('compaction_docs_without_restarts', [('documents: has_own && restarts && own_documents };', 'documents: has_own && own_documents };', 1)]),
    ('branch_same_or', [('opt_same(own_root, next_root) && opt_same(own_at, next_at)', 'opt_same(own_root, next_root) || opt_same(own_at, next_at)', 1)]),
    ('branch_turn_ignored', [('opt_same(own_root, next_root) && opt_same(own_at, next_at)', 'opt_same(own_root, next_root)', 1)]),
    ('drop_folder_known_ignored', [('return is_text && !known;', 'return is_text;', 1)]),
    ('project_path_new_inverted', [('  if !existing {\n    match origin {', '  if existing {\n    match origin {', 1)]),
    ('project_path_current_empty', [('Some(c) => { return Some(own(c)); },', 'Some(c) => { return Some(string_new()); },', 1)]),
    ('use_project_path_relative', [('return is_text && absolute;', 'return is_text;', 1)]),
    ('attach_empty_sha_rejects', [('if len(s) == 0 { return true; }', 'if len(s) == 0 { return false; }', 1)]),
    ('attach_reference_checks_sha', [('if !string_eq(ref_kind, "copy") { return true; }', 'if false { return true; }', 1)]),
    ('attach_name_ignored', [(' || !string_eq(kept_name, safe_name) { return false; }', ' { return false; }', 1)]),
    ('exec_default_approval', [('own("on-request")', 'own("never")', 1)]),
    ('exec_default_sandbox', [('own("read-only")', 'own("read")', 1)]),
    ('seen_unseen_stamp', [('"1970-01-01T00:00:00.000Z"', '"1970-01-01T00:00:00.001Z"', 1)]),
    ('seen_conflict_existing', [('if !existing { return Some(own("1970', 'if existing { return Some(own("1970', 1)]),
    ('seen_text_overwritten', [('if !seen_is_text { return Some(own(updated)); }', 'if seen_is_text { return Some(own(updated)); }', 1)]),
]


# a mutant no input can tell apart: with no row the local vector is empty (README domain), so the dropped `has_row` test still
# reaches the same ApplyRemote with the same merged vector
EQUIVALENT = {'consider_apply_without_row'}


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    results = []
    for name, edits in MUTANTS:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        exe, err = build('rust', f'mut_{name}', m)
        if err:
            mm = re.search(r'"code": ?"(\w+)"', err)
            code = mm.group(1) if mm else err.strip()[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'equivalent' if name in EQUIVALENT else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'] not in ('SURVIVED', 'equivalent'))
    print(f'mutants: {killed}/{len(results)} killed, {sum(1 for r in results if r["status"] == "equivalent")} equivalent')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv_t = (HERE / 'root.pruv').read_text()
    hand_t = (HERE / 'hand' / 'syncpick.rs').read_text()
    pruv = re.findall(r'^(?:pub )?fn (\w+)', pruv_t, re.M)
    hand = re.findall(r'^(?:pub )?fn (\w+)', hand_t, re.M)
    pub_p = re.findall(r'^pub fn (\w+)', pruv_t, re.M)
    pub_h = re.findall(r'^pub fn (\w+)', hand_t, re.M)
    same = pruv == hand and pub_p == pub_h
    print(f'structure: {len(pruv)} fns, {len(pub_p)} pub; diff vs hand = {0 if same else 1}'
          + ('' if same else f'\n  pruv {pruv} {pub_p}\n  hand {hand} {pub_h}'))
    return not same


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    allrows = []
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({err[:160]})'); continue
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand)')
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=3600)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        for line in p.stdout.splitlines():
            j = json.loads(line)
            ratio = j['pruv_ns'] / max(j['hand_ns'], 1)
            allrows.append({'backend': backend, **j, 'ratio': round(ratio, 3)})
            print(f"  {j['cell']:<12} calls={j['n']:<7} pruv {j['pruv_ns']:>12} hand {j['hand_ns']:>12} ratio {ratio:6.3f}"
                  f" allocs {j['pruv_allocs']}/{j['hand_allocs']} peak {j['pruv_peak']}/{j['hand_peak']} {j['check']}")
    (WORK / 'perf.json').write_text(json.dumps(allrows, indent=1))


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
