"""LMAP-W runner: generated and fixed cases judged by Node on the Lair source at dc75b4738, hand Rust and Pruv compared
on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand with memory.
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
ROUTE, GIT, FILES = 'src/remote/route-guide.ts', 'src/backend/git-settings.ts', 'src/backend/files.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {ROUTE}, {GIT} and {FILES} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The judged Lair lines at LAIR_COMMIT, in order: (file, first line, last line, sha256 of the lines joined by '\n'),
# 1-based. Each is asserted by number and hash, so a different file cannot pass.
RANGES = [
    (ROUTE, 36, 36, '5c1220f957fb1f050577ee8c01b0ef17c7a3248780183764776c9a4282e446d1'),     # the default serve port
    (ROUTE, 38, 40, '0a197b6599557f76d5277603d5554212cc70e02cc15ad8430ab3e7a189e2b967'),     # isValidServePort
    (ROUTE, 42, 44, 'd68a15b20e246aa9400941a8b8f0302e6e25f9f52ba1fc0cf1f7ebc9e014c5b1'),     # tailscaleServeArgs
    (ROUTE, 46, 48, 'fa32924cfaeeb7cc5f98c311e4bf2a67b65d9a79c5ebc0a3114b0fea289c7274'),     # tailscaleServeOffArgs
    (ROUTE, 49, 49, 'b329e2bb7e9fd686b1662536bb3df1052b21a02db23b3a763716369a8d993219'),     # tailscaleServeCommand
    (ROUTE, 50, 50, 'c5d03e475d6a9ddf7db17dd161f65984c0982ecb0d527aa7041a009f3ca1c13d'),     # tailscaleServeOffCommand
    (GIT, 140, 151, '393c695417119c24dc662ded99720f82d5d5448e4af19aee752047be799a8ad6'),     # remoteHost
    (FILES, 360, 365, 'db9c3d3458c6c4428b6e2aa0b3a6b0e5626d10e4499aa3f005d9a5b63264478c'),   # percentDecodedPath
]
# spec copy, edited on the loaded text with the hit counts asserted: KD-1 ASCII trim / `\s`, KD-2 ASCII toLowerCase.
# KD-4 (non-i64 values) is the `x` spec column of the Q cases in judge.mjs.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
ASCII_LOWER = ".replace(/[A-Z]+/g, u => u.toLowerCase())"


def spec_edit(s):
    s, n = re.subn(r'(\w+)\.trim\(\)', lambda m: f"{m[1]}.replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')", s)
    assert n == 1, ('trim calls', n)
    hits = []

    def ascii_space(m):                   # every `\s` here sits inside a character class: add the members, no brackets
        text, k = re.subn(r'\\s', lambda _: ASCII_WS[1:-1], m[0])
        hits.append(k)
        return text

    s = re.sub(r'/\^[^\n]*?/i?(?=\.exec\()', ascii_space, s)
    assert len(hits) == 2 and sum(hits) == 4 and '\\s' not in s, ('regex literals', hits)
    s, n = re.subn(r'\.toLowerCase\(\)', lambda _: ASCII_LOWER, s)
    assert n == 1, ('toLowerCase calls', n)
    return s


# ---------------------------------------------------------------- cases
def lair_copy():
    """route.ts: the judged RANGES as of LAIR_COMMIT (git show, or --lair-copy); spec.ts: route.ts after spec_edit."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f in (ROUTE, GIT, FILES):
        if args.lair_copy:
            texts[f] = (Path(args.lair_copy) / f).read_text()
        else:
            texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True,
                                      text=True, check=True).stdout
    out = []
    for f, a, b, h in RANGES:
        piece = '\n'.join(texts[f].split('\n')[a - 1:b])
        assert hashlib.sha256(piece.encode()).hexdigest() == h, f'Lair source changed: {f} {a}-{b}'
        out.append(piece)
    s = '\n'.join(out) + '\n'
    (dst / 'route.ts').write_text(s)
    (dst / 'spec.ts').write_text(spec_edit(s))
    return dst


