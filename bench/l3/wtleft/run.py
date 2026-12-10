#!/usr/bin/env python3
"""LMAP-UQ runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of src/backend/worktrees.ts at
b5bfc4fc3 (LMAP-O form, see assemble.py), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the fn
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
COMMIT = 'b5bfc4fc3'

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
WS = ['', ' ', '\t', '\n', '\r', ' ', ' ', ' ', '﻿', '　', '᠎', '​', ' ', '\v', '\f', '  \n ']
NAMES = ['', 'a', 'proj', 'my-project', 'a' * 19, 'a' * 20, 'a' * 21, 'a' * 40, '가' * 19, '가' * 20, '가' * 21, 'a' * 19 + '😀', 'a' * 18 + '😀', 'a' * 18 + '😀b',
         '😀' * 10, '😀' * 11, '가나다라마바사아자차카타파하', 'é' * 25, 'é' * 12, 'x y z', '.hidden', 'name.git', '한글 name 😀 mix', 'a' * 17 + '가😀']
IDS = ['', '-', '----', '11111111-2222-3333-4444-555555555555', 'abcdefgh', 'abcdefgh1', 'abcdefg', '1234567-8', '1-2-3-4-5-6-7-8-9-a', 'ab😀cdefgh', 'abcdefg😀', 'abcdefgh😀',
       '가나다라마바사아자', '가나다라마바사', '-가-나-다-라-마-바-사-아-자', 'é' * 9, '😀' * 5, 'x-y']
LONGNAMES = ['a' * 200, 'a' * 201, '가' * 100, '가' * 101, '😀' * 100, '😀' * 101, '😀' * 99 + 'a', '😀' * 99 + 'ab', 'a' + '😀' * 99, 'a' + '😀' * 100, 'é' * 200, 'é' * 201, 'a' * 80, 'a' * 81,
             '가' * 80, '가' * 81, '😀' * 40, '😀' * 41, '😀' * 39 + 'a', '😀' * 39 + 'ab', 'x' * 79 + '😀', 'x' * 78 + '😀']
BRANCHES = ['main', 'feature/x', 'a b', 'a@b', 'a@{b', '@{', '@', '-x', '--', 'x-', '-', 'a\u0000b', '\u0000', 'a\tb', 'feat/한글', 'x' * 199, 'x' * 200, 'x' * 201, 'refs/heads/x',
            'x.lock', '.x', 'a..b', 'a~b', 'a^b', 'a:b', 'a?b', 'a*b', 'a[b', 'a\\b', 'a//b', 'a/', '/a', 'a.', 'HEAD']


def junk(r, n=6):
    return ''.join(r.choice(['a', 'b', '/', '-', ' ', '\t', '\n', '\r', '\r\n', '가', '😀', '@', '{', '.', 'x', 'é', ' ', '\u0000', 'refs/heads/', 'branch ', 'HEAD ', 'worktree '])
                   for _ in range(r.randint(0, n)))


def gen_dir(r, out):
    for n in NAMES:
        for i in IDS:
            out.append({'k': 'D', 'name': n, 'id': i})
    for _ in range(args.random):
        out.append({'k': 'D', 'name': junk(r, 12).replace('/', '_'), 'id': junk(r, 12)})  # basename is the host's


def worktree_texts(r):
    blocks = ['worktree /a/b\nHEAD 0123456789abcdef\nbranch refs/heads/main\n\n', 'worktree /a/c\nHEAD fedcba\ndetached\n\n', 'worktree /a/d\nbranch refs/heads/feature/x\n\n',
              'worktree /a/한글 경로\nHEAD abc\nbranch refs/heads/한글\n\n', 'worktree\n', 'worktree \n', 'worktree  x\n', 'worktree /a/e', 'HEAD abc\n', 'HEAD \n', 'HEAD', 'branch refs/heads/x\n',
              'branch \n', 'branch\n', 'branch refs/heads/\n', 'branch refs/heads/', 'branch refs/heads/refs/heads/y\n', 'branch main\n', 'branch refs/tags/t\n', 'branch refs/heads\n',
              'worktree /x\r\nHEAD 1\r\nbranch refs/heads/y\r\n\r\n', 'worktree /x\rHEAD 1\r', 'worktree /x\n\n\nHEAD 1\n', 'prunable gitdir file\n', 'locked\n', 'bare\n',
              'worktree /a/😀\nHEAD ' + 'f' * 40 + '\nbranch refs/heads/' + '😀' * 3 + '\n', 'WORKTREE /x\n', 'worktree /a\nHEAD x\nHEAD y\nbranch refs/heads/p\nbranch refs/heads/q\n',
              ' worktree /x\n', 'worktree\t/x\n', 'worktree /x \nHEAD  abc\n', 'worktree /a\nbranch refs/heads/refs/heads/\n', 'worktree /a\nbranch refs/heads/refs/heads/z']
    out = ['', '\n', '\n\n', '\r\n', '\r', 'x']
    out += blocks
    for _ in range(args.random):
        out.append(''.join(r.choice(blocks) for _ in range(r.randint(1, 5))))
    for _ in range(300):
        out.append(junk(r, 14))
    return out


def gen_wt(r, out):
    for t in worktree_texts(r):
        out.append({'k': 'W', 'text': t})


def gen_name(r, out):
    names = list(BRANCHES) + LONGNAMES
    for n in names:
        for w in ['', ' ', '\t', '\n', ' ', '　', '﻿', ' ']:
            for suffix in ['', ' ', '\n']:
                raw = w + n + suffix
                for ok, outv in ((True, n), (True, raw), (True, n + 'x'), (False, n), (True, ''), (True, w + n.strip() + '\n'), (True, '　' + n + ' ')):
                    out.append({'k': 'N', 'raw': raw, 'ok': ok, 'out': outv})
    for _ in range(args.random):
        n = junk(r, 8)
        out.append({'k': 'N', 'raw': n, 'ok': r.random() < 0.8, 'out': r.choice([n, n.strip(), junk(r, 5), n + '\n'])})


def branch_texts(r):
    lines = ['refs/heads/main\t2026-12-01 10:00:00 +0900\tfirst subject', 'refs/heads/feature/x\t2026-12-02\tsubject two', 'refs/heads/a\t\t', 'refs/heads/b\t\tsub', 'refs/heads/c\ttime\t',
             'refs/heads/d\ttime', 'refs/heads/e', 'refs/heads/f\t', 'refs/heads/', 'refs/heads/\t\t', 'refs/heads/\tt\ts', 'refs/heads', 'refs/heads/한글\t시간\t제목 😀',
             'refs/remotes/origin/x\tt\ts', ' refs/heads/x\tt\ts', 'refs/heads/x\tt\ts\textra\ttabs', 'refs/heads/' + 'n' * 50 + '\tt\t' + 's' * 199, 'refs/heads/y\tt\t' + 's' * 200,
             'refs/heads/y\tt\t' + 's' * 201, 'refs/heads/z\tt\t' + 's' * 199 + '😀', 'refs/heads/z\tt\t' + 's' * 198 + '😀', 'refs/heads/z\tt\t' + '가' * 200, 'refs/heads/z\tt\t' + '가' * 201,
             'refs/heads/z\tt\t' + '😀' * 100, 'refs/heads/z\tt\t' + '😀' * 101, 'refs/heads/z\tt\t' + '😀' * 99 + 'a', 'refs/heads/z\tt\t' + 'a' + '😀' * 99, 'refs/heads/z\tt\t\t',
             'refs/heads/z\t\t\t', 'refs/heads/main2\tt\ts', 'refs/heads/mai\tt\ts', 'refs/heads/main \tt\ts', 'refs/heads/Main\tt\ts', 'refs/heads/feature/x2\tt\ts',
             'refs/heads/x\r', 'refs/heads/x\tt\ts\r', 'refs/heads/x\tt\r', 'refs/heads/x\r\t', '\r', '', 'refs/heads/\r', 'refs/heads/q\t\ts', 'refs/heads/q\ttt\t', 'refs/heads/q\ttt\tss']
    out = ['', '\n', '\r\n', 'x', 'refs/heads/main\tt\ts']
    for ln in lines:
        out.append(ln)
        out.append(ln + '\n')
        out.append(ln + '\r\n')
    out.append('\n'.join(lines))
    out.append('\r\n'.join(lines) + '\r\n')
    out.append('\n'.join(lines[:12]) + '\n')
    for _ in range(args.random):
        out.append(''.join(r.choice(lines) + r.choice(['\n', '\n', '\r\n', '\r', '']) for _ in range(r.randint(1, 6))))
    for _ in range(200):
        out.append(junk(r, 12))
    return out


def gen_branches(r, out):
    heads = [None, '', 'main', 'feature/x', 'a', 'x', '한글', 'mai', 'main2', 'z', 'refs/heads/main']
    useds = [[], [('main', 'dir-main')], [('main', '')], [('main', 'd1'), ('main', 'd2')], [('main', 'd1'), ('main', '')], [('main', ''), ('main', 'd2')],
             [('feature/x', 'wt1'), ('a', 'wt2'), ('한글', 'wt한글 😀'), ('', 'd')], [('mai', 'm'), ('main2', 'm2'), ('x', 'xx')], [('b', ''), ('c', 'cc'), ('c', '')]]
    texts = branch_texts(r)
    for i, t in enumerate(texts):
        for h in r.sample(heads, 2):
            out.append({'k': 'B', 'out': t, 'head': h, 'used': r.choice(useds)})
    for t in texts[:60]:
        for u in useds:
            out.append({'k': 'B', 'out': t, 'head': 'main', 'used': u})
        for h in heads:
            out.append({'k': 'B', 'out': t, 'head': h, 'used': useds[6]})


COUNTS = [0, 1, 2, 9, 10, 99, 100, 999, 1000, 1001, 9999, 10000, 12345, 99999, 100000, 999999, 1000000, 1234567, 12345678, 123456789, 1000000000, 2 ** 31, 2 ** 32 - 1, 2 ** 32,
          10 ** 12, 2 ** 40, 10 ** 15, 2 ** 53 - 1]


def gen_notes(r, out):
    for n in COUNTS:
        out.append({'k': 'G', 'n': n})
    for n in NAMES + [b for b in BRANCHES[:12] if '/' not in b]:  # the host passes basename(sourceRoot)
        out.append({'k': 'C', 'name': n, 'inc': None, 'exc': None})
        for a in (0, 1, 999, 1000, 123456, 2 ** 53 - 1):
            for b in (0, 5, 1000, 2 ** 53 - 1):
                out.append({'k': 'C', 'name': n, 'inc': a, 'exc': b})
    for a in COUNTS:
        for b in COUNTS[::3]:
            out.append({'k': 'C', 'name': 'proj', 'inc': a, 'exc': b})
    for w in (0, 1, 2, 999, 1000, 54321, 2 ** 40):
        for d in (0, 1, 7, 1000, 2 ** 40):
            for c in (True, False):
                out.append({'k': 'S', 'w': w, 'd': d, 'compare': c})
    for c in (0, 1, 2, 999, 1000, 54321, 2 ** 40):
        for e in (0, 1, 3, 1000, 2 ** 40):
            for s in (0, 1, 4, 1000, 2 ** 40):
                out.append({'k': 'X', 'copied': c, 'existing': e, 'skipped': s})
    reasons = ['', 'x', 'boom', 'a b c', 'multi\nline', 'ends\n', ' lead', 'trail ', '가나다', '😀', 'x' * 100, 'x' * 300, '가' * 150, '\n', '\r\n', 'cp: no such file or directory', 'a' * 119 + '😀',
               'a' * 120, 'a' * 121, '가' * 119 + '😀', '😀' * 70, 'a' * 118 + '😀b', 'rc=1\n   at x', ' ', 'tab\there', 'x' * 160, 'x' * 161, 'x' * 199, 'x' * 200, 'x' * 201]
    for rs in reasons:
        out.append({'k': 'F', 'reason': rs})
        out.append({'k': 'Q', 'started': True, 'reason': rs})
        out.append({'k': 'Q', 'started': False, 'reason': rs})
    for _ in range(300):
        rs = junk(r, 20)
        out.append({'k': 'F', 'reason': rs})
        out.append({'k': 'Q', 'started': r.random() < 0.5, 'reason': rs})


TITLES = [None, '', ' ', '\n', 't', 'hello', '  hello  ', 'two\nlines', 'two\r\nlines', '\nlead', ' \n x', 'x\r', '\r\nx', '가나다', '😀', 'a' * 20, 'a' * 40, 'a' * 41, 'a' * 100, '가' * 40, '가' * 41,
          '😀' * 20, '😀' * 21, '😀' * 22, 'a' + '😀' * 20, 'a' + '😀' * 21, 'a' * 39 + '😀', 'a' * 38 + '😀', 'a' * 38 + '😀b', 'a' * 79 + '😀', ' x', 'x ', '　', 'first second',
          'first second', '﻿first', 'x\ty', 'a' * 60 + '\n' + 'b' * 60, '\n\n\nx', 'one\n\ntwo']
REFS = ['', 'main', 'origin/main', 'feature/x', 'a' * 7, 'a' * 40, 'a' * 80, '한글/브랜치', '😀', 'x' * 30, 'main\n', ' main', 'HEAD']
OIDS = ['', 'abc', '0123456789abcdef0123456789abcdef01234567', 'abcdef', 'abcdefg', 'abcdefgh', 'abcdefghi', 'a' * 6, 'a' * 7, 'a' * 8, 'a' * 9, 'a' * 40, '가' * 8, '가' * 7, '😀' * 4, '😀' * 3 + 'a',
        'abcdef😀', 'abcdefg😀', 'abcdefgh😀', 'ab😀def', '1234567', 'é' * 9]


def gen_notice(r, out):
    for t in TITLES:
        for extras in (0, 1, 2):
            for ref in REFS[:8]:
                for oid in OIDS[:6]:
                    out.append({'k': 'A', 'title': t, 'extras': extras, 'ref': ref, 'oid': oid})
        for ref in REFS:
            for oid in OIDS:
                out.append({'k': 'K', 'title': t, 'ref': ref, 'oid': oid, 'branch': r.choice(BRANCHES[:6])})
    for ref in REFS:
        for oid in OIDS:
            out.append({'k': 'A', 'title': None, 'extras': 0, 'ref': ref, 'oid': oid})
            out.append({'k': 'A', 'title': 'x', 'extras': 1, 'ref': ref, 'oid': oid})
    for b in BRANCHES + NAMES:
        out.append({'k': 'K', 'title': None, 'ref': 'main', 'oid': 'abcdef0123', 'branch': b})
        out.append({'k': 'K', 'title': 'hello', 'ref': '', 'oid': 'abcdef0123', 'branch': b})
    for _ in range(args.random):
        out.append({'k': 'K', 'title': r.choice([None, junk(r, 10)]), 'ref': junk(r, 8), 'oid': junk(r, 10), 'branch': junk(r, 6)})
        out.append({'k': 'A', 'title': r.choice([None, junk(r, 10)]), 'extras': r.choice([0, 0, 1, 2]), 'ref': junk(r, 8), 'oid': junk(r, 10)})
    for p in (None, 0, 1, 80, 4100, 4101, 65535, 2 ** 31, 2 ** 53 - 1):
        out.append({'k': 'V', 'port': p})


def gen_tail(r, out):
    texts = ['', '\n', '\r\n', '\r', 'a', 'a\n', 'a\nb', 'a\r\nb\r\n', 'a\rb', 'a\n\nb\n\n', '\n\n\n', 'a\r\r\nb', 'a\n\rb', '한글\n😀\r\nend', 'x\r', 'x\r\r', '\r\n\r\n', 'a b\nc', 'a \nb',
             '﻿a\nb', 'l1\nl2\nl3\nl4\nl5', 'l1\r\nl2\r\nl3\r\nl4\r\nl5\r\n', 'a\n' * 30, 'a\r\n' * 30, '가\n' * 30]
    for _ in range(args.random // 3):
        texts.append(''.join(r.choice(['a', 'bb', '가', '😀', '\n', '\r\n', '\r', ' ', '\n\n']) for _ in range(r.randint(0, 30))))
    for t in texts:
        for m in (0, 1, 2, 3, 5, 10, 29, 30, 31, 100, 2 ** 40):
            out.append({'k': 'T', 'text': t, 'max': m})
    # a log whose lines hold unpaired high surrogates is impossible in UTF-8; the max / line-count edges are the cases that matter
    big = ''.join('line %d 완료\n' % k for k in range(300))
    for m in (0, 1, 199, 200, 299, 300, 301, 5000):
        out.append({'k': 'T', 'text': big, 'max': m})


def gen_port(r, out):
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': [1] * 1000})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': []})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': [0] * 1000})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': [1] * 5})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': [0] * 999 + [1]})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': [0] * 1000 + [1]})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': [], 'free': [0, 0, 1]})
    firsts = [4100 + 10 * n for n in range(1000)]
    out.append({'k': 'P', 'claims': firsts[:999], 'live': [], 'removed': [], 'free': [1] * 1000})
    out.append({'k': 'P', 'claims': firsts[:998], 'live': [firsts[998]], 'removed': [], 'free': [1] * 1000})
    out.append({'k': 'P', 'claims': firsts[:500], 'live': firsts[500:999], 'removed': [], 'free': [1] * 1000})
    out.append({'k': 'P', 'claims': firsts, 'live': [], 'removed': [], 'free': [1] * 1000})
    out.append({'k': 'P', 'claims': [], 'live': firsts, 'removed': [], 'free': [1] * 1000})
    out.append({'k': 'P', 'claims': [], 'live': [], 'removed': firsts, 'free': [1] * 1000})
    for _ in range(args.random):
        n = r.choice([0, 1, 2, 3, 5, 8, 30])
        claims = r.sample(firsts[:40], r.randint(0, min(n, 40)))
        live = r.sample(firsts[:40], r.randint(0, min(n, 40)))
        removed = r.sample(firsts[:40], r.randint(0, 3))
        off = [4101, 4105, 4099, 4109, 4110, 4111, 4100, 0, 5100, 14100, 14090, 14101, 14110]
        claims += r.sample(off, r.randint(0, 3))
        live += r.sample(off, r.randint(0, 3))
        free = [1 if r.random() < 0.7 else 0 for _ in range(r.choice([0, 1, 3, 10, 41, 1000]))]
        out.append({'k': 'P', 'claims': claims, 'live': live, 'removed': removed, 'free': free})


def gen_cases():
    r = random.Random(args.seed)
    out = []
    for g in (gen_dir, gen_wt, gen_name, gen_branches, gen_notes, gen_notice, gen_tail, gen_port):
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
    ('space_nbsp', [('c == 194 && k + 1 < n && t[k + 1] == 160', 'c == 194 && k + 1 < n && t[k + 1] == 161', 1)]),
    ('space_before_vt_dropped', [('if c == 32 || (c >= 9 && c <= 13) { return 1; }\n  if hi - lo >= 2', 'if c == 32 || (c >= 9 && c <= 12) { return 1; }\n  if hi - lo >= 2', 1)]),
    ('units_astral_one', [('      if b >= 240 {\n        n = n + 1;', '      if b >= 250 {\n        n = n + 1;', 1)]),
    ('cut_astral_one_unit', [('    if c >= 240 {\n      w = 2;', '    if c >= 250 {\n      w = 2;', 1)]),
    ('cut_edge_ge', [('if u + w > max {', 'if u + w >= max {', 1)]),
    ('line_stop_cr_kept', [('t[nl - 1] == 13 {', 't[nl - 1] == 12 {', 1)]),
    ('cut_name_21', [('return clipped(name, 20);', 'return clipped(name, 21);', 1)]),
    ('dir_dash_kept', [('if id[i] == 45 {\n      plain', 'if id[i] == 46 {\n      plain', 1)]),
    ('dir_id_nine', [('cut_units(plain, 0, len(plain), 8)', 'cut_units(plain, 0, len(plain), 9)', 1)]),
    ('wt_prefix_exact_dropped', [('if start + 9 <= stop && has_at(out, start, "worktree ")', 'if start + 9 < stop && has_at(out, start, "worktree ")', 1)]),
    ('wt_head_empty_value', [('} else if have && start + 5 <= stop && has_at(out, start, "HEAD ")', '} else if have && start + 5 < stop && has_at(out, start, "HEAD ")', 1)]),
    ('wt_branch_prefix_short', [('from = from + 11;', 'from = from + 10;', 1)]),
    ('wt_last_dropped', [('\n  if have && len(list) < 1099511627776 {', '\n  if false && len(list) < 1099511627776 {', 1)]),
    ('name_dash_other', [('if name[0] == 45 {', 'if name[0] == 44 {', 1)]),
    ('name_at_alone', [('if name[k] == 64 && name[k + 1] == 123 {', 'if name[k] == 64 {', 1)]),
    ('name_limit_201', [('if units_of(name) > 200 {', 'if units_of(name) > 201 {', 1)]),
    ('name_nul_missed', [('if name[i] == 0 {', 'if name[i] == 1 {', 1)]),
    ('rejects_out_untrimmed', [('return !same(js_trimmed(out), js_trimmed(raw));', 'return !same(out, js_trimmed(raw));', 1)]),
    ('name_arg_79', [('clipped(js_trimmed(raw), 80)', 'clipped(js_trimmed(raw), 79)', 1)]),
    ('branches_prefix_exact_dropped', [('if start + 11 <= stop && has_at(out, start, "refs/heads/")', 'if start + 11 < stop && has_at(out, start, "refs/heads/")', 1)]),
    ('branches_time_empty_kept', [('if t1 + 1 < t2 {', 'if t1 + 1 <= t2 {', 1)]),
    ('branches_subject_199', [('clipped_range(out, t2 + 1, stop, 200)', 'clipped_range(out, t2 + 1, stop, 199)', 1)]),
    ('branches_empty_dir_not_clearing', [('dir = None;\n          if len(u.dir) > 0 {', 'if len(u.dir) > 0 {', 1)]),
    ('branches_current_to_stop', [('current = range_is(out, name_lo, t1, h);', 'current = range_is(out, name_lo, stop, h);', 1)]),
    ('digits_group_off', [('(m - i) % 3 == 0', '(m - i) % 3 == 1', 1)]),
    ('copy_wire_always_plain', [('Some(c) => { key = CopyWire::StartedCounts; },', 'Some(c) => { key = CopyWire::Started; },', 1)]),
    ('copy_notice_text', [('"개 복사, "', '"개 복사,"', 1)]),
    ('start_note_deleted_written', [('out = add_num(move out, deleted);', 'out = add_num(move out, written);', 1)]),
    ('include_key_or', [('if existing > 0 && skipped > 0 {\n    return IncludeKey::CopiedDetail;', 'if existing > 0 || skipped > 0 {\n    return IncludeKey::CopiedDetail;', 1)]),
    ('include_note_sep_or', [('if existing > 0 && skipped > 0 {\n      out = add(move out, " · ");', 'if existing > 0 || skipped > 0 {\n      out = add(move out, " · ");', 1)]),
    ('first_line_no_trim_end', [('let hi: usize = trim_end(t, lo, stop);', 'let hi: usize = stop;', 1)]),
    ('base_oid_eight', [('clipped(base_oid, 7)', 'clipped(base_oid, 8)', 1)]),
    ('notice_key_untitled_swapped', [('} else if titled {\n        key = NoticeKey::StartedAuto;', '} else if !titled {\n        key = NoticeKey::StartedAuto;', 1)]),
    ('notice_untitled_text', [('title = own("제목 없는 대화");', 'title = own("제목 없는 대회");', 1)]),
    ('tail_zero_cuts', [('if max > 0 && max < total {', 'if max < total {', 1)]),
    ('tail_sep_skipped', [('if k > skip {\n        out = add(move out, "\\n");', 'if k > skip + 1 {\n        out = add(move out, "\\n");', 1)]),
    ('port_start_off', [('4100 + n * 10', '4101 + n * 10', 1)]),
    ('port_past_free_taken_to_free', [('n < len(free) && vec_get::<bool>(free, n)', '(n >= len(free) || vec_get::<bool>(free, n))', 1)]),
    ('port_used_ignored', [('!has_port(claims, first) && !has_port(used, first)', '!has_port(claims, first)', 1)]),
    ('port_groups_999', [('  while n < 1000\n    invariant n <= 1000', '  while n < 999\n    invariant n <= 1000', 1)]),
]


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
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'] != 'SURVIVED')
    print(f'mutants: {killed}/{len(results)} killed')
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names and order against hand)
def run_structure():
    pruv_t = (HERE / 'root.pruv').read_text()
    hand_t = (HERE / 'hand' / 'wtleft.rs').read_text()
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
