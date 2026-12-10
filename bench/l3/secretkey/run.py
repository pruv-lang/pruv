"""LMAP-BX runner: generated cases (boundaries + random) judged by Node on the Lair source at 653ace14
(src/logic/mcp-secret-key.ts and src/backend/inputs/accounts.ts l13-24), hand Rust and Pruv compared on rs/rust and
rs/llvm; mutants of root.pruv; a structure check; perf cells against hand (valid_mcp_secret_key M = 100 keys x1000,
L = 100,000 keys; clean_provider_key M = 100 values x1000, L = 100,000 values up to 4,096 units). Every entry takes
`str` and returns bool / i64 / `Option<String>`, so every case runs on both back ends.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '653ace14'
KEYS = 'src/logic/mcp-secret-key.ts'
ACCOUNTS = 'src/backend/inputs/accounts.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=11)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {KEYS} and {ACCOUNTS} at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/secretkey.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 prefix of the lines joined by '\n' plus a final
# '\n', the first line's text). Each range is asserted by number, text and hash, so a different file cannot pass.
RANGES = [
    (KEYS, 1, 18, '8ac6cab59e9b7e5a', '// MCP 비밀 키 모양과 값 한도 한 곳(B-117). 데스크톱 보안 저장소(src/desktop/mcp-secrets.ts)와 실행부 입력 검사(src/backend/inputs/accounts.ts)가 함께 쓴다.'),
    (ACCOUNTS, 13, 24, '8a3ce08daaff7f60', 'const PROVIDER_KEY_MAX = 4096;'),  # PROVIDER_KEY_MAX .. cleanProviderKeyValue
]
# spec.ts, KD-1: cleanProviderKeyValue's trim() trims ASCII white space only
TRIM = 'const key = value.trim();'
SPEC_TRIM = "const key = value.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '');"
EXPORT = 'export { PROVIDER_KEY_MAX, validMcpSecretValue, cleanProviderKeyValue };\n'


def source_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts, count = [], 0
    for f, a, b, h, first in RANGES:
        lines = source_text(f).split('\n')
        w = '\n'.join(lines[a - 1:b])
        assert lines[a - 1] == first, (f, a, lines[a - 1][:60])
        assert hashlib.sha256((w + '\n').encode()).hexdigest()[:16] == h, (f, a, b)
        parts.append(w)
        count += b - a + 1
    print(f'source: {count} lines in {len(RANGES)} ranges ({KEYS}, {ACCOUNTS}) match {LAIR_COMMIT} (number, first line, hash)')
    s = '\n'.join(parts) + '\n' + EXPORT
    (dst / 'lair.ts').write_text(s)
    assert s.count(TRIM) == 1
    (dst / 'spec.ts').write_text(s.replace(TRIM, SPEC_TRIM))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


IDS = ['a', 'Z', '0', '_', '-', 'github', 'my-mcp_2', 'x' * 63, 'x' * 64, 'x' * 65, 'issue', '', 'a.b', 'a b', 'é',
       'a\\b', 'ISSUE', 'oauth', 'env', 'a/b']
NAMES = ['', 'X', 'GITHUB_TOKEN', 'Authorization', 'n' * 63, 'n' * 64, 'n' * 65, 'é' * 64, 'é' * 65, '결' * 64,
         '결' * 65, '😀' * 32, '😀' * 33, 'n' * 63 + '😀', 'n' * 62 + '😀', 'a/b', 'a\\b', 'a\0', 'a\x1f', 'a\x7f',
         'a\x80', 'a\u2028', ' ', '\t', 'a b', '=', 'env', 'a\n', '\x20\x7e', '\u00a0', '😀']
KINDS = ['token', 'client', 'client-secret', 'Token', 'client-', 'client-secre', 'tokens', 'client-secrets', '',
         'token/', 'secret', 'client-secret\n']
LITERAL = ['issue/linear/key', 'issue/jira/token', 'issue/linear/token', 'issue/jira/key', 'issue/linear/key/',
           'Issue/linear/key', 'issue/linear/keyx', 'xissue/linear/key', 'issue/linear', 'issue/env/x', 'issue/oauth/token',
           '/oauth/token', 'a/oauth/token/', 'a//env/x', 'a/env//x', 'a/env/', 'a/header/', 'a/env', 'a/oauth/',
           '/env/x', 'a/Env/x', 'a/HEADER/x', 'a/oauthx/token', 'a/x/oauth/token', 'a/env/x/oauth/token',
           'a/header/oauth/client-secret', 'b/env/a/oauth/client', '']
VALUES = ['', 'x', 'a\0b', 'a\rb', 'a\nb', '\r', '\n', '\0', 'a\tb', 'a\x0bb', 'a\u2028', '결과', '😀']
PROV = ['', ' ', '\t\n\r\x0b\x0c ', 'k', ' k ', '\tk\n', 'sk-ant-api03-xyz', 'a\0b', '\0', ' \0 ', 'a\x1fb',
        'a\x7fb', 'a\x80b', 'a\x85b', 'a\x9fb', 'a\xa0b', '\xa0k\xa0', 'k\u2028', '\u2028k', 'a\u2029b', 'a\u2027b',
        'a\u202ab', '\u3000k', '\ufeffk', '\u1680k', 'k\u200b', 'k\u0085', 'x' * 4096, 'x' * 4097, ' ' + 'x' * 4096 + ' ',
        'é' * 4096, 'é' * 4097, '😀' * 2048, '😀' * 2049, 'x' * 4095 + '😀', '결' * 4096, '결' * 4097, 'a\x1c', '\x1ck',
        'k\x1f', ' \u00a0 ', '\u2029', 'a b', 'é', '\u00c2\u0080', '\u00e2\u0080\u00a8']


def gen_cases():
    r = random.Random(args.seed)
    cases = ['C']
    keys = list(LITERAL)
    for i in IDS:
        for n in NAMES:
            keys += [f'{i}/env/{n}', f'{i}/header/{n}']
        for k in KINDS:
            keys += [f'{i}/oauth/{k}']
    cases += [f'K {hx(k)}' for k in keys]
    for k in ['a/env/X', 'a/oauth/token', 'a/oauth/client', 'a/oauth/client-secret', 'x/oauth/clients', '']:
        for v in VALUES:
            cases.append(f'V {hx(k)} {hx(v)}')
        for size in (8191, 8192, 8193, 16383, 16384, 16385):
            cases.append(f'V {hx(k)} {hx("x" * size)}')
            cases.append(f'V {hx(k)} {hx("x" * (size - 3) + "결")}')
            cases.append(f'V {hx(k)} ' + hx('x' * (size - 1) + '\n'))
    cases += [f'B {hx(v)}' for v in VALUES]
    cases += [f'P {hx(v)}' for v in PROV]
    # random: keys from pieces (ids, kinds, names, slashes, bad bytes, Unicode); values from white space, control,
    # C1, U+2028 / U+2029, Unicode white space and plain text
    kp = ['a', 'Z9', '_', '-', '/', 'env/', 'header/', 'oauth/', 'token', 'client', '-secret', 'issue/', 'linear/key',
          'jira/token', '\\', '\0', '\x1f', '\x7f', 'é', '😀', ' ', '.', 'x' * 30]
    vp = [' ', '\t', '\n', '\r', '\x0b', '\x0c', '\0', '\x1f', '\x7f', '\x80', '\x9f', '\xa0', '\u2028', '\u2029',
          '\u3000', '\ufeff', '\u0085', 'k', 'sk-', 'é', '결', '😀', 'x' * 50, '\u00c2']
    for i in range(args.random):
        k = i % 4
        if k in (0, 1):
            cases.append('K ' + hx(''.join(r.choice(kp) for _ in range(r.randint(0, 8)))))
        elif k == 2:
            key = ''.join(r.choice(kp) for _ in range(r.randint(0, 6)))
            v = ''.join(r.choice(vp) for _ in range(r.randint(0, 6)))
            if r.random() < 0.2:
                v = v + 'x' * r.choice([8180, 8190, 16370, 16380])
            cases.append(f'V {hx(key)} {hx(v)}')
            cases.append(f'B {hx(v)}')
        else:
            v = ''.join(r.choice(vp) for _ in range(r.randint(0, 8)))
            if r.random() < 0.1:
                v = r.choice(vp) + 'x' * r.choice([4090, 4094, 4095]) + r.choice(vp)
            cases.append(f'P {hx(v)}')
    return cases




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
        extra, err = g.build_llvm_objects(sol['ll'], 'secretkey', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND)))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps({'cases': cases}))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    try:
        p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=300)
    except subprocess.TimeoutExpired:
        return None, 'timeout 300 s'
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want, tag = e.split('\t')
        if tag != '-':
            kd.append(f'{tag}:{cs[0]}')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs[:200], want[:200], res[lane][:200]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[0]] = per.get(cs[0], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by, kinds = {}, {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[0]}'] = by.get(f'{lane}:{cs[0]}', 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: '
              f'{len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('cap_value', '  return 8192;', '  return 8193;'),
    ('cap_oauth', '    cap = mcp_oauth_secret_max_bytes();', '    cap = mcp_secret_max_bytes();'),
    ('id_dash', '|| b == 95 || b == 45;', '|| b == 95;'),
    ('id_long', '  if e == 0 || e > 64 || e >= n', '  if e == 0 || e > 65 || e >= n'),
    ('name_bslash', '  return b < 32 || b == 127 || b == 47 || b == 92;', '  return b < 32 || b == 127 || b == 47;'),
    ('name_units', '    if u > 64 {\n      return false;', '    if u > 65 {\n      return false;'),
    ('astral', '  if b >= 240 {\n    return 2;', '  if b >= 240 {\n    return 1;'),
    ('issue_jira', '"issue/jira/token", 0, 16)) {', '"issue/jira/tokem", 0, 16)) {'),
    ('header_off', '    return valid_name(key, r + 7);', '    return false;'),
    ('kind_secret', '(m == 13 && eq_range(t, lo, "client-secret", 0, 13))', '(m == 13 && eq_range(t, lo, "client-secreT", 0, 13))'),
    ('screen_any', '  return valid_mcp_secret_key(key) && (!is_oauth_key(key) || (n >= 20', '  return valid_mcp_secret_key(key) && (true || (n >= 20'),
    ('bad_cr', '    if b == 0 || b == 13 || b == 10 {', '    if b == 0 || b == 10 {'),
    ('trim_tab', '  return b == 32 || (b >= 9 && b <= 13);', '  return b == 32 || (b >= 10 && b <= 13);'),
    ('del', '    if b < 32 || b == 127 {', '    if b < 32 {'),
    ('c1_top', 'value[i + 1] <= 159 {', 'value[i + 1] <= 158 {'),
    ('ls_2029', '(value[i + 2] == 168 || value[i + 2] == 169)', 'value[i + 2] == 168'),
    ('prov_max', '  if u > provider_key_max() {', '  if u >= provider_key_max() {'),
    ('empty_some', '    return Some(string_new());', '    return None;'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    a, b = (int(x) if x else None for x in (args.mutants or ':').split(':'))
    for name, old, new in MUTANTS[a:b]:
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
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for n in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
