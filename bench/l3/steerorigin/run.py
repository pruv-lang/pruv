"""LMAP-DA runner: generated cases (boundaries + random) judged by Node on the Lair source lines at a5814a70, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a smoke perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, copy, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'a5814a70'
STEER, ACTIONS, CORE = 'src/backend/steer-steps.ts', 'src/backend/app-actions.ts', 'src/shared/core-types.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n (calls) for the M and L cells')
ap.add_argument('--lair-copy', help=f'a folder holding {STEER}, {ACTIONS} and {CORE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST = HERE / 'root.pruv', HERE / 'pruv.json'

# The exact source lines judged (asserted once each), in order: APPROVAL_RANK is core-types.ts:4, sameSentFrom
# app-actions.ts:298, narrowerApproval app-actions.ts:320, adoptableOrigin steer-steps.ts:22, steerableOrigin 34,
# claimOrigin 48, releaseClaim 55.
LINES = [
    (CORE, 'export const APPROVAL_RANK: Readonly<Record<ApprovalMode, number>> = { ask: 0, workspace: 1, full: 2 };'),
    (ACTIONS,
     'export function sameSentFrom(a: SentFrom | undefined, b: SentFrom | undefined): boolean {\n'
     '  if (!a || !b) return !a && !b;\n'
     '  if (a.via !== b.via) return false;\n'
     '  // 같은 기기라도 그 컴퓨터 AI 가 보낸 글과 사람 글, 다른 대화(제목)의 AI 글은 다른 출처다. 대기열에서 한 요청으로 합치면 보낸 곳 줄이 다른 글에 붙는다(B-1046).\n'
     "  if (a.via === 'remote' && b.via === 'remote') return a.deviceId === b.deviceId && Boolean(a.ai) === Boolean(b.ai) && a.ai?.sessionTitle === b.ai?.sessionTitle;\n"
     "  if (a.via === 'ai' && b.via === 'ai') return a.sessionId === b.sessionId && a.turnId === b.turnId && a.chainId === b.chainId && a.chainCount === b.chainCount;\n"
     '  // 예약 실행과 사람이 이 컴퓨터에서 보낸 글은 다른 출처다. 사람 글이 예약 차례에 끼면 그 뒤 화면 명령이 사람 창 대신 앞 창으로 가기 때문이다(B-954 감사).\n'
     "  if (a.via === 'local' && b.via === 'local') return (a.scheduled === true) === (b.scheduled === true);\n"
     '  return true;\n'
     '}'),
    (ACTIONS,
     'export function narrowerApproval(a: ApprovalMode, b: ApprovalMode): ApprovalMode {\n'
     '  return APPROVAL_RANK[a] <= APPROVAL_RANK[b] ? a : b;\n'
     '}'),
    (STEER,
     "export function adoptableOrigin(turn: Turn | undefined, claim: SteerChain['claim'], from: SentFrom | undefined): boolean {\n"
     '  if (!turn || turn.sentFrom || !from) return false;\n'
     "  if (from.via !== 'local' && from.via !== 'remote') return false;\n"
     '  // 다른 컴퓨터 AI 가 보낸 글(remote 의 ai)은 사람 글이 아니다. 받아들이면 앞 사람 말풍선 위에 그 컴퓨터 줄이 붙는다(B-1046).\n'
     "  if (from.via === 'remote' && from.ai) return false;\n"
     '  return !claim || sameSentFrom(claim.from, from);\n'
     '}'),
    (STEER,
     "export function steerableOrigin(turn: Turn | undefined, claim: SteerChain['claim'], from: SentFrom | undefined, approvalOf: () => ApprovalMode, budgetOf: () => BudgetRef | undefined): boolean {\n"
     '  if (sameSentFrom(turn?.sentFrom, from) || adoptableOrigin(turn, claim, from)) return true;\n'
     '  const origin = turn?.sentFrom;\n'
     "  if (!turn || origin?.via !== 'ai' || !from) return false;\n"
     "  if (from.via === 'ai') {\n"
     '    if (from.sessionId !== origin.sessionId || from.chainCount !== 1 || !sameSentFrom(from.root, origin.root)) return false;\n'
     '    const budget = budgetOf();\n'
     '    if (budget?.sessionId !== turn.budget?.sessionId || budget?.budgetId !== turn.budget?.budgetId) return false;\n'
     '  } else if (!sameSentFrom(from, origin.root)) return false;\n'
     "  const turnApproval = turn.execution?.approval ?? 'ask';\n"
     '  return narrowerApproval(approvalOf(), turnApproval) === turnApproval;\n'
     '}'),
    (STEER,
     'export function claimOrigin(chain: SteerChain, turn: Turn, from: SentFrom | undefined): void {\n'
     '  if (!from || !adoptableOrigin(turn, chain.claim, from)) return;\n'
     '  if (chain.claim) chain.claim.live++;\n'
     '  else chain.claim = { from: structuredClone(from), live: 1 };\n'
     '}'),
    (STEER,
     'export function releaseClaim(chain: SteerChain, step: SteerStep): void {\n'
     '  const claim = chain.claim;\n'
     '  if (!claim || !step.sentFrom || !sameSentFrom(claim.from, step.sentFrom)) return;\n'
     '  if (--claim.live <= 0) delete chain.claim;\n'
     '}'),
]


# ---------------------------------------------------------------- lair copy
def lair_copy():
    """steer.ts: the judged lines as of LAIR_COMMIT (git show, or --lair-copy); spec_steer.ts: the same text (no KD edit)."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for f in (STEER, ACTIONS, CORE):
        if args.lair_copy:
            texts[f] = (Path(args.lair_copy) / f).read_text()
        else:
            texts[f] = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True,
                                      check=True).stdout
    for f, w in LINES:
        lines = texts[f].split('\n')
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (f, w[:50], hits)
    s = '\n'.join(w for _, w in LINES) + '\n'
    (dst / 'steer.ts').write_text(s)
    (dst / 'spec_steer.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
def uuid(r):
    h = '%032x' % r.getrandbits(128)
    return f'{h[:8]}-{h[8:12]}-{h[12:16]}-{h[16:20]}-{h[20:]}'


R0 = random.Random(7)
SESS = [uuid(R0) for _ in range(3)]
TURNS = [uuid(R0) for _ in range(3)]
CHAINS = [uuid(R0) for _ in range(3)]
DEVS = [uuid(R0) for _ in range(3)]
# near ids: empty, one char off, a prefix, non-ASCII
ODD = ['', SESS[0][:-1] + ('0' if SESS[0][-1] != '0' else '1'), SESS[0][:8], 'é' + SESS[0][1:], DEVS[0].upper()]
TITLES = [None, '', 't', 'T', '다른 대화', 't ']
COUNTS = [1, 1, 1, 2, 3, 4, 5]
ODD_COUNTS = [0, -1, 6, 2 ** 31, 2 ** 53 - 1]


def pick(r, pool):
    return r.choice(ODD) if r.random() < 0.06 else r.choice(pool)


def gen_root(r, human=False):
    k = r.random()
    if k < 0.5:
        s = {'via': 'local'}
        sc = r.random()
        if sc < 0.3:
            s['scheduled'] = True
        elif sc < 0.4:
            s['scheduled'] = False          # outside the type (`scheduled?: true`): `=== true` reads it as absent
        if r.random() < 0.15:
            s['remoteRun'] = True
        return s
    if k < 0.97 or human:
        s = {'via': 'remote', 'deviceId': pick(r, DEVS)}
        if r.random() < 0.3:
            s['deviceName'] = r.choice(['맥', 'pc', ''])
        a = r.random()
        if a < 0.25 and not (human and r.random() < 0.8):
            s['ai'] = {}
        elif a < 0.5 and not (human and r.random() < 0.8):
            t = r.choice(TITLES)
            s['ai'] = {} if t is None else {'sessionTitle': t}
        return s
    return {'via': 'mail'}                  # outside the union (accident row A1)


def gen_ai(r, root=None):
    s = {'via': 'ai', 'sessionId': pick(r, SESS), 'turnId': pick(r, TURNS), 'chainId': pick(r, CHAINS),
         'chainCount': r.choice(ODD_COUNTS) if r.random() < 0.05 else r.choice(COUNTS),
         'root': root if root is not None else gen_root(r)}
    if r.random() < 0.3:
        s['sessionTitle'] = r.choice(['a', ''])
    if r.random() < 0.3:
        s['senderApproval'] = r.choice(['ask', 'workspace', 'full'])
    return s


def gen_sender(r):
    k = r.random()
    if k < 0.08:
        return None
    if k < 0.6:
        return gen_root(r)
    return gen_ai(r)


def near(r, s):
    """a copy of s, sometimes with one field changed (same-origin pairs are rare otherwise)."""
    if s is None:
        return None if r.random() < 0.7 else gen_sender(r)
    t = copy.deepcopy(s)
    if r.random() < 0.5:
        return t
    tgt = t['root'] if t['via'] == 'ai' and r.random() < 0.4 else t
    if tgt['via'] == 'local':
        tgt['scheduled'] = r.choice([True, False, None])
        if tgt['scheduled'] is None:
            del tgt['scheduled']
    elif tgt['via'] == 'remote':
        x = r.random()
        if x < 0.4:
            tgt['deviceId'] = pick(r, DEVS)
        elif x < 0.7:
            if 'ai' in tgt:
                del tgt['ai']
            else:
                tgt['ai'] = {}
        else:
            t2 = r.choice(TITLES)
            tgt['ai'] = {} if t2 is None else {'sessionTitle': t2}
    elif tgt['via'] == 'ai':
        f = r.choice(['sessionId', 'turnId', 'chainId', 'chainCount', 'sessionTitle', 'senderApproval'])
        if f == 'chainCount':
            tgt[f] = r.choice(COUNTS + ODD_COUNTS)
        elif f in ('sessionTitle', 'senderApproval'):
            tgt[f] = 'x'                     # ignored fields
        else:
            tgt[f] = pick(r, {'sessionId': SESS, 'turnId': TURNS, 'chainId': CHAINS}[f])
    return t


APPROVALS = ['ask', 'workspace', 'full']


def gen_budget(r):
    return None if r.random() < 0.3 else {'sessionId': pick(r, SESS), 'budgetId': r.choice(['b1', 'b2', ''])}


def gen_turn(r, origin=None):
    if r.random() < 0.06:
        return None
    t = {'id': 'turn'}
    o = origin if origin is not None else (None if r.random() < 0.3 else gen_sender(r))
    if o is not None:
        t['sentFrom'] = o
    e = r.random()
    if e < 0.8:
        t['execution'] = {} if e < 0.1 else {'approval': r.choice(APPROVALS)}
    b = gen_budget(r)
    if b is not None:
        t['budget'] = b
    return t


def gen_claim(r, like=None):
    if r.random() < 0.4:
        return None
    return {'from': near(r, like) if like is not None and r.random() < 0.5 else gen_root(r, human=True),
            'live': r.choice([1, 1, 2, 3, 7])}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    for a in APPROVALS:
        for b in APPROVALS:
            cases.append({'p': 'N', 'a': a, 'b': b})
    edge = [None, {'via': 'local'}, {'via': 'local', 'scheduled': True}, {'via': 'local', 'scheduled': False},
            {'via': 'remote', 'deviceId': DEVS[0]}, {'via': 'remote', 'deviceId': DEVS[0], 'ai': {}},
            {'via': 'remote', 'deviceId': DEVS[0], 'ai': {'sessionTitle': ''}},
            {'via': 'remote', 'deviceId': DEVS[0], 'ai': {'sessionTitle': 't'}}, {'via': 'remote', 'deviceId': ''},
            {'via': 'mail'}, gen_ai(r, {'via': 'local'}), gen_ai(r, {'via': 'remote', 'deviceId': DEVS[1], 'ai': {}})]
    for a in edge:
        for b in edge:
            cases.append({'p': 'S', 'a': a, 'b': b})
        for claim in (None, {'from': {'via': 'local'}, 'live': 1}):
            for turn in (None, {'id': 't'}, {'id': 't', 'sentFrom': {'via': 'local'}}):
                cases.append({'p': 'A', 'turn': turn, 'claim': claim, 'from': a})
            cases.append({'p': 'C', 'turn': {'id': 't'}, 'claim': claim, 'from': a})
            cases.append({'p': 'R', 'claim': claim, 'step': {'id': 's'} if a is None else {'id': 's', 'sentFrom': a}})
    for _ in range(args.random):
        k = r.random()
        if k < 0.25:
            a = gen_sender(r)
            cases.append({'p': 'S', 'a': a, 'b': near(r, a) if r.random() < 0.7 else gen_sender(r)})
        elif k < 0.35:
            cl_from = gen_sender(r)
            turn = gen_turn(r) if r.random() < 0.3 else {'id': 't'}
            cases.append({'p': 'A', 'turn': turn, 'claim': gen_claim(r, cl_from), 'from': near(r, cl_from)})
        elif k < 0.8:
            # steerable: bias to an ai turn and a from that shares its root / session / budget
            origin = gen_sender(r) if r.random() < 0.3 else gen_ai(r)
            turn = gen_turn(r, origin)
            x = r.random()
            if origin is not None and origin['via'] == 'ai' and x < 0.4:
                frm = near(r, origin['root'])
            elif origin is not None and origin['via'] == 'ai' and x < 0.8:
                frm = gen_ai(r, near(r, origin['root']))
                frm['sessionId'] = origin['sessionId'] if r.random() < 0.8 else pick(r, SESS)
                frm['chainCount'] = 1 if r.random() < 0.8 else r.choice(COUNTS + ODD_COUNTS)
            else:
                frm = near(r, origin) if r.random() < 0.5 else gen_sender(r)
            tb = turn.get('budget') if turn else None
            budget = copy.deepcopy(tb) if tb and r.random() < 0.6 else (None if r.random() < 0.4 and tb is None else gen_budget(r))
            cases.append({'p': 'T', 'turn': turn, 'claim': gen_claim(r, frm), 'from': frm, 'approval': r.choice(APPROVALS),
                          'budget': budget})
        elif k < 0.9:
            frm = gen_sender(r)
            turn = {'id': 't'} if r.random() < 0.7 else gen_turn(r) or {'id': 't'}
            cases.append({'p': 'C', 'turn': turn, 'claim': gen_claim(r, frm), 'from': frm})
        else:
            claim = gen_claim(r)
            s = near(r, claim['from']) if claim and r.random() < 0.7 else gen_sender(r)
            cases.append({'p': 'R', 'claim': claim, 'step': {'id': 's'} if s is None else {'id': 's', 'sentFrom': s}})
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Sender group")
VIA = {'local': 0, 'remote': 1, 'ai': 2}


def hx(s):
    return 'x' + s.encode('utf-8').hex()


def ox(s):
    return '-' if s is None else hx(s)


def own(s):
    """(via, sched, dev, rai, title) of a root-shaped sender."""
    v = VIA.get(s['via'], 3)
    ai = s.get('ai')
    return v, s.get('scheduled') is True, s.get('deviceId', ''), ai is not None, (ai or {}).get('sessionTitle')


def group(s):
    if s is None:
        return ['-1', '-1', '0', 'x', '0', '-', 'x', 'x', 'x', '0']
    if s['via'] == 'ai':
        v, sc, dev, rai, title = own(s['root'])
        return ['2', str(v), str(int(sc)), hx(dev), str(int(rai)), ox(title), hx(s['sessionId']), hx(s['turnId']),
                hx(s['chainId']), str(s['chainCount'])]
    v, sc, dev, rai, title = own(s)
    return [str(v), '-1', str(int(sc)), hx(dev), str(int(rai)), ox(title), 'x', 'x', 'x', '0']


def via(s):
    return -1 if s is None else VIA.get(s['via'], 3)


def harness_line(cs):
    p = cs['p']
    if p == 'N':
        return f"N {APPROVALS.index(cs['a'])} {APPROVALS.index(cs['b'])}"
    if p == 'S':
        return ' '.join(['S'] + group(cs['a']) + group(cs['b']))
    claim = cs.get('claim')
    cl = ['1' if claim else '0'] + group(claim['from'] if claim else None)
    live = str(claim['live']) if claim else '0'
    if p == 'A':
        turn = cs['turn']
        return ' '.join(['A', '1' if turn else '0', str(via(turn.get('sentFrom')) if turn else -1)] + cl + group(cs['from']))
    if p == 'C':
        return ' '.join(['C', live] + cl[1:] + [str(via(cs['turn'].get('sentFrom')))] + group(cs['from']))
    if p == 'R':
        return ' '.join(['R', live] + cl[1:] + group(cs['step'].get('sentFrom')))
    turn = cs['turn']
    ex = (turn or {}).get('execution') or {}
    ta = APPROVALS.index(ex['approval']) if 'approval' in ex else -1
    tb = (turn or {}).get('budget')
    b = cs['budget']
    return ' '.join(['T', '1' if turn else '0'] + group(turn.get('sentFrom') if turn else None)
                    + [str(ta), ox(tb['sessionId'] if tb else None), ox(tb['budgetId'] if tb else None)] + cl + group(cs['from'])
                    + [str(APPROVALS.index(cs['approval'])), ox(b['sessionId'] if b else None), ox(b['budgetId'] if b else None)])


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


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
        extra, err = g.build_llvm_objects(sol['ll'], 'steerorigin', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/steerorigin.rs')))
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
    kinds, some = {}, {}
    for cs, e in zip(cases, expect):
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        if e.split('\t')[0] not in ('0',):
            some[cs['p']] = some.get(cs['p'], 0) + 1
    print(f'judged: {len(cases)} cases {kinds}; non-zero results by kind {some}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd.append(cs['p'])
        for lane, v in (('hand', h), ('pruv', s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; judged by spec: {len(kd)}')
        for d in diffs[:10]:
            print('  DIFF', str(d)[:600])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('rank_ws', '  if code == 1 {\n    return 1;', '  if code == 1 {\n    return 2;'),
    ('remote_title', '(!a_rai || same_opt(a_title, b_title))', '(!a_rai || true)'),
    ('ai_turn', 'string_eq(a_sess, b_sess) && string_eq(a_turn, b_turn) && ', 'string_eq(a_sess, b_sess) && '),
    ('remote_ai_human', '  if f_via == 1 && f_rai {', '  if f_via == 1 && false {'),
    ('chain_first', 'f_count != 1\n', 'f_count != 2\n'),
    ('budget_id', '!same_opt(budget_id, t_bid)', 'false'),
    ('ask_default', '    ta = 0;', '    ta = 1;'),
    ('claim_any', 'adoptable_origin(true, t_via, live > 0,', 'adoptable_origin(true, t_via, false,'),
    ('release_other', '    || !same_sent_from(c_via, c_rvia, c_sched, c_dev, c_rai, c_title, c_sess, c_turn, c_chain, c_count,\n'
                      '                       s_via,', '    || !same_sent_from(c_via, c_rvia, c_sched, c_dev, c_rai, c_title, c_sess, c_turn, c_chain, c_count,\n'
                      '                       c_via,'),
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
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke, loaded (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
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
