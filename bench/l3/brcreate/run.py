"""LMAP-EF runner: generated cases (boundaries + random) judged by Node on the exact Lair source lines at 654d6c67 (the
decision half of the branch create: branch-create.ts createBranchRequest, branch-copy.ts, web-refusal.ts), hand Rust and
Pruv compared on rs/rust and rs/llvm (the String-map pieces in maps/ on rs/rust only, LG16-L1); mutants of the Pruv
sources; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '654d6c67'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500, help='random cases per piece')
ap.add_argument('--mutant', help='run only the mutants whose name holds this text')
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--lair-copy', help='a dir that already holds the LINES files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)

# ---------------------------------------------------------------- Lair copy
# (file, first line, last line, sha256 of the block): each block is the exact run of lines of the file at LAIR_COMMIT,
# pinned by hash and asserted to occur once. The first six are the imported values the judged code uses.
LINES = [
    ('src/shared/contracts.ts', 472, 473, 'ENGINE_IDS / ACP_ENGINE_IDS'),
    ('src/shared/contracts.ts', 677, 677, 'BRANCH_MISSING_PREFIX'),
    ('src/logic/engines.ts', 7, 9, 'isAcpEngine'),
    ('src/logic/records.ts', 4, 4, 'copiedTurn'),
    ('src/backend/requests/common.ts', 11, 13, 'message / RUNNING'),
    ('src/backend/file-targets.ts', 11, 11, 'noWorkspaceError'),
    ('src/backend/web-refusal.ts', 8, 18, 'webRefusalKind / webRefusalError'),
    ('src/backend/branch-copy.ts', 11, 89, 'copiedTurnOf .. copiedCompactions'),
    ('src/backend/branch-create.ts', 52, 212, 'createBranchRequest'),
]
HASHES = 'lines.sha256'
# Stubs for the plumbing the judged lines call (not part of the decision); the WireError class and wire() are shared by
# branch.ts and spec.ts through globalThis so judge.mjs can tell a refusal from a crash.
PREAMBLE = '''const H = (globalThis.__lmapef ??= { uuid: 0, top: false, commit: false });
H.wire ??= (key, params) => ({ key, params });
H.WireError ??= class WireError extends Error { constructor(i18n, msg) { super(msg ?? i18n.key); this.i18n = i18n; } };
const wire = H.wire;
const WireError = H.WireError;
function randomUUID() { return `u${++H.uuid}`; }
function wireLocal(_text, fallback) { return fallback; }
function wireReason(_error) { return {}; }
async function gitScopeTop(_path) { return H.top ? '/top' : undefined; }
async function hasGitCommit(_top, _oid) { return H.commit; }
async function noFolderBesides(path, _id) { return path; }
'''
# spec.ts: the port's rules (README.md "Intent / bug / accident"). KD-1 ASCII trim, KD-2 a UTF-16 cut never keeps half
# of a surrogate pair.
SPEC_FNS = '''function asciiTrim(s) { return s.replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, ''); }
function cut16(s, n) { const r = s.slice(0, n); return /[\\uD800-\\uDBFF]$/.test(r) ? r.slice(0, -1) : r; }
'''
KD = [
    ('!repro.text.trim()', '!asciiTrim(repro.text)'),                                       # KD-1
    ('fillText !== undefined && fillText.trim()', 'fillText !== undefined && asciiTrim(fillText)'),  # KD-1
    ('item.summary?.trim()', 'asciiTrim(item.summary ?? \'\')'),                             # KD-1
    ('`${base} · 갈래`.slice(0, 120)', 'cut16(`${base} · 갈래`, 120)'),                      # KD-2
    ('fillText.slice(0, 50_000)', 'cut16(fillText, 50_000)'),                                # KD-2
]


def source(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    pinned = dict(l.split('  ', 1)[::-1] for l in (HERE / HASHES).read_text().splitlines())
    blocks = []
    for f, a, b, what in LINES:
        lines = source(f).split('\n')
        w = '\n'.join(lines[a - 1:b])
        n = b - a + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (f, a, hits)
        h = hashlib.sha256(w.encode()).hexdigest()
        assert pinned[f'{f}:{a}-{b}'] == h, (f, a, b, what, 'block changed')
        blocks.append(w)
    s = PREAMBLE + '\n'.join(blocks) + '\n'
    (dst / 'branch.ts').write_text(s)
    for old, new in KD:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(SPEC_FNS + s)
    return dst, sum(b - a + 1 for _, a, b, _ in LINES)


# ---------------------------------------------------------------- cases
WS = [' ', '\t', '\n', '\r', '\v', '\f']
UWS = [' ', '　', ' ', '﻿']
CHARS = ['a', 'Z', '1', '·', '갈', '래', 'é', '😀', '𝄞', ' ', '\t']
SUFFIX = ' · 갈래'


def text(r, n=None):
    n = r.choice([0, 1, 2, 5, 20]) if n is None else n
    return ''.join(r.choice(CHARS + WS + UWS) for _ in range(n))


def units(s):
    return sum(2 if ord(ch) > 0xFFFF else 1 for ch in s)


def title_of(r):
    k = r.randrange(9)
    if k == 0:
        return text(r)
    if k == 1:
        return text(r) + SUFFIX
    if k == 2:
        return text(r) + SUFFIX + SUFFIX
    if k == 3:
        return text(r) + SUFFIX + r.choice([' ', '\n', 'x'])
    if k == 4:  # near the 120-unit cut: 4-byte chars across it
        base = 'a' * r.randrange(100, 116) + '😀' * r.randrange(0, 6)
        return base + r.choice(['', SUFFIX])
    if k == 5:
        return '😀' * r.randrange(50, 70)
    if k == 6:
        return r.choice(['', SUFFIX, SUFFIX[1:], '·갈래', ' · 갈', SUFFIX.strip()])
    if k == 7:
        return 'a' * r.randrange(0, 230)
    return ''.join(r.choice(CHARS) for _ in range(r.randrange(100, 140)))


def body(r):
    k = r.randrange(8)
    if k == 0:
        return ''
    if k == 1:
        return ''.join(r.choice(WS) for _ in range(r.randrange(1, 4)))
    if k == 2:
        return ''.join(r.choice(UWS + WS) for _ in range(r.randrange(1, 4)))  # KD-1
    if k == 3:
        return 'a' * r.randrange(49990, 50001) + '😀' * r.randrange(0, 4)  # KD-2 at 50 000
    return text(r)


def p_cases(r):
    out = []
    for whole in (0, 1):
        for st in range(7):
            for cp in (0, 1):
                out.append({'p': 'P', 'f': 'start', 'whole': whole, 'status': st, 'copied': cp})
        for at in (0, 1, 5):
            out.append({'p': 'P', 'f': 'end', 'whole': whole, 'at': at})
        for sending in (0, 1):
            for kind in range(4):
                for inp in range(6):
                    for prompt in (0, 1):
                        out.append({'p': 'P', 'f': 'fill', 'whole': whole, 'sending': sending, 'kind': kind, 'input': inp, 'prompt': prompt})
    for e in range(-1, 12):
        for cap in (-1, 0, 1):
            for present in (0, 1):
                for sites in (0, 1, 3):
                    for off in (0, 1):
                        if present or (sites == 0 and off == 0):
                            out.append({'p': 'P', 'f': 'web', 'engine': e, 'cap': cap, 'web': {'present': present, 'sites': sites, 'off': off}})
    return out


TURN_IDS = ['t0', 't1', 't2', 'zz', '']


def opt_id(r):
    return r.choice(TURN_IDS + [None, None])


def c_cases(r):
    out = []
    for i in range(args.random):
        ids = [[k, 'n' + k] for k in r.sample(['t0', 't1', 't2', 'zz'], r.randrange(0, 4))]
        atts = [[k, 'g' + k] for k in r.sample(['f0', 'f1', 'f2'], r.randrange(0, 3))]
        ev = None
        if r.random() < 0.8:
            ev = {'sources': [r.choice(['f0', 'f1', 'f2', 'f9', None]) for _ in range(r.randrange(0, 4))],
                  'cited': [opt_id(r) for _ in range(r.randrange(0, 5))],
                  'web': None if r.random() < 0.3 else [opt_id(r) for _ in range(r.randrange(0, 4))]}
        turn = {'id': 't0', 'status': r.randrange(7), 'resolved': r.randrange(2), 'evidence': ev}
        for k in ('planOf', 'reviseOf', 'exec'):
            v = r.choice(TURN_IDS + [None])
            if v is not None:
                turn[k] = v
        out.append({'p': 'C', 'turn': turn, 'ids': ids, 'attachmentIds': atts})
    return out


def k_cases(r):
    out = [{'p': 'K', 'none': 1, 'items': [], 'ids': []}]
    for i in range(args.random):
        ids = [[k, 'n' + k] for k in r.sample(['t0', 't1', 't2'], r.randrange(0, 4))]
        items = []
        for _ in range(r.randrange(0, 5)):
            items.append({'kind': int(r.random() < 0.85), 'restart': int(r.random() < 0.85), 'done': int(r.random() < 0.85),
                          'summary': r.choice([None, '', ' ', '\t\n', ' ', '　 ', 's', ' s ']),
                          'after': r.choice(['t0', 't1', 't2', 'zz', '', None]),
                          'covers': r.choice(['t0', 't1', 't2', 'zz', '', None])})
        out.append({'p': 'K', 'none': 0, 'items': items, 'ids': ids})
    return out


def b_case(r):
    n = r.randrange(1, 5)
    at = r.randrange(n)
    turn_atts = [r.choice([-1, 0, 0, 1, 2]) for _ in range(n)]
    sending = int(r.random() < 0.5)
    keep = r.choice([0, 0, 1, 2]) if sending else 0
    whole = int(r.random() < 0.2)
    wanted = sum(max(0, x) for x in turn_atts[:at + whole]) + max(turn_atts[at], 0) + keep
    return {
        'p': 'B', 'title': title_of(r), 'srcEngine': r.choice([-1, -1, 0, 1, 4, 9, 11]), 'srcEffort': r.randrange(2),
        'srcMode': r.randrange(4), 'web': {'present': int(r.random() < 0.4), 'sites': r.choice([0, 1, 2]), 'off': int(r.random() < 0.2)},
        'assistant': int(r.random() < 0.12), 'worktree': int(r.random() < 0.3), 'turnAtts': turn_atts, 'at': at,
        'status': r.choice([3, 3, 3, 0, 1, 2, 4, 5, 6]), 'copied': int(r.random() < 0.1), 'execMode': r.randrange(4),
        'prompt': r.choice([None, body(r), body(r)]), 'kind': r.choice([0, 1, 2, 3, 3]), 'whole': whole,
        'op': r.choice([0, 0, 0, 1, 2]), 'reqEngine': r.choice([-1, -1, 0, 1, 4, 10, 11]), 'reqModel': r.choice([-1, -1, 0, 1, 2]),
        'reqEffort': r.randrange(3), 'input': r.randrange(6), 'itext': body(r), 'sending': sending,
        'allow': int(r.random() < 0.5), 'check': int(r.random() < 0.15), 'rmode': r.randrange(1, 4), 'rtext': body(r),
        'keep': keep, 'delivery': int(r.random() < 0.2), 'missing': r.choice([0, 0, 1, 3, 25]),
        'refuse': r.choice([0, 0, 2, 4, 8, 12, 14]), 'cap': r.choice([-1, 0, 1]), 'found': int(r.random() < 0.8),
        'top': int(r.random() < 0.85), 'commit': int(r.random() < 0.85), 'ws': int(r.random() < 0.85),
        'copies': [int(r.random() < 0.8) for _ in range(wanted + 2)],
        'record': r.sample(['a', 'b', 'u1', 'a'], r.randrange(0, 4)),
    }


def b_cases(r):
    out = [b_case(r) for _ in range(args.random * 3)]
    # boundary rows: the title cut, the draft cut, the suffix strip, each refusal step
    base = b_case(random.Random(7))
    base.update({'kind': 3, 'whole': 0, 'op': 0, 'status': 3, 'copied': 0, 'assistant': 0, 'sending': 1, 'rmode': 1,
                 'found': 1, 'top': 1, 'commit': 1, 'ws': 1, 'refuse': 0, 'reqEngine': -1, 'srcEngine': -1,
                 'web': {'present': 0, 'sites': 0, 'off': 0}, 'missing': 0, 'check': 0, 'rtext': 'go', 'turnAtts': [0, 0], 'at': 1,
                 'keep': 0, 'copies': [1, 1, 1, 1], 'worktree': 1, 'record': ['a', 'u1']})
    for k, v in [('copied', 1), ('status', 0), ('op', 2), ('reqEngine', 10), ('reqEngine', 11), ('execMode', 2), ('refuse', 4),
                 ('web', {'present': 1, 'sites': 1, 'off': 0}), ('found', 0), ('top', 0), ('commit', 0), ('ws', 0),
                 ('missing', 21), ('check', 1), ('keep', 2), ('rtext', ' \t'), ('rtext', '　'), ('title', 'a' * 113 + '😀'),
                 ('title', 'a' * 112 + '😀'), ('title', 'a' * 110 + SUFFIX), ('title', SUFFIX), ('worktree', 0)]:
        b = json.loads(json.dumps(base))
        b[k] = v
        if k == 'whole':
            pass
        if k == 'status':
            b['whole'] = 1
        if k == 'execMode':
            b['refuse'] = 4
        if k == 'keep':
            b['copies'] = [1, 0, 0, 0]
        out.append(b)
    for t in ('a' * 49999 + '😀', 'a' * 50000 + '😀', ' ', ' '):
        b = json.loads(json.dumps(base))
        b.update({'kind': 0, 'sending': 0, 'input': 2, 'itext': t})
        out.append(b)
    return out


def gen_cases():
    r = random.Random(args.seed)
    return p_cases(r) + c_cases(r) + k_cases(r) + b_cases(r)


# ---------------------------------------------------------------- host lines (harness.rs "Cases")
def hx(s):
    return 'N' if s is None else 'x' + s.encode().hex()


def lst(xs, f=str):
    return ','.join(f(x) for x in xs) if xs else '-'


def host_line(cs):
    p = cs['p']
    if p == 'P':
        f = cs['f']
        if f == 'start':
            return f"S {cs['whole']} {cs['status']} {cs['copied']}"
        if f == 'end':
            return f"E {cs['whole']} {cs['at']}"
        if f == 'fill':
            return f"F {cs['whole']} {cs['sending']} {cs['kind']} {cs['input']} {cs['prompt']}"
        w = cs['web']
        return f"W {cs['engine']} {cs['cap']} {w['present']} {w['sites']} {w['off']}"
    if p == 'C':
        t = cs['turn']
        ev = t['evidence']
        evs = '_ _ _' if ev is None else f"{lst(ev['sources'], hx)} {lst(ev['cited'], hx)} {'_' if ev['web'] is None else lst(ev['web'], hx)}"
        opt = lambda k: 'U' if k not in t else hx(t[k])
        pairs = lambda m: lst(m, lambda kv: hx(kv[0]) + ':' + hx(kv[1]))
        return (f"C {t['status']} {t['resolved']} {int(ev is not None)} {evs} {opt('planOf')} {opt('reviseOf')} {opt('exec')} "
                f"{pairs(cs['ids'])} {pairs(cs['attachmentIds'])}")
    if p == 'K':
        items = ';'.join(f"{x['kind']},{x['restart']},{x['done']},{hx(x['summary'])},{hx(x['after'])},{hx(x['covers'])}"
                         for x in cs['items']) or '-'
        return f"K {cs['none']} {items} {lst(cs['ids'], lambda kv: hx(kv[0]) + ':' + hx(kv[1]))}"
    w = cs['web']
    f = [hx(cs['title']), cs['srcEngine'], cs['srcEffort'], cs['srcMode'], w['present'], w['sites'], w['off'], cs['assistant'],
         cs['worktree'], lst(cs['turnAtts']), cs['at'], cs['status'], cs['copied'], cs['execMode'], hx(cs['prompt']), cs['kind'],
         cs['whole'], cs['op'], cs['reqEngine'], cs['reqModel'], cs['reqEffort'], cs['input'], hx(cs['itext']), cs['sending'],
         cs['allow'], cs['check'], cs['rmode'], hx(cs['rtext']), cs['keep'], cs['delivery'], cs['missing'], cs['refuse'], cs['cap'],
         cs['found'], cs['top'], cs['commit'], cs['ws'], lst(cs['copies']), lst(cs['record'], hx)]
    return 'B ' + ' '.join(str(x) for x in f)


def node(lair, path):
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(path)], capture_output=True, text=True,
                       env={**__import__('os').environ, 'TZ': 'UTC'})
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return p.stdout.split('\n')[:-1]


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair, n_lines = lair_copy()
    print(f'judge: {len(LINES)} blocks, {n_lines} lines, the exact Lair lines at {LAIR_COMMIT} (sha256 pinned in {HASHES})')
    out = node(lair, WORK / 'cases.json')
    assert len(out) == len(cases), (len(out), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(host_line(cs) for cs in cases) + '\n')
    for cs, line in zip(cases, out):
        cs['ts'], cs['spec'] = line.split('\t')
    return cases


# ---------------------------------------------------------------- build and compare
def build(backend, src, ans_src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    ans_rs = ''
    if backend == 'llvm':
        extra, err = g.build_llvm_objects(built['ll'], 'brcreate', str(out))
        if err:
            raise RuntimeError(err)
        extra += ['--cfg', 'noans']
    else:
        ad = out / 'ans'
        ad.mkdir(exist_ok=True)
        ab = g.compile_pruv('rs', str(ans_src), str(ad), 'rust', ['--manifest', str(Path(ans_src).parent / 'pruv.json')])
        if ab['rc']:
            return None, ab['errors'] or ab['stderr']
        ans_rs = ab['rs']
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs']).replace('@ANS@', ans_rs)
                       .replace('@HAND@', str(HERE / 'hand' / 'brcreate.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def compare(exe, cases, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    if len(got) != len(cases):
        return None, f'runner printed {len(got)} lines for {len(cases)} cases'
    diffs, kd, skipped = [], {}, 0
    for cs, line in zip(cases, got):
        h, s = line.split('\t')
        if h == '~':
            skipped += 1
            continue
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] == cs['ts']:
                continue
            if res[lane] == cs['spec']:
                if lane == lanes[-1]:
                    kd[cs['p']] = kd.get(cs['p'], 0) + 1
                continue
            diffs.append((lane, cs['p'], cs['ts'][:160], res[lane][:160], host_line(cs)[:240]))
    return (diffs, kd, skipped), None


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    ts_spec = sum(1 for cs in cases if cs['ts'] != cs['spec'])
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', HERE / 'maps' / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err)
            continue
        res, err = compare(exe, cases)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, skipped = res
        print(f'rs/{backend}: {len(cases)} cases {by_piece}, {skipped} map cases not run (rs/rust only, LG16-L1), '
              f'{len(diffs)} unexplained differences; TS != spec in {ts_spec}, port equal to the spec (KD rows): {kd}')
        for d in diffs[:15]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
# (name, file, [(old, new, count)]): every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('start_copied_whole', 'root.pruv', [('  if !whole {\n    if copied {', '  if true {\n    if copied {', 1)]),
    ('end_whole_same', 'root.pruv', [('    return at + 1;', '    return at;', 1)]),
    ('fill_rewind_edit', 'root.pruv', [('  let mut fill: bool = kind == 0;', '  let mut fill: bool = kind <= 1;', 1)]),
    ('status_unknown_keep', 'root.pruv', [('  if status == 6 && !resolved {', '  if status == 6 && resolved {', 1)]),
    ('web_cap_none', 'root.pruv', [('  if sites_cap == 1 {', '  if sites_cap >= 0 {', 1)]),
    ('engine_empty_unknown', 'root.pruv', [('  if compare && engine == 10 {', '  if compare && engine >= 10 {', 1)]),
    ('repro_no_commit', 'root.pruv', [('      if !commit {\n        return 11;', '      if false {\n        return 11;', 1)]),
    ('effort_model_free', 'root.pruv', [('(!has_req_model || string_eq(req_model, src_model))', '(true)', 1)]),
    ('held_back_off', 'root.pruv', [('&& i >= held_back', '&& i >= 0', 1)]),
    ('missing_21', 'root.pruv', [('  if n > 20 {\n    return 20;', '  if n > 21 {\n    return 21;', 1)]),
    ('title_no_strip', 'root.pruv', [('    if k == 10 {\n      base = base - 10;', '    if k == 11 {\n      base = base - 10;', 1)]),
    ('cut_4byte_1', 'root.pruv', [('  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;', 1)]),
    ('blank_no_vt', 'root.pruv', [('if c != 32 && (c < 9 || c > 13) {', 'if c != 32 && (c < 9 || c > 12) {', 1)]),
    ('merge_no_dedup', 'root.pruv', [('    if !set_contains::<String>(seen, q) {', '    if true {', 1)]),
    ('cites_keep_absent', 'maps/root.pruv', [('None => { out = vec_push::<String>(move out, string_new()); }', 'None => { out = vec_push::<String>(move out, string_from("gone")); }', 1)]),
    ('compaction_covers_any', 'maps/root.pruv', [('  if len(covers) != 0 && map_contains::<String, String>(ids, covers) {', '  if len(covers) != 0 {', 1)]),
]


def run_mutants(cases):
    mdir = WORK / 'mutants'
    (mdir / 'maps').mkdir(parents=True, exist_ok=True)
    results = []
    for name, file, edits in MUTANTS:
        if args.mutant and args.mutant not in name:
            continue
        for f in ('root.pruv', 'pruv.json', 'maps/root.pruv', 'maps/pruv.json'):
            (mdir / f).write_text((HERE / f).read_text())
        m = (HERE / file).read_text()
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / file).write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', mdir / 'maps' / 'root.pruv', f'mut_{name}')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, lanes=('pruv',))
            status = ('detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED')
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure
FN = re.compile(r'^(?:pub )?fn (\w+)', re.M)


def shape(src, names):
    out = {}
    parts = re.split(r'(?m)^(?=(?:pub )?fn \w+)', src)
    for part in parts:
        m = FN.match(part)
        if not m or m.group(1) not in names:
            continue
        b = part[part.index('{'):] if '{' in part else part
        out[m.group(1)] = (len(re.findall(r'\bwhile\b', b)), len(re.findall(r'\bif\b', b)),
                           len(re.findall(r'\bvec_push\b|\.push\(|\.push_str\(|string_push_str', b)))
    return out


def run_structure():
    hand = (HERE / 'hand' / 'brcreate.rs').read_text()
    bad = False
    for pruv in ('root.pruv', 'maps/root.pruv'):
        src = (HERE / pruv).read_text()
        names = FN.findall(src)
        hn = [n for n in FN.findall(hand) if n in names]
        order = hn == names
        hs, ps = shape(hand, names), shape(src, names)
        diff = [(n, hs.get(n), ps.get(n)) for n in names if hs.get(n) != ps.get(n)]
        print(f'structure {pruv}: {len(names)} fns, order {"same" if order else "DIFFERENT"}, while/if/push per fn: '
              f'{len(diff)} differ')
        for d in diff:
            print('  ', d)
        bad |= (not order) or bool(diff)
    return bad


# ---------------------------------------------------------------- perf
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', HERE / 'maps' / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = [json.loads(l) for l in p.stdout.splitlines()]
        by = {r['lane']: r for r in rows}
        print(f'rs/{backend} perf, smoke, loaded host: median ns over {args.rounds} rounds, ratio = Pruv / hand')
        for r in rows:
            if r['lane'].endswith('_pruv'):
                h = by[r['lane'][:-5] + '_hand']
                ratio = r['median_ns'] / max(h['median_ns'], 1)
                print(f"  {r['lane'][:-5]} n={r['n']}: hand {h['median_ns']} pruv {r['median_ns']} ratio {ratio:.2f} "
                      f"allocs/round hand {h['allocs_per_round']} pruv {r['allocs_per_round']} check {h['check'] == r['check']}")


if __name__ == '__main__':
    bad = False
    if args.only in (None, 'cases', 'mutants'):
        cases = judged_cases()
        if args.only in (None, 'cases'):
            bad |= run_cases(cases)
        if args.only in (None, 'mutants'):
            bad |= run_mutants(cases)
    if args.only in (None, 'structure'):
        bad |= run_structure()
    if args.only in (None, 'perf'):
        run_perf()
    sys.exit(1 if bad else 0)
