"""LMAP-U runner: generated cases (boundaries + random) judged by Node on the Lair source at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (the six *Args are bare Vec<String> entries, LG-27, rs/rust only: they wait on
rs/llvm, asserted as the exact codegen/unsupported_type error; runArgs / runTokenArgs also need LG-25 integer text there);
mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
ROUTE = 'src/remote/cloudflare-route.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {ROUTE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
MARK = '// ---------------------------------------------------------------- ARGS'
# rs/llvm: a bare Vec<String> entry result has no C ABI (LG-27 is rs/rust only, R-6f-12).
LLVM_WAIT = ('unsupported_type', 'host entry crate::login_args has owned collections in its signature, which have no C ABI')

# The exact source lines judged (asserted once each), in order.
ROUTE_LINES = [
    'export function parseCloudflaredVersion(output: string): string | null {\n'
    '  const match = /version\\s+(\\d+\\.\\d+\\.\\d+)/i.exec(output);\n'
    '  return match ? match[1] ?? null : null;\n'
    '}',
    'function versionParts(version: string): number[] | null {\n'
    '  const match = /^(\\d+)\\.(\\d+)\\.(\\d+)$/.exec(version.trim());\n'
    '  return match ? [Number(match[1]), Number(match[2]), Number(match[3])] : null;\n'
    '}',
    'export function versionAtLeast(a: string, b: string): boolean {\n'
    '  const left = versionParts(a);\n'
    '  const right = versionParts(b);\n'
    '  if (!left || !right) return false;\n'
    '  for (let i = 0; i < 3; i += 1) {\n'
    '    const x = left[i] ?? 0;\n'
    '    const y = right[i] ?? 0;\n'
    '    if (x !== y) return x > y;\n'
    '  }\n'
    '  return true;\n'
    '}',
    "export function loginArgs(): string[] { return ['tunnel', 'login']; }",
    'export function createArgs(certPath: string, credentialsFile: string, name: string): string[] {\n'
    "  return ['tunnel', '--origincert', certPath, 'create', '--credentials-file', credentialsFile, '-o', 'json', name];\n"
    '}',
    'export function routeDnsArgs(certPath: string, tunnelId: string, fqdn: string): string[] {\n'
    "  return ['tunnel', '--origincert', certPath, 'route', 'dns', tunnelId, fqdn];\n"
    '}',
    'export function deleteArgs(certPath: string, tunnelId: string): string[] {\n'
    "  return ['tunnel', '--origincert', certPath, 'delete', tunnelId];\n"
    '}',
    'export function runArgs(options: { metricsPort: number; configPath: string; tunnelId: string }): string[] {\n'
    "  return ['tunnel', '--no-autoupdate', '--loglevel', 'info', '--metrics', `127.0.0.1:${options.metricsPort}`, '--config', options.configPath, 'run', options.tunnelId];\n"
    '}',
    'export function runTokenArgs(options: { metricsPort: number }): string[] {\n'
    "  return ['tunnel', '--no-autoupdate', '--loglevel', 'info', '--metrics', `127.0.0.1:${options.metricsPort}`, 'run'];\n"
    '}',
    'export function parseLoginUrl(text: string): string | null {\n'
    '  const match = /https:\\/\\/dash\\.cloudflare\\.com\\/argotunnel[^\\s"\'<>]*/.exec(text);\n'
    '  return match ? match[0] : null;\n'
    '}',
    'export function tunnelCnameTarget(tunnelId: string): string { return `${tunnelId.toLowerCase()}.cfargotunnel.com`; }',
    'const LABEL = /^[a-z0-9](?:[a-z0-9-]{0,61}[a-z0-9])?$/;',
    "export function isSubdomainLabel(name: string): boolean { return typeof name === 'string' && LABEL.test(name); }",
    'export function isDomainName(value: string): boolean {\n'
    "  if (typeof value !== 'string' || value.length < 3 || value.length > 253) return false;\n"
    "  const labels = value.split('.');\n"
    '  return labels.length >= 2 && labels.every(label => LABEL.test(label));\n'
    '}',
    'export function defaultSubdomain(computerName: string, hostId: string): string {\n'
    "  const suffix = hostId.toLowerCase().replace(/[^a-z0-9]/g, '').slice(0, 4);\n"
    "  const tail = suffix ? `-${suffix}` : '';\n"
    "  const room = 63 - 'lair-'.length - tail.length;\n"
    "  const cleaned = computerName.toLowerCase().replace(/\\.local$/, '').replace(/[^a-z0-9]+/g, '-').replace(/^-+|-+$/g, '').slice(0, room).replace(/-+$/g, '');\n"
    "  return `lair-${cleaned || 'pc'}${tail}`;\n"
    '}',
    'export function fqdnOf(subdomain: string, zone: string): string { return `${subdomain}.${zone}`; }',
]
# spec copy (each replaced exactly once): KD-1 ASCII `\s` / trim, KD-2 ASCII toLowerCase, KD-3 exact (BigInt) parts.
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
ASCII_LOWER = ".replace(/[A-Z]+/g, u => u.toLowerCase())"
SPEC_EDITS = [
    ('/version\\s+(', f'/version{ASCII_WS}+('),
    ('version.trim()', f"version.replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '')"),
    ('[Number(match[1]), Number(match[2]), Number(match[3])]', '[BigInt(match[1]), BigInt(match[2]), BigInt(match[3])]'),
    ('argotunnel[^\\s"', 'argotunnel[^\\t\\n\\v\\f\\r "'),
    ('tunnelId.toLowerCase()', 'tunnelId' + ASCII_LOWER),
    ('hostId.toLowerCase()', 'hostId' + ASCII_LOWER),
    ('computerName.toLowerCase()', 'computerName' + ASCII_LOWER),
]


# ---------------------------------------------------------------- cases
def lair_copy():
    """route.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec.ts: route.ts with SPEC_EDITS."""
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
    out = []
    for w in ROUTE_LINES:
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (w[:50], hits)
        out.append(w)
    s = '\n'.join(out) + '\n'
    (dst / 'route.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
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
    return cases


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
    """root: optional mutant root.pruv. Returns (exe, err, txt_waits)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    full = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    waits = False
    if backend == 'llvm':
        errs = full['errors']
        if full['rc'] == 0 or not errs or errs[0].get('code') != LLVM_WAIT[0] or LLVM_WAIT[1] not in json.dumps(errs[0]):
            return None, f'rs/llvm: expected the {LLVM_WAIT} refusal, got rc={full["rc"]} {errs or full["stderr"]}', False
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
        extra, err = g.build_llvm_objects(sol['ll'], 'tunnelargs', str(out))
        if err:
            raise RuntimeError(err)
    txt = Path(sol['rs'])
    if waits:
        txt = out / 'txt_wait.rs'
        txt.write_text('pub fn login_args() -> Vec<String> { vec![] }\n'
                       'pub fn create_args(_a: &str, _b: &str, _c: &str) -> Vec<String> { vec![] }\n'
                       'pub fn route_dns_args(_a: &str, _b: &str, _c: &str) -> Vec<String> { vec![] }\n'
                       'pub fn delete_args(_a: &str, _b: &str) -> Vec<String> { vec![] }\n'
                       'pub fn run_args(_p: i64, _c: &str, _t: &str) -> Vec<String> { vec![] }\n'
                       'pub fn run_token_args(_p: i64) -> Vec<String> { vec![] }\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HERE / 'hand/tunnelargs.rs')).replace('@TXTWAIT@', 'true' if waits else 'false')
                       .replace('@OUTIMPL@', OUTIMPL if backend == 'llvm' else ''))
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
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd, waits = [], [], 0
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # only KD-1 / KD-2 / KD-3 make the spec column differ (judge.mjs)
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
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        kinds = {}
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}; *Args cells waiting (LG-27 / LG-25): {waits}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
OUTIMPL = 'impl Out for sol::pruv_owned::PruvOwned<u8> { fn text(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }'

