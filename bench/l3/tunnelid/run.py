"""LMAP-PF source comparison, mutation checks and performance smoke."""
import argparse
import importlib.util
import itertools
import json
import random
import re
import subprocess
import sys
from pathlib import Path

# First fixtures: grammar decision table measured with Node v26.4.0 net.isIP.
IP_GRAMMAR = [
    ("", 0),
    (" ", 0),
    (".", 0),
    (":", 0),
    ("::", 6),
    (":::", 0),
    ("::::", 0),
    ("1::", 6),
    ("::1", 6),
    (":1", 0),
    ("1:", 0),
    ("1::2", 6),
    ("1::2::3", 0),
    ("1:2:3:4:5:6:7:8", 6),
    ("1:2:3:4:5:6:7:8:9", 0),
    ("1:2:3:4:5:6:7", 0),
    ("1:2:3:4:5:6:7::", 6),
    ("::1:2:3:4:5:6:7", 6),
    ("1:2:3:4:5:6:7::8", 0),
    ("1:2:3:4:5:6:7:8::", 0),
    ("1:2:3:4:5:6::8", 6),
    ("::1:2:3:4:5:6:7:8", 0),
    ("1:2:3:4:5:6:7:", 0),
    ("1:2:3:4:5:6:7:::", 0),
    ("ABCD::Ef", 6),
    ("abcd::ffff", 6),
    ("0:0:0:0:0:0:0:0", 6),
    ("0000::0000", 6),
    ("abcde::1", 0),
    ("::00000", 0),
    ("g::1", 0),
    ("::G", 0),
    ("::é", 0),
    ("0.0.0.0", 4),
    ("127.0.0.1", 4),
    ("1.2.3.4", 4),
    ("255.255.255.255", 4),
    ("256.1.1.1", 0),
    ("300.1.1.1", 0),
    ("1.1.1.256", 0),
    ("1.1.1.300", 0),
    ("249.250.254.255", 4),
    ("1.9.10.99", 4),
    ("100.199.200.209", 4),
    ("01.2.3.4", 0),
    ("1.02.3.4", 0),
    ("1.2.3.00", 0),
    ("000.0.0.0", 0),
    ("1.2.3", 0),
    ("1.2.3.4.5", 0),
    ("1..3.4", 0),
    (".1.2.3.4", 0),
    ("1.2.3.4.", 0),
    ("+1.2.3.4", 0),
    ("-1.2.3.4", 0),
    ("0x1.2.3.4", 0),
    ("１.2.3.4", 0),
    ("1.2.3.a", 0),
    ("1.2.3.0000", 0),
    ("1.2.3.4%eth0", 0),
    ("1.2.3.4/32", 0),
    ("::ffff:1.2.3.4", 6),
    ("::1.2.3.4", 6),
    ("1:2:3:4:5:6:1.2.3.4", 6),
    ("1:2:3:4:5:6:7:1.2.3.4", 0),
    ("1:2:3:4:5::1.2.3.4", 6),
    ("1:2:3:4:5:6::1.2.3.4", 0),
    ("1:2:3:4:5:1.2.3.4", 0),
    ("1.2.3.4::", 0),
    ("::ffff:01.2.3.4", 0),
    ("::ffff:1.2.3.256", 0),
    ("::ffff:1.2.3.4:0", 0),
    ("fe80::1%eth0", 6),
    ("fe80::1%", 0),
    ("fe80::1%%", 0),
    ("fe80::1%é", 0),
    ("fe80::1%a_b", 0),
    ("fe80::1%a+b", 0),
    ("fe80::1%a~b", 0),
    ("fe80::1%a:b.c-d9Z", 6),
    ("fe80::1%a%b", 0),
    ("::%-", 6),
    ("::%:", 6),
    ("::%.", 6),
    ("%eth0", 0),
    ("::ffff:1.2.3.4%en0", 6),
    ("1:2:3:4:5:6:7:8%1", 6),
    ("[::1]", 0),
    ("[fe80::1%en0]", 0),
    ("::1/128", 0),
    (" 1.2.3.4", 0),
    ("1.2.3.4 ", 0),
    (" ::1", 0),
    ("::1 ", 0),
    ("1.2.3.4\n", 0),
    ("::1\n", 0),
    ("::1\r", 0),
    ("::1\u2028", 0),
    ("::1\t", 0),
    (" ::1", 0),
    ("::1\u0000", 0),
    ("::1%en0\n", 0),
    ("\n", 0),
    ("::%0a", 6),
    ("::%a b", 0),
]

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
ROOT = HERE / 'root.pruv'
HAND = HERE / 'hand/tunnelid.rs'
MANIFEST = HERE / 'pruv.json'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '509849fc'
IDENTITY = 'src/remote/identity.ts'

