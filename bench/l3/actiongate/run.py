"""LMAP-DH runner: generated cases (boundaries + random) judged by Node on the Lair source at 125f84be, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '125f84be'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=6000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='10000,1000000', help='perf cells: calls per round (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/actiongate.rs'

DESC = 'src/backend/app-action-descriptions.ts'
RAISE = 'src/logic/request-raise.ts'
KEY = 'src/logic/mcp-secret-key.ts'
# The exact source lines judged: (file, first line, last line), each range asserted against the file at LAIR_COMMIT
# by its first and last line text and found once. lair.ts = the stubs, then the ranges in this order, then EXPORTS.
#   mcp-secret-key.ts 5 (MCP_SECRET_KEY), 13 (validMcpSecretKey); request-raise.ts 4-14 (requestRaisedToChange,
#   changesRaisedToChange); app-action-descriptions.ts 350-406 (READ_CORRECTIONS .. PLAN_ALONE_ACTIONS) and 425-584
#   (openSecretStore .. appActionEffect). Lines 407-424 (appActionInputForDisplay) are not ported.
PIECES = [
    (KEY, 5, 5, 'export const MCP_SECRET_KEY = /^', None),
    (KEY, 13, 13, 'export function validMcpSecretKey(value: unknown)', None),
    (RAISE, 4, 14, '/** skills-list 의 refresh 참은', '}'),
    (DESC, 350, 406, '/** 읽기 보정:', "export const PLAN_ALONE_ACTIONS: ReadonlySet<string> = new Set(['request.schedule-finish']);"),
    (DESC, 425, 584, '/** AI 가 넣을 수 있는 비밀 저장:', '}'),
]
# stand-ins for what the file imports and the pieces call outside them: the two text helpers (reason / place only);
# validMcpSecretKey and the raise fns come from their own pieces above
STUBS = ('const text = (ko: string, en: string) => ({ ko, en });\n'
         'const pick = (value: { ko: string; en: string }, language: string) => language === "en" ? value.en : value.ko;\n')
EXPORTS = 'export { READ_CORRECTIONS, LOW_CHANGES, ALWAYS_ASK_APP_ACTIONS, CLOSED_RULES, closedByArgs };\n'


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the judged lines as of LAIR_COMMIT"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, out, total = {}, [STUBS], 0
    for path, a, b, first, last in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        piece = lines[a - 1:b]
        assert piece[0].startswith(first), (path, a, piece[0][:60])
        assert last is None or piece[-1] == last, (path, b, piece[-1][:60])
        w = '\n'.join(piece)
        n = len(piece)
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, a, hits)
        out.append(w)
        total += n
    print(f'source: {total} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    (dst / 'lair.ts').write_text('\n\n'.join(out) + '\n\n' + EXPORTS)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def table_names():
    """every channel.kind literal of the hand (tables, closed rows, by-args names, entry names)"""
    return sorted(set(re.findall(r'"((?:request|changes|app|bridge)\.[^"]*)"', HAND.read_text())))


NAMES = table_names()
NEAR = ['', 'request.', 'request', 'changes.', 'request.account-', 'request.account-x', 'request.account-renamed',
        'request.account-rename ', 'request.engine-login', 'request.engine-login-codex', 'request.engine-logi',
        'request.sync-', 'request.sync', 'request.sync-start', 'request.engine-install', 'request.engine-installer',
        'request.engine-update-all', 'request.engine-updat', 'request.skills-list', 'request.skills-lis',
        'request.skills-list ', 'changes.read-github', 'changes.read-githu', 'request.read-github',
        'request.relocate-project', 'request.rename-project', 'Request.mcp-login', 'REQUEST.MCP-LOGIN',
        'request.mcp-login\n', 'request.설정', '설정.request', 'request.transfer-exportx', 'app.remote-enable',
        'request.mcp-loginfinish', 'request.mcp-login-finish ', 'changes.pr-create', 'request.quick-setupp',
        'request.secret-storee', 'request.set-notification', 'bridge.searchSession', 'request.skills-list-x',
        'request.account-credit-use', 'request.account-reset-credit', 'request.budget-decide', 'request.set-new-chat-default',
        'request.mcp-save', 'request.secret-store', 'request.set-new-chat-approval', 'request.settings-proposal',
        'request.set-session-approval', 'request.set-notifications', 'request.set-request-budget', 'x', 'a.b',
        'request.account-providers', 'request.engine-login/x', 'request.sync-é']
POOL = NAMES + NEAR


def s(t):
    return ['s', hx(t)]


U, NUL = ['u'], ['null']
KEYS = ['srv/oauth/client-secret', 'a/oauth/client-secret', 'my_srv-1/oauth/client-secret', '/oauth/client-secret',
        'srv/oauth/token', 'srv/oauth/client', 'srv/env/TOKEN', 'srv/header/X-Key', 'issue/linear/key',
        'x' * 64 + '/oauth/client-secret', 'x' * 65 + '/oauth/client-secret', 'a b/oauth/client-secret',
        'srv/oauth/client-secret ', 'srv/oauth/client-secret\n', '서버/oauth/client-secret', 'srv/OAUTH/client-secret',
        'srv/oauth/client-secret/oauth/client-secret', 'srv//oauth/client-secret', '', 'oauth/client-secret',
        'srv/env/a/oauth/client-secret']
# per field: the value forms (absent = not in args)
FORMS = {
    'auth': ['absent', U, NUL, s('x'), ['b', 0], ['n', 0], ['obj', {}]],
    'server': ['absent', NUL, ['arr'], s('srv'), ['obj', {}], ['obj', {'auth': NUL}], ['obj', {'auth': U}],
               ['obj', {'auth': s('a')}], ['obj', {'auth': ['b', 0]}]],
    'approval': ['absent', U, s('full'), s('ask'), s('workspace'), NUL, s('Full'), s('none'), s(''), ['n', 1], ['b', 1]],
    'account': ['absent', U, NUL, s('acc'), s('')],
    'target': ['absent', U, s('mcp'), s('host'), s('MCP'), NUL, s('engine'), s(''), ['n', 1]],
    'key': ['absent'] + [s(k) for k in KEYS] + [NUL, ['n', 5]],
    'choice': ['absent', s('extend'), s('end'), s('Extend'), ['b', 1]],
    'on': ['absent', ['b', 0], ['b', 1], s('false'), ['n', 0], NUL, U],
    'consent': ['absent', ['b', 1], s('true'), ['n', 1], ['b', 0], s('1'), s('TRUE'), ['n', 0], ['n', 2], NUL],
    'action': ['absent', U, s('decline'), s('apply'), s('revert'), NUL, s('Decline'), s('')],
    'seen': ['absent', ['b', 1], s('true'), ['n', 1], ['b', 0], s('1'), ['n', 0], s('yes'), NUL],
    'refresh': ['absent', ['b', 1], s('true'), ['n', 1], ['b', 0]],
    'dryRun': ['absent', ['b', 1], s('true'), ['b', 0], ['n', 1]],
}


def unh(v):
    return '' if v[1] == '-' else bytes.fromhex(v[1]).decode('utf-8')


def present(a, k):
    return k in a


def defined(a, k):
    return k in a and a[k][0] not in ('u', 'null')


def is_s(a, k, t):
    return k in a and a[k][0] == 's' and unh(a[k]) == t


# host flags (the hand header); JS rules: absent and undefined read alike, `=== 1` is the number 1 only
def flags(a):
    approval = 0 if a.get('approval', U)[0] == 'u' else 1 if is_s(a, 'approval', 'full') else 2 if is_s(a, 'approval', 'ask') \
        else 3 if is_s(a, 'approval', 'workspace') else 4
    target = 0 if a.get('target', U)[0] == 'u' else 1 if is_s(a, 'target', 'mcp') else 2 if is_s(a, 'target', 'host') else 3
    key = (1, hx(unh(a['key']))) if 'key' in a and a['key'][0] == 's' else (0, '-')
    sv = a.get('server', U)
    server_auth = sv[0] == 'obj' and defined(sv[1], 'auth')
    action = 0 if a.get('action', U)[0] == 'u' else 1 if is_s(a, 'action', 'decline') else 2
    c = a.get('consent', U)
    consent = c == ['b', 1] or (c[0] == 's' and unh(c) == 'true') or c == ['n', 1]
    sn = a.get('seen', U)
    seen = 1 if sn == ['b', 1] else 2 if sn[0] == 's' and unh(sn) == 'true' else 3 if sn == ['n', 1] else 0
    return dict(has_auth=int(defined(a, 'auth')), server_auth=int(server_auth), approval=approval,
                has_account=int(present(a, 'account')), target=target, key=key, choice=int(is_s(a, 'choice', 'extend')),
                on=int(a.get('on') != ['b', 0]), consent=int(consent), action=action, seen=seen,
                refresh=int(a.get('refresh') == ['b', 1]), dry=int(a.get('dryRun') == ['b', 1]))


def r_args(r, fields=None):
    a = {}
    for k in (fields or FORMS):
        if r.random() < 0.5:
            v = r.choice(FORMS[k])
            if v != 'absent':
                a[k] = v
    return a


def r_name(r):
    k = r.random()
    if k < 0.6:
        return r.choice(POOL)
    v = r.choice(POOL)
    if k < 0.75 and v:
        a = r.randrange(len(v))
        return v[:a] if r.random() < 0.5 else v[:a] + r.choice('-.xAé ') + v[a:]
    head = r.choice(['request.', 'changes.', 'request.account-', 'request.engine-', 'request.sync-', 'request.transfer-',
                     'request.set-', 'request.mcp-', 'app.'])
    return head + ''.join(r.choice('abcdefgh-ilmnoprstu') for _ in range(r.randrange(0, 18)))


ENTRY_ARGS = {
    'request.mcp-save': ['auth', 'server'], 'request.set-new-chat-approval': ['approval', 'consent'],
    'request.set-new-chat-default': ['account'], 'request.secret-store': ['target', 'key'],
    'request.budget-decide': ['choice'], 'request.account-credit-use': ['on'], 'request.settings-proposal': ['action'],
    'request.set-session-approval': ['approval'], 'request.set-notifications': ['target'],
    'changes.read-github': ['seen'], 'request.skills-list': ['refresh'], 'request.relocate-project': ['dryRun'],
    'request.rename-project': ['dryRun'],
}


def pins():
    """every name alone (T, A and F with no args, both bases); each arg-reading name across every form of its fields"""
    out = []
    for n in POOL:
        out.append({'p': 'T', 'name': hx(n)})
        out.append({'p': 'A', 'name': hx(n), 'args': {}})
        out.append({'p': 'F', 'name': hx(n), 'args': {}, 'base': 0})
        out.append({'p': 'F', 'name': hx(n), 'args': {}, 'base': 2})
    for n, fields in ENTRY_ARGS.items():
        combos = [{}]
        for k in fields:
            combos = [{**a, **({} if v == 'absent' else {k: v})} for a in combos for v in FORMS[k]]
        for a in combos:
            out.append({'p': 'A', 'name': hx(n), 'args': a})
            for base in (0, 2):
                out.append({'p': 'F', 'name': hx(n), 'args': a, 'base': base})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = pins()
    for _ in range(args.random):
        n = r_name(r)
        k = r.random()
        if k < 0.1:
            cases.append({'p': 'T', 'name': hx(n)})
        elif k < 0.5:
            cases.append({'p': 'A', 'name': hx(n), 'args': r_args(r)})
        else:
            cases.append({'p': 'F', 'name': hx(n), 'args': r_args(r), 'base': r.choice([0, 2])})
    return cases


def harness_line(cs):
    p, n = cs['p'], cs['name']
    if p == 'T':
        return f'T {n}'
    f = flags(cs['args'])
    if p == 'A':
        return (f"A {n} {f['has_auth']} {f['server_auth']} {f['approval']} {f['has_account']} {f['target']} "
                f"{f['key'][0]} {f['key'][1]} {f['choice']} {f['on']}")
    return (f"F {n} {f['approval']} {f['target']} {f['key'][0]} {f['key'][1]} {f['consent']} {f['action']} "
            f"{f['seen']} {f['refresh']} {f['dry']} {cs['base']}")


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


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
        extra, err = g.build_llvm_objects(sol['ll'], 'actiongate', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', ''))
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
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, want, line in zip(cases, expect, got):
        h, s_ = line.split('\t')
        res = {'hand': h, 'pruv': s_}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    per, rules, effects = {}, set(), {}
    for cs, want in zip(cases, expect):
        per[cs['p']] = per.get(cs['p'], 0) + 1
        if cs['p'] == 'F':
            e, rl = want.split(',')
            rules.add(int(rl)); effects[e] = effects.get(e, 0) + 1
    print(f'cases: {per}; F effects {effects}; rule codes hit {len(rules - {-1})} of 33 ({sorted(rules)})')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('read_corr_name', '"request.transfer-notes-inspect", ', '"request.transfer-notes-inspekt", '),
    ('effect_low_base', 'if base == CHANGE && is_low_change(name) {', 'if is_low_change(name) {'),
    ('effect_order', '  if is_read_correction(name) {\n    return READ;', '  if is_read_correction(name) && false {\n    return READ;'),
    ('rule_kind_prefix', 'hit = len(texts[k]) <= len(name) && eq_range(name, 0, texts[k], 0, len(texts[k]));\n    } else {',
     'hit = string_eq(name, texts[k]);\n    } else {'),
    ('rule_account_open', '&& !is_open_account(name);', ';'),
    ('rule_index', '24, 25, 26, 27];', '24, 25, 27, 27];'),
    ('by_args_consent', 'if string_eq(name, "request.set-new-chat-approval") && consent && approval != APPROVAL_FULL {',
     'if string_eq(name, "request.set-new-chat-approval") && approval != APPROVAL_FULL {'),
    ('by_args_secret_open', '&& target != TARGET_UNDEFINED && !open {', '&& target != TARGET_UNDEFINED {'),
    ('by_args_session_null', '&& approval != APPROVAL_WORKSPACE && approval != APPROVAL_FULL {',
     '&& approval != APPROVAL_WORKSPACE {'),
    ('ask_secret_suffix', 'eq_range(key, n - 20, "/oauth/client-secret", 0, 20)', 'eq_range(key, n - 13, "client-secret", 0, 13)'),
    ('ask_credit_on', '(string_eq(name, "request.account-credit-use") && on_not_false)', 'string_eq(name, "request.account-credit-use")'),
    ('ask_mcp_save', 'if string_eq(name, "request.mcp-save") && (has_auth || server_auth) {',
     'if string_eq(name, "request.mcp-save") && has_auth {'),
    ('dry_run_read', 'string_eq(name, "request.rename-project")) && dry_run {', 'string_eq(name, "request.rename-project")) {'),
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
            diffs, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(diffs)} cases)' if diffs else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def run_perf():
    r = random.Random(args.seed + 7)
    names = POOL + [r_name(r) for _ in range(len(POOL))]
    nf = WORK / 'perf-names.txt'
    nf.write_text('\n'.join(hx(n) for n in names) + '\n')
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell, str(nf)], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf (smoke, loaded; hand and Pruv alternating, median ns per call over {args.rounds} '
              f'rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<11} n={n:<8} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd_ = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd_)} in hand, '
          + ('same names in the same order' if pv == hd_ else f'DIFFER {pv} != {hd_}'))
    return pv != hd_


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