UWS = ['\u00a0', '\u2003', '\u3000', '\ufeff', '\u2028', '\u1680']    # JS \s / trim, not ASCII (KD-1)
WS = [' ', '\t', '\n', '\v', '\f', '\r', '  ', ' \t ']
ULOW = ['\u0130', '\u212a', '\u00c9', '\u0399', '\u1e9e']              # toLowerCase outside ASCII (KD-2)
SAFE = 2 ** 53 - 1
PORTS = [-SAFE, -65536, -1, 0, 1, 80, 443, 8443, 65534, 65535, 65536, 2 ** 31, SAFE]
QS = ['half', 'str', 'nan', 'inf', 'ninf', 'nul', 'undef', 'big', 'neg0', 'obj', 'arr', 'bool']


def hx(s):
    return s.encode('utf-8').hex()


REMOTES = ['', ' ', 'https://github.com/a/b.git', 'HTTPS://GitHub.COM/a/b', 'ssh://git@ssh.github.com:443/a/b.git',
           'git@github.com:a/b.git', 'git@ssh.github.com:a/b', 'SSH.GITHUB.COM:x', 'C:\\Users\\x', 'C:/x', 'ab:x',
           'a:x', 'é:x', '😀:x', 'éé:x', 'host://x', 'host:', 'host:/x', 'host://', 'git@host', '@host:x', 'a@b@c:x',
           'u@:x', ':x', 'http://[::1]:80/', 'http://[]/', 'http://[/', 'http://[', 'http://[x]y', 'http://[A]',
           'http://u:p@[FE80::1]:22', 'http://@h', 'http://a@b@c/', 'http://a/b@c', 'http://', 'http:///x', 'h://x',
           '1http://x', 'h-t.t+p://X.Y', 'h_t://x', 'ssh://h?x', 'ssh://h#x', 'ssh://h x', 'ssh://h\tx', 'ssh://h\u00a0x',
           '  https://A.b  ', '\thttps://a\n', '\u00a0https://a', 'https://a\u3000', '\ufeffgit@a:b', 'git@a:b\u2028',
           'https://İstanbul.com', 'https://\u212aelvin.org', 'git@ÉCOLE:x', 'https://ssh.github.com', 'ssh.github.com:',
           'https://ssh.github.com.evil', 'git@[::1]:x', '[::1]:x', 'a b:x', 'https://a b', 'xn--d1a.com:x']


def rand_remote(r):
    pre = r.choice([''] * 6 + WS + ([r.choice(UWS)] if r.random() < 0.3 else []))
    scheme = r.choice(['https', 'ssh', 'git+ssh', 'HTTP', 'Git', '1http', 'h-t.t+p', 'h_t', 'é', '', '', 'c', 'C'])
    sep = r.choice(['://', '://', '://', ':/', ':', '', '//'])
    user = r.choice(['', '', 'git@', 'u:p@', '@', 'a@b@', 'é@', 'a b@', 'u/x@'])
    host = r.choice(['github.com', 'GitHub.COM', 'ssh.github.com', 'SSH.GitHub.Com', 'gitlab.example.org', 'C', 'c',
                     'ab', 'é', 'éé', '😀', '[::1]', '[FE80::A]', '[', '[]', '[a]b', 'h', ''] +
                    [''.join(r.choice('abAZ09.-_é') for _ in range(r.randint(1, 12)))] +
                    ([r.choice(ULOW) + 'x'] if r.random() < 0.2 else []))
    suf = r.choice(['', ':22/x', '/path/r.git', ':', ':x', '?q', '#f', ':/x', '://x', ' x', '\tx', '@x', ']'] +
                   ([r.choice(UWS) + 'x'] if r.random() < 0.2 else []))
    post = r.choice([''] * 6 + WS + ([r.choice(UWS)] if r.random() < 0.3 else []))
    if r.random() < 0.3:
        return pre + user + host + suf + post
    return pre + scheme + sep + user + host + suf + post


