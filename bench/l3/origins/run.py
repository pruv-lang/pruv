"""LMAP-V runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (the three origin entries wait on rs/llvm: LG-25, asserted as the exact
codegen/unsupported_type error); mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
SHARED = 'src/remote/shared.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {SHARED} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
MARK = '// ======================================================================== TEXT ENTRIES'
# rs/llvm: the port written as text is refused (LG-25), so the three origin entries below MARK wait there.
LG25 = 'integer text (P17)'

# The exact source lines judged (asserted once each), in order. GUEST_FEATURE_SESSION_PROJECT is line 111,
# hostKnowsSessionProject 238, channelOrigin 1093, sshTunnelOrigin 1114, guestChannelOrigin 1128,
# developmentLoopbackOrigin 1136.
LINES = [
    "export const GUEST_FEATURE_SESSION_PROJECT = 'session-project';",
    'export function hostKnowsSessionProject(features: readonly string[] | null | undefined): boolean {\n'
    '  return features === null || Boolean(features?.includes(GUEST_FEATURE_SESSION_PROJECT));\n'
    '}',
    'export function channelOrigin(text: string): string | null {\n'
    '  const match = /^https:\\/\\/([^/?#@\\s]+)\\/?$/i.exec(text.trim());\n'
    '  if (!match) return null;\n'
    '  const hostPort = /^([^:]+)(?::(\\d{1,5}))?$/.exec(match[1].toLowerCase());\n'
    '  if (!hostPort) return null;\n'
    '  const host = hostPort[1];\n'
    "  if (host.length > 253 || !host.includes('.')) return null;\n"
    "  const labels = host.split('.');\n"
    '  if (!labels.every(label => /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/.test(label)) || /^\\d+$/.test(labels[labels.length - 1])) return null;\n'
    '  if (hostPort[2] === undefined) return `https://${host}`;\n'
    '  const port = Number(hostPort[2]);\n'
    '  if (!Number.isInteger(port) || port < 1 || port > 65535) return null;\n'
    '  return port === 443 ? `https://${host}` : `https://${host}:${port}`;\n'
    '}',
    'function sshTunnelOrigin(text: string): string | null {\n'
    '  const match = /^http:\\/\\/(127\\.0\\.0\\.1|localhost)(?::(\\d{1,5}))?\\/?$/i.exec(text.trim());\n'
    '  if (!match) return null;\n'
    '  const host = match[1].toLowerCase();\n'
    '  if (match[2] === undefined) return `http://${host}`;\n'
    '  const port = Number(match[2]);\n'
    '  if (!Number.isInteger(port) || port < 1 || port > 65535) return null;\n'
    '  return port === 80 ? `http://${host}` : `http://${host}:${port}`;\n'
    '}',
    'export function guestChannelOrigin(text: string): string | null {\n'
    '  return channelOrigin(text) ?? sshTunnelOrigin(text);\n'
    '}',
    'export function developmentLoopbackOrigin(text: string): string | null {\n'
    '  const match = /^http:\\/\\/(127\\.0\\.0\\.1|localhost|\\[::1\\])(?::(\\d{1,5}))?\\/?$/i.exec(text.trim());\n'
    '  if (!match) return null;\n'
    '  const port = match[2] === undefined ? 80 : Number(match[2]);\n'
    '  if (!Number.isInteger(port) || port < 1 || port > 65535) return null;\n'
    '  const host = match[1].toLowerCase();\n'
    '  return port === 80 ? `http://${host}` : `http://${host}:${port}`;\n'
    '}',
]
# KD-1 spec copy: the Unicode trim / toLowerCase spots in ASCII form (each replaced the stated number of times).
# KD-2 (`/i` folding) needs no edit: without the u flag JS /i maps no non-ASCII letter to an ASCII one, so the cases
# with ſ / K / İ in the scheme or host show 0 differing cells.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
TRIM = lambda x: f"{x}.replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')"
LOWER = lambda x: f'{x}.replace(/[A-Z]/g, (ch) => ch.toLowerCase())'
SPEC_EDITS = [('text.trim()', TRIM('text'), 3), ('match[1].toLowerCase()', LOWER('match[1]'), 3)]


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
    for w in LINES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:50], hits)
    s = '\n'.join(LINES) + '\n'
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


TXT_STUB = ('pub fn channel_origin(_t: &str) -> Option<String> { None }\n'
            'pub fn guest_channel_origin(_t: &str) -> Option<String> { None }\n'
            'pub fn development_loopback_origin(_t: &str) -> Option<String> { None }\n')


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err, txt_waits)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    if backend == 'llvm':
        errs = full['errors']
        if full['rc'] == 0 or not errs or errs[0].get('stage') != 'codegen' or errs[0].get('code') != 'unsupported_type' \
                or LG25 not in errs[0].get('message', ''):
            return None, f'rs/llvm: expected the LG-25 refusal ({LG25}), got rc={full["rc"]} {errs or full["stderr"]}', False
        waits = True
        src = root.read_text()
        assert src.count(MARK) == 1
        pre = out / 'pre'
        pre.mkdir(exist_ok=True)
        (pre / 'root.pruv').write_text(src[:src.index(MARK)])
        sol = g.compile_pruv('rs', str(pre / 'root.pruv'), str(pre), backend, ['--manifest', str(manifest(pre / 'root.pruv'))])
    else:
        sol = full
    if sol['rc']:
        return None, sol['errors'] or sol['stderr'], False
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'origins', str(out))
        if err:
            raise RuntimeError(err)
    txt = Path(sol['rs'])
    if waits:
        txt = out / 'txt_wait.rs'
        txt.write_text(TXT_STUB)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HERE / 'hand/origins.rs')).replace('@TXTWAIT@', 'true' if waits else 'false'))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None, waits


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
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 makes the spec column differ (SPEC_EDITS)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if lane == 'pruv' and res[lane] == 'wait':
                waits += 1
                continue
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd, waits), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err, _ = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, waits = res
        by, kinds = {}, {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kinds}; origin entry cells waiting (LG-25): {waits}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('knows_null', '  if state == 0 {\n    return true;', '  if state == 0 {\n    return false;'),
    ('feature_name', 'let name: str = "session-project";', 'let name: str = "session-projec";'),
    ('trim_end', '  while hi > lo && is_space(t[hi - 1])', '  while false && is_space(t[hi - 1])'),
    ('auth_at', '  return b != 47 && b != 63 && b != 35 && b != 64 && !is_space(b);', '  return b != 47 && b != 63 && b != 35 && !is_space(b);'),
    ('port_five', '  if b - a < 1 || b - a > 5 {', '  if b - a < 1 || b - a > 6 {'),
    ('port_443', 'origin_text("https://", text, p, h, port, 443)', 'origin_text("https://", text, p, h, port, 80)'),
    ('label_63', '  if b - a < 1 || b - a > 63', '  if b - a < 1 || b - a > 64'),
    ('host_dot', '  if dots == 0 || !label_ok(t, start, b) {', '  if !label_ok(t, start, b) {'),
    ('dev_port0', '    port = 80;\n  }\n  if port < 1 || port > 65535 {', '    port = 80;\n  }\n  if port > 65535 {'),
    ('ssh_v6', 'let q: i64 = loop_host_end(text, p, false);', 'let q: i64 = loop_host_end(text, p, true);'),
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
        exe, err, _ = build('rust', f'mut_{name}', d / 'root.pruv')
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
    for _, backend in c.PAIRS:
        exe, err, waits = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)'
              + ('; guest/dev: wait (LG-25)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
