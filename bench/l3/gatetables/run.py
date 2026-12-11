"""LMAP-CH / LMAP-XX runner: generated cases (every table entry, near misses, inherited keys, random) judged by Node on the Lair
source at dc75b4738 (src/shared/remote-channels.ts and src/shared/host-admin.ts whole, request-gate.ts lines 18, 98 and 203),
hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; a structure check;
perf cells M (100 names) / L (100,000 names) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells: M (100 names x 1000 passes) and L (100,000 names)')
ap.add_argument('--lair-copy', help='a folder holding src/shared/{remote-channels,host-admin}.ts and '
                'src/host/request-gate.ts at LAIR_COMMIT, same relative paths (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/gatetables.rs'

# ---------------------------------------------------------------- the lair copy
# request-gate.ts imports the table and the `HostAdminKind` type of host-admin.ts
CH, HA, RG = 'src/shared/remote-channels.ts', 'src/shared/host-admin.ts', 'src/host/request-gate.ts'
# the two table files whole: line count and sha256 of the text
WHOLE = [(CH, 64, '0cee26a236ac97f1dfc63307ff09ccf9a02b141034cda99ae74444f282a146b2'),
         (HA, 39, '559942c883d367353fc101f016f1404c595fef0251cc7661f6decc653351c067')]
# request-gate.ts: the import line of host-admin.ts and the two lines the host-admin gate runs (number, sha256 of the line)
GATE_LINES = [(18, 'c5e4583046a91094ac75c75c252b996b59221e43c31ecc71d6ef9675b6c0884e'),
              (98, 'bb4d70a2fb793765799d31a9481176fcb2d8b8291d9d5bf0eae177254ddbb6b6'),
              (203, 'f02da602974b11e3f42082a84d0e7882359178525cb148107a5cf39c64a5357b')]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    for path, n, sha in WHOLE:
        s = source_text(path)
        assert s.count('\n') == n and s.endswith('\n'), (path, s.count('\n'))
        assert hashlib.sha256(s.encode()).hexdigest() == sha, (path, hashlib.sha256(s.encode()).hexdigest())
        (dst / Path(path).name).write_text(s)
    rg = source_text(RG).split('\n')
    lines = []
    for ln, sha in GATE_LINES:
        got = hashlib.sha256(rg[ln - 1].encode()).hexdigest()
        assert got == sha, (RG, ln, got)
        lines.append(rg[ln - 1])
    head, hits = re.subn(r"from '\.\./shared/host-admin'", "from './host-admin.ts'", lines[0])
    assert hits == 1, hits
    gate = (head + '\n' + lines[1] + '\nconst table: Record<string, (args: unknown[]) => string> = {\n'
            + lines[2] + "\n};\nexport const hostAdminGate = table['remote:host-admin'];\n")
    (dst / 'gate.ts').write_text(gate)
    print(f'source: {LAIR_COMMIT} {CH} {WHOLE[0][1]} lines (sha256 {WHOLE[0][2]}); {HA} {WHOLE[1][1]} lines '
          f'(sha256 {WHOLE[1][2]}); {RG} lines {", ".join(str(ln) for ln, _ in GATE_LINES)}')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def tables():
    """the tables read back from the hand: channels, door actions, view keys, change keys (the judge checks them
    against Lair on the C case)"""
    t = HAND.read_text()
    blocks = re.findall(r'let (?:table|views|changes): \[&str; \d+\] = \[(.*?)\];', t, re.S)
    assert len(blocks) == 6 and blocks[0] == blocks[1] and blocks[2] == blocks[3]
    return tuple(re.findall(r'"([^"]*)"', blocks[i]) for i in (0, 2, 4, 5))


def near(s, r):
    """one byte off: each position changed, dropped; one added at each end and inside; case flips; spacing"""
    out = []
    for i in range(len(s)):
        out.append(s[:i] + chr(ord(s[i]) ^ 1) + s[i + 1:])
        out.append(s[:i] + s[i + 1:])
    out += [s + 'x', 'x' + s, s + ' ', ' ' + s, s + '\0', s.upper(), s[:1].upper() + s[1:], s + 'é', s[:-1] + 'é']
    out += [s[:k] for k in range(1, len(s))]                  # prefix-only
    i = r.randrange(len(s) + 1)
    out.append(s[:i] + r.choice('-:.az') + s[i:])
    return out


INHERITED = ['toString', '__proto__', 'constructor', 'hasOwnProperty', 'valueOf', 'isPrototypeOf',
             'propertyIsEnumerable', 'toLocaleString', '__defineGetter__', '__lookupGetter__', 'length', 'prototype']
ODD = ['', ' ', 'remote:', 'internal:', 'device.', 'remote.', 'remote', 'device', 'person-', 'oidc', 'cli-', 'view',
       'change', 'remote:host-admin:status', 'status\n', '😀', 'é', '한글', 'remote:logs\0']


# fixed cases (LMAPWXWY-T1): every table name with each control character, '"', '\\', U+2028, U+2029 and U+FEFF
# appended and prepended, those characters alone, the empty name, and near misses of the two new channels.
# A lone surrogate cannot be a Rust str: host-side.
ODD_CHARS = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']


def fixed_names(names):
    out = ['', 'remote:theme-transfer ', ' remote:theme-transfer', 'remote:theme-transfers', 'remote:theme-packages',
           'remote:theme-package ', 'remote:theme-packag', 'remote:theme-changed'] + ODD_CHARS
    for s in names:
        for ch in ODD_CHARS:
            out += [s + ch, ch + s]
    return out


def boundary_names(lists):
    """every table entry as is, with one byte added / dropped / case-changed at either end, the empty name, names an
    object inherits, and the first and last entry of each list again"""
    out = ['', 'constructor', 'toString', '__proto__']
    for names in lists:
        for s in names:
            out += [s, s + 'a', 'a' + s, s[:-1], s[1:], s[:-1] + s[-1].upper(), s[:1].upper() + s[1:], s.upper()]
        out += [names[0], names[-1]]
    return out


def gen_cases():
    r = random.Random(args.seed)
    ch, dr, views, changes = tables()
    ha = views + changes
    names = ch + dr + ha + INHERITED + ODD
    for s in ch + dr + ha:
        names += near(s, r)
    cases = [{'p': 'C', 'views': views, 'changes': changes}]
    for n in names:
        for p in 'RDH':
            cases.append({'p': p, 'name': hx(n)})
    alpha = 'abcdefghijklmnopqrstuvwxyz-:._ ' + 'ABZ0é😀'
    pool = ch + dr + ha + INHERITED
    for _ in range(args.random):
        k = r.random()
        if k < 0.4:
            n = r.choice(pool)
            if r.random() < 0.7:
                n = r.choice(near(n, r))
        elif k < 0.7:
            n = r.choice(pool) + r.choice(pool) if r.random() < 0.5 else r.choice(pool)[:r.randint(0, 6)]
        else:
            n = ''.join(r.choice(alpha) for _ in range(r.randint(0, 30)))
        cases.append({'p': r.choice('RDH'), 'name': hx(n)})
    generated = len(cases)
    for n in fixed_names(ch + dr + ha) + boundary_names([ch, dr, views, changes]):
        for p in 'RDH':
            cases.append({'p': p, 'name': hx(n)})
    print(f'cases: {generated} generated + {len(cases) - generated} fixed')
    return cases


def harness_line(cs):
    return cs['p'] if cs['p'] == 'C' else f"{cs['p']} {cs['name']}"


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', rustc=g.RUSTC)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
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
    rows = p.stdout.split('\n')[:-1]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    by_p, hits = {}, {}
    for cs, row in zip(cases, rows):
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
        if cs['p'] != 'C':
            hits[cs['p'] + row] = hits.get(cs['p'] + row, 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; results {dict(sorted(hits.items()))}')
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row:
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def dec(h):
    try:
        return bytes.fromhex(h).decode() if h not in ('-', '') else ''
    except ValueError:
        return h


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, cs['p'], repr(dec(cs.get('name', ''))), 'want', row[:120], 'got', got[:120])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('reply_text', 'string_from("remote:app-command-reply")', 'string_from("remote:app-command-replay")'),
    # the list entries: one entry dropped, one changed, two swapped
    ('list_dropped', 'vec_reserve::<String>(inout out, 39);\n  let mut i: usize = 0;\n  while i < 39\n',
     'vec_reserve::<String>(inout out, 39);\n  let mut i: usize = 0;\n  while i < 38\n'),
    ('list_entry', '"internal:commit-upload"\n  ];\n  let mut out', '"internal:commit-uploads"\n  ];\n  let mut out'),
    ('list_swapped', '"remote:theme-request", "remote:theme-package", "remote:app-command-reply", "internal:dictation",\n'
     '    "internal:canvas-source", "internal:file-source", "internal:commit-upload"\n  ];\n  let mut out',
     '"remote:theme-package", "remote:theme-request", "remote:app-command-reply", "internal:dictation",\n'
     '    "internal:canvas-source", "internal:file-source", "internal:commit-upload"\n  ];\n  let mut out'),
    ('chan_entry', '"internal:commit-upload"\n  ];\n  let mut i', '"internal:commit-uplod"\n  ];\n  let mut i'),
    ('chan_new_dropped', '"remote:theme-read", "remote:theme-transfer",\n    "remote:theme-request", "remote:theme-package", '
     '"remote:app-command-reply", "internal:dictation",\n    "internal:canvas-source", "internal:file-source", '
     '"internal:commit-upload"\n  ];\n  let mut i',
     '"remote:theme-read", "remote:theme-read",\n    "remote:theme-request", "remote:theme-package", '
     '"remote:app-command-reply", "internal:dictation",\n    "internal:canvas-source", "internal:file-source", '
     '"internal:commit-upload"\n  ];\n  let mut i'),
    ('chan_found_false', 'if string_eq(name, table[i]) {\n      return true;\n    }\n    i = i + 1;\n  }\n  return false;\n}\n\n// DOOR',
     'if string_eq(name, table[i]) {\n      return false;\n    }\n    i = i + 1;\n  }\n  return false;\n}\n\n// DOOR'),
    ('door_skip_last', '"remote.status"\n  ];\n  let mut i: usize = 0;\n  while i < len(table)',
     '"remote.status"\n  ];\n  let mut i: usize = 0;\n  while i < 6 && i < len(table)'),
    ('door_entry', '"remote.disable", "remote.status"\n  ];\n  let mut i',
     '"remote.disabled", "remote.status"\n  ];\n  let mut i'),
    ('view_as_change', 'return Some(AdminLevel::View);', 'return Some(AdminLevel::Change);'),
    ('key_view_to_change', 'let views: [str; 5] = [\n    "status", "audit-list", "tailscale-serve-state", "cli-status", "people-list"\n'
     '  ];\n  let changes: [str; 17] = [\n    ',
     'let views: [str; 4] = [\n    "status", "audit-list", "tailscale-serve-state", "people-list"\n'
     '  ];\n  let changes: [str; 18] = [\n    "cli-status", '),
    ('unknown_as_change', '  return None;\n}', '  return Some(AdminLevel::Change);\n}'),
    ('admin_key', '"person-remove-project", "person-remove"', '"person-remove-project", "person-remov"'),
    ('door_dup', 'let mut out: Vec<String> = vec_new::<String>();\n  vec_reserve::<String>(inout out, 7);',
     'let mut out: Vec<String> = vec_new::<String>();\n  vec_reserve::<String>(inout out, 7);\n'
     '  out = vec_push::<String>(move out, string_from(table[0]));'),
    ('admin_case', 'if string_eq(action, views[i]) {', 'if string_eq(action, views[i]) || string_eq(action, "STATUS") {'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def max_rss(exe, lane, cell):
    """peak resident bytes of `exe rss <lane> <cell>`, median of args.rounds processes"""
    linux = sys.platform.startswith('linux')
    seen = []
    for _ in range(args.rounds):
        p = subprocess.run(['/usr/bin/time', '-v' if linux else '-l', str(exe), 'rss', lane, cell], capture_output=True,
                           text=True, timeout=600, check=True)
        m = re.search(r'Maximum resident set size \(kbytes\):\s*(\d+)' if linux else r'(\d+)\s+maximum resident set size',
                      p.stderr)
        assert m, p.stderr[-500:]
        seen.append(int(m[1]) * (1024 if linux else 1))
    return sorted(seen)[len(seen) // 2]


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        for key, j in rows.items():
            j['rss'] = max_rss(exe, key[0], key[1])
        print(f'\nrs/{backend} perf (median ns per round over {args.rounds} rounds; ratio = Pruv / hand; allocs per round; '
              'max RSS of a process running that lane alone)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<6} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} "
                      f"peak B {j['peak_bytes']}/{h['peak_bytes']} "
                      f"RSS B {j['rss']}/{h['rss']} ({j['rss'] / h['rss']:.3f})"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """root.pruv against the hand: the same fns and types (with member names) in file order, and per fn the same count of
    loops, vector reservations and pushes"""
    def read(path):
        return re.sub(r'(?m)^\s*//[^\n]*', '', path.read_text())
    hand, root = read(HAND), read(ROOT)

    def fns(src):
        found = list(re.finditer(r'^(?:pub )?fn (\w+)', src, re.M))
        ends = [m.start() for m in found[1:]] + [len(src)]
        return {m[1]: src[m.start():end] for m, end in zip(found, ends)}

    def types(src):
        return [(kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip()))
                for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S)]

    hf, rf, ht, rt = fns(hand), fns(root), types(hand), types(root)
    diffs = 0
    if list(hf) != list(rf):
        diffs += 1
        print('fns differ:', 'hand only', [f for f in hf if f not in rf], 'Pruv only', [f for f in rf if f not in hf])
    if ht != rt:
        diffs += 1
        print('types differ:', set(ht) ^ set(rt))
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, hf[name])) for p in (r'\bwhile ', r'\bfor \w+ in ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, rf[name])) for p in (r'\bwhile ', r'\bfor \w+ in ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand while/for/reservations/pushes {h}, Pruv {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
