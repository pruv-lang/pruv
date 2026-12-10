"""LMAP-ACR runner: generated cases (fixed + random) judged by Node on the Lair source at dc75b4738 (RANGES below), hand
Rust and Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; perf cells against hand
(same_sent_from and steerable_origin, M = 10,000 calls, L = 1,000,000 calls over 1,024 inputs), with allocations, peak heap
and max RSS. LAIR_REPO names the Lair checkout.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, copy, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
STEER, ACTIONS, CORE = 'src/backend/steer-steps.ts', 'src/backend/app-actions.ts', 'src/shared/core-types.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='M,L', help='perf cells')
ap.add_argument('--lair-copy', help=f'a folder holding {STEER}, {ACTIONS} and {CORE} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/steerorigin.rs'

# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n'). Each range is
# asserted by number and hash, so a different file cannot pass. In order: APPROVAL_RANK, sameSentFrom, narrowerApproval,
# adoptableOrigin, steerableOrigin, claimOrigin, releaseClaim.
RANGES = [
    (CORE, 4, 4, '93ade6ca38e850eb0c01945a1b837885f8c0db1fcb0b99fa07fed6ba10b2a247'),
    (ACTIONS, 353, 362, '8b0e86aee7f73ee9ed457a455a88bbab8d0d60231a48aea551225dadd6f5afe5'),
    (ACTIONS, 375, 377, 'fc84fb3c43244d5fc128714c93b7ab0976a5abda4dff6030b13a2f7d11e3bb27'),
    (STEER, 22, 28, 'c444849205b0a6d55619ec448deb39592f77972a2eff1505e46660a0ccd2bd1a'),
    (STEER, 34, 45, 'f7bbd65d94203c7e189237dd01b8c28906ef09889a609e38e554e975f483bfa1'),
    (STEER, 48, 52, 'c92d09c8a48e79d2538a51581dc76f2d51d6fb1ac40120436b22d075b0fe30c6'),
    (STEER, 55, 59, 'fe09bc84ce93b158fff611334e2f1dcf1845a641b46a1ea23ea87748588f673b'),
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
    parts = []
    for f, a, b, h in RANGES:
        w = '\n'.join(texts[f].split('\n')[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (f, a, b)
        parts.append(w)
    src = '\n'.join(parts) + '\n'
    (dst / 'steer.ts').write_text(src)
    (dst / 'spec_steer.ts').write_text(src)
    print(f'source: {src.count(chr(10))} lines in {len(RANGES)} ranges match {LAIR_COMMIT} (number, hash)')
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
ODD_COUNTS = [0, -1, 6, 2 ** 31, 2 ** 53 - 1]     # -1 is outside the typed domain (usize): such cases are dropped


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
    return {'via': 'mail'}                  # outside the union (A1): such cases are dropped, counted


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


# Fixed boundary cases (counted apart from the generated ones).
def pinned_cases():
    loc, sch = {'via': 'local'}, {'via': 'local', 'scheduled': True}
    rem = {'via': 'remote', 'deviceId': DEVS[0]}
    ais = [rem, {**rem, 'ai': {}}, {**rem, 'ai': {'sessionTitle': ''}}, {**rem, 'ai': {'sessionTitle': 't'}}]

    def ai(count, root):
        return {'via': 'ai', 'sessionId': SESS[0], 'turnId': TURNS[0], 'chainId': CHAINS[0], 'chainCount': count, 'root': root}

    cases = []
    senders = [None, loc, sch] + ais + [ai(1, loc)]
    # both absent / one absent, every remote `ai` form against every other, scheduled against not
    for a in senders:
        for b in senders:
            cases.append({'p': 'S', 'a': a, 'b': b})
    # an ai turn and an ai sender with chain count 0 / 1 / 2, same and other root
    for n in (0, 1, 2):
        for root in (loc, sch):
            turn = {'id': 't', 'sentFrom': ai(3, loc)}
            cases.append({'p': 'T', 'turn': turn, 'claim': None, 'from': ai(n, root), 'approval': 'ask', 'budget': None})
    # no turn; a turn that already has a sender
    for turn in (None, {'id': 't', 'sentFrom': loc}):
        for f in (None, loc, sch):
            cases.append({'p': 'A', 'turn': turn, 'claim': None, 'from': f})
            cases.append({'p': 'T', 'turn': turn, 'claim': None, 'from': f, 'approval': 'full', 'budget': None})
    # turn approval absent / each value against each current approval
    for ta in (None, 'ask', 'workspace', 'full'):
        for a in ('ask', 'workspace', 'full'):
            turn = {'id': 't', 'sentFrom': ai(1, loc)}
            if ta:
                turn['execution'] = {'approval': ta}
            cases.append({'p': 'T', 'turn': turn, 'claim': None, 'from': loc, 'approval': a, 'budget': None})
    # budget absent on one side, on both, equal, another budget id
    bud = {'sessionId': SESS[0], 'budgetId': 'b1'}
    for tb, nb in ((None, None), (bud, None), (None, bud), (bud, bud), (bud, {**bud, 'budgetId': 'b2'})):
        turn = {'id': 't', 'sentFrom': ai(1, loc)}
        if tb:
            turn['budget'] = tb
        cases.append({'p': 'T', 'turn': turn, 'claim': None, 'from': ai(1, loc), 'approval': 'ask', 'budget': nb})
    # a claim with one live step released to none; a claim held by another via
    cases.append({'p': 'R', 'claim': {'from': loc, 'live': 1}, 'step': {'id': 's', 'sentFrom': loc}})
    for f in (loc, rem):
        other = rem if f is loc else loc
        cases.append({'p': 'A', 'turn': {'id': 't'}, 'claim': {'from': other, 'live': 1}, 'from': f})
        cases.append({'p': 'C', 'turn': {'id': 't'}, 'claim': {'from': other, 'live': 1}, 'from': f})
        cases.append({'p': 'R', 'claim': {'from': other, 'live': 1}, 'step': {'id': 's', 'sentFrom': f}})
    return cases


def outside(cs):
    """a case holding a value the types cannot: an unknown `via`, a negative chain count."""
    t = json.dumps(cs)
    return '"via": "mail"' in t or '"chainCount": -' in t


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
    kept = [cs for cs in cases if not outside(cs)]
    fixed = pinned_cases()
    assert not any(outside(cs) for cs in fixed)
    print(f'fixed cases pinned apart: {len(fixed)}; dropped as outside the typed domain: {len(cases) - len(kept)}')
    return fixed + kept


# ---------------------------------------------------------------- harness lines (the format is at the top of harness.rs)
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def sender(s):
    if s is None:
        return ['-']
    if s['via'] == 'local':
        return ['L', str(int(s.get('scheduled') is True))]
    if s['via'] == 'remote':
        ai = s.get('ai')
        if ai is None:
            tail = ['h']
        elif 'sessionTitle' not in ai:
            tail = ['a']
        else:
            tail = ['t', hx(ai['sessionTitle'])]
        return ['R', hx(s['deviceId'])] + tail
    return ['A', hx(s['sessionId']), hx(s['turnId']), hx(s['chainId']), str(s['chainCount'])] + sender(s['root'])


def approval(a):
    return '-' if a is None else str(APPROVALS.index(a))


def budget(b):
    return ['-'] if b is None else ['B', hx(b['sessionId']), hx(b['budgetId'])]


def turn_words(t):
    if t is None:
        return ['-']
    return ['U'] + sender(t.get('sentFrom')) + [approval((t.get('execution') or {}).get('approval'))] + budget(t.get('budget'))


def claim_words(cl):
    return ['-'] if cl is None else ['M', str(cl['live'])] + sender(cl['from'])


def harness_line(cs):
    p = cs['p']
    if p == 'N':
        w = [approval(cs['a']), approval(cs['b'])]
    elif p == 'S':
        w = sender(cs['a']) + sender(cs['b'])
    elif p == 'A':
        w = turn_words(cs['turn']) + claim_words(cs['claim']) + sender(cs['from'])
    elif p == 'T':
        w = (turn_words(cs['turn']) + claim_words(cs['claim']) + sender(cs['from']) + [approval(cs['approval'])]
             + budget(cs['budget']))
    elif p == 'C':
        w = claim_words(cs['claim']) + turn_words(cs['turn']) + sender(cs['from'])
    else:
        w = claim_words(cs['claim']) + sender(cs['step'].get('sentFrom'))
    return ' '.join([p] + w)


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
                       .replace('@HAND@', str(HAND)))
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
    ('rank_ws', 'Approval::Workspace => { return 1; },', 'Approval::Workspace => { return 2; },'),
    ('remote_title', 'RemoteAi::AiTitled(y) => { return string_eq(x, y); },', 'RemoteAi::AiTitled(y) => { return true; },'),
    ('ai_turn', 'string_eq(s, s2) && string_eq(t, t2) && ', 'string_eq(s, s2) && '),
    ('remote_ai_human', '        RemoteAi::Human => {},\n        _ => { return false; }', '        RemoteAi::Human => {},\n        _ => {}'),
    ('chain_first', 'count != 1 || !same_root', 'count != 2 || !same_root'),
    ('budget_id', ' && string_eq(x.budget_id, y.budget_id)', ''),
    ('ask_default', 'let mut turn_approval: Approval = Approval::Ask;', 'let mut turn_approval: Approval = Approval::Workspace;'),
    ('claim_any', 'if !adoptable_origin(true, turn, claimed, claim, from) {', 'if !adoptable_origin(true, turn, false, claim, from) {'),
    ('release_other', 'if !same_sent_from(claim.from, step_from) {', 'if !same_sent_from(claim.from, claim.from) {'),
    ('titled-equals-untitled', '        RemoteAi::Ai => { return true; },\n',
     '        RemoteAi::Ai => { return true; },\n        RemoteAi::AiTitled(z) => { return true; },\n'),
    ('missing-approval-full', '    None => {}\n  }\n  return narrower_approval',
     '    None => { turn_approval = Approval::Full; }\n  }\n  return narrower_approval'),
    ('adopt-ai-sender', 'SentFrom::Ai(s, u, c, n, r) => { return false; },', 'SentFrom::Ai(s, u, c, n, r) => {},'),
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


# ---------------------------------------------------------------- perf
def measure_mem(exe, n, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', n, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {lane} {n} exit {p.returncode}')
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; Pruv/hand allocs, '
              f'peak heap bytes, max RSS KB)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mp, mh = measure_mem(exe, n, lane), measure_mem(exe, n, lane[:-5] + '_hand')
                print(f"  {lane[:-5]:<9} cell={n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"heap {mp['peak_heap']}/{mh['peak_heap']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """root.pruv against the hand: the same fns (methods included) and the same types (structs / enums with their member
    names) in file order, and per fn the same count of loops, vector reservations and pushes (a one-char push included)."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())
    # the one listed type difference: `SentFrom::Absent` stands for `Option<SentFrom>::None` (LMAPPLAN198-G1)
    assert root.count('\n  Absent,\n') == 1
    root = root.replace('\n  Absent,\n', '\n')

    def fns(src):
        return re.findall(r'^\s*(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            body = re.sub(r'\([^)]*\)', '', body)
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^([ \t]*)(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index(f'\n{m.group(1)}}}\n', m.start())]

    diffs = 0
    hf, rf = fns(hand), fns(root)
    if hf != rf:
        diffs += 1
        print(f'fns differ: hand {hf}\n  root {rf}')
    ht, rt = types(hand), types(root)
    if ht != rt:
        diffs += 1
        print(f'types differ: hand {ht}\n  root {rt}')
    for name in hf:
        if name not in rf:
            continue
        h = tuple(len(re.findall(p, body(hand, name))) for p in (r'\bwhile ', r'Vec::with_capacity\(', r'\.push\('))
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::|string_push_char\('))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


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