PATHS = ['', '%', '%4', '%41', '%4g', '%zz', '%%41', 'a%41b', '%41%42', 'abc', '/x%20y', '/x%2fy', '/x%2Fy', '%2', 'a%',
         '%C3%A9', '%c3%a9', '%C3', '%C3%', '%C3%4', '%C3%41', '%C3%C3', '%C0%80', '%C1%BF', '%C2%80', '%DF%BF',
         '%E0%80%80', '%E0%9F%BF', '%E0%A0%80', '%ED%9F%BF', '%ED%A0%80', '%ED%BF%BF', '%EE%80%80', '%EF%BF%BF',
         '%F0%80%80%80', '%F0%8F%BF%BF', '%F0%90%80%80', '%F4%8F%BF%BF', '%F4%90%80%80', '%F5%80%80%80', '%F8%80%80%80',
         '%FF', '%80', '%BF', '%E2%82', '%E2%82%AC', '%F0%9F%98%80', '%F0%9F%98', 'é%41', '😀%20', '%00', '%7F', '%7f',
         'C:%5CUsers%5C%ED%95%9C', '%25', '%2525', '%25%41', 'x%%', '%E2%82%AC%', '%41 %ZZ']


def enc_cp(r):
    cp = r.choice([0x41, 0x7F, 0x80, 0xE9, 0x7FF, 0x800, 0xD7FF, 0xE000, 0xFFFD, 0xFFFF, 0x10000, 0x1F600, 0x10FFFF,
                   r.randint(0, 0x10FFFF)])
    if 0xD800 <= cp <= 0xDFFF:
        cp = 0xFFFD
    b = chr(cp).encode('utf-8')
    return ''.join(r.choice(['%{:02X}', '%{:02x}']).format(x) for x in b)


