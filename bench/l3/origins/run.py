"""LMAP-ACT runner: generated and fixed cases judged by Node on the Lair source at dc75b4738, hand Rust and Pruv
compared on rs/rust and rs/llvm; the structure diff (fns and types) of root.pruv against hand/origins.rs; mutants of
root.pruv; a smoke perf cell (M/L) with time, allocations, peak heap and max RSS against hand.
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
SHARED = 'src/remote/shared.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['structure', 'cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SHARED} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/origins.rs'
REPO = HERE.parents[2]

# The judged lines of SHARED at LAIR_COMMIT: (first line, last line, sha256 of those lines joined by '\n'). Each range
# is cut by number and asserted by hash, so a different file cannot pass. In order: GUEST_FEATURE_SESSION_PROJECT,
# hostKnowsSessionProject, channelOrigin, sshTunnelOrigin, guestChannelOrigin, developmentLoopbackOrigin.
RANGES = [
    (136, 136, '400e9eb89e8ffb7ce18880a8b061b6b3f9871771abb3cec0488204e226ca5b4d'),
    (278, 280, '6eae952ea34a00b295d34bb46dcd78826eeae00722e3df028dcacb3b5203032b'),
    (1153, 1166, '9b5240e9b251ebe4e449ef6426c66301aaae715adf4a2e110d86161d0916c6cf'),
    (1174, 1182, '28bd5d2b6fc7113d9ee6e1cbb615ad66aabfb4fcf54412f795a02b55cc275d65'),
    (1188, 1190, 'f2a2416caf5b8dd7bea3fc044447faf847defba7cd4ce894e8bbdb1eb0c16921'),
    (1196, 1203, '96cc12390667dbbdbbea1ca390bbb5111bb780d6ce7148f62233021b1074140e'),
]
# KD-1 spec copy: the Unicode trim / toLowerCase calls in ASCII form (each replaced the stated number of times).
# KD-2 (`/i` folding) needs no edit: without the u flag JS /i maps no non-ASCII letter to an ASCII one, so the cases
# with ſ / K / İ in the scheme or host show 0 differing cells.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
SPEC_EDITS = [('.trim()', f".replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')", 3),
              ('.toLowerCase()', '.replace(/[A-Z]/g, (ch) => ch.toLowerCase())', 3)]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """shared.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec_shared.ts: the same with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    if args.lair_copy:
        text = (Path(args.lair_copy) / SHARED).read_text()
    else:
        text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SHARED}'], capture_output=True, text=True,
                              check=True).stdout
    lines = text.split('\n')
    out, count = [], 0
    for a, b, h in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (SHARED, a, b)
        out.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, hash)')
    s = '\n'.join(out) + '\n'
    (dst / 'shared.ts').write_text(s)
    for old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'spec_shared.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
UWS = ['\u00a0', '\u2028', '\u3000', '\ufeff', '\u2003', '\u1680']   # JS trim, not ASCII (KD-1)
WS = [' ', '\t', '\v', '\f', '  ', ' \t ', '\n', '\r\n']
LABELS = ['a', 'z', '0', '9', 'ab', 'a-b', 'a--b', '-a', 'a-', '-', 'x1', '1x', '123', 'Lair', 'EXAMPLE', 'com', 'dev', 'io',
          'trycloudflare', 'xn--hxa', 'a' * 63, 'a' * 64, 'b' * 62 + 'c', 'é', 'É', '\u212a', 'ſ', 'İ', 'a_b', '']
GOOD = ['a', 'z', '0', 'ab', 'a-b', 'a--b', 'x1', 'Lair', 'EXAMPLE', 'com', 'dev', 'io', 'trycloudflare', 'xn--hxa']
SCHEMES = ['https://', 'HTTPS://', 'Https://', 'hTtPs://', 'http://', 'HTTP://', 'https:/', 'https:', 'https//', 'ftp://',
           'https:///', 'ſttps://', 'http\u212a://', '', 'https://https://']
LOOPS = ['localhost', 'LOCALHOST', 'LocalHost', '127.0.0.1', '[::1]', '[::1', '::1', '127.0.0.2', 'localhost.', 'localhos',
         'localhostx', '127.0.0.10', 'loca\u212ahost', '\u212aocalhost', '127.0.0.1.', '[::0]']
PORTS = ['', ':', ':0', ':1', ':00', ':01', ':80', ':080', ':443', ':0443', ':00443', ':8080', ':65535', ':65536', ':99999',
         ':100000', ':123456', ':-1', ':+1', ':1e3', ':８０', ':3000', ':5173', ': 80', ':80:80', ':1.5']
TAILS = ['', '/', '//', '/x', '?', '?a', '#', '#a', '/?', ' /', '/ ']


def hx(s):
    return 'x' + s.encode('utf-8').hex()


