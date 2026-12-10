"""LMAP-Q runner (re-pinned LMAP-ADG): generated cases (boundaries + random + fixed) judged by Node on the Lair sources
at dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure against hand; a
smoke perf cell (M/L) with time and memory against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
ROUTE, SERVER = 'src/remote/ssh-route.ts', 'src/desktop/remote-routes/ssh-server.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/sshline.rs'

# The judged lines at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n'). Each range is asserted by
# number and hash, so a different file cannot pass.
ROUTE_RANGES = [
    (7, 7, '5db826332e8b4f75d47903d319b45980e3f7925d8dd505037c11f274be3419c5'),
    (15, 15, 'ffe191d75b216dce20c3a2733da36418a2deb76d97fc04fbba88ca765d7fdc87'),
    (24, 24, '16acf663f1dd452f306df73cd3cd58dc8d2e4f32f6bcd9b77c3d3526dd9d67ca'),
    (25, 25, '0035c128270386a3fbbaea271564863a756487e9a9d13eb3c649ee57ca216154'),
    (27, 31, '309ed7e54b99df90f71300acfd15c26c1a04250b8e38b0c85d866162450a1097'),
    (40, 45, 'c400c8b998d3e7e3b0a40999cc59e0e32ab6f732fdbc8ecd1d8eef7cac6441e5'),
    (48, 48, 'e0504d36b7b35b8c6abfe1e1d7a2d734c43081d383f669bbdee21061777a89ec'),
    (50, 52, 'd2e31f1fa8c6a08a0b697ff0c26326665e48ce91479dc8ba67e3cfcc2dd960ef'),
    (59, 62, 'a76c5ac9b7b066963401e8cd015f9633c75b50f2e555163200d404cfeef0985f'),
    (65, 69, 'd1cfdaa42ba359e88dee51e2b6156eac903762cb6db9e4e71c3098476660b854'),
    (71, 73, '1a6044c0ce404e8ac1e0d8628e794c6458c594839b6093b1d8ac8363cc8be010'),
    (86, 96, '1377e4346046b699663bbf2989c844ae05bd8ea36e1524ecaf30838abff7cf58'),
    (246, 250, 'e5d692ea876740bc808db29348a1ebfb8f878cebf8d211a73d7ff62eaee36db8'),
]
SERVER_RANGES = [
    (84, 84, '5700c0f1b95186f3f9a9190c86693c4ab252eb8224d95c28c3ffb384bae9f89c'),
    (87, 98, '63f9b8c4179b120d4516bb6bb0e12e5cb4c388457402094523a329da9243ad8c'),
    (198, 203, '150485f62c38b7115294422a1d01695baaeb0e31142bb689594aa782a7c1d83e'),
    (206, 212, '5cb2720f20dd250d4618cdc95eb67020ea310499c5da3441f10415467afbbe83'),
]
# KD-1 spec copy: the two Unicode whitespace spots in their ASCII forms, as JS-syntax edits on the loaded text.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
SPEC_EDITS_JS = [(r'\.trim\(\)', f".replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')", 1), (r'\\s', ASCII_WS, 1)]


# ---------------------------------------------------------------- cases
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """sshroute.ts / sshserver.ts: the judged ranges at LAIR_COMMIT (git show, or --lair-copy) and one export line each;
    spec.ts: sshroute.ts with SPEC_EDITS_JS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f, ranges, name, export in ((ROUTE, ROUTE_RANGES, 'sshroute.ts', 'export { KEY_TYPES, isKeyType, isIpv4 };'),
                                    (SERVER, SERVER_RANGES, 'sshserver.ts', '')):
        lines = source_text(f).split('\n')
        out = []
        for a, b, h in ranges:
            w = '\n'.join(lines[a - 1:b])
            assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
            out.append(w)
        print(f'source: {sum(b - a + 1 for a, b, _ in ranges)} lines in {len(ranges)} ranges of {f} match {LAIR_COMMIT}')
        texts[name] = '\n'.join(out + [export]) + '\n'
        (dst / name).write_text(texts[name])
    s = texts['sshroute.ts']
    for pat, new, want in SPEC_EDITS_JS:
        s, hits = re.subn(pat, lambda _: new, s)
        assert hits == want, (pat, hits)
    (dst / 'spec.ts').write_text(s)
    return dst