EXCERPTS = [
    (8, """import { isIP } from 'node:net';
"""),
    (24, """function header(request: IncomingMessage, name: string): string | null {
  const value = request.headers[name];
  if (Array.isArray(value)) return value.length === 1 ? value[0] : null;
  return typeof value === 'string' ? value : null;
}
"""),
    (30, """export function tailscaleIdentity(request: IncomingMessage): TunnelIdentity {
  const funnel = request.headers['tailscale-funnel-request'] !== undefined;
  const login = funnel ? null : header(request, 'tailscale-user-login')?.trim().toLowerCase() || null;
  return { tunnel: 'tailscale', identity: login ? `tailscale:${login}` : null, login, funnel, source: null };
}
"""),
    (37, """export function cloudflareIdentity(request: IncomingMessage, trustIpHeader = true): TunnelIdentity {
  if (!trustIpHeader) return { tunnel: 'cloudflare', identity: null, login: null, funnel: false, source: null };
  const ip = header(request, 'cf-connecting-ip')?.trim() ?? '';
  return { tunnel: 'cloudflare', identity: null, login: null, funnel: false, source: isIP(ip) ? ip.toLowerCase() : null };
}
"""),
]

PRELUDE = """
type IncomingMessage = { headers: Record<string, string | string[] | undefined> };
type TunnelIdentity = {
  tunnel: 'tailscale' | 'cloudflare';
  identity: string | null;
  login: string | null;
  funnel: boolean;
  source: string | null;
};
"""


def lair_copy(copy):
    source = ((Path(copy) / IDENTITY).read_text(encoding='utf-8') if copy else subprocess.check_output(
        ['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{IDENTITY}'], text=True)).split('\n')
    pinned = []
    for first, excerpt in EXCERPTS:
        for number, line in enumerate(excerpt.splitlines(), first):
            if source[number - 1:number] != [line]:
                raise ValueError(f'{IDENTITY}:{number} differs from the pinned judge line')
            pinned.append(source[number - 1])
    dst = WORK / 'lair'
    dst.mkdir(parents=True, exist_ok=True)
    (dst / 'lair.ts').write_text(PRELUDE + '\n'.join(pinned) + '\n', encoding='utf-8')
    return dst


def fixtures(seed, count):
    for text, expected in IP_GRAMMAR:
        yield dict(op='P', text=text, expected=expected)
    for header, funnel in itertools.product(
        (None, [], [''], [' Alice@EXAMPLE.Com '], ['Alice', 'Bob'], '', ' \t\n\v\f\r ',
         ' \t\n\v\f\rAlice@EXAMPLE.Com \t\n\v\f\r', 'Z', 'a\0 B', '한😀Z', 'x' * 100000 + 'Z'),
        (None, '', [], ['present']),
    ):
        c = dict(op='T')
        if header is not None:
            c['header'] = header
        if funnel is not None:
            c['funnelHeader'] = funnel
        yield c
    for text in ('', 'a', 'alice@example.com', 'x y', '한😀', 'à', 'a\0b'):
        yield dict(op='I', text=text)
    for header, trust in itertools.product(
        (None, [], [''], ['::'], ['::1', '::2'], '', ' A ', '01.2.3.4', 'fe80::1%é',
         ' \t2001:DB8::1%EN0\r\n', ' \v255.0.0.1\f', '1.2.3.4\n', 'x' * 100000),
        (False, True),
    ):
        c = dict(op='C', trust=trust)
        if header is not None:
            c['header'] = header
        yield c

    for text in ('\u00a0alice\u00a0', '\ufeffalice', 'alice\u2028', '\u00a0'):
        yield dict(op='T', header=text, kd=True)
    for text in ('À', 'İ', 'ΟΣ'):
        yield dict(op='T', header=text, kd=True)
    yield dict(op='C', header='\u00a02001:DB8::1', trust=True, kd=True)

    rng = random.Random(seed)
    alphabet = '0123456789abcdefABCDEF:.%gG x'
    for k in range(count):
        junk = ''.join(rng.choices(alphabet, k=rng.randrange(46)))
        yield dict(op='P', text=junk)
        v4 = '.'.join(str(rng.randrange(256)) for _ in range(4))
        yield dict(op='P', text=v4)
        groups = [format(rng.randrange(65536), 'X' if k % 2 else 'x') for _ in range(8)]
        yield dict(op='P', text=':'.join(groups))
        # Rotate the run through all eight starts, with widths from one through eight.
        start = k % 8
        width = rng.randint(1, 8 - start)
        compressed = ':'.join(groups[:start]) + '::' + ':'.join(groups[start + width:])
        yield dict(op='P', text=compressed + ('%eN.0-:A' if k % 2 else ''))
        yield dict(op='P', text=':'.join(groups[:6] + [v4]))
        tail_start = k % 6
        width = rng.randint(1, 6 - tail_start)
        tail = ':'.join(groups[:tail_start]) + '::' + ':'.join(groups[tail_start + width:6] + [v4])
        yield dict(op='P', text=tail)
        yield dict(op='C', trust=True, header=[' \r' + (compressed if k % 2 else junk) + '\t'])
        text = ''.join(rng.choices('abcABC XYZ012\t\n\0한😀é', k=rng.randrange(46)))
        yield dict(op='T', header=text if k % 2 else [text])


