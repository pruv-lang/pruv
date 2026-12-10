#!/usr/bin/env python3
"""LMAP-UM runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of
src/backend/run-record.ts at e462eb0f9 (LMAP-O form; withinPath from path-compare.ts is the real one), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; the fn structure against hand; smoke perf cells (time, allocations, peak heap) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import argparse, json, os, random, re, shutil, statistics, subprocess, sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = 'e462eb0f9'
SRC = 'src/backend/run-record.ts'
SRCS = [SRC, 'src/backend/path-compare.ts']

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=5000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/run-record.ts and path-compare.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)


# ---------------------------------------------------------------- the Lair copy and the judge cuts
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in SRCS:
        p = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    src = (lair / SRC).read_text().split('\n')
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        assert any(src[i:i + len(lines)] == lines for i in range(len(src))), f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)



# ---------------------------------------------------------------- cases
UUIDS = ['11111111-2222-3333-4444-555555555555', 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeeee', 'AAAAAAAA-BBBB-CCCC-DDDD-EEEEEEEEEEEE',
         '0123abcd-4567-89ab-cdef-0123456789ab']
BAD_IDS = ['', 'a', '11111111-2222-3333-4444-55555555555', '11111111-2222-3333-4444-5555555555555', '11111111_2222-3333-4444-555555555555',
           '1111111g-2222-3333-4444-555555555555', ' 11111111-2222-3333-4444-555555555555', '11111111-2222-3333-4444-555555555555\n',
           '11111111-2222-3333-4444-55555555555５', '１1111111-2222-3333-4444-555555555555', '11111111-2222-3333-4444-555555555555 ',
           '11111111222233334444555555555555', '11111111-2222-3333-44445-55555555555', '1111111-12222-3333-4444-555555555555',
           'ΑΑΑΑΑΑΑΑ-BBBB-CCCC-DDDD-EEEEEEEEEEEE', 'aaaaaaaa-bbbb-cccc-dddd-eeeeeeeeeee가', 'g' * 36, '-' * 36]
TEXTS = ['', ' ', 't', 'hello', '가나다', '😀', 'a\nb', 'é', 'e\u0301', 'x' * 300, '\u2028', '\ufeff', 'T']
KEYS_PATHS = ['', '/', '/a', '/a/', '/a/b', '/a/b/', '/a/b/c', '/A/B', '/a/../b', '/a/./b', '/a//b', 'a/b', '.', '..', '/데이터/폴더', '/é', '/e\u0301',
              'C:\\a', 'C:\\a\\b', 'c:/a/B', 'C:/A/b/', 'C:\\', 'C:a', '\\\\srv\\sh\\x', '\\\\srv\\sh', '\\\\?\\C:\\a', '\\\\?\\UNC\\s\\h\\f',
              '\\\\.\\pipe', '/a b', '/a\\b', 'D:\\a', '/Users/x/proj', '/Users/x', '/Users/x/proj/sub', '/users/x/proj']
PATH_POOL = ['/a/b.rs', '/a/b.rs', '/a/c.md', '/a/d', '/a/e.txt', '/w/p/x.ts', '/w/p/y.ts', '/w/z.ts', '/Users/x/f.rs', '/a b/c', 'C:\\a\\b.rs', '/é.rs']


def pick_text(r):
    return r.choice(TEXTS) if r.random() < 0.6 else ''.join(r.choice('ab /가😀é.:') for _ in range(r.randint(0, 20)))


def gen_scalars(r, out):
    for plat in (0, 1, 2, 5, -1):
        for a in KEYS_PATHS:
            for b in KEYS_PATHS:
                if plat in (0, 1, 2) or r.random() < 0.05:
                    out.append({'k': 'H', 'plat': plat, 'a': a, 'b': b})
    for d in (False, True):
        for c in (False, True):
            for cs in (False, True):
                out.append({'k': 'M', 'd': d, 'c': c, 'cs': cs})
                for ao in (False, True):
                    out.append({'k': 'A', 'd': d, 'c': c, 'cs': cs, 'ao': ao})
    out += [{'k': 'K', 'd': True}, {'k': 'K', 'd': False}]
    for kept in list(range(0, 45)) + [100, 1000]:
        out.append({'k': 'T', 'kept': kept})
    for s in UUIDS + BAD_IDS:
        out.append({'k': 'I', 's': s})
    for _ in range(200):
        out.append({'k': 'I', 's': ''.join(r.choice('0123456789abcdefABCDEF-gG ') for _ in range(36))})
    for _ in range(100):
        u = list(r.choice(UUIDS))
        u[r.randrange(36)] = r.choice('0g-A/:@`F')
        out.append({'k': 'I', 's': ''.join(u)})
    pool = ['', 'a', 'b', 'a,b', '"', 'é', '가', '😀', 'a b']
    for _ in range(300):
        a = [r.choice(pool) for _ in range(r.randint(0, 3))]
        b = list(a) if r.random() < 0.4 else [r.choice(pool) for _ in range(r.randint(0, 3))]
        out.append({'k': 'Z', 'a': a, 'b': b})
    for found in ('folder', 'file', 'missing', 'unknown'):
        out.append({'k': 'E', 'found': found})
        for ext in (False, True):
            out.append({'k': 'V', 'found': found, 'p': '/a', 'ext': ext})


def gen_receipts(r, out):
    def payload(r):
        k = r.random()
        if k < 0.08:
            return r.choice(['', '{', 'null', '1', '"x"', '[]', '[1]', 'true', '{"text":', '{"text":"t"', 'not json', '{"attachmentIds":[]}', '{"text":1}'])
        d = {}
        if r.random() < 0.9:
            d['text'] = r.choice(['t', 'hello', '가나다', '', 1, None, ['t']]) if r.random() < 0.85 else pick_text(r)
        if r.random() < 0.9:
            d['attachmentIds'] = r.choice([[], UUIDS[:1], UUIDS[:2], UUIDS[1:], UUIDS + BAD_IDS[:3], BAD_IDS[:4], [1, 2], [UUIDS[0], 5, UUIDS[1]],
                                           [None, UUIDS[2]], 'x', None, {}, UUIDS[0]])
        return json.dumps(d, ensure_ascii=r.random() < 0.5)
    for _ in range(900):
        pl = payload(r)
        try:
            p = json.loads(pl)
        except Exception:
            p = None
        text = p['text'] if isinstance(p, dict) and isinstance(p.get('text'), str) and r.random() < 0.7 else r.choice(['t', 'hello', '', '가나다'])
        ids = [i for i in (p.get('attachmentIds') if isinstance(p, dict) and isinstance(p.get('attachmentIds'), list) else [])
               if isinstance(i, str) and re.fullmatch(r'[0-9a-fA-F]{8}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{4}-[0-9a-fA-F]{12}', i)]
        if r.random() < 0.35 and ids:
            ids = ids[:-1] if r.random() < 0.5 else ids + [r.choice(UUIDS)] if r.random() < 0.5 else list(reversed(ids))
        out.append({'k': 'R', 'payload': pl, 'text': text, 'ids': ids})
    for f in range(512):
        bits = [(f >> i) & 1 for i in range(9)]
        for v in range(6):
            out.append({'k': 'J', 'f': bits, 'v': v})


def gen_received(r, out):
    pool = ['a', 'b', 'c', 'd', 'e']
    for _ in range(500):
        turns = []
        for i in range(r.randint(0, 5)):
            t = {'id': r.choice(pool + ['t%d' % i])}
            if r.random() < 0.5:
                t['merged'] = [r.choice(pool) for _ in range(r.randint(0, 3))]
            turns.append(t)
        out.append({'k': 'Q', 'id': r.choice(pool + ['zz']), 'turns': turns})


def gen_prune(r, out):
    ds = ['', '', 'k', 't1', 't2', 't3']
    for n in (0, 1, 10, 49, 50, 51, 52, 53, 60, 100, 130):
        for _ in range(8):
            items = [{'id': 'r%d' % i, 'delivered': r.choice(ds), 'dropped': r.random() < 0.2} for i in range(n)]
            if r.random() < 0.15 and n > 2:
                items[r.randrange(n)]['id'] = items[0]['id']
            out.append({'k': 'U', 'keep': r.choice(['', 'k', 't1']), 'items': items})
    for n in (50, 51, 52):
        items = [{'id': 'r%d' % i, 'delivered': 't1' if i < n else '', 'dropped': False} for i in range(n + 3)]
        out.append({'k': 'U', 'keep': '', 'items': items})
    for _ in range(40):
        items = [{'id': 'r%d' % i, 'delivered': 'k' if i % 2 else 't', 'dropped': False} for i in range(r.randint(48, 70))]
        out.append({'k': 'U', 'keep': 'k', 'items': items})


def rcross(r, sessions=('s1', 's2', 's3', 's4'), turns=('t1', 't2', 'u1')):
    kind = r.choice(['both', 'both', 'unsure', 'command', 'terminal', 'temporary'])
    line = {'sessionId': r.choice(sessions), 'title': r.choice(['대화', 'x', '', '😀 title', 'é']), 'kind': kind}
    if kind in ('both', 'unsure') and r.random() < 0.8:
        line['turnId'] = r.choice(turns)
    if kind == 'both':
        line['paths'] = [r.choice(PATH_POOL) for _ in range(r.randint(1, 5))]
        if r.random() < 0.3:
            line['more'] = r.randint(1, 20)
    if r.random() < 0.15:
        line['temporary'] = True
    return line


def gen_merge(r, out):
    for _ in range(400):
        m = [rcross(r, tuple('s%d' % i for i in range(8)), tuple('t%d' % i for i in range(8))) for _ in range(r.choice([0, 0, 1, 3, 10, 45, 48, 49, 50, 51]))]
        ls = [rcross(r, tuple('s%d' % i for i in range(8)), tuple('t%d' % i for i in range(8))) for _ in range(r.choice([0, 1, 2, 5, 20, 60]))]
        out.append({'k': 'C', 'merged': m, 'lines': ls})
    for n in (49, 50):
        m = [{'sessionId': 's%d' % i, 'turnId': 't', 'title': 'x', 'kind': 'both', 'paths': ['/a']} for i in range(n)]
        out.append({'k': 'C', 'merged': m, 'lines': [{'sessionId': 'n1', 'title': 'x', 'kind': 'command'}, {'sessionId': 'n2', 'title': 'x', 'kind': 'command'}]})


def gen_cross(r, out):
    keys = ['/w/p', '/w/p', '/w', '/w/p/sub', '/x', '/W/P', '', 'C:\\w\\p', '/w/p/', '/w/pp', 'c:/w']
    pool = PATH_POOL
    for _ in range(900):
        plat = r.choice([0, 1, 2, 2, 1])
        nsess = r.randint(1, 5)
        peers = {}
        for i in range(nsess):
            sid = 's%d' % i
            tl = []
            for j in range(r.randint(1, 3)):
                t = {'id': 't%d' % j, 'status': r.choice(['done', 'done', 'running', 'failed']),
                     'changes': [{'path': r.choice(pool)} for _ in range(r.randint(0, 8))]}
                if r.random() < 0.85:
                    t['checkpoint'] = {'key': '/w/p', 'crossEdits': [rcross(r, ('s9', 'main'), ('m1', 't0')) for _ in range(r.choice([0, 0, 1, 3, 49, 50]))]
                                       if r.random() < 0.6 else []}
                tl.append(t)
            peers[sid] = {'id': sid, 'title': r.choice(['  제목  ', '', 'x' * 60, '가' * 45, '대화', '   ']), 'turns': tl}
            if r.random() < 0.2:
                peers[sid]['temporary'] = True
        items = []
        for _ in range(r.randint(1, 8)):
            sid = r.choice(['s%d' % i for i in range(nsess)] + ['gone'])
            peer = peers.get(sid)
            hold = r.choice([t['id'] for t in peer['turns']] + ['zz']) if peer else 't0'
            it = {'sessionId': sid, 'holdId': hold, 'kind': r.choice(['request', 'request', 'request', 'command', 'terminal']), 'key': r.choice(keys)}
            if r.random() < 0.12:
                it['temporary'] = True
            items.append(it)
        if r.random() < 0.3 and items:
            items.append(dict(r.choice(items)))
        files = [{'uncertain': r.random() < 0.4} for _ in range(r.choice([0, 0, 1, 2]))]
        sess = {'id': 'main', 'title': r.choice(['  메인  ', '', 'm' * 50, '대화 제목']), 'temporary': r.random() < 0.15}
        mine = [r.choice(pool) for _ in range(r.randint(0, 9))]
        pend = ['%s:%s' % (it['sessionId'], it['holdId']) for it in items if r.random() < 0.3]
        if r.random() < 0.3:
            # ids holding ':' make `session:hold` ambiguous across items
            for it in items:
                if r.random() < 0.5:
                    it['sessionId'] += ':x'
                    it['holdId'] = 'y:' + it['holdId']
            if r.random() < 0.5 and len(items) > 1:
                items[1]['sessionId'], items[1]['holdId'] = items[0]['sessionId'] + ':' + items[0]['holdId'].split(':')[0], items[0]['holdId'].split(':', 1)[-1]
        out.append({'k': 'X', 'plat': plat, 'slotKey': r.choice(['/w/p', '/w/p', '/w', 'C:\\w\\p', '/x']), 'changedNo': r.random() < 0.5, 'files': files,
                    'session': sess, 'turnId': 'main-t', 'mine': mine, 'items': items, 'peers': peers, 'pending': pend,
                    'failing': [s for s in peers if r.random() < 0.25],
                    **({'initial': [rcross(r, ('s0', 's1', 's9'), ('t0', 't1', 'm1')) for _ in range(r.choice([0, 1, 3, 48, 49, 50]))]} if r.random() < 0.5 else {})})


PATH_TEXT = ['/a/b.rs', '/a/b.rs:12', '/a/b.rs:12:5', '/a/b', '/a/b/', '/a b/c.rs', '/w/p/x.ts', 'C:\\a\\b.rs', 'C:/a/b.rs', 'C:\\a b\\c', '\\\\srv\\sh\\f.rs',
             '//a/b', '/', '/ a', '/a/b%20c.rs', '/a/%2Fb.rs', '/a/b%00.rs', '/a/b%zz', '/é/ü.rs', '/데이터/파일.md', '/a/b.tar.gz', '/a/.hidden', 'a/b.rs',
             '/Users/x/f.rs', '/a/b.toolongextension', '/api/users', '/a/b.', '/w', '/w/', '/a/b:1', '/a/b:x', '/a/b.rs:1:2:3']
WRAP = ['`{}`', '`{}', '{}`', '[t]({})', '[t](<{}>)', '[t](<{}', ']({})', ']({}', ']()', '](<>)', '``', '(`{}`)', '"{}"', "'{}'", '{} ', ' {}', '({})',
        '（{}）', '「{}」', '『{}』', '[{}]', '{{{}}}', ':{}', '：{}', 'x:{}', 'ab:{}', 'a:{}', '{},', '{}.', '{};', '{}:', '{}!', '{}?', '{}。', '{}、', '{})',
        '{}가', '{}를', '{}입니다.', '{}\n', '\n{}', '\t{}', '\u00a0{}', '\u3000{}', '\u2028{}', '{}\u00a0', '<{}>', '`{}\n`', 'a{}', '{}가나다.,)']
PROSE = ['고친 파일은 ', 'see ', '그리고 ', 'file: ', '\n', '  ', '이어서 ', 'and ', '']


def gen_reply(r, k=None):
    n = k if k is not None else r.randint(0, 6)
    parts = []
    for _ in range(n):
        parts.append(r.choice(PROSE) + r.choice(WRAP).format(r.choice(PATH_TEXT)))
    s = ' '.join(parts) if r.random() < 0.5 else ''.join(parts)
    return s


def gen_paths_cases(r, out):
    for w in (False, True):
        for p in PATH_TEXT + ['', '/', '//', '/ ', '/\ta', '/\u00a0a', '\\', '\\\\', '\\\\a', 'C:', 'C:\\', 'C:\\ ', 'C:\\\\', 'C:/', 'a:\\b', '1:\\b', 'C:\\a', '.', 'a.b',
                              '/a/b.rs/', '/a\\b.rs', '/a/b.R_S', '/a/b.r s', '/a/.', '/a/b.12345678901', '/a/b.1234567890', '/a/b.가', '/a/..', '/a/b..c']:
            out.append({'k': 'N', 'win': w, 'p': p})
    for t in PATH_TEXT:
        for wrap in WRAP:
            s = wrap.format(t)
            out.append({'k': 'P', 's': s})
            out.append({'k': 'Y', 's': s})
    for s in ['[t](<\n/a/b.rs>)', '[t](</a/b\n.rs>) `/c/d.rs`', '[t](</a/b.rs\n>)', '](<\n>)', '[t](<a\nb>) [u](/x/y.rs)', '[t](</a b/c.rs>)', '[t](</a/b.rs> )']:
        out.append({'k': 'P', 's': s})
        out.append({'k': 'W', 'win': False, 'work': '', 'reply': s, 'salt': 3, 'mix': [8, 1, 1, 0]})
    for _ in range(600):
        s = gen_reply(r)
        out.append({'k': 'P', 's': s})
        out.append({'k': 'Y', 's': s})
    for raw in ['/a/b.md가', '/a/b.md가나다', '/a/가', '가', '/a/b가나다.', '/가나다', '/a/b가a', '/a/b😀가', '/a/b.md', '', '/', '/a/b한', '/a/b힣', '/a/b힤', '/a/b\ud7a3'.replace('\ud7a3', '힣'),
                '/a/\uac00', '/a/\uabff', '/a/\ud7a4', '/a/b가.', '/a/b가가가가가']:
        out.append({'k': 'G', 's': raw})
    for _ in range(200):
        out.append({'k': 'G', 's': ''.join(r.choice('/ab.가나힣힤😀') for _ in range(r.randint(0, 8)))})


def gen_mention(r, out):
    mixes = [[4, 4, 1, 1], [1, 1, 1, 1], [8, 1, 1, 0], [1, 8, 1, 1], [2, 2, 2, 2], [6, 1, 0, 0]]
    for _ in range(900):
        out.append({'k': 'W', 'win': r.random() < 0.3, 'work': r.choice(['', '/w', '/a/b.rs', '/a', 'C:\\w']), 'reply': gen_reply(r, r.randint(1, 12)),
                    'salt': r.randrange(1000), 'mix': r.choice(mixes)})
    for n in (99, 100, 101, 150, 250):
        reply = ' '.join('`/f/dir%d/file%d.rs` /p/dir%d/g%d.md [l](/q/h%d.ts)' % (i, i, i, i, i) for i in range(n))
        for mix in ([1, 0, 0, 0], [8, 1, 1, 0]):
            out.append({'k': 'W', 'win': False, 'work': '', 'reply': reply, 'salt': n, 'mix': mix})
    out.append({'k': 'W', 'win': False, 'work': '', 'reply': '', 'salt': 1, 'mix': [1, 1, 1, 1]})


def gen_cases():
    r = random.Random(args.seed)
    out = []
    gen_scalars(r, out)
    gen_receipts(r, out)
    gen_received(r, out)
    gen_prune(r, out)
    gen_merge(r, out)
    gen_cross(r, out)
    gen_paths_cases(r, out)
    gen_mention(r, out)
    return out


# ---------------------------------------------------------------- judging
def run_node(lair, cases):
    (WORK / 'cases.json').write_text(json.dumps(cases))
    p = subprocess.run(['node', '--no-warnings', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return [x.split('\t') for x in p.stdout.split('\n')[:-1]]


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {COMMIT}')
    rows = run_node(lair, cases)
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(x[1] for x in rows) + '\n')
    expect = [x[0] for x in rows]
    kinds = {}
    for case in cases:
        kinds[case['k']] = kinds.get(case['k'], 0) + 1
    print(f'judge: {len(cases)} cases by kind {dict(sorted(kinds.items()))}')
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
        shutil.copy(HERE / 'form.pruv', out / 'form.pruv')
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
        for d in diffs[:12]:
            print('  DIFF', d[0], d[1], 'want', d[2][:100], 'got', d[3][:100], json.dumps(cases[d[1]], ensure_ascii=False)[:260])
        failed |= bool(diffs)
    return failed



# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('hold_above_one_way', [('return within(hold_key, own_key, platform) && !within(own_key, hold_key, platform);', 'return within(hold_key, own_key, platform);', 1)]),
    ('same_key_one_way', [('return !hold_above(key, slot_key, platform) && !hold_above(slot_key, key, platform);', 'return !hold_above(key, slot_key, platform);', 1)]),
    ('apply_only_swapped', [('  if apply_only {\n    return Some(Extra::Apply);', '  if !apply_only {\n    return Some(Extra::Apply);', 1)]),
    ('drop_off_by_one', [('  if kept + 1 > 20 {\n    return kept + 1 - 20;', '  if kept + 1 > 21 {\n    return kept + 1 - 21;', 1),
                         ('ensures kept + 1 <= 20 ==> result == 0', 'ensures kept + 1 <= 21 ==> result == 0', 1),
                         ('ensures kept + 1 > 20 ==> result == kept + 1 - 20', 'ensures kept + 1 > 21 ==> result == kept + 1 - 21', 1)]),
    ('id_len_35', [('if len(s) != 36 { return false; }', 'if len(s) != 35 { return false; }', 1)]),
    ('id_dash_24', [('i == 8 || i == 13 || i == 18 || i == 23', 'i == 8 || i == 13 || i == 18 || i == 24', 1)]),
    ('id_upper_f', [('(65 <= c && c <= 70)', '(65 <= c && c <= 69)', 1)]),
    ('receipt_text_not', [('if !string_eq(t, send_text) {', 'if string_eq(t, send_text) {', 1)]),
    ('receipt_ids_loose', [('if j >= len(send_ids) || !string_eq(vec_get::<String>(ids, i), vec_get::<String>(send_ids, j)) {', 'if j >= len(send_ids) {', 1)]),
    ('received_part_index', [('return Recv::Part(flat + p);', 'return Recv::Part(p);', 1)]),
    ('judge_prepared_inverted', [('if f.prepared_given && !f.prepared_same {', 'if f.prepared_given && f.prepared_same {', 1)]),
    ('judge_state_ignored', [('    if f.state_live {\n      return Verdict::Same;\n    }\n', '    return Verdict::Same;\n', 1)]),
    ('prune_keep_51', [('  if finished <= 50 {', '  if finished <= 51 {', 1)]),
    ('finished_keep_ignored', [('(len(delivered) > 0 && !string_eq(delivered, keep)) || dropped', '(len(delivered) > 0) || dropped', 1)]),
    ('merge_cap_51', [('    if len(out) >= 50 {\n      break;', '    if len(out) >= 51 {\n      break;', 1)]),
    ('joined_colon', [('    return 58;\n  }\n  return h[k - len(s) - 1];', '    return 59;\n  }\n  return h[k - len(s) - 1];', 1)]),
    ('unchanged_ignores_mine', [('let unchanged: bool = changed_no && len(mine) == 0 && no_files;', 'let unchanged: bool = changed_no && no_files;', 1)]),
    ('shaped_second_slash', [('c0 == 47 && n > 1 && p[1] != 47 && space_at(p, 1, n) == 0', 'c0 == 47 && n > 1 && p[1] != 46 && space_at(p, 1, n) == 0', 1)]),
    ('ext_11', [('if e == 0 || n - e < 1 || n - e > 10 {', 'if e == 0 || n - e < 1 || n - e > 11 {', 1)]),
    ('network_first_slash_only', [('(p[0] == 47 || p[0] == 92) && (p[1] == 47 || p[1] == 92)', '(p[0] == 47) && (p[1] == 47 || p[1] == 92)', 1)]),
    ('keep_missing_any', [('if found == Stat::Missing && !ext {', 'if found == Stat::Missing {', 1)]),
    ('decoded_unknown_used', [('  if found == Stat::File {\n    return Decoded::Use;', '  if found == Stat::File || found == Stat::Unknown {\n    return Decoded::Use;', 1)]),
    ('hangul_empty_ok', [('if e == n || e == 0 || !is_char_boundary(raw, e) {', 'if e == n || !is_char_boundary(raw, e) {', 1)]),
    ('hangul_low_edge', [('    return b >= 176 && b <= 191;', '    return b >= 177 && b <= 191;', 1)]),
    ('link_angle_newline', [('while k < n && reply[k] != 62 && reply[k] != 10\n          invariant j + 1 <= k', 'while k < n && reply[k] != 62\n          invariant j + 1 <= k', 1)]),
    ('plain_drive_ignored', [('if c == 47 && !drive_before(reply, i) {', 'if c == 47 {', 1)]),
    ('punct_ideographic', [('(t[k - 1] == 129 || t[k - 1] == 130 || t[k - 1] == 141 || t[k - 1] == 143)', '(t[k - 1] == 129 || t[k - 1] == 130 || t[k - 1] == 141)', 1)]),
    ('stop_comma', [('c == 40 || c == 41 || c == 44 {\n    return true;', 'c == 40 || c == 41 {\n    return true;', 1)]),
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
    hand_t = (HERE / 'hand' / 'runrec.rs').read_text()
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
