"""LMAP-FG runner: generated cases (boundaries + random) judged by Node on the exact lines of Lair
src/remote/tailscale-serve.ts and src/remote/route-guide.ts l36-50 at efbc399e, hand Rust and Pruv compared on rs/rust
and rs/llvm; mutants of root.pruv on both back ends; smoke perf cells against hand (used_ports L, same_target M,
inspect_phase M).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = 'efbc399e'
LAIR_FILES = ['src/remote/tailscale-serve.ts', 'src/remote/route-guide.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- cases
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every piece the judge runs is a run of consecutive lines of one Lair file."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


# ---------------------------------------------------------------- case generator
# Kinds: O an operation (0 readState, 1 serveOn, 2 serveOff) over scripted CLI results, T sameTarget, U firstFreePort,
# P isApprovalUrl, R reason. "__undefined" stands for undefined. Ports are integers (the host passes numbers it read).
U = '__undefined'
DNS = 'host.tail1a2b.ts.net'
NODES = ['nodeA', 'nodeB']
PORTS = [443, 8443, 4443, 10000]
LONG = ['a' * 199 + '😀', 'a' * 200, 'a' * 201, 'a' * 199 + '😀b', '😀' * 100, '😀' * 101, 'é' * 250, '가' * 201, ' ' + 'a' * 200 + ' ']
ERRS = ['', '', 'boom', 'Access denied: checkprefs', 'ACCESS DENIED', 'serve config denied', 'Serve Config Denied!', 'acc\u0131ss denied',
        'access  denied', '  \n', '\u00a0x\u00a0', '\u2028\u2028', 'line1\nAccess', 'serve config\ndenied'] + LONG
URLS = ['https://login.tailscale.com/a/123', 'https://LOGIN.Tailscale.COM', 'http://login.tailscale.com/a',
        'https://login.tailscale.com.evil/a', 'https://login.tailscale.com:443/x', 'https://login.tailscale.com:99999/',
        'https://login.tailscale.com:65535', 'https://login.tailscale.com:/a', 'https://login.tailscale.com?x', 'https://login.tailscale.com#f',
        'https://login.tailscale.com\\a', 'https://user@login.tailscale.com/a', 'https:login.tailscale.com/a', 'https://login.tailscale.co',
        ' https://login.tailscale.com/a\n', 'https://login.tail\tscale.com/a', 'https://evil.com/?login.tailscale.com',
        'https://login.tailscale.com.', 'https://login.tailscale.com:44a', 'https://login.tailscale.com:0443', '',
        'https://login.tailscale.com:00000000000000000000443', 'https://login.tailscale.com:+443', 'https://xn--login.tailscale.com',
        'HTTPS://login.tailscale.com', 'https:///login.tailscale.com/a', 'https://login.tailscale.com%2f']
TKEYS = ['443', '8443', '4443', '10000', ' 8443', '+8443', '8443.0', '0x20FB', '08443', '', 'abc', '1e4', '\u00a08443', '-0', '4443 ',
         '99999999999999999999', '+', '10000\n']
WKEYS = [DNS + ':8443', 'h:4443', 'h:1e4', 'h:', 'h', 'h:10000 ', 'h:+4443', 'x:y:8443', ':10000', 'h:8443.5', 'h:\u00a04443']


def tgt(r, port):
    return r.choice([f'http://127.0.0.1:{port}', f'http://localhost:{port}/', f'HTTP://LocalHost:{port}//', f' http://127.0.0.1:{port} ',
                     f'http://127.0.0.1:{port + 1}', f'http://127.0.0.1:{port}/x', f'\u00a0http://127.0.0.1:{port}', f'http://127.0.0.1:0{port}',
                     f'http://127.0.0.1:{port}\t/', f'http://localhost:{port}//localhost', 'http://127.0.0.1:', ''])


def gen_handler(r, port, on):
    if on:
        return {'Proxy': r.choice([f'http://127.0.0.1:{port}', f'http://localhost:{port}/', tgt(r, port)])}
    return r.choice([None, {}, 'str', 1, {'Proxy': tgt(r, port)}, {'Proxy': ''}, {'Proxy': 3, 'Path': '/srv'}, {'Path': '/srv'},
                     {'Path': ''}, {'Text': 'hi'}, {'Text': ''}, {'Path': '', 'Text': 3}, {'Proxy': 'http://10.0.0.1:80'}])


def gen_config(r, port, kind):
    """kind: 'ready' (nothing on the usual ports), 'on' (our proxy on every usual port), else random."""
    cfg = {}
    if kind == 'ready':
        if r.random() < 0.3:
            cfg['TCP'] = {str(p): {'HTTPS': True} for p in r.sample([3000, 80, 81], 2)}
        return cfg
    if kind == 'on':
        cfg['TCP'] = {str(p): {'HTTPS': True} for p in PORTS}
        cfg['Web'] = {f'{DNS}:{p}': {'Handlers': {'/': gen_handler(r, port, True)}} for p in PORTS}
        return cfg
    if r.random() < 0.6:
        cfg['TCP'] = {}
        for p in r.sample(PORTS + [3000], r.randint(0, 3)):
            cfg['TCP'][str(p)] = r.choice([None, 0, 1, {}, {'HTTPS': True}, {'HTTPS': True}, {'HTTPS': 1}, {'HTTPS': False},
                                           {'HTTPS': True, 'TCPForward': r.choice(['127.0.0.1:3000', '', None, 0, 5, True])}])
        for k in r.sample(TKEYS, r.randint(0, 2)):
            cfg['TCP'][k] = r.choice([1, None, {'HTTPS': True}])
    if r.random() < 0.7:
        cfg['Web'] = {}
        for p in r.sample(PORTS, r.randint(0, 3)):
            cfg['Web'][f'{DNS}:{p}'] = r.choice([None, 1, {}, {'Handlers': None}, {'Handlers': {'/x': {}}}]) if r.random() < 0.2 \
                else {'Handlers': {'/': gen_handler(r, port, r.random() < 0.4)}}
        for k in r.sample(WKEYS, r.randint(0, 2)):
            cfg['Web'][k] = {'Handlers': {'/': {'Proxy': 'http://127.0.0.1:1'}}}
    if r.random() < 0.3:
        cfg['AllowFunnel'] = {f'{DNS}:{p}': r.choice([True, False, 'true', 1]) for p in r.sample(PORTS, r.randint(1, 2))}
        if r.random() < 0.3:
            cfg['AllowFunnel'][r.choice(WKEYS)] = True
    if r.random() < 0.25:
        cfg['Foreground'] = r.choice(['x', None, 3]) if r.random() < 0.15 else {
            f's{i}': r.choice([None, 'x', {}, {'TCP': {str(r.choice(PORTS)): r.choice([1, 0, {}])}},
                               {'Web': {f'{DNS}:{r.choice(PORTS)}': {}}}, {'Web': {r.choice(WKEYS): {}}, 'AllowFunnel': {r.choice(WKEYS): 0}},
                               {'TCP': {r.choice(TKEYS): 1}}])
            for i in range(r.randint(1, 3))}
    return cfg


def gen_status(r, node):
    k = r.random()
    if k < 0.05:
        return {'out': r.choice(['', 'garbage', 'null', '[1]', '{bad', '"x"']), 'err': r.choice(ERRS)}
    self = {}
    if r.random() < 0.95:
        self['ID'] = node if r.random() < 0.85 else r.choice(['', 3, None, 'nodeZ'])
    if r.random() < 0.95:
        self['DNSName'] = DNS + '.' if r.random() < 0.8 else r.choice(
            [DNS, ' ' + DNS + '..  ', '', '...', '\u00a0' + DNS + '\u00a0', DNS + '.\u00a0', 3, None, '\t' + DNS + '.\n'])
    if r.random() < 0.85:
        self['CapMap'] = r.choice([{'https': None}, {'https': [], 'x': 1}, {}, None, 'https', {'HTTPS': 1}])
    be = 'Running' if r.random() < 0.85 else r.choice(['NeedsLogin', 'NeedsMachineAuth', 'Stopped', 'Starting', None, 3, 'running'])
    obj = {'BackendState': be, 'Self': self if r.random() < 0.97 else r.choice([None, 'x'])}
    return {'out': r.choice(['', '', 'warn: x\n']) + json.dumps(obj) + r.choice(['', '\n', ' trailing']), 'err': r.choice(ERRS)}


def gen_serve(r, port, kind):
    sv = {'err': r.choice(ERRS), 'code': 0}
    if kind == 'any' and r.random() < 0.1:
        sv['code'] = r.choice([1, None, 2, -1])
        sv['timedOut'] = r.random() < 0.3
    if kind == 'any' and r.random() < 0.08:
        sv['out'] = r.choice(['', 'null', '  null\n', '\u00a0null', 'garbage', '{bad', ' ', 'nul', '{}', '\u3000'])
    else:
        sv['out'] = r.choice(['', '\n']) + json.dumps(gen_config(r, port, kind)) + r.choice(['', '\n'])
    return sv


def gen_mark(r, node, port):
    k = r.random()
    if k < 0.3:
        return U
    if k < 0.36:
        return r.choice(['garbage', 'null', '[]', '{}', '"x"'])
    mk = {'nodeId': node if r.random() < 0.75 else r.choice(['', 'nodeZ', 3]),
          'servePort': r.choice(PORTS) if r.random() < 0.85 else r.choice([0, 70000, 1.5, '443', -1]),
          'path': '/' if r.random() < 0.95 else '/x',
          'target': f'http://127.0.0.1:{port}' if r.random() < 0.7 else r.choice(['', 'http://localhost:3000/', tgt(r, port), 3])}
    return json.dumps(mk)


def gen_op(r, op=None):
    op = r.choice([0, 1, 1, 2, 2]) if op is None else op
    node = r.choice(NODES)
    port = r.choice([3000, 3000, 3000, 80, 8080])
    o = {'k': 'O', 'op': op, 'port': port, 'files': [r.random() < 0.95 for _ in range(r.randint(1, 3))],
         'writeOk': r.random() < 0.9, 'markRaw': gen_mark(r, node, port)}
    if r.random() < 0.3:
        o['view'] = r.choice(PORTS + [3000, 0, 70000])
    if r.random() < 0.5:
        o['settings'] = r.choice(PORTS + [3000, 0, 70000])
    if op == 2:
        o['force'] = r.choice([U, U, True, False, 'yes'])
    first = 'ready' if op == 1 and r.random() < 0.6 else 'on' if op == 2 and r.random() < 0.6 else 'any'
    second = r.choice(['ready', 'on', 'any'])
    o['reads'] = [{'status': gen_status(r, node), 'serve': gen_serve(r, port, first)},
                  {'status': gen_status(r, node), 'serve': gen_serve(r, port, second)}]
    o['act'] = {'err': r.choice(ERRS), 'out': r.choice(ERRS), 'timedOut': r.random() < 0.1, 'code': r.choice([0, 0, 1, None, 2]),
                'urls': r.sample(URLS, r.randint(0, 3))}
    return o


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for v in URLS:
        cases.append({'k': 'P', 'v': v})
    for v in LONG + ERRS + ['', ' x ', '\u00a0', 'a' * 198 + '😀😀', 'a' * 200 + '\n', '\t' + 'é' * 199 + '😀']:
        cases.append({'k': 'R', 'v': v})
    for port in [3000, 80, 0, 65535, 7]:
        for _ in range(12):
            cases.append({'k': 'T', 'v': tgt(r, port), 'port': port})
        for v in [f'http://127.0.0.1:{port}', f'http://localhost:{port}', f'http://LOCALHOST:{port}///', f'http://127.0.0.1:-{port}',
                  f'http://localhost:{port}//localhost', f'//localhost:{port}', f'http://127.0.0.1:{port}0', f'Http://127.0.0.1:{port}']:
            cases.append({'k': 'T', 'v': v, 'port': port})
    for cur in PORTS + [0, 3000]:
        for tk in [[], ['8443'], ['8443', '4443'], ['8443', '4443', '10000'], ['1e4', ' 4443', '+8443']]:
            for wk in [[], ['h:4443'], ['h:1e4'], ['h:10000', 'x:8443']]:
                cases.append({'k': 'U', 'cur': cur, 'tcp': tk, 'web': wk, 'fun': []})
    for op in (0, 1, 2):
        for _ in range(60):
            cases.append(gen_op(r, op))
    for _ in range(args.random):
        k = r.random()
        if k < 0.75:
            cases.append(gen_op(r))
        elif k < 0.82:
            cases.append({'k': 'T', 'v': tgt(r, r.choice([3000, 80, 12345])), 'port': r.choice([3000, 80, 12345])})
        elif k < 0.9:
            cases.append({'k': 'U', 'cur': r.choice(PORTS + [0]), 'tcp': r.sample(TKEYS, r.randint(0, 4)), 'web': r.sample(WKEYS, r.randint(0, 3)),
                          'fun': r.sample(WKEYS, r.randint(0, 2))})
        elif k < 0.95:
            cases.append({'k': 'P', 'v': r.choice(URLS) + r.choice(['', '/', 'x', ':1', ' '])})
        else:
            cases.append({'k': 'R', 'v': r.choice(ERRS) + r.choice(LONG)})
    return cases


OUT_LLVM = ('impl Codes for sol::pruv_owned::PruvOwned<i64> { fn codes(&self) -> &[i64] { self.as_slice() } }\n'
            'impl Text for sol::pruv_owned::PruvOwned<u8> { fn bytes(&self) -> &[u8] { self.as_slice() } }')
OUT_RUST = ''


def build(backend, src, tag, manifest):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(manifest)])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'tsserve', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'tsserve.rs'))
                       .replace('@OUTIMPL@', OUT_LLVM if built['ll'] else OUT_RUST))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def build_backend(backend):
    return build(backend, HERE / 'root.pruv', f'rs_{backend}', HERE / 'pruv.json')


def compare(exe, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-800:]
    diffs = []
    for i, (e, line) in enumerate(zip(expect, p.stdout.splitlines())):
        h, s = line.split('#')
        for lane, got in (('hand', h), ('pruv', s)):
            if lane in lanes and got != e:
                diffs.append((lane, i, e, got))
    return diffs, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copy at {LAIR_COMMIT}')
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.splitlines()]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(r[3] for r in rows) + '\n')
    expect = [r[0] for r in rows]
    kd = {}
    for cs, row in zip(cases, rows):
        if row[2] != '-':
            kd[row[2]] = kd.get(row[2], 0) + 1
    kinds = {}
    for cs, e in zip(cases, expect):
        kinds.setdefault(cs['k'], [0, set()])
        kinds[cs['k']][0] += 1
        kinds[cs['k']][1].add(e)
    phases = {}
    for cs, e in zip(cases, expect):
        if cs['k'] == 'O':
            key = (cs['op'], int(e.split(';')[0]))
            phases[key] = phases.get(key, 0) + 1
    print('judge: ' + ', '.join(f'{k} {n} ({len(a)} distinct answers)' for k, (n, a) in kinds.items()))
    print('judge: O (op, phase) counts: ' + ', '.join(f'{k}: {v}' for k, v in sorted(phases.items())))
    print(f'judge: known differences (spec != lair): {kd or "none"}')
    return cases, expect, kd


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases, expect, kd):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: compile/verify failed:')
            failed = True; show_err(err)
            continue
        diffs, err = compare(exe, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for d in diffs:
            by[d[0]] = by.get(d[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences vs lair: {kd or "none"}')
        for d in diffs[:10]:
            print('  DIFF', d, json.dumps(cases[d[1]], ensure_ascii=False)[:300])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (code only; a verifier rejection counts as killed)
MUTANTS = [
    ('status-error-sub', [('    return 1 + 16;', '    return 1 + 32;', 1)]),
    ('login-is-auth', [('  if backend == 0 {\n    return 2;', '  if backend == 0 {\n    return 3;', 1)]),
    ('tcp-https-only', [('if tcp_present && (!tcp_https || tcp_fwd) {', 'if tcp_present && !tcp_https {', 1)]),
    ('on-owned-any-target', [('if owned && mark_port == serve_port && mark_same {', 'if owned && mark_port == serve_port {', 1)]),
    ('ready-remove-any-port', [('  if owned && mark_port == serve_port {\n    return 7 + 256;', '  if owned {\n    return 7 + 256;', 1)]),
    ('proxy-before-path', [('    if proxy_set {\n      return 5 + 80;\n    } else if path_set {',
                            '    if path_set {\n      return 5 + 80;\n    } else if proxy_set {', 1)]),
    ('reason-201', [('if units + size > 200 {', 'if units + size > 201 {', 1)]),
    ('url-port-any', [('  return v <= 65535 && (k == hi || url_end(value[k]));', '  return k == hi || url_end(value[k]);', 1)]),
    ('suggest-first-4443', [('    return 8443;', '    return 4443;', 1)]),
    ('free-ignores-current', [('if p != current && !has_port(used, p) {', 'if !has_port(used, p) {', 1)]),
    ('target-keeps-slash', [('while hi > lo && value[hi - 1] == 47', 'while hi > lo && value[hi - 1] == 0', 1)]),
    ('off-ignores-owned', [('if !owned && !force {', 'if !force {', 1)]),
    ('off-keeps-mark', [('    if mark_match {\n      return 7 + 256;', '    if false {\n      return 7 + 256;', 1)]),
    ('denied-one-text', [('has_ci(err, "serve config denied") || ', '', 1)]),
    ('null-not-empty', [('return hi == lo || (hi - lo == 4 && eq_range(out, lo, "null", 0, 4));', 'return hi == lo;', 1)]),
    ('web-port-no-colon', [('return k > 0 && key[k - 1] == 58;', 'return k >= 0;', 1)]),
    ('address-443-port', [('  if serve_port != default_tailscale_serve_port() {\n    s = string_push_char(move s, 58);',
                           '  if true {\n    s = string_push_char(move s, 58);', 1)]),
    ('address-on-dns-error', [('return p == 5 || p == 6 || p == 7 || (p == 1 && sub_of(code) >= 4);',
                               'return p == 5 || p == 6 || p == 7 || (p == 1 && sub_of(code) >= 3);', 1)]),
    ('approval-after-denied', [('  if has_approval {\n    return 8;\n  }\n  if denied {\n    return 9;\n  }',
                                '  if denied {\n    return 9;\n  }\n  if has_approval {\n    return 8;\n  }', 1)]),
    ('port-no-plus', [('  if t[a] == 43 {', '  if t[a] == 0 {', 1)]),
]


def run_mutants(expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for (_, backend), (name, edits) in [(b, m) for b in c.PAIRS for m in MUTANTS]:
        m = src
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build(backend, mdir / 'root.pruv', f'mut_{backend}_{name}', mdir / 'pruv.json')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'backend': backend, 'mutant': name, 'status': status})
        print(f'rs/{backend} mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke only)
CELLS = [('used_ports', 100000), ('same_target', 100000), ('inspect_phase', 1000000)]


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build_backend(backend)
        if err:
            print(f'rs/{backend}: off ({json.dumps(err)[:160]})'); continue
        rows = {}
        for cell, n in CELLS:
            p = subprocess.run([str(exe), 'perf', str(args.rounds), str(n), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                ok = 'same' if j['check'] == h['check'] else 'CHECK DIFFERS'
                print(f"  {lane[:-5]:<14} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']} {ok}")


failed = False
if args.only in (None, 'cases', 'mutants'):
    cases, expect, kd = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect, kd)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
