#!/usr/bin/env python3
"""LMAP-UM runner: generated cases (boundaries + random) judged by Node on the exact Lair lines of
src/backend/run-record.ts at fc7754176 (LMAP-O form; withinPath from path-compare.ts is the real one), hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of
root.pruv; the fn structure against hand; smoke perf cells (time, allocations, peak heap) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = Path(os.environ.get('RUNREC_WORK', HERE / 'work')).resolve()
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = 'fc7754176'
SRC = 'src/backend/run-record.ts'
SOURCE_HASHES = {
    SRC: '3f7fd1a7e1fe90f307bef548f32bd42c486e474728a4751f22d0ae22457d14a2',
    'src/backend/path-compare.ts': '787d093891684bea64f7589641d86920e3f384c9360df696af20e477176d3632',
    'src/backend/files.ts': 'e1b85cf53b815b3b66ea140013b535ddf0bd3daee880ccd88240ff2bea6990c8',
    'src/backend/requests/common.ts': '087ed24574e6e90557854ef9f787ff1b265e870adafcf084cde008727621e888',
    'src/backend/workspace.ts': '2ce745386389a9d7b7c2a76221f6d76e0798b46c1694ee0dffe3b4b3025896b1',
    'src/shared/file-types.ts': '05d60a3fe186e52be5a3bb9d66d378f6e09fe0404ff9ee9172d26d3fd364fb8c',
    'src/shared/session-run.ts': '96a97bcc283fac2e61a025543cb011c2a59df7560acecd62938a8e777a227f82',
}

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/run-record.ts and path-compare.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()
WORK.mkdir(exist_ok=True)
RUSTC = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
HOST_LIB = WORK / 'libdiscovery_host.rlib'


# ---------------------------------------------------------------- the Lair copy and the judge cuts
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in SOURCE_HASHES:
        p = subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_bytes(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of the Lair file."""
    for name, want in SOURCE_HASHES.items():
        got = hashlib.sha256((lair / name).read_bytes()).hexdigest()
        if got != want:
            raise ValueError(f'oracle SHA-256 mismatch for {name}: {got} != {want}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    cuts = json.loads(p.stdout)
    for name, piece in cuts:
        src = (lair / name).read_text().split('\n')
        lines = piece.split('\n')
        assert any(src[i:i + len(lines)] == lines for i in range(len(src))), f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(piece.split('\n')) for _, piece in cuts)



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
    def fixture(label, reply, **options):
        out.append(dict(k='W', label=label, win=False, work='', reply=reply, salt=1, mix=[1, 0, 0, 0], **options))
    def prefix(n):
        return ' '.join(f'`/w/file{i}.rs`' for i in range(n))
    for _ in range(900):
        out.append({'k': 'W', 'win': r.random() < 0.3, 'work': r.choice(['', '/w', '/a/b.rs', '/a', 'C:\\w']),
                    'reply': gen_reply(r, r.randint(1, 12)), 'salt': r.randrange(1000), 'mix': r.choice(mixes)})
    for n in (99, 100, 101, 150, 250):
        reply = ' '.join('`/f/dir%d/file%d.rs` /p/dir%d/g%d.md [l](/q/h%d.ts)' % (i, i, i, i, i) for i in range(n))
        for mix in ([1, 0, 0, 0], [8, 1, 1, 0]):
            out.append({'k': 'W', 'win': False, 'work': '', 'reply': reply, 'salt': n, 'mix': mix})
    for n in (99, 100, 101):
        fixture(f'quota-{n}', prefix(n) + ' `/ordinary.rs` `/photo.PNG` `/document.pdf` `/alias%2ers` /plain.pdf',
                stat={'/alias%2ers': 'M', '/alias.rs': 'F'})
    for n in (99, 100, 101, 199, 200, 201):
        links = ' '.join(f'`/failed{i}.PNG`' for i in range(n))
        plain = ' '.join(f'/plain{i}.pdf' for i in range(103))
        fixture(f'failed-links-{n}', prefix(100) + ' ' + links + ' ' + plain,
                stat={f'/failed{i}.PNG': 'D' if i % 2 else 'M' for i in range(n)})
    fixture('plain-raw-before-stripped', prefix(100) + ' /both.PDF가 /fallback.PNG는 /skip.rs가 /seen0.pdf `/seen0.pdf` /seen0.pdf',
            stat={'/fallback.PNG는': 'M'})
    fixture('alias-dedup-and-errors', prefix(100) + r' `/a%20b.txt` `/a%20b.txt` `/a b.txt` `/folder%2ePDF` `/unknown%2epdf` `/bad%00.pdf` `/not%2fdir` `/special.PDF` `/decode-to-network%2ex`',
            stat={'/a%20b.txt': 'M', '/folder%2ePDF': 'M', '/folder.PDF': 'D', '/unknown%2epdf': 'U',
                  '/bad%00.pdf': 'M', '/bad\0.pdf': 'U', '/not%2fdir': 'N', '/not/dir': 'N',
                  '/special.PDF': 'O', '/decode-to-network%2ex': 'M'},
            decode={'/decode-to-network%2ex': '//server/share/file.pdf'})
    out.append(dict(k='W', label='windows-network-and-work-alias', win=True, work=r'C:\work', salt=1, mix=[1,0,0,0],
                    reply=r'`c:/work` `C:\work\inside.PDF` `\\server\share\missing%20file.pdf` `D:\outside.PDF`',
                    stat={r'\\server\share\missing%20file.pdf': 'M'}, start=5, mtime=5))
    for label, work, start, no_folder in [
        ('timestamp-equality', '/w', 12.5, False), ('no-folder-recent-inside', '/w', 12.5, True),
        ('no-work-dir', '', 12.5, True), ('nan-start', '/w', 'NaN', False), ('infinite-start', '/w', '-Infinity', True),
    ]:
        out.append(dict(k='W', label=label, work=work, start=start, noFolder=no_folder, win=False, salt=1, mix=[1,0,0,0],
                        reply='`/w` `/w/inside.PDF` `/outside/equal.txt` `/outside/earlier.txt` `/outside/later.txt` `/outside/special.txt` /w/inside.PDF',
                        stat={'/w/inside.PDF': ['F', 12.5], '/outside/equal.txt': ['F', 12.5], '/outside/earlier.txt': ['F', 12.49],
                              '/outside/later.txt': ['F', 12.51], '/outside/special.txt': ['O', 12.5]}))
    fixture('empty-reply', '')
    for i in range(args.random):
        n = r.choice([0, 0, 0, 0, 0, 99, 100, 101]) if i % 37 == 0 else 0
        out.append({'k': 'W', 'seeded': True, 'win': r.random() < 0.3, 'work': r.choice(['', '/w', '/a/b.rs', '/a', 'C:\\w']),
                    'reply': prefix(n) + ' ' + gen_reply(r, r.randint(1, 12)), 'salt': r.randrange(1000), 'mix': r.choice(mixes),
                    'mtime': r.choice([0, 10, 10.5]), 'start': r.choice(['NaN', 'Infinity', 0, 10, 10.5]), 'noFolder': r.choice([False, True])})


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
    seeded = sum(bool(case.get('seeded')) for case in cases)
    print(f'judge: {len(cases)} cases ({len(cases) - seeded} controls, {seeded} added seeded) by kind {dict(sorted(kinds.items()))}')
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
    if not HOST_LIB.exists() or HOST_LIB.stat().st_mtime < (HERE / 'discovery_host.rs').stat().st_mtime:
        checked([RUSTC, '-O', '--edition', '2021', '--crate-type', 'rlib', str(HERE / 'discovery_host.rs'), '-o', str(HOST_LIB)])
    rust_extern = f'discovery_host={HOST_LIB}'
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend, '--rust-extern', rust_extern]
    extra = []
    if backend == 'llvm':
        ll = out / 'sol.ll'
        p = command(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=RUSTC)]
    else:
        p = command(a + ['--emit', 'rs', '-o', str(generated)])
        if p.returncode:
            return None, (p.stdout or p.stderr)
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand')))
    exe = out / 'runner'
    checked([RUSTC, '-O', '--edition', '2021', str(main), '-o', str(exe), '--extern', rust_extern, *extra])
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
    ('break_at_100', [('    if len(files) >= 100 {\n      if !(', '    if len(files) >= 100 { break; }\n    if len(files) >= 100 {\n      if !(', 1)]),
    ('reset_before_plain', [('  let plain: Vec<String> = plain_paths(reply);', '  extra = 0;\n  let plain: Vec<String> = plain_paths(reply);', 1)]),
    ('charge_only_success', [('      extra = extra + 1;\n      if extra > 100', '      if extra > 100', 1),
                             ('    if keep_found(found, has_extension(path)) && !contains_path(files, path) {', '    if keep_found(found, has_extension(path)) && !contains_path(files, path) {\n      if len(files) >= 100 { extra = extra + 1; }', 1),
                             ('if extra > 100 { continue; }','if extra >= 100 { continue; }',1)]),
    ('ignore_percent_eligibility', [('discovery_viewable(path) || find_byte(path, 37, 0, len(path)) < len(path)', 'discovery_viewable(path)', 1)]),
    ('raw_suffix_only', [('Some(path) => discovery_viewable(raw) || discovery_viewable(path),', 'Some(path) => discovery_viewable(raw),', 1)]),
    ('ignore_no_folder', [('(no_folder || !discovery_within(work, path))','!discovery_within(work, path)',1)]),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    results = []
    for backend in ('rust', 'llvm'):
        for name, edits in (MUTANTS if backend == 'rust' else MUTANTS[-6:]):
            m = src
            for old, new, count in edits:
                assert m.count(old) == count, (name, old, m.count(old))
                m = m.replace(old, new)
            tag = f'mut_{backend}_{name}'
            exe, err = build(backend, tag, m)
            if err:
                proof = re.search(r'"stage":\s*"verify"[^\n]*?"code":\s*"([\w/]+)"', err)
                status = f'rejected ({proof.group(1)})' if proof else f'ERROR ({err.strip()[:160]})'
            else:
                diffs, rerr = compare(exe, expect, lanes=('pruv',))
                if rerr:
                    status = f'ERROR ({rerr})'
                elif diffs:
                    fixed = next((d for d in diffs if cases[d[1]].get('label')), diffs[0])
                    label = cases[fixed[1]].get('label', f'case {fixed[1]}')
                    status = f'detected ({len(diffs)} cases, {label})'
                else:
                    status = 'SURVIVED'
            results.append({'backend': backend, 'mutant': name, 'status': status})
            print(f'rs/{backend} mutant {name}: {status}', flush=True)
            shutil.rmtree(WORK / tag, ignore_errors=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    killed = sum(1 for r in results if r['status'].startswith(('detected', 'rejected')))
    print(f'mutants: {killed}/{len(results)} killed')
    return killed != len(results)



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
PERF_CELLS = (
    'mention_M', 'mention_L', 'discovery_M', 'discovery_L', 'merge_M', 'prune_M', 'prune_L', 'cross_lines_M',
    'judge_send_tiny', 'mark_delivered_tiny', 'hold_above_tiny', 'receipt_tiny',
)


def sample_perf(exe, lane, cell):
    with subprocess.Popen([str(exe), 'perf', lane, cell], stdout=subprocess.PIPE, text=True) as child:
        output = child.stdout.read()
        _, status, usage = os.wait4(child.pid, 0)
        child.returncode = os.waitstatus_to_exitcode(status)
        if child.returncode:
            raise RuntimeError(f'{lane} {cell}: performance process exited {child.returncode}')
    ns, allocations, heap, rss, checksum = output.split()
    rss = int(rss) or usage.ru_maxrss * (1 if sys.platform == 'darwin' else 1024)
    return (float(ns), float(allocations), int(heap), rss), checksum


def run_perf():
    if args.rounds < 5:
        ap.error('performance requires at least five alternating rounds')
    rows = []
    for backend in ('rust', 'llvm'):
        exe, err = build_backend(backend)
        if err:
            raise RuntimeError(f'rs/{backend}: compile/verify failed: {err}')
        for cell in PERF_CELLS:
            samples = {'hand': [], 'pruv': []}
            checksums = set()
            for i in range(args.rounds):
                lanes = ('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')
                for lane in lanes:
                    sample, checksum = sample_perf(exe, lane, cell)
                    samples[lane].append(sample)
                    checksums.add(checksum)
            if len(checksums) != 1:
                raise RuntimeError(f'rs/{backend} {cell}: performance checksum mismatch')
            hand, pruv = [tuple(statistics.median(col) for col in zip(*samples[lane])) for lane in ('hand', 'pruv')]
            metrics = ', '.join(f'{h:g}/{p:g} {unit}' for h, p, unit in zip(
                hand, pruv, ('ns/call', 'allocs/call', 'peak heap bytes', 'max RSS bytes')))
            ratios = [p / h if h else (1.0 if not p else float('inf')) for h, p in zip(hand, pruv)]
            print(f'rs/{backend} {cell}: {metrics} hand/Pruv, ratios {", ".join(f"{x:.3f}" for x in ratios)}', flush=True)
            rows.append(dict(backend=backend, cell=cell, hand=hand, pruv=pruv, ratios=ratios, samples=samples))
    (WORK / 'perf.json').write_text(json.dumps(rows, indent=1))


failed = False
if args.only in (None, 'structure', 'perf'):
    failed |= run_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if not failed and args.only == 'perf':
    run_perf()
sys.exit(1 if failed else 0)
