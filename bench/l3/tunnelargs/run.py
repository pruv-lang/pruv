"""LMAP-U runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm; structure check against the hand; mutants of root.pruv; perf smoke (M/L, time
and memory) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--k N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
ROUTE = 'src/remote/cloudflare-route.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--k', type=int, default=5, help='alternating perf repetitions per cell')
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {ROUTE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged line ranges, by number and sha256 (lines joined by newline).
RANGES = [
    (44, 47, '7b6fb13feb7bfa789140c0569fb60bbd4858ba04e666fcf8298cd8f32bfe7237'),
    (49, 52, '8bfa090a6cba122067e6c0eaf9f4d79ccfe7d2b6390cacddfebc3de92b71ead3'),
    (55, 65, '21c8bbc6e90e045db36da032e56b8f56e3d9f8d9d1acc815e7bf6481b6028971'),
    (71, 71, 'cb37879223d4b74e4eca8a07476e6a1a52ad80e7624cb33807fa02e34b114350'),
    (73, 75, '7b44768c50caa6c1a38adce470a2fb835fda93e15a1ab8aa2e59660d29b30664'),
    (77, 79, '56df799ceab422efbe02a579d853ec3350121c49b6be24ba4af257f6d58493cc'),
    (81, 83, '0d4202bc0a8a1ffd236a6c634005cdf029dcf830fe5cbcad3437916069496873'),
    (86, 88, '89a5ba3f1c2aca797779154591efe70e773d738274f9ed756793ddd0b463ef23'),
    (91, 93, '101ab78d6f3a5f61cc925911c08226f76299446730c125a1b8ed6a4f817078f7'),
    (117, 120, '03ecf043f78cb366837035ef2c1d28e1a940ebef7c16035c4d0b1ff59ae8beb5'),
    (228, 228, 'ea815cc4a11405ef82d65cde441bbf1252e0f7a30f6003806884b19c2fa24523'),
    (259, 259, '891b3958d2ab8021d8295dffe4bf740a321e9ac9e9a83252e8b37582cfa75f7e'),
    (262, 262, '624675aa72e7e8e92417c2c1706fa175cc1ab928773f006960af1461e30e712f'),
    (265, 269, '4904c84f12285ac7516192db4d752e3a71e4e5893b46fba09ec517d97a26e86f'),
    (282, 288, '39cc76616f7a57efa9d6acd90be82a674aa24e4b2758704b71871a43c83a9a95'),
    (290, 290, 'bd4634520392872391047c138735ccec23dfc33df58d74bdc307d69ae6d27a61'),
]
# spec copy: JS-syntax regex edits with their hit counts. KD-1 ASCII `\s` / trim, KD-2 ASCII toLowerCase, KD-3 BigInt
# version parts. A `\s` inside a character class gets the members without brackets.
WS_MEMBERS = r'\t\n\v\f\r '
ASCII_WS = f'[{WS_MEMBERS}]'
SPEC_REGEX = [
    (r'(\[\^)\\s', lambda m: m.group(1) + WS_MEMBERS, 1),
    (r'\\s', lambda m: ASCII_WS, 1),
    (r'\.trim\(\)', lambda m: f".replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')", 1),
    (r'\bNumber\(', lambda m: 'BigInt(', 3),
    (r'\.toLowerCase\(\)', lambda m: ".replace(/[A-Z]+/g, u => u.toLowerCase())", 3),
]


# ---------------------------------------------------------------- cases
def lair_copy():
    # route.ts: the judged ranges at LAIR_COMMIT (git show, or --lair-copy); spec.ts: route.ts with SPEC_REGEX.
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / ROUTE).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{ROUTE}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    out, count = [], 0
    for a, b, h in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (a, b)
        out.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges of {ROUTE} match {LAIR_COMMIT} (number, hash)')
    s = '\n'.join(out) + '\n'
    (dst / 'route.ts').write_text(s)
    for pat, new, hits in SPEC_REGEX:
        s, n = re.subn(pat, new, s)
        assert n == hits, (pat, n)
    (dst / 'spec.ts').write_text(s)
    return dst


UWS = ['\u00a0', '\u2003', '\u3000', '\ufeff', '\u2028', '\u1680']    # JS \s / trim, not ASCII (KD-1)
WS = [' ', '\t', '\n', '\v', '\f', '\r', '  ', ' \t ']
ULOW = ['\u0130', '\u212a', '\u00c9', '\u0399', 'K']                    # toLowerCase outside ASCII (KD-2)
PORTS = [-(2 ** 53 - 1), -1, 0, 1, 80, 443, 2000, 20241, 65535, 65536, 2 ** 31, 2 ** 53 - 1]
LOGIN = 'https://dash.cloudflare.com/argotunnel'


def hx(s):
    return s.encode('utf-8').hex()


def rand_word(r, alpha='abcAZ09 ./-_:"\'<>', n=None):
    n = r.randint(0, 12) if n is None else n
    w = ''.join(r.choice(alpha) for _ in range(n))
    if r.random() < 0.1:
        w += r.choice(['é', '😀', '\u00a0', '\t', '\n', 'İ'])
    return w


def rand_version_text(r):
    head = r.choice(['', 'cloudflared ', 'x', 'version', 'Version ', 'VERSION:', 'versio', 'versionversion'])
    word = r.choice(['version', 'VERSION', 'Version', 'vErSiOn', 'versioN', 'versio n', 'ver', 'version'])
    sep = r.choice(WS + [''] + ([r.choice(UWS)] if r.random() < 0.2 else []))
    parts = [str(r.choice([0, 1, 9, 10, 2026, r.randint(0, 99999)])) for _ in range(r.randint(1, 4))]
    if r.random() < 0.2:
        parts[r.randrange(len(parts))] = r.choice(['', 'a', '٣', '1a', '.'])
    tail = r.choice(['', ' (built 2026-10-01-1234 UTC)', '\n', '.', 'x', ' version 9.9.9'])
    t = head + word + sep + '.'.join(parts) + tail
    if r.random() < 0.2:
        t = rand_word(r) + t
    return t


def rand_login_text(r):
    k = r.random()
    pre = r.choice(['', 'open: ', 'x', '"', '<', LOGIN[:-1], 'https://dash.cloudflare.com/argo'])
    url = LOGIN if k < 0.8 else r.choice(['HTTPS://dash.cloudflare.com/argotunnel', 'https://dash.cloudflare.com/argotunne',
                                           'http://dash.cloudflare.com/argotunnel', 'https://dash-cloudflare.com/argotunnel'])
    q = ''.join(r.choice('?=&%aZ09/._-~:+') for _ in range(r.randint(0, 30)))
    if r.random() < 0.2:
        q += r.choice(['é', '😀', 'İ'])
    stop = r.choice(WS + ['"', "'", '<', '>', '']) if r.random() < 0.9 else r.choice(UWS)
    t = pre + url + q + stop + r.choice(['', 'rest', LOGIN + '?second', 'x y'])
    return t


VERSIONS = ['1.2.3', '1.2.4', '1.3.0', '2.0.0', '0.0.0', '2026.10.7', '2026.9.30', '2026.10.07', '01.2.3', '1.2.03',
            ' 1.2.3', '1.2.3 ', '\t1.2.3\n', '\v1.2.3\f', '1.2', '1.2.3.4', '1..3', '.1.2', '1.2.', 'a.b.c', '', ' ',
            '1.2.3x', '+1.2.3', '-1.2.3', '1 .2.3', '\u00a01.2.3', '1.2.3\u3000', '\ufeff2.0.0',
            '9007199254740993.0.0', '9007199254740992.0.0', '9007199254740991.0.0', '9999999999999999.0.0',
            '0.9007199254740993.0', '0.0.9007199254740993', '0.0.9007199254740992', '1.2.3' + ' ' * 15, '٣.2.3']


def rand_version(r):
    k = r.random()
    if k < 0.6:
        v = '.'.join(str(r.choice([0, 1, 2, 9, 10, 11, r.randint(0, 3000)])) for _ in range(3))
    elif k < 0.8:
        v = r.choice(VERSIONS)
    else:
        v = '.'.join(str(r.randint(0, 10 ** r.randint(1, 15))) for _ in range(r.choice([2, 3, 3, 4])))
    if r.random() < 0.15:
        v = r.choice(WS) + v
    if r.random() < 0.15:
        v = v + r.choice(WS + UWS)
    if len(v.encode()) > 20:
        v = v[:20]
        while len(v.encode()) > 20:
            v = v[:-1]
    return v


def rand_name(r):
    k = r.random()
    if k < 0.6:
        labels = []
        for _ in range(r.randint(1, 4)):
            n = r.choice([1, 2, 3, 8, 62, 63, 64, r.randint(1, 20)])
            lab = ''.join(r.choice('abcxyz019-') for _ in range(n))
            if r.random() < 0.6 and n:
                lab = r.choice('ab9') + lab[1:]
                lab = lab[:-1] + r.choice('z0c') if len(lab) > 1 else lab
            if r.random() < 0.1:
                p = r.randrange(len(lab))
                lab = lab[:p] + r.choice(['A', 'Z', '_', ' ', 'é', '😀'] + ULOW) + lab[p + 1:]
            labels.append(lab)
        v = '.'.join(labels)
        if r.random() < 0.1:
            v = r.choice(['-', '.', '']) + v + r.choice(['', '.', '-'])
        return v
    if k < 0.75:
        n = r.choice([252, 253, 254, 255])
        return ('a' * 62 + 'b.') * 4 + 'c' * (n - 4 * 64) if n > 256 else (('a' * 62 + 'b.') * 4)[:n - 1] + 'c'
    if k < 0.85:
        return r.choice(['', 'a', 'ab', 'a.b', 'A.b', 'a.B', '.ab', 'ab.', 'a..b', '-a.b', 'a-.b', 'a.b-', 'é.b',
                         'xn--d1a.com', '1.2', 'a_b.c', 'a b.c', 'lair-pc-abcd.example.com', '0.0', '-', '--',
                         'a' * 63, 'a' * 64, 'a' * 63 + '.b', 'a' * 64 + '.b'])
    return ''.join(r.choice('abcABCxyzXYZ0189-._ ') + (r.choice(ULOW + ['é', '😀']) if r.random() < 0.05 else '')
                   for _ in range(r.randint(0, 40)))


COMPUTERS = ['', 'MacBook-Pro.local', "Ann's MacBook Pro", '.local', 'x.LOCAL', 'x.local.local', 'x.locals', 'local',
             '---', 'a--b', '-a-', '__a__b__', 'DESKTOP-7Q3K9ZL', 'Chloé’s iMac', 'İstanbul', '\u212aelvin', 'ÉCOLE',
             '😀', 'a.local ', ' a', 'A' * 100, 'a' * 57, 'a' * 58, 'a' * 59, 'a' * 52 + '-b', 'a' * 51 + '-b',
             'a' * 52 + '--bc', 'a' * 53 + '-b', 'a' * 56 + '-b', 'a' * 57 + '-b', 'a' * 58 + '.local', 'pc.local']
HOSTS = ['', '-', '----', 'ABCD-1234', 'ab', 'a-b-c', 'abcdef', '0f3a9c', 'İd', '\u212a', 'é1', '😀abc', '_x_y_',
         'zz', 'Z', '12345678-aaaa-bbbb']


def rand_computer(r):
    k = r.random()
    if k < 0.4:
        return r.choice(COMPUTERS)
    n = r.choice([0, 1, 5, 20, 52, 53, 57, 58, 59, 60, 70, r.randint(0, 80)])
    t = ''.join(r.choice('abzAZ09-_. \'') for _ in range(n))
    if r.random() < 0.1:
        t += r.choice(ULOW + ['é', '😀'])
    if r.random() < 0.3:
        t += r.choice(['.local', '.LOCAL', '.Local', '.loca', 'local'])
    return t


def rand_host(r):
    if r.random() < 0.4:
        return r.choice(HOSTS)
    t = ''.join(r.choice('abfAF0189-_') for _ in range(r.randint(0, 10)))
    if r.random() < 0.1:
        t = r.choice(ULOW + ['é']) + t
    return t


def fixed_cases():
    # boundaries random generators rarely make (GAPS LMAPWXWY-T1); counted apart from the rest
    cs = []
    for t in ['', 'version 1.2.3.4', 'Version 01.002.3', 'version 9007199254740993.1.1', 'version 100000000000000001.1.1',
              'version', 'version x.y.z']:
        cs.append({'p': 'V', 't': hx(t)})
    for v in ['1.2', '1..3', ' 1.2.3 ', '9007199254740993.0.0']:
        for a, b in [(v, '1.2.3'), ('1.2.3', v)]:
            cs.append({'p': 'A', 'a': hx(a), 'b': hx(b)})
    for end in [' x', '"x', "'x", '<x', '>x', '']:
        cs.append({'p': 'U', 't': hx(LOGIN + '?q=1' + end)})
    cs.append({'p': 'U', 't': ''})
    label = 'a' * 63
    d253 = '.'.join([label, label, label, 'a' * 61])
    assert len(d253) == 253
    for v in ['a', label, label + 'a', 'a.b', d253, d253 + 'a', 'example.com.']:
        cs.append({'p': 'N', 'v': hx(v)})
    for a, b in [('Mac', ''), ('Mac', '--__'), ('!!!', 'abcd'), ('!!!', ''), ('Name.local', 'abcd'), ('n' * 70, 'abcd'),
                 ('n' * 70, '')]:
        cs.append({'p': 'D', 'a': hx(a), 'b': hx(b)})
    for port in [-1, 0, 65535, 65536, 2 ** 53 - 1, -(2 ** 53 - 1)]:
        for k in (4, 5):
            cs.append({'p': 'G', 'k': k, 'port': port, 's': [hx('/c.yml'), hx('id'), hx('')]})
    return cs


FIXED = len(fixed_cases())


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # parseCloudflaredVersion
    for t in ['', 'version', 'version 1.2.3', 'cloudflared version 2026.10.7 (built 2026-10-01-1234 UTC)',
              'VERSION\t1.2.3', 'Version1.2.3', 'version  1.2', 'version 1.2.3.4', 'version 01.002.3x', 'versionversion 1.2.3',
              'version version 1.2.3', 'version 1.2 version 3.4.5', 'version\u00a01.2.3', 'version\u30001.2.3',
              'version \u00a01.2.3', 'vErSiOn \n 9.9.9', 'version 1.2.', 'version .1.2.3', 've rsion 1.2.3',
              'version ٣.2.3', 'versioN 1.2.3', 'version 1.2.3', 'xversion 0.0.0', 'version 99999999999999999999.1.1']:
        cases.append({'p': 'V', 't': hx(t)})
    for _ in range(args.random):
        cases.append({'p': 'V', 't': hx(rand_version_text(r))})
    # parseLoginUrl
    for t in ['', LOGIN, LOGIN[:-1], 'x' + LOGIN, LOGIN + '?a=b c', LOGIN + '"x', LOGIN + "'x", LOGIN + '<x', LOGIN + '>x',
              LOGIN + '\tx', LOGIN + '\u00a0x', LOGIN + '\u2028x', LOGIN + 'é😀', 'HTTPS://dash.cloudflare.com/argotunnel',
              LOGIN + ' ' + LOGIN + '?2', LOGIN[:20] + ' ' + LOGIN + '?b', '<' + LOGIN + '?c>']:
        cases.append({'p': 'U', 't': hx(t)})
    for _ in range(args.random):
        cases.append({'p': 'U', 't': hx(rand_login_text(r))})
    # versionAtLeast: every pair of the fixed list, then random pairs
    for a in VERSIONS:
        for b in VERSIONS:
            cases.append({'p': 'A', 'a': hx(a), 'b': hx(b)})
    for _ in range(args.random):
        cases.append({'p': 'A', 'a': hx(rand_version(r)), 'b': hx(rand_version(r))})
    # names: isSubdomainLabel, isDomainName, tunnelCnameTarget
    for v in ['', 'a', 'A', '-', 'a-', '-a', 'a-b', 'a' * 63, 'a' * 64, 'a.b', 'ab', 'abc', 'a.', '.a', 'a.b.c', 'a..b',
              'AbC-123', '\u0130d', '\u212a', 'É', 'aé', '😀', ('a' * 62 + 'b.') * 4, (('a' * 62 + 'b.') * 4)[:252] + 'c',
              (('a' * 62 + 'b.') * 4)[:253] + 'c', '0f1e2d3c-4b5a-6978-8796-a5b4c3d2e1f0',
              '0F1E2D3C-4B5A-6978-8796-A5B4C3D2E1F0']:
        cases.append({'p': 'N', 'v': hx(v)})
    for _ in range(args.random):
        cases.append({'p': 'N', 'v': hx(rand_name(r))})
    # defaultSubdomain
    for a in COMPUTERS:
        for b in HOSTS:
            cases.append({'p': 'D', 'a': hx(a), 'b': hx(b)})
    for _ in range(args.random):
        cases.append({'p': 'D', 'a': hx(rand_computer(r)), 'b': hx(rand_host(r))})
    # fqdnOf
    for a, b in [('', ''), ('a', 'b'), ('lair-pc', 'example.com'), ('é', '😀'), ('a.', '.b')]:
        cases.append({'p': 'F', 'a': hx(a), 'b': hx(b)})
    for _ in range(200):
        cases.append({'p': 'F', 'a': hx(rand_word(r)), 'b': hx(rand_word(r))})
    # *Args
    for k in range(6):
        for port in PORTS:
            cases.append({'p': 'G', 'k': k, 'port': port, 's': [hx(''), hx(''), hx('')]})
            cases.append({'p': 'G', 'k': k, 'port': port, 's': [hx('/c/cert.pem'), hx('C:\\a b\\x.json'), hx('lair-é')]})
    for _ in range(args.random):
        k = r.randrange(6)
        port = r.choice(PORTS) if r.random() < 0.3 else r.randint(-100, 70000)
        cases.append({'p': 'G', 'k': k, 'port': port, 's': [hx(rand_word(r)) for _ in range(3)]})
    return cases + fixed_cases()


def harness_line(cs):
    p = cs['p']
    if p in ('V', 'U'):
        return f"{p} {cs['t']}"
    if p == 'N':
        return f"N {cs['v']}"
    if p in ('A', 'D', 'F'):
        return f"{p} {cs['a'] or '-'} {cs['b'] or '-'}".replace(' - ', ' ').replace(' -', ' ') if False else \
            f"{p} {cs['a']} {cs['b']}"
    return f"G {cs['k']} {cs['port']} " + ' '.join(x or '-' for x in cs['s'])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'tunnelargs', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HERE / 'hand/tunnelargs.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 / KD-2 / KD-3 make the spec column differ (judge.mjs)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        kinds = {}
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases ({FIXED} fixed), {len(diffs)} unexplained differences {by}; KD judged by '
              f'spec: {len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
OUTIMPL = 'impl Out for sol::pruv_owned::PruvText { fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }'

MUTANTS = [
    ('version_word_n', 'lower(t[p + 6]) == 110;', 'lower(t[p + 6]) == 109;'),
    ('version_no_space', 'if i > p + 7 {', 'if i >= p + 7 {'),
    ('digits_empty', '  if k == i {\n    return None;', '  if k < i {\n    return None;'),
    ('parts_tail', 'if k != hi {', 'if k > hi {'),
    ('at_least_minor', 'return left.minor > right.minor;', 'return left.minor < right.minor;'),
    ('url_gt', ' && b != 62;', ';'),
    ('label_63', 'hi - lo > 63', 'hi - lo > 64'),
    ('domain_253', 'n > 253', 'n > 254'),
    ('local_strip', 'if end >= 6 && name[end - 6] == 46', 'if end > 6 && name[end - 6] == 46'),
    ('dash_room', 'if kept + 1 >= room {', 'if kept + 1 > room {'),
    ('suffix_4', 'while k < len(host_id) && count < 4', 'while k < len(host_id) && count < 5'),
    ('room_lair', 'let room: usize = 58 - tail;', 'let room: usize = 59 - tail;'),
    ('cname_z', 'if c >= 65 && c <= 90 {', 'if c >= 65 && c < 90 {'),
    ('fqdn_dot', 's = string_push_str(move s, ".");', 's = string_push_str(move s, "-");'),
    ('create_o', 'string_from("-o")', 'string_from("--output")'),
    ('run_config', 'string_from(options.config_path)', 'string_from(options.tunnel_id)'),
    ('metrics_host', '"127.0.0.1:"', '"127.0.0.1 "'),
    ('triple_two_parts', '    if part < 3 {\n      if k >= len(t) || t[k] != 46 {',
     '    if part == 2 && (k >= len(t) || t[k] != 46) {\n      return Some(k);\n    }\n    if part < 3 {\n      if k >= len(t) || t[k] != 46 {'),
    ('token_port_off', 'metrics_address(options.metrics_port));\n  v = vec_push::<String>(move v, string_from("run"));',
     'metrics_address(options.metrics_port + 1));\n  v = vec_push::<String>(move v, string_from("run"));'),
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
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    """per cell: K alternating repetitions, one process per lane (so max RSS is per lane); medians"""
    failed = False
    cells = ('parse', 'names', 'args', 'run')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        print(f'\nrs/{backend} perf (median over K={args.k} alternating repetitions of {args.rounds} rounds; '
              'ratio = Pruv / hand; allocs per round; peak heap bytes; max RSS raw)')
        for n in args.sizes.split(','):
            got = {}
            for k in range(args.k):
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    for what in cells:
                        p = subprocess.run([str(exe), 'perf', str(args.rounds), n, what, lane], capture_output=True,
                                           text=True, timeout=1800)
                        if p.returncode:
                            raise RuntimeError(p.stderr[-500:])
                        got.setdefault((what, lane), []).append(json.loads(p.stdout))
            for what in cells:
                h, s = (sorted(got[(what, x)], key=lambda j: j['median_ns'])[args.k // 2] for x in ('hand', 'pruv'))
                hr, sr = (max(j['max_rss_raw'] for j in got[(what, x)]) for x in ('hand', 'pruv'))
                same = s['check'] == h['check']
                failed |= not same
                print(f"  {what:<6} n={n:<7} pruv {s['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']} "
                      f"heap {s['peak_heap_bytes']}/{h['peak_heap_bytes']} rss {sr}/{hr} ({sr / hr:5.3f})"
                      f"{'' if same else '  CHECK MISMATCH'}", flush=True)
    return failed


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, reservations and pushes."""
    hand = re.sub(r'(?m)//[^\n]*', '', (HERE / 'hand/tunnelargs.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\b(?:while|for) ', r'with_capacity\(', r'\.push(?:_str)?\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in
                  (r'\b(?:while|for) ', r'string_with_capacity\(', r'vec_push::|string_push_(?:str|char|int)\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