def token(value):
    return value.encode('utf-8').hex() or '~'


def case_line(c):
    op = c['op']
    if op in ('P', 'I'):
        return f"{op} {token(c['text'])}"
    header = c.get('header')
    count = len(header) if isinstance(header, list) else int(header is not None)
    value = (header[0] if isinstance(header, list) else header) if count == 1 else ''
    flag = ('funnelHeader' in c) if op == 'T' else c['trust']
    return f'{op} {int(flag)} {count} {token(value)}'


def judged_cases(args):
    cases = list(fixtures(args.seed, args.random))
    path = WORK / 'cases.json'
    path.write_text(json.dumps(cases), encoding='utf-8')
    output = subprocess.check_output(
        ['node', str(HERE / 'judge.mjs'), str(lair_copy(args.lair_copy)), str(path)], text=True)
    rows = output.splitlines()
    if len(rows) != len(cases):
        raise ValueError(f'Node returned {len(rows)} rows for {len(cases)} cases')
    expected = []
    kd_count = 0
    for index, (row, case) in enumerate(zip(rows, cases)):
        lair, spec = row.split('\t')
        if case.get('kd'):
            kd_count += 1
        elif lair != spec:
            raise ValueError(f'case {index}: Lair {lair!r} differs from spec {spec!r}')
        expected.append(spec)
    inputs = WORK / 'cases.txt'
    inputs.write_text(''.join(case_line(c) + '\n' for c in cases), encoding='utf-8')
    print(f'Node source and spec compared on {len(expected)} cases ({kd_count} known-difference cases)', flush=True)
    return inputs, expected


MUTANTS = [
    ('ipv4_leading_zero', ' || (digits != 0 && octet == 0)', ''),
    ('ipv4_octet_limit', '(octet == 25 && d > 5)', '(octet == 25 && d >= 5)'),
    ('ipv6_group_width', 'if i - start == 4 {', 'if i - start == 3 {'),
    ('ipv6_zero_width_compression', 'return if compressed { groups < 8 }',
     'return if compressed { groups <= 8 }'),
    ('ipv6_ipv4_tail', 'return if compressed { groups < 6 }', 'return if compressed { groups <= 6 }'),
    ('ipv6_empty_zone', 'if i == n { return 0; }', ''),
    ('zone_dash', '|| byte == 45 || byte == 46', '|| byte == 95 || byte == 46'),
    ('login_funnel', 'if funnel || count != 1 { return string_new(); }',
     'if count != 1 { return string_new(); }'),
    ('ascii_upper_z', 'if 65 <= byte && byte <= 90 {', 'if 65 <= byte && byte < 90 {'),
]


def check_structure(source):
    pattern = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pruv, hand = pattern.findall(source), pattern.findall(HAND.read_text())
    if pruv != hand:
        raise ValueError(f'function order mismatch: {pruv} vs {hand}')
    print(f'structure: {len(pruv)} functions in the same order')
    for name, old, _ in MUTANTS:
        if source.count(old) != 1:
            raise ValueError(f'mutant {name}: expected exactly one edit site')


