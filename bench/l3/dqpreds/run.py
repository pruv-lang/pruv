"""LMAP-YX runner: generated cases (boundaries + fixed + random) judged by Node on the Lair source at dc75b4738, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf smoke cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ..] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR_COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--cells', default='50:20:10000,2000:500:100000', help='perf cells <turns>:<delegations>:<calls> (M, L)')
ap.add_argument('--lair-copy', help='a folder holding the five src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/dqpreds.rs'

# The judged line ranges, in the order they go into lair.ts: (path, first, last, sha256 of the lines joined with '\n').
# contracts.ts ENGINE_IDS / ACP_ENGINE_IDS, engines.ts isAcpEngine, run-record.ts deliveryPending, codex-app-server.ts
# codexReadOnly, delivery-queue.ts appActionToolsOn + canReadMoreOn, quietStart, fromParent, childQuiet + clearsOnSteer,
# childResultOf, undelivered .. inFlightDelivery. The types they name sit in type positions only and are stripped.
CONTRACTS = 'src/shared/contracts.ts'
ENGINES = 'src/logic/engines.ts'
RUNREC = 'src/backend/run-record.ts'
CODEX = 'src/backend/codex-app-server.ts'
DQ = 'src/backend/delivery-queue.ts'
RANGES = [
    (CONTRACTS, 466, 467, 'f40720c4ee8a5e46db4c8d3f73ae9085abf37f4514596186250c76ae899df3de'),
    (ENGINES, 7, 9, '1f75403b21029f319f0901980e76f1fec9efdb606f0a2373c065978a6193494f'),
    (RUNREC, 45, 51, 'c5872020bbca5a23578f906a66ae51a08e525b05638ae81c663bf1784d437666'),
    (CODEX, 66, 66, 'f0b28eb960a80349484f781442bc8ce51344049bc403e6c676e40931c2b69d99'),
    (DQ, 60, 79, '9f8576f3cd29ada46bf1d9d697232eeda8250ccf5e33dd36be42eeec2b1cf29c'),
    (DQ, 96, 107, 'bd7a4ebfb67e50d7f6de20139edddbebb6686e16b0960b5038c49ebb32f75f37'),
    (DQ, 109, 118, '79bcc5e40e3cd9bcfa7ada1e7e22846c23f6a898acc13d881fd2e568d02ad1e4'),
    (DQ, 120, 140, 'dcb5d4af32ac280f7950b0c072361d547ae1101ae8b2d658cb5a16aa4e15dd8e'),
    (DQ, 142, 145, '427f2216ed4e158226ae9430acd8172793d226f649fcdd23aa13b9b608d4b017'),
    (DQ, 168, 189, '37966432119e2a59d7a6b55d37e11d8bed1da24a085cd7fb67e6dffbdb3fe8ed'),
]

# Not Lair lines: the not-ported host callee of canReadMoreOn. The port takes its answer as `codex_reach`; the judge
# sets it per case (setReach) and it returns it.
STUBS = '''let reach = false;
export function setReach(v) { reach = v; }
function codexAppToolsReach(input) { return reach; }'''


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts: the STUBS head and the judged ranges cut from the files at LAIR_COMMIT, each checked by sha256"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts, cuts = {}, []
    for path, first, last, want in RANGES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        piece = '\n'.join(texts[path][first - 1:last])
        got = hashlib.sha256(piece.encode('utf-8')).hexdigest()
        assert got == want, (path, first, last, got)
        cuts.append(piece)
    print(f'source: {len(RANGES)} line ranges match their sha256 at {LAIR_COMMIT}')
    (dst / 'lair.ts').write_text(STUBS + '\n\n' + '\n\n'.join(cuts) + '\n')
    return dst


# ---------------------------------------------------------------- cases
ENGINE_IDS = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
TURN = ['running', 'waiting-approval', 'stopping', 'completed', 'failed', 'interrupted', 'unknown']
DEL = ['running', 'completed', 'failed', 'timeout', 'stopped', 'interrupted', 'unknown']
STEER = ['sending', 'accepted', 'delivered', 'unknown']
VIA = ['local', 'remote', 'ai']


def hx(s):
    return s.encode('utf-8').hex()


def hd(s):
    return hx(s) or '-'


# raw values: {'k': 'u'} undefined, {'k': 's', 'v': hex} a string, {'k': 'j', 'v': json} anything else
U = {'k': 'u'}


def S(t):
    return {'k': 's', 'v': hd(t)}


def J(v):
    return {'k': 'j', 'v': v}


def truthy(x):
    if x['k'] == 'u':
        return False
    if x['k'] == 's':
        return x['v'] != '-'
    v = x['v']
    return not (v is None or v is False or v == 0 or v == '')


def defined(x):
    return x['k'] != 'u'


FLAG_VALUES = [U, J(False), J(True), S(''), S('x'), J(0), J(1), J(None)]
ENGINE_VALUES = [S(e) for e in ENGINE_IDS] + [U, S(''), S('Claude'), S('codex '), S('acp'), S('none'), S('opencod'),
                                              S('kiro\x00'), S('제미나이')]


def engine_code(x):
    if x['k'] != 's':
        return '~'
    t = bytes.fromhex(x['v']).decode() if x['v'] != '-' else ''
    return str(ENGINE_IDS.index(t)) if t in ENGINE_IDS else '~'


def a_case(on, tmp, sa, ra, engine, mode, reach):
    return {'p': 'A', 'on': on, 'temporary': tmp, 'settingsAssistant': sa, 'runAs': ra, 'engine': engine, 'mode': mode,
            'reach': reach}


MODE_VALUES = [U, S('research'), S('plan'), S('write'), S(''), S('Plan')]


def a_pins():
    out = []
    # on x owner flags x (ten engines, absent, one non-id) x mode x reach
    for on in (False, True):
        for bits in range(8):
            owner = [J(True) if bits >> k & 1 else U for k in range(3)]
            for e in [S(x) for x in ENGINE_IDS] + [U, S('acp')]:
                for mode in MODE_VALUES:
                    for reach in (False, True):
                        out.append(a_case(on, *owner, e, mode, reach))
    for e in ENGINE_VALUES:
        for mode in (U, S('plan')):
            out.append(a_case(True, U, U, U, e, mode, True))
    for k in range(3):
        for v in FLAG_VALUES:
            for e in (S('claude'), S('codex'), S('cursor'), U):
                f = [U, U, U]
                f[k] = v
                out.append(a_case(True, *f, e, U, True))
    return out


def r_a(r):
    return a_case(r.random() < 0.8, *[r.choice([U, U, U] + FLAG_VALUES) for _ in range(3)], r.choice(ENGINE_VALUES),
                  r.choice(MODE_VALUES), r.random() < 0.5)


STAMP = [U, S(''), S('turn-1')]


def p_case(status, rn, can, dl, cor, cdel, fl, ts):
    return {'p': 'P', 'status': status, 'restartNotice': rn, 'canceled': can, 'delivered': dl, 'corrected': cor,
            'correctionDelivered': cdel, 'inFlight': fl, 'turnStatus': ts}


def p_pins():
    out, k = [], 0
    for st in DEL:
        for dl in STAMP:
            for cor in [U, S(''), S('2026-12-05T01:00:00Z')]:
                for cdel in STAMP:
                    for rn in (False, True):
                        for can in (False, True):
                            for fl in (False, True):
                                out.append(p_case(st, rn, can, dl, cor, cdel, fl, TURN[k % len(TURN)]))
                                k += 1
    return out


def r_p(r):
    return p_case(r.choice(DEL), r.random() < 0.3, r.random() < 0.2, r.choice(STAMP), r.choice(STAMP), r.choice(STAMP),
                  r.random() < 0.2, r.choice(TURN))


# worlds: small id pools so finds collide (duplicates, delegation / child overlap, '' ids)
TIDS = ['t1', 't2', 't3', 't4', '', 'T1']
DIDS = ['d1', 'd2', 'd3', 'd4', 'd5', 't1', '']
CIDS = ['c1', 'c2', 'd1']
SESS = ['p', 'q', '', 'P']
CHAINS = ['k1', 'k2', '']


def r_from(r, none=0.2, parent=None):
    x = r.random()
    if x < none:
        return None
    if x < none + 0.2:
        return {'via': r.choice(['local', 'remote'])}
    s = parent if parent is not None and r.random() < 0.3 else r.choice(SESS)
    return {'via': 'ai', 'session': hd(s), 'chain': hd(r.choice(CHAINS))}


def r_world(r):
    parent = None if r.random() < 0.3 else r.choice(SESS)
    turns = []
    for _ in range(r.choice([0, 1, 2, 3, 4, 5])):
        steers = None
        if r.random() < 0.5:
            steers = [{'status': r.choice(STEER),
                       'delivery': None if r.random() < 0.2 else [hd(r.choice(DIDS + CIDS)) for _ in range(r.randrange(4))]}
                      for _ in range(r.randrange(3))]
        turns.append({'id': hd(r.choice(TIDS)), 'status': r.choice(TURN), 'noParent': r.random() < 0.35,
                      'from': r_from(r, 0.3, parent), 'steers': steers})
    dels = None if r.random() < 0.15 else [
        {'id': hd(r.choice(DIDS)), 'turn': hd(r.choice(TIDS)), 'status': r.choice(DEL),
         'delivered': r.choice([U, U, S(''), S('t9')]), 'corrected': r.choice([U, U, U, S(''), S('2026')]),
         'correctionDelivered': r.choice([U, U, S(''), S('t9')]), 'restartNotice': r.random() < 0.25,
         'canceled': r.random() < 0.15} for _ in range(r.randrange(6))]
    children = None if r.random() < 0.4 else [
        {'id': hd(r.choice(CIDS)), 'delivered': r.choice([U, U, S(''), S('t9')]), 'dropped': r.choice([U, U, S(''), S('x')])}
        for _ in range(r.randrange(4))]
    queue = None if r.random() < 0.3 else [
        {'noParent': r.random() < 0.25, 'continuation': r.choice([U, U, U, S(''), S('go')]),
         'parentReport': r.choice([U] * 8 + [J(True), J(False)]),
         'delivery': None if r.random() < 0.15 else [hd(r.choice(DIDS + CIDS + ['zz'])) for _ in range(r.randrange(4))]}
        for _ in range(r.randrange(4))]
    spec = {'noParent': r.random() < 0.3, 'parentReport': r.random() < 0.12,
            'recovery': r.choice([U] * 6 + FLAG_VALUES), 'autoContinue': r.choice([U] * 6 + FLAG_VALUES)}
    ids = [hd(r.choice(DIDS + CIDS + ['zz'])) for _ in range(3)]
    return {'p': 'W', 'turns': turns, 'parent': None if parent is None else hd(parent), 'dels': dels, 'children': children,
            'spec': spec, 'queue': queue, 'from': r_from(r, 0.2, parent), 'ids': ids}


def w_pins():
    """hand-made worlds at the edges: no parent / parent '' / from the parent itself / grandchild chain / quiet queues"""
    def turn(id, status='completed', np=False, frm=None, steers=None):
        return {'id': hd(id), 'status': status, 'noParent': np, 'from': frm, 'steers': steers}

    def dl(id, t, status='completed', **kw):
        d = {'id': hd(id), 'turn': hd(t), 'status': status, 'delivered': U, 'corrected': U, 'correctionDelivered': U,
             'restartNotice': False, 'canceled': False}
        d.update(kw)
        return d

    def ai(s, ch):
        return {'via': 'ai', 'session': hd(s), 'chain': hd(ch)}
    spec0 = {'noParent': False, 'parentReport': False, 'recovery': U, 'autoContinue': U}
    q = lambda ids, np=False, cont=U, pr=U: {'noParent': np, 'continuation': cont, 'parentReport': pr,
                                             'delivery': None if ids is None else [hd(i) for i in ids]}
    out = []
    turns = [turn('t1', np=True), turn('t2'), turn('t3', 'running', frm=ai('p', 'k1'),
                                                    steers=[{'status': 'sending', 'delivery': [hd('d3')]},
                                                            {'status': 'delivered', 'delivery': [hd('d1')]}])]
    dels = [dl('d1', 't1'), dl('d2', 't2'), dl('d3', 't2'), dl('d4', 't1', 'interrupted'),
            dl('d5', 't1', 'interrupted', restartNotice=True), dl('d6', 't9', 'running')]
    ids = [hd(x) for x in ['d1', 'd2', 'd3', 'd4', 'd5', 'd6', 'zz', '']]
    for parent in (None, '', 'p', 'q'):
        for frm in (None, {'via': 'local'}, {'via': 'remote'}, ai('p', 'k1'), ai('q', 'k1'), ai('q', 'k2'), ai('', '')):
            for queue in (None, [], [q(['d1'])], [q(['d2'])], [q(['d1', 'd2'])], [q([])], [q(None)], [q(['d1'], np=True)],
                          [q(['d2'], np=True), q(['d1'])], [q(['zz'])], [q(['d1'], cont=S(''))], [q(['d1'], cont=S('go'))], [q(['d1'], pr=J(True))],
                          [q(['d1'], pr=J(False))], [q(['d1']), q(['d1'], np=True, pr=J(True))], [q(['d1'], pr=S('x'))]):
                for spec in (spec0, {**spec0, 'noParent': True}, {**spec0, 'parentReport': True},
                             {**spec0, 'recovery': J(0)}, {**spec0, 'autoContinue': S('x')}):
                    out.append({'p': 'W', 'turns': turns, 'parent': None if parent is None else hd(parent), 'dels': dels,
                                'children': [{'id': hd('c1'), 'delivered': U, 'dropped': U},
                                             {'id': hd('d2'), 'delivered': S(''), 'dropped': S('x')}],
                                'spec': spec, 'queue': queue, 'from': frm, 'ids': ids})
    # absent turns' steers, absent delegations / children, '' ids
    out.append({'p': 'W', 'turns': [turn('', 'stopping', steers=[{'status': 'unknown', 'delivery': [hd('')]}])],
                'parent': hd(''), 'dels': None, 'children': None, 'spec': spec0, 'queue': [q([''])], 'from': ai('', ''),
                'ids': [hd(''), hd('d1')]})
    return out


SPECIALS = [chr(k) for k in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff', '']


def fixed_cases():
    """LMAPWXWY-T1: control characters and the like in every text input, empty lists, flag-only records"""
    out = []

    def world(parent, turns, dels, children, queue, frm, ids, flag=False):
        return {'p': 'W', 'turns': turns, 'parent': parent, 'dels': dels, 'children': children,
                'spec': {'noParent': flag, 'parentReport': flag, 'recovery': J(flag), 'autoContinue': J(flag)},
                'queue': queue, 'from': frm, 'ids': ids}

    for x in SPECIALS:
        t, d, ch, p, k = 't' + x, 'd' + x, 'c' + x, 'p' + x, 'k' + x
        # exact matches, then the same world asked with the character dropped
        for t2, d2, ch2, p2, k2 in ((t, d, ch, p, k), ('t', 'd', 'c', 'p', 'k')):
            turns = [{'id': hd(t), 'status': 'running', 'noParent': False,
                      'from': {'via': 'ai', 'session': hd(p), 'chain': hd(k)},
                      'steers': [{'status': 'sending', 'delivery': [hd(ch)]}]}]
            dels = [{'id': hd(d), 'turn': hd(t2), 'status': 'completed', 'delivered': U, 'corrected': U,
                     'correctionDelivered': U, 'restartNotice': False, 'canceled': False}]
            queue = [{'noParent': False, 'continuation': U, 'parentReport': U, 'delivery': [hd(d2)]}]
            for sess in (p2, 'other'):
                out.append(world(hd(p), turns, dels, [{'id': hd(ch), 'delivered': U, 'dropped': U}], queue,
                                 {'via': 'ai', 'session': hd(sess), 'chain': hd(k2)}, [hd(d2), hd(ch2), hd(d), hd(ch)]))
        for mode in (x, 'research' + x, x + 'plan'):
            for e in ('opencode', 'qwen', 'codex'):
                out.append(a_case(True, U, U, U, S(e), S(mode), True))
        for e in ENGINE_IDS:
            if x:
                for name in (e + x, x + e):
                    out.append(a_case(True, U, U, U, S(name), U, True))
    # empty lists, absent lists
    for lists in (([], [], [], []), ([], None, None, None)):
        for parent in (None, hd(''), hd('p')):
            for frm in (None, {'via': 'local'}, {'via': 'ai', 'session': hd('p'), 'chain': hd('k')}):
                out.append(world(parent, *lists, frm, []))
                out.append(world(parent, *lists, frm, [hd(''), hd('d1')]))
    # an `ai` origin without a chain id / session id (JS: undefined === undefined)
    for a in ((None, None), (hd('q'), None), (None, hd('k'))):
        for b_ in ((hd('p'), None), (hd('p'), hd('k')), (None, None)):
            turns = [{'id': hd('t1'), 'status': 'completed', 'noParent': False,
                      'from': {'via': 'ai', 'session': b_[0], 'chain': b_[1]}, 'steers': []}]
            out.append(world(hd('p'), turns, [], [], [], {'via': 'ai', 'session': a[0], 'chain': a[1]}, []))
    # flag-only records: every bool true, every bool false; empty delivery and steer lists
    for v in (False, True):
        st = J(True) if v else U
        turns = [{'id': '-', 'status': 'running', 'noParent': v, 'from': None, 'steers': [{'status': 'sending', 'delivery': []}]},
                 {'id': '-', 'status': 'stopping', 'noParent': v, 'from': None, 'steers': []}]
        dels = [{'id': '-', 'turn': '-', 'status': 'interrupted', 'delivered': st, 'corrected': st, 'correctionDelivered': st,
                 'restartNotice': v, 'canceled': v}]
        children = [{'id': '-', 'delivered': st, 'dropped': st}]
        queue = [{'noParent': v, 'continuation': st, 'parentReport': st, 'delivery': []},
                 {'noParent': v, 'continuation': st, 'parentReport': st, 'delivery': None}]
        for parent in (None, '-'):
            out.append(world(parent, turns, dels, children, queue, None, ['-'], v))
            out.append(world(parent, turns, dels, [], queue, None, ['-'], v))
    return out


def gen_cases():
    r = random.Random(args.seed)
    fixed = fixed_cases()
    pins = [{'p': 'C'}] + a_pins() + p_pins() + w_pins()
    print(f'cases: {len(pins)} boundary, {len(fixed)} fixed, {args.random} random (seed {args.seed})')
    cases = pins + fixed
    for _ in range(args.random):
        k = r.random()
        cases.append(r_a(r) if k < 0.15 else r_p(r) if k < 0.3 else r_world(r))
    return cases


def opt(x):
    return '~' if x is None else x


def lst(xs):
    return ','.join(xs) if xs else '~'


TURN_CODE = {'running': 0, 'waiting-approval': 1, 'stopping': 2}
DEL_CODE = {'running': 0, 'interrupted': 1}


def from_tokens(f):
    if f is None:
        return ['~']
    if f['via'] != 'ai':
        return ['1', '~', '~']
    return ['0', opt(f['session']), opt(f['chain'])]


def b(x):
    return str(int(x))


def world_line(w):
    out = ['W', str(len(w['turns']))]
    for t in w['turns']:
        steers = t['steers'] or []
        out += [t['id'], str(TURN_CODE.get(t['status'], 3)), b(t['noParent']), *from_tokens(t['from']), str(len(steers))]
        for st in steers:
            out += ['0' if st['status'] == 'delivered' else '1', lst(st['delivery'] or [])]
    dels = w['dels'] or []
    out.append(str(len(dels)))
    for d in dels:
        out += [d['id'], d['turn'], str(DEL_CODE.get(d['status'], 2)), b(d['restartNotice']), b(d['canceled']),
                b(truthy(d['delivered'])), b(defined(d['corrected'])), b(defined(d['correctionDelivered']))]
    ch = w['children'] or []
    out.append(str(len(ch)))
    for x in ch:
        out += [x['id'], b(truthy(x['delivered'])), b(truthy(x['dropped']))]
    queue = w['queue'] or []
    out += [opt(w['parent']), str(len(queue))]
    for it in queue:
        out += [b(it['noParent']), b(it['parentReport'] == J(True)), b(truthy(it['continuation'])), lst(it['delivery'] or [])]
    sp = w['spec']
    out += [b(sp['noParent']), b(sp['parentReport']), b(truthy(sp['recovery'])), b(truthy(sp['autoContinue']))]
    out += [*from_tokens(w['from']), lst(w['ids'])]
    return ' '.join(out)


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'A':
        mode = '~' if cs['mode']['k'] == 'u' else cs['mode']['v']
        return (f"A {int(cs['on'])} {int(truthy(cs['temporary']))} {int(truthy(cs['settingsAssistant']))} "
                f"{int(truthy(cs['runAs']))} {engine_code(cs['engine'])} {mode} {int(cs['reach'])}")
    if p == 'P':
        return (f"P {DEL_CODE.get(cs['status'], 2)} {b(cs['restartNotice'])} {b(cs['canceled'])} {b(truthy(cs['delivered']))} "
                f"{b(defined(cs['corrected']))} {b(defined(cs['correctionDelivered']))} {b(cs['inFlight'])} "
                f"{TURN_CODE.get(cs['turnStatus'], 3)}")
    if p == 'W':
        return world_line(cs)
    raise ValueError(p)


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    mf = root.parent / 'pruv.json'
    mf.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return mf


OUTIMPL = ''   # every entry returns a scalar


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
        extra, err = g.build_llvm_objects(sol['ll'], 'dqpreds', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL))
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
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return diffs, None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by, per = {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, str(cs)[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('acp_table', '    || engine == Engine::Copilot || engine == Engine::Cursor;\n}', '    || engine == Engine::Copilot;\n}'),
    ('tools_grok', 'e == Engine::Codex || e == Engine::Grok || is_acp_engine(e);', 'e == Engine::Codex || is_acp_engine(e);'),
    ('read_codex', 'return e != Engine::Codex || codex_reach;', 'return codex_reach;'),
    ('pending_corrected', 'return !item.delivered || (item.corrected && !item.correction_delivered);',
     'return !item.delivered || item.corrected;'),
    ('undeliv_interrupted', '    && (item.status != DelegationStatus::Interrupted || item.restart_notice)\n    && delivery_pending',
     '    && (item.status != DelegationStatus::Interrupted && item.restart_notice)\n    && delivery_pending'),
    ('steer_stopping', 'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval || status == TurnStatus::Stopping;',
     'return status == TurnStatus::Running || status == TurnStatus::WaitingApproval;'),
    ('inflight_delivered', 'if steer.status != SteerStatus::Delivered && has_id', 'if has_id'),
    ('quiet_empty_item', '  if len(delivery) == 0 {\n    return false;\n  }', '  if len(delivery) == 0 {\n    return true;\n  }'),
    ('quiet_flag', 'delivery_all(item.delivery, delegations, turns, true)', 'delivery_all(item.delivery, delegations, turns, false)'),
    ('from_chain', 'if same_chain {', 'if same_chain || same_session {'),
    ('from_session', 'if string_eq(s, p) {\n                return true;', 'if string_eq(s, s) {\n                return true;'),
    ('child_continuation', 'if item.parent_report || item.continuation {',
     'if item.parent_report || (item.continuation && spec.recovery) {'),
    ('child_empty_queue', '  if len(queue) == 0 {\n    return true;\n  }', '  if len(queue) == 0 {\n    return false;\n  }'),
    ('undeliv_child_dropped', 'return !child.delivered && !child.dropped &&', 'return !child.delivered &&'),
    ('find_last', 'if string_eq(item.id, id) {\n      return Some(k);', 'if string_eq(item.id, id) && k > 0 {\n      return Some(k);'),
    ('readonly_line_dropped', 'if (e == Engine::Opencode || e == Engine::Qwen) && codex_read_only(mode) {',
     'if (e == Engine::Opencode && e == Engine::Qwen) && codex_read_only(mode) {'),
    ('readonly_no_research', 'return string_eq(m, "research") || string_eq(m, "plan");', 'return string_eq(m, "plan");'),
    ('readonly_kiro', '(e == Engine::Opencode || e == Engine::Qwen)', '(e == Engine::Opencode || e == Engine::Qwen || e == Engine::Kiro)'),
    ('parent_report_ignored', 'if item.parent_report || item.continuation {', 'if item.continuation {'),
    ('parent_report_for_continuation', 'if item.parent_report || item.continuation {', 'if item.parent_report {'),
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


# ---------------------------------------------------------------- perf (smoke, loaded)
def memory(exe, lane, kind, nt, nd, calls):
    """one lane alone: (peak heap bytes, allocations during the calls, max RSS as wait4 reports it)"""
    p = subprocess.Popen([str(exe), 'mem', lane, kind, nt, nd, calls], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    if p.returncode:
        raise RuntimeError(f'mem {lane} {kind}: exit {p.returncode}')
    j = json.loads(out)
    return j['peak_heap'], j['call_allocs'], usage.ru_maxrss


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            nt, nd, calls = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), nt, nd, calls], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
            for kind in ('undelivered', 'child_quiet'):
                mem = {tag: memory(exe, tag, kind, nt, nd, calls) for tag in ('hand', 'pruv')}
                h, q = mem['hand'], mem['pruv']
                print(f"rs/{backend} mem {kind} turns={nt}: peak heap pruv {q[0]} hand {h[0]}, call allocs {q[1]}/{h[1]}, "
                      f"max RSS pruv {q[2]} hand {h[2]} ratio {q[2] / max(h[2], 1):.3f}")
        print(f'\nrs/{backend} perf smoke, loaded (hand and Pruv alternating, median ns per call over {args.rounds} rounds; '
              f'ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<12} turns={n:<5} pruv {j['per_call_ns']:>10} hand {h['per_call_ns']:>10} "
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