def rand_host(r):
    k = r.random()
    if k < 0.1:
        return r.choice(['', '.', '..', 'a.', '.a', 'a..b', 'localhost', '127.0.0.1', '1.2.3.4', 'a.1', 'a.1a', 'a.b-1',
                         'user@a.com', 'a.com@b.com', 'a b.com', 'a.c/m', 'a?.com', 'a#.com', ('a' * 63 + '.') * 3 + 'com',
                         ('a' * 63 + '.') * 3 + 'a' * 61, ('a' * 63 + '.') * 3 + 'a' * 62, '[::1]'])
    pool = GOOD if r.random() < 0.6 else LABELS
    return '.'.join(r.choice(pool) for _ in range(r.choice([1, 2, 2, 2, 3, 3, 4, 5])))


def pad(r, t):
    if r.random() < 0.2:
        t = r.choice(WS) + t
    if r.random() < 0.2:
        t += r.choice(WS)
    if r.random() < 0.05:
        t = r.choice(UWS) + t
    if r.random() < 0.05:
        t += r.choice(UWS)
    return t


def rand_https(r):
    s = 'https://' if r.random() < 0.6 else r.choice(SCHEMES)
    return pad(r, s + rand_host(r) + (r.choice(PORTS) if r.random() < 0.4 else '') + (r.choice(TAILS) if r.random() < 0.4 else ''))


def rand_loop(r):
    s = 'http://' if r.random() < 0.6 else r.choice(SCHEMES)
    return pad(r, s + r.choice(LOOPS) + (r.choice(PORTS) if r.random() < 0.6 else '') + (r.choice(TAILS) if r.random() < 0.4 else ''))