def rand_path(r):
    out = []
    for _ in range(r.randint(0, 8)):
        k = r.random()
        if k < 0.35:
            out.append(enc_cp(r))
        elif k < 0.45:
            b = bytes(r.randint(0, 255) for _ in range(r.randint(1, 4)))
            out.append(''.join('%{:02X}'.format(x) for x in b))
        elif k < 0.55:
            out.append(r.choice(['%', '%4', '%g1', '%%', '%ZZ', '%E2%82', '%C3']))
        else:
            out.append(''.join(r.choice('ab/._- é😀AZ') for _ in range(r.randint(0, 5))))
    return ''.join(out)


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for v in PORTS + [2, 442, 444, 1023, 1024, 32767, 32768, 65533]:
        cases.append({'p': 'P', 'v': v})
    for _ in range(args.random // 3):
        cases.append({'p': 'P', 'v': r.choice([r.randint(-5, 70000), r.randint(-SAFE, SAFE)])})
    for q in QS:
        cases.append({'p': 'Q', 'q': q})
    for port in PORTS:
        cases.append({'p': 'S', 'port': port, 'sp': 443, 'd': 1})
        cases.append({'p': 'O', 'sp': 443, 'd': 1})
        for sp in PORTS:
            cases.append({'p': 'S', 'port': port, 'sp': sp, 'd': 0})
        cases.append({'p': 'O', 'sp': port, 'd': 0})
    for _ in range(args.random // 3):
        pick = lambda: r.choice(PORTS) if r.random() < 0.3 else r.randint(-100, 70000)
        cases.append({'p': 'S', 'port': pick(), 'sp': pick(), 'd': int(r.random() < 0.1)})
        cases.append({'p': 'O', 'sp': pick(), 'd': int(r.random() < 0.1)})
    for t in REMOTES:
        cases.append({'p': 'H', 't': hx(t)})
    for _ in range(args.random):
        cases.append({'p': 'H', 't': hx(rand_remote(r))})
    for t in PATHS:
        cases.append({'p': 'D', 't': hx(t)})
    for _ in range(args.random):
        cases.append({'p': 'D', 't': hx(rand_path(r))})
    return cases


# boundaries named one by one, counted apart from the generated cases
FIXED_REMOTES = ['', ' \t\r\n', 'https://', 'ssh:///path', 'http://[]', 'http://[', 'http://[x]y', 'C:\\x', 'ab:\\x',
                 'ssh.github.com:org/repo', 'git@ssh.github.com:org/repo', 'ssh://ssh.github.com/org/repo',
                 'ssh://git@ssh.github.com:443/org/repo', 'https://SSH.GITHUB.COM']
FIXED_PATHS = ['abc%', '%4', '%zz', '%C0%80', '%ED%A0%80', '%F4%90%80%80', '%F0%9F%98%80', '/no/escape/here.png']
FIXED_PORTS = [0, 1, 65535, 65536, -1, -SAFE, SAFE]


def fixed_cases():
    cases = [{'p': 'H', 't': hx(t)} for t in FIXED_REMOTES] + [{'p': 'D', 't': hx(t)} for t in FIXED_PATHS]
    for v in FIXED_PORTS:
        cases += [{'p': 'P', 'v': v}, {'p': 'S', 'port': v, 'sp': v, 'd': 0}, {'p': 'O', 'sp': v, 'd': 0}]
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'P':
        return f"P {cs['v']}"
    if p == 'Q':
        return 'Q'
    if p == 'S':
        return f"S {cs['port']} {cs['sp']} {cs['d']}"
    if p == 'O':
        return f"O {cs['sp']} {cs['d']}"
    return f"{p} {cs['t']}"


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
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    sol = full
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'serveargs', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/serveargs.rs'))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    generated = gen_cases()
    cases = generated + fixed_cases()
    print(f'cases: {len(generated)} generated + {len(cases) - len(generated)} fixed')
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
        if ts != want:                    # only KD-1 / KD-2 / KD-4 make the spec column differ (judge.mjs)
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
OUTIMPL = 'impl Out for sol::pruv_owned::PruvText { fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }'

MUTANTS = [
    ('port_65535', 'return value >= 1 && value <= 65535;', 'return value >= 1 && value < 65535;'),
    ('port_1', 'return value >= 1 && value <= 65535;', 'return value >= 0 && value <= 65535;'),
    ('scheme_slashes', 't[k + 1] != 47 || t[k + 2] != 47', 't[k + 1] != 47'),
    ('user_min', 'k - p >= min', 'k - p > min'),
    ('bracket_empty', 'k > p + 1 {', 'k > p {'),
    ('scp_not_slashes', 't[k + 1] == 47 && t[k + 2] == 47)', 't[k + 1] == 47)'),
    ('drive_one', 'utf16_len(raw, h.lo, h.hi) <= 1', 'utf16_len(raw, h.lo, h.hi) < 1'),
    ('lower_z', 'if c >= 65 && c <= 90 {', 'if c >= 65 && c < 90 {'),
    ('github', '"ssh.github.com"', '"ssh.gitlab.com"'),
    ('escape_end', 'while k + 3 <= len(t)', 'while k + 3 < len(t)'),
    ('overlong_e0', 'lo1 = 160;', 'lo1 = 128;'),
    ('f4_top', 'hi1 = 143;', 'hi1 = 191;'),
    ('cont_b2', 'if b2 < 128 || b2 > 191 {', 'if b2 < 128 || b2 > 192 {'),
    ('bg', '"--bg"', '"--bg "'),
    ('set_path', '"--set-path=/"', '"--set-path="'),
    ('join_space', 'string_push_char(move s, 32)', 'string_push_char(move s, 44)'),
    ('local_host', '"http://127.0.0.1:"', '"http://localhost:"'),
    # the Option shapes of the re-port: `g` read as 16, the overlong leads 0xC0 / 0xC1 taken as two-escape leads
    ('hex_g', 'if b >= 97 && b <= 102 {', 'if b >= 97 && b <= 103 {'),
    ('seq_c0', 'if b0 >= 194 && b0 <= 223 {', 'if b0 >= 192 && b0 <= 223 {'),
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
def run_structure():
    """root.pruv against the hand: the same types (member names) and fns in file order and, per fn, the same count of
    loops, capacity reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand/serveargs.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(m.strip().removeprefix('pub ').split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        return re.search(rf'^(?:pub )?fn {name}\b.*?^}}', src, re.M | re.S).group(0)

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
        h = tuple(len(re.findall(p, body(hand, name))) for p in
                  (r'\bwhile ', r'::with_capacity\(', r'\.push(?:_str)?\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in
                  (r'\bwhile ', r'string_with_capacity\(', r'\b(?:vec_push::<\w+>|string_push_(?:str|char|int))\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


# ---------------------------------------------------------------- perf
def memory(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', n, lane], stdout=subprocess.PIPE, text=True)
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
                rows[(j['lane'], n)] = j
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (int(kv[0][1]), kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, lane[:-5] + '_hand')
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")



if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
failed = run_structure() if args.only in (None, 'cases') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