def build(g, backend, root, out):
    out.mkdir(parents=True, exist_ok=True)
    manifest = root.parent / MANIFEST.name
    if root != ROOT:
        manifest.write_text(MANIFEST.read_text())
    compiled = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest)])
    if compiled['rc']:
        if compiled['errors']:
            return None, compiled['errors']
        raise RuntimeError(compiled['stderr'])
    extra = []
    if compiled['ll']:
        extra, error = g.build_llvm_objects(compiled['ll'], 'tunnelid', str(out))
        if error:
            raise RuntimeError(error)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', compiled['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    subprocess.run([g.RUSTC, '-O', '--edition', '2021', *(['--cfg', 'llvm'] if compiled['ll'] else []), str(harness), '-o', str(exe), *extra], check=True)
    return exe, None


def compare(exe, inputs, expected, *, mutant=False):
    output = subprocess.check_output([str(exe), 'cases', str(inputs)], text=True, timeout=1200)
    rows = output.splitlines()
    if len(rows) != len(expected):
        raise ValueError(f'runner returned {len(rows)} rows for {len(expected)} cases')
    differences = []
    for index, (row, want) in enumerate(zip(rows, expected)):
        hand, pruv = row.split('\t')
        for name, actual in [('hand', hand), ('pruv', pruv)]:
            if actual != want:
                if mutant and name == 'hand':
                    raise ValueError(f'hand disagrees with Node in case {index}')
                differences.append((index, name, want, actual))
    return differences


def run_mutants(g, source, inputs, expected):
    results = {}
    for name, old, new in MUTANTS:
        directory = WORK / 'mutants' / name
        directory.mkdir(parents=True, exist_ok=True)
        root = directory / ROOT.name
        root.write_text(source.replace(old, new))
        exe, rejection = build(g, 'rust', root, directory / 'build')
        if rejection:
            status = f'rejected ({rejection[0]})'
        else:
            differences = compare(exe, inputs, expected, mutant=True)
            status = f'killed ({len(differences)} cases)' if differences else 'SURVIVED'
        results[name] = status
        print(f'{name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=2))
    return 'SURVIVED' in results.values()


def run_perf(exe, cells, rounds):
    failed = False
    for cell in cells:
        output = subprocess.check_output([str(exe), 'perf', str(rounds), cell], text=True, timeout=1800)
        rows = {}
        for line in output.splitlines():
            row = json.loads(line)
            rows.setdefault(row['name'], {})[row['lane']] = row
        for name, lanes in rows.items():
            hand, pruv = lanes['hand'], lanes['pruv']
            match = hand['check'] == pruv['check']
            failed |= not match
            ratio = pruv['median_ns'] / max(hand['median_ns'], 1)
            print(f"{cell} {name}: hand {hand['per_call_ns']:.2f} ns, Pruv {pruv['per_call_ns']:.2f} ns, "
                  f"ratio {ratio:.3f}, allocs/round {hand['allocs_per_round']}/{pruv['allocs_per_round']}"
                  f"{'' if match else ' CHECK MISMATCH'}")
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=4000)
    parser.add_argument('--rounds', type=int, default=5)
    parser.add_argument('--cells', default='M,L')
    parser.add_argument('--lair-copy', help='directory containing src/ from the pinned Lair commit')
    args = parser.parse_args()
    cells = args.cells.split(',')
    if args.rounds < 1 or args.random < 0 or any(cell not in ('M', 'L') for cell in cells):
        parser.error('expected positive rounds, non-negative random count, and cells M,L')
    source = ROOT.read_text()
    check_structure(source)
    WORK.mkdir(exist_ok=True)
    if args.only != 'perf':
        inputs, expected = judged_cases(args)

    common = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
    shared = importlib.util.module_from_spec(common)
    common.loader.exec_module(shared)
    g, _ = shared.configure(WORK)
    failed = False
    for compiler, backend in shared.PAIRS:
        exe, rejection = build(g, backend, ROOT, WORK / f'{compiler}_{backend}')
        if rejection:
            print(f'{compiler}/{backend}: compile/verify failed: {rejection}')
            failed = True
            continue
        if args.only in (None, 'cases', 'mutants'):
            differences = compare(exe, inputs, expected)
            print(f'{compiler}/{backend}: {len(expected)} cases, {len(differences)} unexplained differences')
            for index, lane, want, actual in differences[:8]:
                print(f'  {index} {lane}: expected {want[:100]}, got {actual[:100]}')
            failed |= bool(differences)
        if args.only in (None, 'perf'):
            print(f'{compiler}/{backend}: performance smoke')
            failed |= run_perf(exe, cells, args.rounds)
    if not failed and args.only in (None, 'mutants'):
        failed |= run_mutants(g, source, inputs, expected)
    return int(failed)


if __name__ == '__main__':
    sys.exit(main())