ED, EC, RSA = 'AAAAC3NzaC1lZDI1NTE5', 'AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY', 'AAAAB3NzaC1yc2E'
TYPES = ['ssh-ed25519', 'ecdsa-sha2-nistp256', 'ssh-rsa']
PREFIX = [ED, EC, RSA]
B64C = 'ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/'
UWS = [' ', ' ', '　', '﻿', ' ', ' ']          # JS \s / trim, not ASCII (KD-1)
WS = [' ', '\t', '\v', '\f', '  ', ' \t ']
PORTS = [-(2 ** 53), -1, 0, 1, 2, 21, 22, 23, 80, 443, 2222, 9999, 65534, 65535, 65536, 65537, 100000, 2 ** 31, 2 ** 53 - 1]
OSNAMES = ['debian', 'ubuntu', 'fedora', 'rhel', 'centos', 'rocky', 'almalinux', 'suse', 'opensuse', 'sles', 'arch',
           'manjaro', 'alpine', 'linuxmint', 'pop', 'opensuse-tumbleweed', 'archarm', 'debia', 'Ubuntu', 'rhe', '']


def hx(s):
    return s.encode('utf-8').hex()


def b64(r, n):
    return ''.join(r.choice(B64C) for _ in range(n))


def key_body(r, code, total):
    """A base64 field of `total` chars that starts with the type prefix (total >= prefix)."""
    p = PREFIX[code]
    return p + b64(r, max(0, total - len(p)))


def rand_key(r):
    code = r.randrange(3)
    k = r.random()
    total = len(PREFIX[code]) + r.randint(0, 12)
    if k < 0.05:
        total = r.choice([7996, 8000, 8004])
    body = key_body(r, code, total)
    if r.random() < 0.3:
        body = body[:-2] + r.choice(['=', '==', 'A=', '=A', '==='])[:2]
    typ = TYPES[code] if r.random() < 0.8 else r.choice(TYPES + ['ssh-dss', 'SSH-RSA', 'ssh-ed25519x', ''])
    if r.random() < 0.1:
        body = PREFIX[(code + 1) % 3] + b64(r, 8)
    sep = r.choice(WS) if r.random() < 0.85 else r.choice(UWS)
    t = typ + sep + body
    if r.random() < 0.4:
        t += r.choice(WS + UWS) + r.choice(['user@host', 'a b c', 'é', '😀', '#'])
    if r.random() < 0.3:
        t = r.choice(WS + UWS + ['\n', '\r\n']) + t
    if r.random() < 0.3:
        t = t + r.choice(WS + UWS + ['\n', '\r\n', '\0'])
    if r.random() < 0.05:
        t = t.replace(' ', r.choice(['\n', '\r', '\0']), 1)
    return t


def rand_host(r):
    k = r.random()
    oct3 = lambda: str(r.choice([0, 1, 9, 10, 99, 100, 127, 128, 199, 255, 256, 299, 999, r.randint(0, 300)]))
    if k < 0.3:
        parts = [r.choice(['100', '100', '10', '0100', '1000', oct3()]), r.choice(['63', '64', '65', '100', '127', '128', oct3()]),
                 oct3(), oct3()]
        if r.random() < 0.2:
            parts = parts[:r.randint(1, 5)] + ([oct3()] if r.random() < 0.3 else [])
        h = '.'.join(parts)
        if r.random() < 0.1:
            h = r.choice(['.', '', '..']) + h + r.choice(['', '.', '0'])
        return h
    if k < 0.75:
        labels = []
        for _ in range(r.randint(1, 4)):
            n = r.choice([1, 2, 3, 8, 62, 63, 64, r.randint(1, 20)])
            lab = ''.join(r.choice('abcxyzABC019-') for _ in range(n))
            if r.random() < 0.6 and n:
                lab = r.choice('ab9') + lab[1:]
                lab = lab[:-1] + r.choice('z0C') if len(lab) > 1 else lab
            labels.append(lab)
        h = '.'.join(labels)
        if r.random() < 0.1:
            h = r.choice(['-', '.', '']) + h + r.choice(['', '.', '_', ':22'])
        return h
    if k < 0.85:
        return r.choice(['', 'a', '-', '.', 'a.', '.a', 'a..b', 'é', 'aéb', '😀', 'xn--d1a', 'a_b', 'a b', '1', '1.2.3',
                         '1.2.3.4.', '255.255.255.255', '256.1.1.1', '1.1.1.1a', '1a.1.1.1', 'localhost', 'my-pc.local'])
    n = r.choice([252, 253, 254, 300])
    return '.'.join('a' * 63 for _ in range(5))[:n - 1] + 'b'