MUTANTS = [
    ('version_word_n', 'lower(t[p + 6]) == 110;', 'lower(t[p + 6]) == 109;'),
    ('version_no_space', 'if i > p + 7 {', 'if i >= p + 7 {'),
    ('digits_empty', '  if k == i {\n    return -1;', '  if k < i {\n    return -1;'),
    ('parts_tail', 'if k != hi {', 'if k > hi {'),
    ('at_least_minor', 'return left.minor > right.minor;', 'return left.minor < right.minor;'),
    ('url_gt', ' && b != 62;', ';'),
    ('label_63', 'hi - lo > 63', 'hi - lo > 64'),
    ('domain_253', 'n > 253', 'n > 254'),
    ('local_strip', 'if end >= 6 && name[end - 6] == 46', 'if end > 6 && name[end - 6] == 46'),
    ('dash_room', 'if kept + 1 >= room {', 'if kept + 1 > room {'),
    ('suffix_4', 'while k < len(host_id) && count < 4', 'while k < len(host_id) && count < 5'),
    ('room_lair', 'let room: i64 = 63 - 5 - tail;', 'let room: i64 = 63 - 4 - tail;'),
    ('cname_z', 'if c >= 65 && c <= 90 {', 'if c >= 65 && c < 90 {'),
    ('fqdn_dot', 's = string_push_str(move s, ".");', 's = string_push_str(move s, "-");'),
    ('create_o', 'string_from("-o")', 'string_from("--output")'),
    ('run_config', 'string_from(config_path)', 'string_from(tunnel_id)'),
    ('metrics_host', '"127.0.0.1:"', '"127.0.0.1 "'),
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
              + ('; args, run: wait (LG-27 / LG-25)' if waits else ''))
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
