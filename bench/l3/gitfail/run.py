#!/usr/bin/env python3
"""LMAP-UH runner: generated cases (boundaries + random) judged by Node on the exact Lair 18e452470 lines of
src/backend/git-changes.ts (commitFailure, pushFailure, stripUserInfo, remoteFailureCode, gitFailure, gitProblem, chunked,
chunkedPaths, decode, encodeLike, splitFields as whole functions; the readRepo quick check, target checks, glance head pick
and countOne line count as their exact lines inside small wrappers); hand Rust and Pruv compared on rs/rust and rs/llvm;
mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '18e452470'
SRC = 'src/backend/git-changes.ts'

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding src/backend/git-changes.ts at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()

# stand-ins for the imports the copied functions use (wire keys and WireError carry what the judge reads)
PREAMBLE = r'''const wire = (key: string) => ({ key });
class WireError extends Error { i18n: any; constructor(i18n: any, message: string) { super(message); this.i18n = i18n; } }
type WireText = any; type WireKey = string; type GitFailureCode = string; type ChangesResult = any;
interface GitResult { code: number; stdout: Buffer; stderr: string; overflow: boolean; timedOut?: boolean }
const BOM = Buffer.from([0xef, 0xbb, 0xbf]);
'''


def lair_text():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{SRC}'], capture_output=True, text=True, check=True).stdout


def lair_copy():
    lines = lair_text().split('\n')

    def at(prefix):
        hits = [i for i, l in enumerate(lines) if l.strip().startswith(prefix)]
        assert len(hits) == 1, (prefix, hits)
        return hits[0]

    def function(prefix):    # a top-level function: its first line to the first `}` at column 0
        i = at(prefix)
        j = lines.index('}', i)
        return '\n'.join(lines[i:j + 1])

    def exact(prefix, count=1):    # `count` lines from the one that starts with prefix, as they are (indent dropped)
        i = at(prefix)
        return '\n'.join(l.strip() for l in lines[i:i + count])

    parts = [function(p) for p in ('function commitFailure(', 'export function pushFailure(', 'export function stripUserInfo(',
                                   'function remoteFailureCode(', 'function gitFailure(', 'function gitProblem(', 'function chunked<T>(',
                                   'function chunkedPaths(', 'function decode(', 'function encodeLike(', 'function splitFields(')]
    quick = exact("const lines = quick.code === 0", 2)
    cond = exact("if (lines.length === 5 && lines[4] === ''", 2)
    name = exact("const name = quickRef === 'HEAD'")
    assert cond.endswith('{'), cond
    target = exact("const trimmed = path.endsWith('/')", 5)
    assert target.split('\n')[4].startswith('if (repo.folderRel && trimmed !== repo.folderRel'), target
    glance = exact("const head = raw.toString('utf8').split('\\0')")
    pick = exact("return { ...(head && head !== '(detached)' ? { branch: head } : {})")
    count = exact('const decoded = decode(work.bytes);', 3)
    assert count.split('\n')[1] == 'if (!decoded) { entry.binary = true; return; }', count
    body = '\n\n'.join(parts) + f'''

export {{ commitFailure, remoteFailureCode, gitFailure, gitProblem, chunked, chunkedPaths, decode, encodeLike, splitFields }};

// readRepo quick path (the realpath / relative after it stay on the host)
export function quickRepo(quick: any): any {{
{quick}
{cond}
{name}
return {{ top: quickTop, oid: quickOid, branch: name || null }};
}}
return null;
}}

// target checks (join / relative after them stay on the host)
export function target(repo: any, path: string): string {{
try {{
{target}
return 'Inside';
}} catch (e: any) {{ return e.i18n.key === 'wireWork.git.pathInvalid' ? 'Invalid' : e.i18n.key === 'wireWork.git.pathOutside' ? 'Outside' : 'ERR ' + e.message; }}
}}

// glance: the head pick ({pick.split('?')[0].strip()} ...)
export function glance(raw: Buffer): string | null {{
{glance}
return head && head !== '(detached)' ? head : null;
}}

// countOne: the line count of one small untracked file
export function countOne(bytes: Buffer): number | null {{
const work = {{ bytes }};
const entry: any = {{}};
const run = () => {{
{count}
entry.added = lines;
}};
run();
return entry.binary ? null : entry.added;
}}
'''
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    (dst / 'blocks_ts.ts').write_text(PREAMBLE + body)
    (dst / 'body.sha').write_text(hashlib.sha256(body.encode()).hexdigest())
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def bx(b):
    return 'x' + b.hex()


def fl(x):
    return '1' if x else '0'


PHRASES = ['Please tell me who you are', 'Author identity unknown', 'empty ident', 'gpg failed', 'failed to sign', 'error: cannot run gpg',
           'unmerged files', 'Committing is not possible', 'index.lock', 'index_lock', '[rejected]', 'non-fast-forward', 'fetch first',
           'Updates were rejected', 'Permission denied', 'Authentication failed', 'could not read Username', 'could not read Password',
           'terminal prompts disabled', 'Host key verification failed', 'REMOTE HOST IDENTIFICATION HAS CHANGED', 'publickey', '403', '401',
           'x401', '4013', '_403', '403.', 'HTTP 401:', '402', 'Could not resolve host', 'unable to access', 'Connection refused',
           'Connection timed out', 'Connection reset', 'Network is unreachable', 'Could not read from remote repository',
           'does not appear to be a git repository', 'unable to connect', 'dubious ownership', 'https://user:pw@host.example/x',
           'ssh://git@h/x', 'git@github.com:a/b', 'HTTPS://a@b@c/d', '1http://u@h', 'x://@', 'ſ', 'K', 'İ']
FILL = ['a', 'Z', ' ', ' ', '\n', '\n', '\r', '\t', '\v', '\f', 'é', '한', '😀', '\u00a0', '\u1680', '\u2000', '\u200a', '\u200b', '\u2028', '\u2029',
        '\u202f', '\u205f', '\u3000', '\ufeff', '\u0085', '@', '/', ':', '_', '4', '0', '1', '3', '.']
SPACES = [' ', '\t', '\n', '\r', '\v', '\f', '\u00a0', '\u1680', '\u2000', '\u2005', '\u200a', '\u2028', '\u2029', '\u202f', '\u205f', '\u3000', '\ufeff',
          '\u200b', '\u0085', '\u180e']


def flip(r, t):
    return ''.join(c.swapcase() if c.isascii() and r.random() < 0.3 else c for c in t)


def rand_err(r, n=None):
    out = []
    for _ in range(r.randint(0, 6) if n is None else n):
        x = r.random()
        if x < 0.4:
            p = r.choice(PHRASES)
            if r.random() < 0.2:
                p = p[:r.randint(0, len(p))]
            out.append(flip(r, p) if r.random() < 0.5 else p)
        elif x < 0.6:
            out.append(r.choice(SPACES) * r.randint(1, 3))
        else:
            out.append(''.join(r.choice(FILL) for _ in range(r.randint(1, 8))))
    return ''.join(out)


def long_text(r, units, tail='😀'):
    """text whose UTF-16 length lands around `units`, emoji placed near the cut points"""
    body = ''.join(r.choice(['a', 'é', '한', '😀', ' ', '\n']) for _ in range(units))
    return body + tail


def rand_bytes(r):
    pieces = [b'a', b'\n', b'\r', b'\r\n', b'\n\r', b'\x00', b'\xff', b'\xc3\xa9', b'\xed\x95\x9c', b'\xf0\x9f\x98\x80', b'\xed\xa0\x80',
              b'\xc0\xaf', b'\xef\xbb\xbf', b'\xc3', b' ', b'\xe2\x80\xa8']
    weights = [10, 6, 3, 5, 2, 1, 1, 2, 2, 1, 1, 1, 1, 1, 4, 1]
    b = b''.join(r.choices(pieces, weights)[0] for _ in range(r.randint(0, 12)))
    if r.random() < 0.2:
        b = b'\xef\xbb\xbf' + b
    return b


def gen_cases():
    r = random.Random(args.seed)
    cs = []
    add = cs.append
    # ---- commit / push / remote / gitFailure: every phrase alone, flipped, inside text, after spaces
    fixed = [''] + PHRASES + [flip(r, p) for p in PHRASES] + [' \n ' + p + ' \u3000' for p in PHRASES] + ['\u2028x\u2029', '\ufeff', '\u200b',
             '\u0085', 'a\u00a0', '\u180e', 'Updates were rejected; Permission denied', 'publickey 403 Could not resolve host',
             'index.lock unmerged files', 'INDEX.LOCK', 'x index.lock', 'gpg failed index.lock', '.git/index.lock exists', 'index.locked', 'empty ident gpg failed', 'Connection timed out 401']
    for t in fixed:
        for to in (False, True) if t in ('', 'index.lock') else (False,):
            add(dict(k='C', t=to, e=t))
            add(dict(k='P', t=to, e=t, c='git push -u origin main'))
            add(dict(k='R', t=to, e=t))
        add(dict(k='F', code='auth', e=t))
        add(dict(k='G', code=128, e=t, a='저장소를 확인'))
    for c in ['auth', 'host-key', 'network', 'timeout', 'rejected-non-ff', 'dirty', 'conflict', 'diverged', 'no-upstream', 'detached',
              'target-changed', 'overwrite-untracked', 'other']:
        add(dict(k='F', code=c, e='x https://me:tok@h/r'))
    # gitFailure / gitProblem cuts: 2000 / 300 UTF-16 units with a pair across the cut
    for extra in range(-3, 4):
        for e in ['a' * (2000 + extra), '😀' + 'a' * (1999 + extra), 'a' * (1999 + extra) + '😀', '😀' * (1000 + extra), 'é' * (2000 + extra),
                  'https://u:p@h/' + 'x' * (1990 + extra), ' \n' + '한' * (2000 + extra) + '\n ']:
            add(dict(k='F', code='other', e=e))
        for e in ['a' * (300 + extra), 'a' * (299 + extra) + '😀', '😀' * (150 + extra), 'a' * (300 + extra) + '\nnext', '한' * (300 + extra),
                  '\u3000x' + 'b' * (298 + extra) + '😀z']:
            add(dict(k='G', code=1, e=e, a='목록을 읽'))
    for code in (-1, 0, 1, 128, 255, 2 ** 31):
        add(dict(k='G', code=code, e=' \n\t', a='푸시'))
    for e in ['\n\nfatal: x', 'fatal: one\nfatal: two', 'warn\r\nnext', 'dubious ownership\nindex.lock', 'DUBIOUS OWNERSHIP', 'Index.lock']:
        add(dict(k='G', code=2, e=e, a=''))
    # ---- chunked
    for size in (0, 1, 2, 3, 100):
        for mx in ('inf', 0, 1, 5, 10):
            for w in ([], [0], [5], [11], [5, 5], [5, 6], [10, 0, 0], [3, 3, 3, 3], [11, 1, 11, 0, 9], [2 ** 50, 2 ** 50]):
                add(dict(k='K', size=size, max=mx, w=w))
    # ---- chunkedPaths: 100-count and 20000-weight boundaries
    for n, ln in ((100, 1), (101, 1), (200, 0), (80, 249), (81, 249), (79, 250), (100, 199), (101, 199), (2, 19999), (2, 20000), (3, 30000), (1, 0)):
        add(dict(k='H', p=['p' * ln] * n))
    add(dict(k='H', p=[]))
    add(dict(k='H', p=['😀' * 5000, '😀' * 4999, 'a', '😀' * 10000, 'b']))
    add(dict(k='H', p=['한' * 9999, 'x', 'é' * 19998, 'y']))
    # ---- decode / countOne / encodeLike
    fixed_b = [b'', b'\n', b'\r', b'\r\n', b'a\nb', b'a\r\nb\r\n', b'a\r\nb\n', b'a\rb', b'\xef\xbb\xbf', b'\xef\xbb\xbfa\r\n', b'\xef\xbb\xbf\n',
               b'\x00', b'a' * 7999 + b'\x00', b'a' * 8000 + b'\x00', b'a' * 8000 + b'\x00\r\n', b'\xff', b'\xed\xa0\x80', b'\xc0\xaf', b'\xf4\x90\x80\x80',
               b'\xe2\x80\xa8', b'x\n\n', b'\n\r', b'\r\r\n', b'\xef\xbb', b'\xef\xbb\xbf\r', b'\xf0\x9f\x98']
    for b in fixed_b:
        add(dict(k='D', b=b))
        add(dict(k='L', b=b))
        for t in ('', 'a\nb', 'a\r\nb\n', '\n', '\r\n\n', 'x\r', '한\n😀'):
            add(dict(k='E', b=b, t=t))
    # ---- splitFields
    for line in ('', ' ', 'a', 'a b', 'a  b', ' a b ', 'M 100644 100644 abc def\tpath with spaces', '한 😀 é', 'a b c d e f'):
        for count in (0, 1, 2, 3, 4, 8):
            add(dict(k='S', l=line, c=count))
    # ---- readRepo quick path
    oid40, oid64 = 'a' * 40, '0123456789abcdef' * 4
    quicks = []
    for top in ('/repo', '', '/r e/😀'):
        for inside in ('true', 'false', 'True', ''):
            for oid in (oid40, oid64, 'a' * 39, 'a' * 65, 'A' * 40, 'g' * 40, ''):
                for ref in ('HEAD', 'refs/heads/main', 'refs/heads/', 'refs/heads/a/b', 'refs/tags/v1', '', 'head', 'HEAD\r'):
                    quicks.append(f'{top}\n{inside}\n{oid}\n{ref}\n')
    for q in quicks:
        if not q.startswith('/repo\n') and r.random() < 0.6:
            continue
        add(dict(k='Q', code=0, o=q))
    for q in ['/r\ntrue\n' + oid40 + '\nHEAD', '/r\ntrue\n' + oid40 + '\nHEAD\n\n', '/r\ntrue\n' + oid40 + '\nHEAD\nx', '\n\n\n\n', '/r\ntrue\n' + oid40 + '\n', '']:
        add(dict(k='Q', code=0, o=q))
    add(dict(k='Q', code=1, o='/r\ntrue\n' + oid40 + '\nHEAD\n'))
    add(dict(k='Q', code=128, o=''))
    # ---- target
    paths = ['', '/', 'a', 'a/', 'a//', 'a//b', '/a', './a', 'a/.', 'a/..', '..', '...', '.a', 'a/.b', '.git', '.git/', '.git/x', '.GIT/x', '.Git', '.gitx',
             'x/.git', 'a\\b', 'a\x00b', 'ab', 'ab/c', 'a/b', 'a/b/c', 'a/bc', 'é/😀', 'a' * 4096, 'a' * 4097, 'a' * 4096 + '/', '😀' * 2048, '😀' * 2048 + 'a',
             'a/' * 2048, 'b' * 4095 + 'é']
    for p in paths:
        for f in ('', 'a', 'a/b', 'ab', 'é'):
            add(dict(k='T', p=p, f=f))
    # ---- glance
    for raw in ['', '# branch.head main', '# branch.oid x\x00# branch.head main\x00', '# branch.head \x00# branch.head dev', '# branch.head (detached)\x00# branch.head x',
                '# branch.head a\nb\x00# branch.head c', '# branch.head a\u2028\x00# branch.head d', '# branch.head a\r', '# branch.headx\x00 # branch.head y',
                '# branch.head 😀 x', '1 .M N... \x00# branch.head  ', '# Branch.head m', '# branch.head (detached)', '# branch.head (detached)x',
                '\x00\x00# branch.head z\x00']:
        add(dict(k='B', r=raw))
    # ---- random
    for _ in range(args.random):
        x = r.random()
        e = rand_err(r)
        if x < 0.12:
            add(dict(k='C', t=r.random() < 0.1, e=e))
        elif x < 0.24:
            add(dict(k='P', t=r.random() < 0.1, e=e, c=rand_err(r, 1)))
        elif x < 0.36:
            add(dict(k='R', t=r.random() < 0.1, e=e))
        elif x < 0.44:
            add(dict(k='F', code=r.choice(['auth', 'other', 'network']), e=e if r.random() < 0.7 else long_text(r, r.randint(1990, 2010))))
        elif x < 0.54:
            add(dict(k='G', code=r.randint(-2, 300), e=e if r.random() < 0.7 else long_text(r, r.randint(290, 310)), a=rand_err(r, 1)))
        elif x < 0.60:
            add(dict(k='K', size=r.randint(0, 5), max=r.choice(['inf', r.randint(0, 30)]), w=[r.randint(0, 12) for _ in range(r.randint(0, 12))]))
        elif x < 0.64:
            add(dict(k='H', p=[''.join(r.choice(['a', 'é', '😀', '/']) for _ in range(r.choice([0, 1, 50, 199, 250, 400, 5000]))) for _ in range(r.randint(0, 150))]))
        elif x < 0.72:
            add(dict(k='D', b=rand_bytes(r)))
        elif x < 0.78:
            add(dict(k='L', b=rand_bytes(r)))
        elif x < 0.84:
            add(dict(k='E', b=rand_bytes(r), t=''.join(r.choice(['a', '\n', '\r', '\r\n', '한', '😀']) for _ in range(r.randint(0, 10)))))
        elif x < 0.88:
            add(dict(k='S', l=''.join(r.choice(['a', ' ', ' ', '\t', '한', '😀']) for _ in range(r.randint(0, 10))), c=r.randint(0, 5)))
        elif x < 0.92:
            if r.random() < 0.5:
                top = r.choice(['/r', '/a b/c', '/😀/한', 'C:/w', '/x\r', ' '])
                oid = ''.join(r.choice('0123456789abcdef') for _ in range(r.choice([40, 40, 64, 41, 63])))
                ref = r.choice(['HEAD', 'refs/heads/', 'refs/heads/' + r.choice(['main', 'a/b', '한', 'x y', '😀', 'HEAD'])])
                add(dict(k='Q', code=0, o=f'{top}\ntrue\n{oid}\n{ref}\n'))
                continue
            add(dict(k='Q', code=r.choice([0, 0, 0, 1]), o=r.choice(quicks) if r.random() < 0.7 else ''.join(r.choice(['/r', '\n', 'true', oid40, 'HEAD', 'refs/heads/', 'x']) for _ in range(r.randint(0, 9)))))
        elif x < 0.96:
            add(dict(k='T', p=''.join(r.choice(['a', '/', '.', '..', '.git', '.GIT', '\\', 'é', '😀', '\x00']) for _ in range(r.randint(0, 6))), f=r.choice(['', 'a', 'a/b', '.', 'é'])))
        else:
            add(dict(k='B', r=''.join(r.choice(['# branch.head ', 'main', '\x00', '\n', '(detached)', ' ', '\u2029', '# branch.oid ']) for _ in range(r.randint(0, 6)))))
    return cs


def harness_line(c):
    k = c['k']
    if k == 'C':
        return f"C {fl(c['t'])} {hx(c['e'])}"
    if k == 'P':
        return f"P {fl(c['t'])} {hx(c['e'])} {hx(c['c'])}"
    if k == 'R':
        return f"R {fl(c['t'])} {hx(c['e'])}"
    if k == 'F':
        return f"F {c['code']} {hx(c['e'])}"
    if k == 'G':
        return f"G {c['code']} {hx(c['e'])} {hx(c['a'])}"
    if k == 'K':
        return f"K {c['size']} {c['max']} {len(c['w'])} " + ' '.join(map(str, c['w']))
    if k == 'H':
        return f"H {len(c['p'])} " + ' '.join(hx(p) for p in c['p'])
    if k in ('D', 'L'):
        return f"{k} {bx(c['b'])}"
    if k == 'E':
        return f"E {bx(c['b'])} {hx(c['t'])}"
    if k == 'S':
        return f"S {hx(c['l'])} {c['c']}"
    if k == 'Q':
        return f"Q {c['code']} {hx(c['o'])}"
    if k == 'T':
        return f"T {hx(c['p'])} {hx(c['f'])}"
    if k == 'B':
        return f"B {hx(c['r'])}"
    raise ValueError(k)


def judge_case(c):
    c = dict(c)
    for key in ('b',):
        if key in c:
            c[key] = c[key].hex()
    return c


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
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
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/gitfail.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    lair = lair_copy()
    (WORK / 'cases.json').write_text(json.dumps([judge_case(c) for c in cases]))
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    for cs, e in zip(cases, expect):
        cs['line'] = harness_line(cs)
        cs['want'] = e
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    return [(i, c['k'], c['want'][:90], r[0][:90]) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'trim_no_nbsp': ("  if c == 194 && k + 1 < hi && t[k + 1] == 160 {\n    return 2;", "  if c == 194 && k + 1 < hi && t[k + 1] == 161 {\n    return 2;"),
    'trim_no_3000': ("      || (c == 227 && d == 128 && e == 128)\n", ""),
    'trim_hi_kept': ("    hi = hi - width;\n", "    break;\n"),
    'commit_timeout_late': ("  if timed_out {\n    why = CommitWhy::Timeout;\n  } else if has_ci(t, \"please", "  if false {\n    why = CommitWhy::Timeout;\n  } else if has_ci(t, \"please"),
    'commit_no_empty_ident': ('|| has_ci(t, "empty ident")', ''),
    'commit_gpg_text': ('has_ci(t, "error: cannot run gpg")', 'has_ci(t, "error: cannot run  gpg")'),
    'commit_unmerged_2': ('|| has_ci(t, "committing is not possible")', ''),
    'commit_lock_ci': ('  } else if has(t, "index.lock") {\n    why = CommitWhy::IndexLock;', '  } else if has_ci(t, "index.lock") {\n    why = CommitWhy::IndexLock;'),
    'commit_untrimmed': ('return CommitFail { why: why, output: string_from(t) };', 'return CommitFail { why: why, output: string_from(stderr) };'),
    'push_rejected_first': ("  } else if rejected(t) {\n    why = PushWhy::Rejected;", "  } else if false {\n    why = PushWhy::Rejected;"),
    'push_no_401': ('|| has(t, "403") || has(t, "401")', '|| has(t, "403")'),
    'push_host_key': ('auth_common(t) || has_ci(t, "host key verification failed") ||', 'auth_common(t) ||'),
    'push_terminal_cmd': ('    terminal = string_from("git pull");', '    terminal = string_from(command);'),
    'push_net_remote_repo': ('|| has_ci(t, "could not read from remote repository") {\n    why = PushWhy::Network;', ' {\n    why = PushWhy::Network;'),
    'rejected_fetch_first': ('|| has_ci(t, "fetch first")', ''),
    'auth_password': ('|| has_ci(t, "could not read password")', ''),
    'remote_hostkey_after_auth': ("  if has_ci(stderr, \"host key verification failed\") || has_ci(stderr, \"remote host identification has changed\") {\n    return Code::HostKey;\n  }\n", ""),
    'word_b_left': ("&& (i == 0 || !is_word(t[i - 1]))", ""),
    'word_b_right': ("&& (i + 3 == n || !is_word(t[i + 3]))", ""),
    'only_403': ("(t[i + 2] == 49 || t[i + 2] == 51)", "(t[i + 2] == 51)"),
    'remote_reset': ('|| has_ci(stderr, "connection reset")', ''),
    'remote_unable_connect': ('|| has_ci(stderr, "unable to connect")', ''),
    'failure_tail_1999': ("let start: i64 = tail_start(stripped, 2000);", "let start: i64 = tail_start(stripped, 1999);"),
    'failure_no_strip': ("let stripped: String = strip_user_info(trimmed(stderr));", "let stripped: String = string_from(trimmed(stderr));"),
    'tail_pair_one': ("  if b >= 240 {\n    return 2;\n  }\n  return 1;", "  return 1;"),
    'strip_keeps_last_at': ("    if t[j] == 64 {\n      at = j;\n    }", "    if t[j] == 64 && at == -1 {\n      at = j;\n    }"),
    'problem_lock_late': ("  if has(text, \"index.lock\") {\n    return Problem::IndexLock;\n  }\n", ""),
    'problem_dubious_case': ('if has_ci(text, "dubious ownership") {', 'if has(text, "dubious ownership") {'),
    'problem_line_301': ("let h: i64 = head_end(text, end, 300);", "let h: i64 = head_end(text, end, 301);"),
    'problem_whole_text': ("  while end < len(text) && text[end] != 10\n", "  while end < len(text) && text[end] != 0\n"),
    'problem_code_text': ('"종료 코드 "', '"종료코드 "'),
    'chunk_size_gt': ("if count > 0 && (count >= size ||", "if count > 0 && (count > size ||"),
    'chunk_weight_ge': ("|| w > max_weight - weight)", "|| w >= max_weight - weight)"),
    'chunk_tail_lost': ("  if count > 0 {\n    ends = vec_push::<usize>(move ends, len(weights));", "  if count > 1 {\n    ends = vec_push::<usize>(move ends, len(weights));"),
    'paths_count_101': ("(i - start >= 100 ||", "(i - start >= 101 ||"),
    'paths_no_plus_one': ("len(vec_get::<String>(paths, i))) + 1;", "len(vec_get::<String>(paths, i)));"),
    'paths_bytes_not_units': ("    if !is_cont(t[i]) {\n      u = u + lead_units(t[i]);\n    }", "    u = u + 1;"),
    'nul_window_8001': ("while i < len(bytes) && i < 8000", "while i < len(bytes) && i < 7999"),
    'nul_ignored': ("    if bytes[i] == 0 {\n      return false;\n    }", ""),
    'utf8_unchecked': ("  return utf8_valid(bytes);\n}", "  return true;\n}"),
    'eol_lone_cr_ok': ("if b.cr > 0 || (b.crlf > 0 && b.lf > 0) {", "if (b.crlf > 0 && b.lf > 0) {"),
    'eol_crlf_pair_off': ("        crlf = crlf + 1;\n        i = i + 1;", "        crlf = crlf + 1;"),
    'encode_bom_lost': ("return Encoded { bom: has_bom(before), body: move body };", "return Encoded { bom: false, body: move body };"),
    'encode_crlf_doubled': ("    if text[i] == 10 && (i == 0 || text[i - 1] != 13) {\n      body", "    if text[i] == 10 {\n      body"),
    'encode_mixed_converts': ("Some(e) => { crlf = e == Eol::Crlf; },", "Some(e) => { crlf = e != Eol::Lf; },"),
    'lines_bom_counted': ("  if has_bom(bytes) {\n    from = 3;\n  }", ""),
    'lines_final_break': ("if last == 10 || last == 13 {", "if last == 10 {"),
    'fields_count_off': ("let mut k: usize = 1;", "let mut k: usize = 0;"),
    'fields_skip_space': ("    start = at + 1;\n    k = k + 1;", "    start = at;\n    k = k + 1;"),
    'quick_top_empty_ok': ("if e0 == 0 || !(e1 - e0 - 1 == 4", "if !(e1 - e0 - 1 == 4"),
    'quick_oid_upper': ("(t[i] >= 97 && t[i] <= 102)", "(t[i] >= 97 && t[i] <= 102) || (t[i] >= 65 && t[i] <= 70)"),
    'quick_oid_65': ("if b - a < 40 || b - a > 64 {", "if b - a < 40 || b - a > 65 {"),
    'quick_trailing': ("if e3 + 1 != n { return None; }", "if e3 == n { return None; }"),
    'quick_refs_tags': ('eq_at(stdout, r, "refs/heads/")', 'eq_at(stdout, r, "refs/")'),
    'quick_empty_branch': ("    if e3 - r > 11 {\n      branch", "    if e3 - r >= 11 {\n      branch"),
    'target_slash_kept': ("  if n > 0 && path[n - 1] == 47 {\n    n = n - 1;\n  }", ""),
    'target_4097': ("units_of(path, n) > 4096", "units_of(path, n) > 4097"),
    'target_dotdot_ok': ("|| (b - a == 2 && t[a] == 46 && t[a + 1] == 46)", ""),
    'target_git_cs': ('eq_ci(path, 0, ".git")', 'eq_at(path, 0, ".git")'),
    'target_backslash': ("path[i] == 0 || path[i] == 92", "path[i] == 0"),
    'target_prefix_no_slash': ("&& eq_at(path, 0, folder_rel) && path[f] == 47)", "&& eq_at(path, 0, folder_rel))"),
    'glance_detached_kept': ("if b - h == 10 && eq_at(t, h, \"(detached)\") {", "if false {"),
    'glance_2028_ok': ("(t[i + 2] == 168 || t[i + 2] == 169)", "(t[i + 2] == 168)"),
    'glance_last_record': ("  if head_of(raw, a, n) {\n    return head_name(raw, a + 14, n);\n  }\n", ""),
    'glance_empty_head': ("if b - a <= 14 || !eq_at(t, a, \"# branch.head \")", "if b - a < 14 || !eq_at(t, a, \"# branch.head \")"),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    killed = 0
    tried = 0
    pick = os.environ.get('MUTANTS_ONLY')    # comma list: rerun a few after an edit
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        if pick and name not in pick.split(','):
            continue
        tried += 1
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            killed += 1
            continue
        try:
            hits = len(diffs(exe, 'pruv', cases))
            how = 'detected (%d cases)' % hits if hits else 'SURVIVED'
        except RuntimeError as err:    # a contract panic in the runner is a kill too
            hits = 1
            how = 'detected (runner panic: %s)' % re.sub(r'\s+', ' ', err.args[0].split('panicked at')[-1])[:110]
        print(f'mutant {name}: {how}', flush=True)
        killed += hits > 0
        failed |= hits == 0
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
    print(f'mutants: {killed}/{tried} killed')
    return failed


# the copied pieces (bench/l3/gitremote stripUserInfo, bench/l3/ccsettings JS trim) are private in both files
def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)(?:<[^>]*>)?\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take|inout) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{(.*)\}\s*$', src, re.M):
            if kind == 'struct':
                fields = re.findall(r'(?:pub )?(\w+)\s*:', body)
            else:
                fields = [v.split('(')[0].split('{')[0].strip() for v in re.split(r',(?![^({]*[)}])', body) if v.strip()]
            types.append((kind, name, fields))
        return fns, sorted(types)
    h, p = shapes('hand/gitfail.rs'), shapes('root.pruv')
    # P11: Pruv's encode_like returns Encoded { bom, body } where the hand returns Vec<u8>; the type exists only in Pruv
    p = (p[0], [t for t in p[1] if t[1] != 'Encoded'])
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
        else:
            print('  lengths', len(h[0]), len(p[0]), len(h[1]), len(p[1]))
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    cells = [('commit_M', 'QC 2000', 2000), ('commit_L', 'QC 20000', 200), ('push_M', 'QP 2000', 2000), ('push_L', 'QP 20000', 200),
             ('remote_M', 'QR 2000', 2000), ('remote_L', 'QR 20000', 200), ('git_failure_M', 'QF 200000', 20),
             ('chunked_paths_M', 'QH 20000', 20), ('chunked_paths_L', 'QH 200000', 3), ('decode_eol_M', 'QD 1000000', 10),
             ('decode_eol_L', 'QD 16000000', 2), ('split_fields_M', 'QS 20000', 20), ('git_problem_tiny', 'QG', 200000)]
    return [(name, {'line': line}, n) for name, line, n in cells]


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, cs, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [cs['line']], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:6], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