def rand_unit(r):
    k = r.random()
    if k < 0.3:
        return r.choice(['ssh', 'sshd', 'ssh.service', 'sshd.service', 'openssh-server', '.service', 'a.service',
                         'ssh.service.service', 'ssh.servicex', 'ssh.socket', '', 'sshd@1', 'a b', 'é', 'ssh\n', '-'])
    n = r.choice([1, 2, 63, 64, 65, r.randint(1, 20)])
    u = ''.join(r.choice('az09._@-') for _ in range(n))
    if r.random() < 0.05:
        u = u[:-1] + r.choice(['/', ' ', 'é', '$'])
    if r.random() < 0.4:
        u += '.service'
    return u


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # validators on fixed and random hosts
    for h in ['', 'a', '100.64.0.0', '100.63.255.255', '100.127.255.255', '100.128.0.0', '99.64.0.1', '100.064.1.1',
              '0100.64.1.1', '100.64.1', '100.64.1.1.1', '1.2.3.4', '255.255.255.255', '256.0.0.0', '1..2.3', '.1.2.3',
              '1.2.3.', '1000.1.1.1', '1.2.3.04', 'ssh-ed25519', 'ecdsa-sha2-nistp256', 'ssh-rsa', 'ssh-rsa ', 'SSH-RSA',
              'a' * 63, 'a' * 64, 'a-b', '-ab', 'ab-', 'a.b.c', 'a..b', 'é.com', '١.2.3.4']:
        cases.append({'p': 'Q', 'v': hx(h)})
    for _ in range(args.random):
        cases.append({'p': 'Q', 'v': hx(rand_host(r))})
    for p in PORTS:
        cases.append({'p': 'P', 'port': p})
    for _ in range(200):
        cases.append({'p': 'P', 'port': r.randint(-70000, 140000)})
    # keys: exact boundaries
    for code in range(3):
        p = PREFIX[code]
        for total in [len(p), len(p) + 1, len(p) + 2, len(p) + 3, len(p) + 4, 7996, 8000, 8004]:
            cases.append({'p': 'K', 'text': hx(TYPES[code] + ' ' + key_body(r, code, total))})
        body = key_body(r, code, 8000)
        for pad in [0, 1, 2, 3]:
            t = TYPES[code] + ' ' + key_body(r, code, 64) + ' ' + 'c' * (8192 - len(TYPES[code]) - 66 - 1 + pad)
            cases.append({'p': 'K', 'text': hx(t)})                       # trimmed length 8191..8194
        t = TYPES[code] + ' ' + key_body(r, code, 64) + ' ' + '😀' * 4062   # UTF-16 units vs bytes
        cases.append({'p': 'K', 'text': hx(t)})
        head = TYPES[code] + ' ' + key_body(r, code, 64) + ' '
        for extra in (0, 1):                                                # 8192 / 8193 UTF-16 units, over 8192 bytes
            cases.append({'p': 'K', 'text': hx(head + '😀' * ((8192 - len(head)) // 2) + 'c' * ((8192 - len(head)) % 2 + extra))})
        cases.append({'p': 'K', 'text': hx(head + 'é' * 4100)})             # 8200+ bytes, about 4180 units
        cases.append({'p': 'K', 'text': hx(TYPES[code] + ' ' + body + ' x\0')})
        cases.append({'p': 'K', 'text': hx(TYPES[code] + ' ' + p[:-1])})
        cases.append({'p': 'K', 'text': hx(TYPES[code])})
        cases.append({'p': 'K', 'text': hx(TYPES[code] + ' ')})
        cases.append({'p': 'K', 'text': hx(TYPES[code] + ' ' + key_body(r, code, 64))})
        cases.append({'p': 'K', 'text': hx('　' + TYPES[code] + ' ' + key_body(r, code, 64) + ' ')})
    for t in ['', ' ', '\n', ' ', 'x', 'ssh-ed25519 AAAA', 'ssh-ed25519 ' + ED + '====']:
        cases.append({'p': 'K', 'text': hx(t)})
    for _ in range(args.random):
        cases.append({'p': 'K', 'text': hx(rand_key(r))})
    # known hosts: every port boundary with good host and key, then random
    good = TYPES[0] + ' ' + key_body(r, 0, 68) + ' me@pc'
    for p in PORTS:
        for h in ['host', '100.100.1.1', 'a.b', '']:
            cases.append({'p': 'L', 'host': hx(h), 'port': p, 'key': hx(good)})
    for _ in range(args.random):
        host = rand_host(r)
        port = r.choice(PORTS) if r.random() < 0.5 else r.randint(-10, 70000)
        cases.append({'p': 'L', 'host': hx(host), 'port': port, 'key': hx(rand_key(r))})
    # pickPackageManager
    for avail in [[], [0], [3], [0, 1, 2, 3], [3, 2, 1, 0], [1, 1], [2, 0]]:
        for ids in [[], [''], ['ubuntu'], ['opensuse-leap', 'suse'], ['archarm'], ['alpine'], ['rhel', 'debian'], ['manjaro', 'fedora']]:
            cases.append({'p': 'M', 'ids': [hx(x) for x in ids], 'avail': avail})
    for _ in range(args.random):
        ids = [r.choice(OSNAMES) if r.random() < 0.8 else r.choice(['x', 'Y']) + r.choice(OSNAMES) + 'z' for _ in range(r.randint(0, 4))]
        avail = [r.randrange(4) for _ in range(r.randint(0, 4))]
        cases.append({'p': 'M', 'ids': [hx(x) for x in ids], 'avail': avail})
    # buildLinuxEnableCommand
    for m in [None, 0, 1, 2, 3]:
        for inst in (0, 1):
            for u in ['ssh', 'ssh.service', '.service', 'a' * 64, 'a' * 65, 'a' * 64 + '.service', 'a' * 65 + '.service', '',
                      'a.service.service', 'sshd@x', 'a/b']:
                cases.append({'p': 'E', 'manager': m, 'installed': inst, 'unit': hx(u)})
    for _ in range(args.random):
        cases.append({'p': 'E', 'manager': r.choice([None, 0, 1, 2, 3]), 'installed': r.randint(0, 1), 'unit': hx(rand_unit(r))})
    return cases + fixed_cases()


def fixed_cases():
    """Boundaries the random generators rarely or never make (counted apart)."""
    cases = []
    key = lambda code, body: TYPES[code] + ' ' + body
    full = lambda code: (PREFIX[code] + 'AAAA')[:(len(PREFIX[code]) + 3) // 4 * 4]
    good = key(0, full(0))
    texts = ['', '   \t  ', ' \n ', 'ssh-dss AAAAB3NzaC1kc3MAAACB']
    texts += [key(code, 'A') for code in range(3)]
    texts += [key(code, full(code)[:len(full(code)) - n] + '=' * n) for code in range(3) for n in range(4)]
    texts += [good, good + ' me@pc']
    cases += [{'p': 'K', 'text': hx(t)} for t in texts]
    cases += [{'p': 'L', 'host': hx('host'), 'port': p, 'key': hx(good)} for p in (22, 23, 0, 65535, 65536, -1)]
    cases += [{'p': 'L', 'host': hx(''), 'port': 22, 'key': hx(good)}, {'p': 'L', 'host': hx('host'), 'port': 22, 'key': hx('')}]
    for ids in ([], ['ubuntu'], ['x', 'y', 'arch']):
        for avail in ([], [3], [0, 1, 2, 3]):
            cases.append({'p': 'M', 'ids': [hx(x) for x in ids], 'avail': avail})
    for inst in (0, 1):
        cases.append({'p': 'E', 'manager': None, 'installed': inst, 'unit': hx('ssh')})
        cases.append({'p': 'E', 'manager': 1, 'installed': inst, 'unit': hx('')})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'Q':
        return f"Q {cs['v']}"
    if p == 'P':
        return f"P {cs['port']}"
    if p == 'K':
        return f"K {cs['text']}"
    if p == 'L':
        return f"L {cs['host']} {cs['port']} {cs['key']}"
    if p == 'M':
        return f"M {','.join(cs['ids']) if cs['ids'] else '-'} {','.join(map(str, cs['avail'])) if cs['avail'] else '-'}"
    return f"E {'-' if cs['manager'] is None else cs['manager']} {cs['installed']} {cs['unit']}"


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
        extra, err = g.build_llvm_objects(sol['ll'], 'sshline', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/sshline.rs')))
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
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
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
        print(f'rs/{backend}: {len(cases)} cases ({len(fixed_cases())} fixed), {len(diffs)} unexplained differences {by}; '
              f'KD-1 judged by spec: {len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('port_lo', 'return value >= 1 && value <= 65535;', 'return value >= 0 && value <= 65535;'),
    ('ts_b_hi', 'return a == 100 && b >= 64 && b <= 127;', 'return a == 100 && b >= 64 && b <= 128;'),
    ('ipv4_255', 'if i == start || v > 255 {', 'if i == start || v > 256 {'),
    ('label_63', '  if hi - lo < 1 || hi - lo > 63 {', '  if hi - lo < 1 || hi - lo > 64 {'),
    ('host_253', '  if n == 0 || n > 253 {\n', '  if n == 0 || n > 254 {\n'),
    ('b64_pad3', 'while i < hi && i - body < 2 && t[i] == 61', 'while i < hi && i - body < 3 && t[i] == 61'),
    ('b64_mod4', '|| (e1 - s1) % 4 != 0 {', '|| (e1 - s1) % 2 != 0 {'),
    ('b64_8000', '|| e1 - s1 > 8000 ||', '|| e1 - s1 > 8004 ||'),
    ('key_8192', 'if hi == lo || utf16_len(text, lo, hi) > 8192 {', 'if hi == lo || hi - lo > 8192 {'),
    ('key_nul', 'if text[k] == 13 || text[k] == 10 || text[k] == 0 {', 'if text[k] == 13 || text[k] == 10 {'),
    ('prefix_rsa', 'SshKeyType::Rsa => { return hi - lo >= 15 && eq_range(t, i64(lo), "AAAAB3NzaC1yc2E", 0, 15); }',
     'SshKeyType::Rsa => { return true; }'),
    ('port22', 'if port == 22 {', 'if port == 2222 {'),
    ('pick_order', 'if has(available, PackageManager::AptGet) && hinted(os_ids, PackageManager::AptGet) {', 'if false {'),
    ('pick_fallback', 'return Some(vec_get::<PackageManager>(available, 0));',
     'return Some(vec_get::<PackageManager>(available, i64(len(available)) - 1));'),
    ('rhel_hint', 'includes(id, "rhel") || ', ''),
    ('service_strip', 'if len(unit) >= 8 && eq_range(unit, i64(len(unit)) - 8, ".service", 0, 8) {', 'if false {'),
    ('unit_64', '  if end == 0 || end > 64 {', '  if end == 0 || end > 65 {'),
    ('unit_at', '&& c != 64 && c != 45', '&& c != 45'),
    ('enable_and', 's = string_push_str(move s, " && ");', 's = string_push_str(move s, " ; ");'),
    ('kind_swap', 'o = string_push_str(move o, "ecdsa-sha2-nistp256");', 'o = string_push_str(move o, "ssh-rsa");'),
    ('pick_empty', '  if len(available) == 0 {\n    return None;', '  if len(available) == 0 {\n    return Some(PackageManager::AptGet);'),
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


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops, string reservations, text pushes and number pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b[^\n]*', src, re.M)
        if m.group(0).rstrip().endswith('}'):
            return m.group(0)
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
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'String::with_capacity\(', r'\.push_str\(', r'write!\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'string_with_capacity\(', r'string_push_str\(', r'string_push_int\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes/number pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf (smoke)
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', str(n), lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (n, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.sizes.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                name = lane[:-5]
                h = rows[(name + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, name + '_hand')
                print(f"  {name:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


if args.only == 'structure':
    sys.exit(1 if check_structure() else 0)
failed = check_structure() if args.only is None else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
