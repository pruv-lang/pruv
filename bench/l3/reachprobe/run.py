"""LMAP-CA runner: generated cases (pins + random) judged by Node on the Lair source at 653ace14, hand Rust and Pruv
compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '653ace14'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='100,100000', help='perf cells: responses / errors per round (M, L)')
ap.add_argument('--lair-copy', help='a folder holding src/remote/reach-probe.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/reachprobe.rs'

# The judged source lines (LMAP-O form): (file, first line, last line, first line text, sha256[:16] of the lines joined
# by \n). Each range is copied from the file at LAIR_COMMIT and asserted by number, first line and hash.
RP = 'src/remote/reach-probe.ts'
PIECES = [
    (RP, 17, 17, 'export function reason(error: unknown): string {', '4860390899ad8bbf'),
    (RP, 20, 28, 'export function reasonItem(error: unknown): { detail: string; detailI18n?: WireText } {', '8c7247da13d3b8d2'),
    (RP, 31, 49, 'export function classify(address: string, status: number, headers:', '4a41bd5b5567a688'),
]
# `wire` (src/shared/i18n/wire.ts) is not loaded: a stub keeps its key and arguments, which the judge maps to codes.
PRELUDE = 'const wire = (k: string, a?: unknown) => ({ k, a });'
EXPORTS = ''  # the three pieces are `export function` already
# reach.spec.mts: the port's rule (README KD-1): a high surrogate cut off its pair at unit 160 is dropped.
SPEC_EDITS = [
    ('KD-1', '.slice(0, 160)',
     '.slice(0, 160 - (/[\\uD800-\\uDBFF]/.test((error instanceof Error ? error.message : String(error))[159] ?? "") ? 1 : 0))', 1),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """reach.mts (stub + the judged lines as of LAIR_COMMIT), reach.spec.mts (+ SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    text = source_text(RP).split('\n')
    parts, n = [PRELUDE], 0
    for path, a, b, first, sha in PIECES:
        lines = text[a - 1:b]
        t = '\n'.join(lines)
        assert lines[0].startswith(first), (path, a, lines[0][:80])
        assert hashlib.sha256(t.encode()).hexdigest()[:16] == sha, (path, a, b)
        parts.append(t)
        n += b - a + 1
    s = '\n\n'.join(parts + [EXPORTS]) + '\n'
    (dst / 'reach.mts').write_text(s)
    for _, old, new, k in SPEC_EDITS:
        assert s.count(old) == k, old
        s = s.replace(old, new)
    (dst / 'reach.spec.mts').write_text(s)
    print(f'source: {n} lines in {len(PIECES)} pieces match {LAIR_COMMIT} by number, first line and hash')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex()


def recipe(runs):
    """a text as (piece, count) runs -> `<hex>*<count>` joined by `+` (harness.rs text_of), `-` if empty"""
    runs = [(p, k) for p, k in runs if p and k]
    return '+'.join(f'{hx(p)}*{k}' for p, k in runs) or '-'


def tx(s):
    return recipe([(s, 1)])


E, KELVIN, LONG_S = '😀', 'K', 'ſ'
CODES = ['ENOTFOUND', 'EAI_AGAIN', 'ECONNREFUSED', 'ECONNRESET', 'EPIPE', 'ETIMEDOUT', 'EHOSTUNREACH', 'ENETUNREACH']
CERT_W = ['CERT', 'TLS', 'SSL', 'SELF_SIGNED', 'UNABLE_TO_VERIFY', 'ALTNAME']
NEAR_CODES = ['', 'E', 'enotfound', 'ENOTFOUND ', ' ENOTFOUND', 'ENOTFOUNDX', 'ECONNREFUSE', 'EPIP', 'ETIMEDOUTS',
              'CER', 'TL', 'SS', 'SELF SIGNED', 'SELFSIGNED', 'UNABLE_TO_VERIF', 'ALTNAM', 'ALT_NAME', 'C3RT',
              'ERR_TLS_CERT_ALTNAME_INVALID', 'DEPTH_ZERO_SELF_SIGNED_CERT', 'UNABLE_TO_VERIFY_LEAF_SIGNATURE',
              'CERT_HAS_EXPIRED', 'ERR_SSL_WRONG_VERSION_NUMBER', 'EPROTO', 'ECONNABORTED', 'ERR_INVALID_URL',
              'tls', 'Cert', 'ſsl', 'TLſ', 'CERK', '인증CERT', 'CERT😀', 'abc', 'no-key']
MSG_FILL = ['a', ' ', 'x1', '가', 'é', E, '\n', '—', '\t', "'", 'connect ECONNREFUSED 127.0.0.1:443']


def fold(r, w):
    """random ASCII case changes; sometimes a non-folding look-alike (ſ for S, Kelvin sign for K)"""
    out = []
    for ch in w:
        x = r.random()
        if ch in 'Ss' and x < 0.05:
            out.append(LONG_S)
        elif ch in 'Kk' and x < 0.05:
            out.append(KELVIN)
        elif x < 0.25:
            out.append(ch.swapcase())
        else:
            out.append(ch)
    return ''.join(out)


def msg_pins():
    """messages around the 160-unit cut: ASCII, BMP, astral chars straddling unit 160"""
    out = []
    for pre in (158, 159, 160, 161):
        for tail in ('', 'a', E, E + 'a', '가', 'é', E * 3):
            out.append(recipe([('m', pre), (tail, 1)]))
    for k in (79, 80, 81):
        for tail in ('', 'a', E):
            out.append(recipe([(E, k), (tail, 1)]))
            out.append(recipe([('a', 1), (E, k), (tail, 1)]))
    out += [recipe([('가', 160)]), recipe([('가', 161)]), recipe([('é', 200)]), recipe([('ab' + E, 100)]),
            recipe([('x', 1000000)]), recipe([(E, 300000)]), tx(''), tx('connect ECONNREFUSED'), tx(E), tx('a' + E)]
    return out


ADDRS = ['https://lair.example.com/lair/hello', 'https://team.cloudflareaccess.com/lair/hello',
         'https://cloudflareaccess.com/lair/hello', 'https://x.cloudflareaccess.com.evil.com/lair/hello',
         'http://[::1]:3000/lair/hello']
LOCS = [None, '', '/login', 'https://cloudflareaccess.com/', 'https://team.cloudflareaccess.com/cdn-cgi/access/login',
        'https://TEAM.CloudFlareAccess.COM/x', 'https://cloudflareaccess.com.evil.com/', 'https://xcloudflareaccess.com/',
        'https://cloudflareaccess.co/', 'https://evil.com/?r=cloudflareaccess.com', 'https://evil.com/cloudflareaccess.com',
        '//a.b.cloudflareaccess.com/p', 'https://cloudflareaccess.com./', 'https://team.cloudflareaccess。com/',
        'https://user:pw@team.cloudflareaccess.com:8443/', 'http:// bad host', 'https://[::1]/', 'https://loudflareaccess.com/',
        '.cloudflareaccess.com', 'https://.cloudflareaccess.com/', 'https://a.cloudflareaccesſ.com/', 'mailto:x@cloudflareaccess.com',
        'https://xn--bcher-kva.cloudflareaccess.com/', 'https://bücher.cloudflareaccess.com/']
STATUSES = [0, 1, 200, 204, 299, 300, 301, 302, 303, 307, 308, 399, 400, 401, 402, 403, 404, 418, 500, 503, 599, 999,
            -1, -401, 1000, 9007199254740991, -9007199254740991]
SERVERS = ['', 'cloudflare', 'Cloudflare', 'CLOUDFLARE', 'cloudflare-nginx', 'nginx', 'cloudflar', 'cloud flare',
           'xcloudflarex', 'cloudflaſe', 'cloud' + KELVIN + 'flare', 'nginx (cloudflare)', '😀cloudflare', 'cloudflare😀']
# body kinds (the host's JSON.parse, LG-16): 0 = {"error":{"code":<code>,"message":"m"}} (lair), the rest are not lair
BODIES = 8
LAIR_CODES = ['no-key', 'No-Key', 'no-key ', 'bad-key', '', 'no_key', '열쇠', 'x' * 70, 'no-keyx', E]


def gen_cases():
    """case lines without the host's location hostname (added by hosts())"""
    r = random.Random(args.seed)
    L = []
    # reasonItem / reason
    codes = list(dict.fromkeys(CODES + CERT_W + NEAR_CODES + [w.lower() for w in CERT_W] + [f'x{w}x' for w in CERT_W]
                               + [f'ERR_{w}_FAILED' for w in CERT_W] + [w.lower() for w in CODES]))
    for cd in codes:
        for m in ('', 'boom', 'connect ' + cd + ' 1.2.3.4:443'):
            L.append(f'RD {tx(cd)} {tx(m)}')
    for m in msg_pins():
        for cd in ('', 'EPROTO', 'ENOTFOUND', 'CERT'):
            L.append(f'RD {tx(cd)} {m}')
    # classify: every branch over statuses x bodies x cf-ray x servers, locations near the guarded host
    for st in STATUSES:
        for body in range(BODIES):
            for code in (LAIR_CODES if body == 0 else ['']):
                for cf in '01':
                    for sv in ('', 'cloudflare', 'nginx'):
                        L.append(('CV', st, body, code, cf, sv, ADDRS[0], None))
    for st in (301, 302, 399, 300, 401, 403, 200, 400):
        for addr in ADDRS:
            for loc in LOCS:
                for cf, sv in (('0', 'cloudflare'), ('1', ''), ('0', 'nginx')):
                    L.append(('CV', st, 1, '', cf, sv, addr, loc))
    for sv in SERVERS:
        for st in (302, 401, 403, 404):
            L.append(('CV', st, 2, '', '0', sv, ADDRS[1], None))
    # random
    for _ in range(args.random):
        if r.random() < 0.4:
            cd = r.choice([r.choice(codes), fold(r, r.choice(CERT_W + CODES)),
                           ''.join(r.choice(['E', 'RR', '_', 'C', 'ERT', 'T', 'LS', 'S', 'x', '😀', '가']) for _ in range(r.randint(0, 6)))])
            m = ''.join(r.choice(MSG_FILL) * r.choice([1, 1, 3, 40]) for _ in range(r.randint(0, 12)))
            L.append(f'RD {tx(cd)} {tx(m)}')
        else:
            st = r.choice(STATUSES + [r.randint(-5, 1000)])
            body = r.randrange(BODIES)
            code = r.choice(LAIR_CODES) if body == 0 else ''
            L.append(('CV', st, body, code, r.choice('01'), fold(r, r.choice(SERVERS)), r.choice(ADDRS), r.choice(LOCS)))
    return L


def hosts(cases):
    """the host's `new URL(String(location ?? ''), address).hostname.toLowerCase()` ('' on a throw), by Node (LMAPBE-G1)"""
    pairs = sorted({(x[6], x[7] or '') for x in cases if isinstance(x, tuple)})
    src = ("const p=JSON.parse(require('fs').readFileSync(0,'utf8'));console.log(JSON.stringify(p.map(([a,l])=>"
           "{try{return new URL(String(l??''),a).hostname.toLowerCase()}catch{return ''}})))")
    out = subprocess.run(['node', '-e', src], input=json.dumps(pairs), capture_output=True, text=True, check=True).stdout
    host = dict(zip(pairs, json.loads(out)))
    lines = []
    for x in cases:
        if isinstance(x, str):
            lines.append(x)
            continue
        _, st, body, code, cf, sv, addr, loc = x
        lt = '~' if loc is None else tx(loc)
        lines.append(f'CV {st} {body} {tx(code)} {cf} {tx(sv)} {tx(addr)} {lt} {tx(host[(addr, loc or "")])}')
    return lines


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUT_LLVM = 'impl Bytes for sol::pruv_owned::PruvText { fn bytes(&self) -> &[u8] { self.as_slice() } }'
OUT_RUST = ''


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
        extra, err = g.build_llvm_objects(sol['ll'], 'reachprobe', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUT_LLVM if sol['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = hosts(gen_cases())
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', '--max-old-space-size=8192', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')],
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append('KD-1')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs[:2]] = per.get(cs[:2], 0) + 1
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for lane, cs, _, _ in diffs:
            by[f'{lane}:{cs[:2]}'] = by.get(f'{lane}:{cs[:2]}', 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'KD judged by spec: {len(kd)} (KD-1)', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, cs[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('fold_range', 'return b == c || (b >= 97 && b <= 122 && b - 32 == c);', 'return b == c || (b >= 98 && b <= 122 && b - 32 == c);'),
    ('cert_altname', '|| has_ci(code, "UNABLE_TO_VERIFY") || has_ci(code, "ALTNAME");', '|| has_ci(code, "UNABLE_TO_VERIFY");'),
    ('cert_tls', 'has_ci(code, "CERT") || has_ci(code, "TLS") ||', 'has_ci(code, "CERT") ||'),
    ('eai_again', 'string_eq(code, "ENOTFOUND") || string_eq(code, "EAI_AGAIN")', 'string_eq(code, "ENOTFOUND")'),
    ('epipe', 'string_eq(code, "ECONNRESET") || string_eq(code, "EPIPE")', 'string_eq(code, "ECONNRESET")'),
    ('order', '  if cert_like(code) {\n    return 4;', '  if cert_like(code) && len(code) > 99 {\n    return 4;'),
    ('astral_units', 'if b >= 240 {\n    return 2;', 'if b >= 241 {\n    return 2;'),
    ('cut_limit', 'if u + n > limit || at + w > len(message) {', 'if u + n > limit + 1 || at + w > len(message) {'),
    ('raw_units', 'const RAW_UNITS: i64 = 160;', 'const RAW_UNITS: i64 = 159;'),
    ('cert_text', 's = string_push_str(move s, code);\n    s = string_push_str(move s, ").");\n    return move s;',
     's = string_push_str(move s, ").");\n    return move s;'),
    ('cf_case', 'has_ci(server, "CLOUDFLARE")', 'has_ci(server, "cloudflare")'),
    ('access_exact', 'if string_eq(location_host, "cloudflareaccess.com") {\n    return true;',
     'if string_eq(location_host, "cloudflareaccess.co") {\n    return true;'),
    ('access_dot', 'at_eq(location_host, n - 21, ".cloudflareaccess.com")', 'at_eq(location_host, n - 20, "cloudflareaccess.com")'),
    ('redirect_400', '(status >= 300 && status < 400 && access(location_host))', '(status >= 300 && status <= 400 && access(location_host))'),
    ('guard_403', '|| status == 401 || status == 403;', '|| status == 401;'),
    ('guard_lair', 'if cloudflare(has_cf_ray, server) && !lair && guarded_status {', 'if cloudflare(has_cf_ray, server) && guarded_status {'),
    ('nokey_status', 'if status == 401 && lair && string_eq(code, "no-key") {', 'if lair && string_eq(code, "no-key") {'),
    ('redirect_lo', '  if status >= 300 && status < 400 {\n    return 3;', '  if status > 300 && status < 400 {\n    return 3;'),
    ('detail_code', 's = string_push_str(move s, ", ");\n    s = string_push_str(move s, code);', 's = string_push_str(move s, ", ");'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, (name, src.count(old))
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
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
            p = subprocess.run([str(exe), 'perf', str(args.rounds), n], capture_output=True, text=True, timeout=3600)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (hand and Pruv rounds alternate; median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<9} {n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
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
