"""LMAP-Q runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm (the text entries wait on rs/llvm: L-LG11 / L-LG13 / LG-25, asserted as the exact
codegen/unsupported_type error); mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '657ef63e'
ROUTE, SERVER = 'src/remote/ssh-route.ts', 'src/desktop/remote-routes/ssh-server.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,200000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two files at LAIR_COMMIT under src/ (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'
MARK = '// ---------------------------------------------------------------- TEXT ENTRIES'
# rs/llvm: the first text entry refused, as LGAP-LLVM leaves it (R-6f-8 Option<String> results are Rust only).
LLVM_WAIT = ('unsupported_type', 'parse_test')

# The exact source lines judged (asserted once each), in order.
ROUTE_LINES = [
    "export type SshKeyType = 'ssh-ed25519' | 'ecdsa-sha2-nistp256' | 'ssh-rsa';",
    "export interface SshPublicKey { type: SshKeyType; base64: string; /** 'type base64' 한 줄(주석 없음) */ line: string }",
    'const HOST_LABEL = /^[A-Za-z0-9](?:[A-Za-z0-9-]{0,61}[A-Za-z0-9])?$/;',
    'const BASE64 = /^[A-Za-z0-9+/]+={0,2}$/;',
    'const KEY_PREFIX: Record<SshKeyType, string> = {\n'
    "  'ssh-ed25519': 'AAAAC3NzaC1lZDI1NTE5',\n"
    "  'ecdsa-sha2-nistp256': 'AAAAE2VjZHNhLXNoYTItbmlzdHAyNTY',\n"
    "  'ssh-rsa': 'AAAAB3NzaC1yc2E',\n"
    '};',
    'export function isTailscaleAddress(host: string): boolean {\n'
    '  const match = /^(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})\\.(\\d{1,3})$/.exec(host);\n'
    '  if (!match) return false;\n'
    '  const [a, b] = [Number(match[1]), Number(match[2])];\n'
    '  return a === 100 && b >= 64 && b <= 127;\n'
    '}',
    'const KEY_TYPES = Object.keys(KEY_PREFIX) as SshKeyType[];',
    'function isKeyType(value: unknown): value is SshKeyType {\n'
    "  return typeof value === 'string' && (KEY_TYPES as string[]).includes(value);\n"
    '}',
    'function isIpv4(value: string): boolean {\n'
    "  const parts = value.split('.');\n"
    '  return parts.length === 4 && parts.every(part => /^\\d{1,3}$/.test(part) && Number(part) <= 255);\n'
    '}',
    'export function isValidSshHost(value: unknown): value is string {\n'
    "  if (typeof value !== 'string' || value.length === 0 || value.length > 253) return false;\n"
    '  if (/^[\\d.]+$/.test(value)) return isIpv4(value);\n'
    "  return value.split('.').every(label => HOST_LABEL.test(label));\n"
    '}',
    'export function isValidSshPort(value: unknown): value is number {\n'
    "  return typeof value === 'number' && Number.isInteger(value) && value >= 1 && value <= 65535;\n"
    '}',
    'export function parseSshPublicKey(text: unknown): SshPublicKey | null {\n'
    "  if (typeof text !== 'string') return null;\n"
    '  const trimmed = text.trim();\n'
    '  if (trimmed.length === 0 || trimmed.length > 8192 || /[\\r\\n\\0]/.test(trimmed)) return null;\n'
    '  const parts = trimmed.split(/\\s+/);\n'
    '  const type = parts[0] as SshKeyType;\n'
    '  const base64 = parts[1];\n'
    '  if (!isKeyType(type) || !base64 || base64.length > 8000 || !BASE64.test(base64) || base64.length % 4 !== 0) return null;\n'
    '  if (!base64.startsWith(KEY_PREFIX[type])) return null;\n'
    '  return { type, base64, line: `${type} ${base64}` };\n'
    '}',
    'export function buildKnownHostsLine(host: string, port: number, hostKey: string): string | null {\n'
    '  const key = parseSshPublicKey(hostKey);\n'
    '  if (!key || !isValidSshHost(host) || !isValidSshPort(port)) return null;\n'
    '  return `${port === 22 ? host : `[${host}]:${port}`} ${key.line}`;\n'
    '}',
]
SERVER_LINES = [
    "export type PackageManager = 'apt-get' | 'dnf' | 'zypper' | 'pacman';",
    'export function pickPackageManager(osIds: string[], available: PackageManager[]): PackageManager | null {\n'
    '  const hints: Array<[PackageManager, string[]]> = [\n'
    "    ['apt-get', ['debian', 'ubuntu']],\n"
    "    ['dnf', ['fedora', 'rhel', 'centos', 'rocky', 'almalinux']],\n"
    "    ['zypper', ['suse', 'opensuse', 'sles']],\n"
    "    ['pacman', ['arch', 'manjaro']],\n"
    '  ];\n'
    '  for (const [manager, names] of hints) {\n'
    '    if (available.includes(manager) && osIds.some(id => names.some(name => id.includes(name)))) return manager;\n'
    '  }\n'
    '  return available[0] ?? null;\n'
    '}',
    'const INSTALL_COMMANDS: Record<PackageManager, string> = {\n'
    "  'apt-get': 'sudo apt-get install -y openssh-server',\n"
    "  dnf: 'sudo dnf install -y openssh-server',\n"
    "  zypper: 'sudo zypper --non-interactive install openssh',\n"
    "  pacman: 'sudo pacman -S --noconfirm openssh',\n"
    '};',
    'export function buildLinuxEnableCommand(manager: PackageManager | null, installed: boolean, unit: string): string | null {\n'
    "  const name = unit.replace(/\\.service$/, '');\n"
    "  if (!/^[A-Za-z0-9._@-]{1,64}$/.test(name)) return null;\n"
    '  const start = `sudo systemctl enable --now ${name}`;\n'
    '  if (installed) return start;\n'
    '  return manager ? `${INSTALL_COMMANDS[manager]} && ${start}` : null;\n'
    '}',
]
# KD-1 spec copy: the two Unicode whitespace spots in their ASCII forms (each replaced exactly once).
ASCII_WS = '[\\t\\n\\v\\f\\r ]'
SPEC_EDITS = [('const trimmed = text.trim();', f"const trimmed = text.replace(/^{ASCII_WS}+|{ASCII_WS}+$/g, '');"),
              ('trimmed.split(/\\s+/)', f'trimmed.split(/{ASCII_WS}+/)')]


# ---------------------------------------------------------------- cases
def lair_copy():
    """sshroute.ts / sshserver.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy) and one export each;
    spec.ts: sshroute.ts with SPEC_EDITS."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f, wanted, name, export in ((ROUTE, ROUTE_LINES, 'sshroute.ts', 'export { KEY_TYPES, isKeyType, isIpv4 };'),
                                    (SERVER, SERVER_LINES, 'sshserver.ts', '')):
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            text = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                  check=True).stdout
        lines = text.split('\n')
        out = []
        for w in wanted:
            n = w.count('\n') + 1
            hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
            assert hits == 1, (f, w[:40], hits)
            out.append(w)
        out.append(export)
        texts[name] = '\n'.join(out) + '\n'
        (dst / name).write_text(texts[name])
    s = texts['sshroute.ts']
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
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
        extra, err = g.build_llvm_objects(sol['ll'], 'sshline', str(out))
        if err:
            raise RuntimeError(err)
    txt = Path(sol['rs'])
    if waits:
        txt = out / 'txt_wait.rs'
        txt.write_text('pub fn parse_test(_t: &str) -> Option<String> { None }\n'
                       'pub fn build_known_hosts_line(_h: &str, _p: i64, _k: &str) -> Option<String> { None }\n'
                       'pub fn pick_package_manager(_i: &Vec<String>, _a: &[i64]) -> Option<i64> { None }\n'
                       'pub fn build_linux_enable_command(_m: Option<i64>, _i: bool, _u: &str) -> Option<String> { None }\n')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@TXT@', str(txt))
                       .replace('@HAND@', str(HERE / 'hand/sshline.rs')).replace('@TXTWAIT@', 'true' if waits else 'false'))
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
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; KD-1 judged by spec: '
              f'{len(kd)} {kinds}; text cells waiting (L-LG11/L-LG13/LG-25): {waits}')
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
    ('prefix_rsa', 'return code == 2 && hi - lo >= 15 && eq_range(t, lo, "AAAAB3NzaC1yc2E", 0, 15);', 'return code == 2;'),
    ('port22', 'if port == 22 {', 'if port == 2222 {'),
    ('pick_order', '  while manager < 4\n', '  manager = 1;\n  while manager < 4\n'),
    ('pick_fallback', '  return Some(available[0]);', '  return Some(available[len(available) - 1]);'),
    ('rhel_hint', 'includes(id, "rhel") || ', ''),
    ('service_strip', 'if len(unit) >= 8 && eq_range(unit, len(unit) - 8, ".service", 0, 8) {', 'if false {'),
    ('unit_64', '  if end == 0 || end > 64 {', '  if end == 0 || end > 65 {'),
    ('unit_at', '&& c != 64 && c != 45', '&& c != 45'),
    ('enable_and', 's = string_push_str(move s, " && ");', 's = string_push_str(move s, " ; ");'),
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
              + ('; known/pick/enable: wait (L-LG11/L-LG13/LG-25)' if waits else ''))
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