NAMES = ['session-project', 'SESSION-PROJECT', 'session-projects', 'session-projec', ' session-project', 'session_project',
         'transfer', 'request-mode', '', 'session-project\u0000', 'chat-folder']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    edge = ['', ' ', 'https://', 'https:///', 'https://a.b', 'https://a.b/', 'https://a.b//', 'https://A.B', 'https://a.b:443',
            'https://a.b:443/', 'https://a.b:0443', 'https://a.b:00443', 'https://a.b:0', 'https://a.b:65535',
            'https://a.b:65536', 'https://a.b:123456', 'https://a.b:', 'https://a.b:8443', 'https://a.b:08080', 'https://a.1',
            'https://a.1b', 'https://1.2', 'https://a', 'https://.a', 'https://a.', 'https://-a.b', 'https://a-.b', 'https://a.b-',
            'https://a--b.c', 'https://xn--hxa.com', 'https://' + 'a' * 63 + '.b', 'https://' + 'a' * 64 + '.b',
            'https://' + ('a' * 63 + '.') * 3 + 'a' * 61, 'https://' + ('a' * 63 + '.') * 3 + 'a' * 62,
            'https://user@a.b', 'https://a.b?x', 'https://a.b#x', 'https://a.b/x', 'https://a b.c', 'https://a.b:80:80',
            'https://a:b.c', 'https://:443', 'https://a.b :443', '  https://a.b  ', '\thttps://a.b/\n', '\u00a0https://a.b',
            'https://a.b\u3000', '\ufeffhttps://a.b', 'https://\u212a.com', 'https://a.\u212aa', 'https://é.com', 'https://É.com',
            'ſttps://a.b', 'https://İ.com', 'https://a.b:８０', 'HTTPS://Lair.Example.COM:443/',
            'http://localhost', 'http://localhost/', 'http://localhost//', 'http://localhost:80', 'http://localhost:080',
            'http://localhost:0', 'http://localhost:1', 'http://localhost:65535', 'http://localhost:65536',
            'http://localhost:123456', 'http://localhost:', 'http://LOCALHOST:3000', 'http://127.0.0.1:5173/',
            'http://127.0.0.1', 'http://[::1]', 'http://[::1]:80', 'http://[::1]:0', 'http://[::1]:5173/', 'http://[::1]/',
            'HTTP://[::1]:00080', 'http://localhost.', 'http://localhostx', 'http://127.0.0.10', 'http://loca\u212ahost',
            'http://\u212aocalhost', 'https://localhost', 'https://127.0.0.1', 'http://a.b', ' http://localhost:3000 ',
            '\u00a0http://localhost', 'http://localhost\u3000', 'http://localhost:3000/x', 'http://localhost?x']
    for t in edge:
        for p in 'OGD':
            cases.append({'p': p, 'v': hx(t)})
    for _ in range(args.random):
        t = rand_https(r) if r.random() < 0.6 else rand_loop(r)
        cases.append({'p': r.choice('OGD'), 'v': hx(t)})
    # hostKnowsSessionProject: state 0 null / 1 undefined / 2 the list (the list is ignored for 0 and 1)
    for st in (0, 1):
        for v in ([], ['session-project'], ['transfer']):
            cases.append({'p': 'K', 'state': st, 'list': [hx(x) for x in v]})
    for v in ([], ['session-project'], ['transfer'], ['transfer', 'session-project'], ['SESSION-PROJECT'], ['session-projects'],
              ['session-projec'], [''], ['', 'session-project', '']):
        cases.append({'p': 'K', 'state': 2, 'list': [hx(x) for x in v]})
    for _ in range(args.random // 10):
        cases.append({'p': 'K', 'state': r.choice([0, 1, 2, 2, 2, 2]),
                      'list': [hx(r.choice(NAMES)) for _ in range(r.choice([0, 1, 2, 3, 5, 8]))]})
    return cases


def fixed_cases():
    """Boundaries the random generator rarely makes (GAPS LMAPWXWY-T1)."""
    texts = []
    for port in (':0', ':1', ':65535', ':65536', ':00443', ':99999', ':100000'):
        texts += ['https://a.b' + port, 'http://localhost' + port, 'http://127.0.0.1' + port + '/', 'http://[::1]' + port]
    texts += ['https://a.b/', 'http://localhost/', 'http://127.0.0.1/', 'http://[::1]/', 'http://[::1]', 'http://[::1]:3000']
    long = ('a' * 63 + '.') * 3
    texts += ['https://' + long + 'a' * 61, 'https://' + long + 'a' * 62]        # 253 and 254 bytes
    cases = [{'p': p, 'v': hx(t)} for t in texts for p in 'OGD']
    for v in ([], ['session-project'], ['session-projecT']):
        cases.append({'p': 'K', 'state': 2, 'list': [hx(x) for x in v]})
    return cases


def harness_line(cs):
    if cs['p'] == 'K':
        return f"K {cs['state']} {','.join(cs['list']) if cs['list'] else '-'}"
    return f"{cs['p']} {cs['v']}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = 'impl Out for sol::pruv_owned::PruvText { fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } fn tlen(&self) -> usize { self.as_slice().len() } }'


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = Path(root or ROOT)
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        sys.path.insert(0, str(REPO / 'tests'))
        import llvm_lto
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    gen, fixed = gen_cases(), fixed_cases()
    print(f'cases: {len(gen)} generated + {len(fixed)} fixed')
    cases = gen + fixed
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    some = {}
    for cs, e in zip(cases, expect):
        if e.split('\t')[1] not in ('-', '0'):
            some[cs['p']] = some.get(cs['p'], 0) + 1
    print(f'judged: {len(cases)} cases; non-null / true results by kind {some}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 makes the spec column differ (SPEC_EDITS)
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
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# The language-forced differences: the hand's Features enum carries the list, Pruv has FeatureState plus a `names`
# param (LMAPPLAN199-G1, LMAPV-G1); lower_is is a contract-only helper.
SPLIT_TYPE = (('enum', 'Features', ('Null', 'Missing', 'List')), ('enum', 'FeatureState', ('Null', 'Missing', 'Listed')))
CONTRACT_ONLY = {'lower_is'}


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, apart from the listed differences."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+)(?:<[^>]*>)? \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    hf, rf = fns(hand), [f for f in fns(root) if f not in CONTRACT_ONLY]
    ht = [SPLIT_TYPE[1] if t == SPLIT_TYPE[0] else t for t in types(hand)]
    rt = types(root)
    diffs = 0
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    print(f'structure diff vs hand: {diffs} ({len(rf)} fns, {len(rt)} types); listed: Features -> FeatureState + names '
          f'(LMAPPLAN199-G1, LMAPV-G1); contract-only lower_is')
    return bool(diffs)


# ---------------------------------------------------------------- mutants (string edits of root.pruv, rs/rust)
MUTANTS = [
    ('knows_null', 'FeatureState::Null => { return true; },', 'FeatureState::Null => { return false; },'),
    ('feature_name', 'let name: str = "session-project";', 'let name: str = "session-projec";'),
    ('trim_end', '  while hi > lo && is_space(t[hi - 1])', '  while false && is_space(t[hi - 1])'),
    ('auth_at', '  return b != 47 && b != 63 && b != 35 && b != 64 && !is_space(b);', '  return b != 47 && b != 63 && b != 35 && !is_space(b);'),
    ('port_five', '  if b - a < 1 || b - a > 5 {', '  if b - a < 1 || b - a > 4 {'),
    ('port_443', 'origin_text("https://", text, p, h, port, 443)', 'origin_text("https://", text, p, h, port, 80)'),
    ('label_63', 'if b - a < 1 || b - a > 63', 'if b - a < 1 || b - a > 64'),
    ('host_dot', '  if dots == 0 || !label_ok(t, start, b) {', '  if !label_ok(t, start, b) {'),
    ('dev_port0', 'Some(80), 80)); },\n        PortTail::Port(n) => {\n          if n < 1 || n > 65535 {',
     'Some(80), 80)); },\n        PortTail::Port(n) => {\n          if n > 65535 {'),
    ('ssh_v6', 'match loop_host_end(text, p, false) {', 'match loop_host_end(text, p, true) {'),
    ('bare-as-bad', '  if q == e {\n    return PortTail::Bare;', '  if q == e {\n    return PortTail::Bad;'),
    ('missing-true', 'FeatureState::Missing => { return false; },', 'FeatureState::Missing => { return true; },'),
    ('digits-six', '  if b - a < 1 || b - a > 5 {', '  if b - a < 1 || b - a > 6 {'),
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
                print(f"  {name:<9} n={n:<7} pruv {j['median_ns']:>11} hand {h['median_ns']:>11} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = check_structure() if args.only in (None, 'structure', 'cases') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
