"""LMAP-QL runner: generated cases (boundaries + random) judged by Node on the Lair source at 5f14b25b, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; perf cells against hand (smoke; the PC Linux gate runs them).
The Pruv entries return one piece of an output (a list of events, keys, skip lines, partial) because a struct result
with Vecs has no C ABI on rs/llvm (LMAPAH-G1); the harness assembles the pieces and prints hand and Pruv the same way.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, datetime, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '5f14b25b'
SRC = 'src/backend/github-events.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--k', type=int, default=3, help='alternating hand/Pruv repetitions per size')
ap.add_argument('--sizes', default='2000,20000', help='perf n for the M and L cells')
ap.add_argument('--mutant', action='append', help='run only these mutants')
ap.add_argument('--lair-copy', help='a folder holding src/backend/github-events.ts at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/ghevents.rs'

# The judged lines of the Lair file, as 1-based inclusive ranges, each with the text its first line starts with (the
# lines move when Lair changes; the pin is the commit). Imports (1-3), the types and the gh/IO parts are left out.
RANGES = [(13, 28, 'export const EVENT_OLD_MS'), (35, 39, 'export function needsOf'), (41, 43, 'export function mergeNeeds'),
          (62, 62, 'const PR_FIELDS'), (64, 72, 'export function pollQuery'), (75, 79, 'export function repoParts'),
          (152, 152, 'export function writesAllowed'), (224, 227, 'export const draftKey'),
          (237, 359, 'export function matchEvents'), (362, 369, 'export function mergeSeen')]
# spec.ts: the port's two rules (README KD-1, KD-2)
SPEC_EDITS = [
    ("(value ?? '').toLowerCase()", "(value ?? '').replace(/[A-Z]/g, ch => ch.toLowerCase())"),
    ('a.key.localeCompare(b.key)', 'Buffer.compare(Buffer.from(a.key), Buffer.from(b.key))'),
]


def source_lines():
    if args.lair_copy:
        return (Path(args.lair_copy) / SRC).read_text().split('\n')
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{SRC}'], capture_output=True, text=True,
                          check=True).stdout.split('\n')


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_lines()
    parts = []
    for a, b, head in RANGES:
        assert head in lines[a - 1], (a, head, lines[a - 1][:60])
        parts.append('\n'.join(lines[a - 1:b]))
    s = '\n\n'.join(parts) + '\n'
    print(f'source: {sum(b - a + 1 for a, b, _ in RANGES)} lines in {len(RANGES)} ranges of {SRC} at {LAIR_COMMIT}')
    (dst / 'lair.ts').write_text(s)
    for old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


def check_limits():
    src = '\n'.join(source_lines())
    want = {}
    for m in re.finditer(r'(?:export )?const (EVENT_OLD_MS|EVENT_FORGET_MS|SEEN_MAX|PENDING_MAX|POLL_EVERY_MS|PR_WINDOW_CREATED|PR_WINDOW_UPDATED|ISSUE_WINDOW|LABEL_WINDOW) = ([0-9_* ]+);', src):
        want[m.group(1)] = eval(m.group(2).replace('_', ''))
    ok = True
    for name, text in (('root.pruv', ROOT.read_text()), ('hand', HAND.read_text())):
        got = {}
        for m in re.finditer(r'pub const (\w+): (?:i64|usize) = ([0-9_* ]+);', text):
            if m.group(1) in want:
                got[m.group(1)] = eval(m.group(2).replace('_', ''))
        got.pop('POLL_EVERY_MS', None) if name == 'root.pruv' else None
        w = {k: v for k, v in want.items() if k in got or name == 'hand'}
        if got != w:
            print(f'LIMITS MISMATCH {name}: {got} != {w}'); ok = False
    print(f"limits: {', '.join(f'{k} {v}' for k, v in want.items())}; root.pruv and hand {'match' if ok else 'DIFFER'}")
    return not ok


# ---------------------------------------------------------------- cases
DAY = 86_400_000
NOW0 = int(datetime.datetime(2026, 12, 4, 12, 0, tzinfo=datetime.timezone.utc).timestamp() * 1000)
EPOCH = datetime.datetime(1970, 1, 1)


def iso(ms):
    return (EPOCH + datetime.timedelta(milliseconds=ms)).strftime('%Y-%m-%dT%H:%M:%S.') + f'{ms % 1000:03d}Z'


def T(ms):
    return [iso(ms), ms]


BADS = ['', 'soon', '2026-13-45T00:00:00.000Z', 'N/A']


def hx(s):
    return s.encode('utf-8').hex() if s else '-'


def tt(t):
    return f'{hx(t[0])} {int(t[1] is not None)} {t[1] or 0}'


def ms_tok(v):
    return f'{int(v is not None)} {v or 0}'


def b(v):
    return str(int(bool(v)))


def lst(items):
    return [str(len(items))] + items


def rec(items, f):
    """a count of records, then each record's tokens"""
    return [str(len(items))] + [x for i in items for x in f(i)]


def ev_toks(e):
    return [str(e['kind']), hx(e['repo']), hx(e['key']), str(e['number']), hx(e['title']), hx(e['url']), hx(e['actor']),
            hx(e['at'][0]), ms_tok(e['at'][1]), hx(e['base']), hx(e['head']), hx(e['oid']), b(e['ready']), hx(e['label'])]


def pr_toks(p):
    return [str(p['number']), hx(p['title']), hx(p['url']), b(p['draft']), tt(p['created']), ms_tok(p['updated'][1]), hx(p['author']),
            hx(p['base']), hx(p['head']), hx(p['oid']), hx(p['rollup']), hx(p['rollupOid'])]


def lb_toks(l):
    return [hx(l['id']), tt(l['created']), hx(l['label']), hx(l['actor']), str(l['number']), hx(l['title']), hx(l['url'])]


def harness_line(cs):
    p = cs['p']
    t = [p]
    if p == 'N':
        t += [str(cs['event']), b(cs['drafts'])]
    elif p == 'M':
        t += lst([' '.join(map(str, x)) for x in cs['list']])
    elif p == 'Q':
        t += [str(x) for x in cs['n']]
    elif p == 'P':
        t += [hx(cs['repo'])]
    elif p == 'W':
        t += [hx(cs['s'])]
    elif p == 'D':
        t += [hx(cs['repo']), str(cs['number'])]
    elif p == 'S':
        t += lst([f"{hx(k)} {hx(at[0])} {ms_tok(at[1])}" for k, at in cs['current']]) + lst([hx(k) for k in cs['keys']])
        t += [str(cs['now']), hx(cs['stamp'])]
    else:
        r, st, po = cs['repeat'], cs['state'], cs['poll']
        t += [str(r['event']), b(r['drafts']), b(r['anyone']), hx(r['branch'])] + lst([hx(x) for x in r['authors']]) + lst([hx(x) for x in r['labels']])
        t += [hx(cs['repo'])] + lst([hx(k) for k in st['seen']])
        t += rec(st['pending'], ev_toks)
        t += [b(st['latest'] is not None)] + (ev_toks(st['latest']) if st['latest'] else [])
        t += [b(st['partial']), str(st['armed']), b(st['primed'])]
        t += rec(po['opened'], pr_toks) + rec(po['updated'], pr_toks)
        t += rec(po['labels'], lb_toks)
        t += [str(po['issueCount']), ms_tok(po['issueLast'][1] if po['issueLast'] else None)]
        t += lst([str(x[1]) for x in po['windowFull'] if x[1] is not None])
        t += [str(cs['now']), hx(cs['nowIso']), ms_tok(cs['since'])]
        t += lst([f"{hx(l)} {v}" for l, v in cs['perms']])
    return ' '.join(' '.join(x.split()) for x in t)


REPOS = ['github.com/acme/widgets', 'github.com/o/r', 'ghe.corp.io/team/x.y']
LOGINS = ['alice', 'Alice', 'bob', 'carol[bot]', 'dave', '한글']
BRANCHES = ['main', 'release', 'dev']
LABELS = ['bug', 'Bug', 'ready', 'needs-review']
OIDS = ['aaa', 'bbb', 'c0ffee']
ROLLUPS = ['FAILURE', 'ERROR', 'SUCCESS', 'PENDING', '']


class G:
    """one random case generator: time choices respect the NaN rule (a bad time only when few events are sorted)"""
    def __init__(s, r):
        s.r = r
        s.bad = r.random() < 0.2

    def time(s, now, armed):
        r = s.r
        if s.bad and r.random() < 0.3:
            return [r.choice(BADS), None]
        base = r.choice([now, armed, now - 7 * DAY, now - 90 * DAY, now - 1 * DAY, now - 3600_000, now + 60_000])
        return T(base + r.choice([0, 0, 1, -1, 1000, -1000, r.randint(-3 * DAY, DAY)]))

    def pr(s, now, armed, number=None):
        r = s.r
        oid = r.choice(OIDS + [''])
        return {'number': number if number is not None else r.randint(1, 12), 'title': r.choice(['fix', 'feat: x', '한글 제목', '']),
                'url': 'https://github.com/x/y/pull/1', 'draft': r.random() < 0.3, 'created': s.time(now, armed),
                'updated': s.time(now, armed), 'author': r.choice(LOGINS + ['']), 'base': r.choice(BRANCHES),
                'head': r.choice(['feat/a', 'fix/b']), 'oid': oid, 'rollup': r.choice(ROLLUPS),
                'rollupOid': oid if r.random() < 0.8 else r.choice(OIDS + [''])}

    def label(s, now, armed, k):
        r = s.r
        return {'id': r.choice([f'l{k}', f'l{r.randint(0, 5)}']), 'created': s.time(now, armed), 'label': r.choice(LABELS),
                'actor': r.choice(LOGINS + ['']), 'number': r.randint(1, 8), 'title': 'issue', 'url': 'u'}

    def event(s, repo, now, armed):
        r = s.r
        kind = r.randrange(3)
        n = r.randint(1, 12)
        key = [f'pr:{repo}#{n}', f'checks:{repo}#{n}@{r.choice(OIDS)}', f'label:l{r.randint(0, 5)}'][kind]
        at = s.time(now, armed)
        return {'kind': kind, 'repo': repo, 'key': key, 'number': n, 'title': 'p', 'url': 'u', 'actor': r.choice(LOGINS + ['']),
                'at': at, 'base': r.choice(BRANCHES) if kind < 2 else '', 'head': '', 'oid': '' if kind == 2 else r.choice(OIDS),
                'ready': r.random() < 0.15, 'label': 'bug' if kind == 2 else ''}


def gen_E(r, size=None):
    s = G(r)
    event = r.choice([0, 0, 1, 2])
    repo = r.choice(REPOS)
    now = NOW0 + r.choice([0, 1, 12345])
    armed = r.choice([0, now - 30 * DAY, now - 3 * DAY, now - 1 * DAY, now - 8 * DAY, now - 3600_000, now])
    big = (not s.bad) and r.random() < 0.08
    n_pr = r.randint(0, 2) if s.bad else (r.choice([30, 31, 40]) if big else r.randint(0, 6))
    n_up = r.randint(0, 2 - min(2, n_pr)) if s.bad else (r.choice([50, 49, 60]) if big and r.random() < 0.5 else r.randint(0, 6))
    prs_o = [s.pr(now, armed, number=(i + 1 if big else None)) for i in range(n_pr)]
    prs_u = [s.pr(now, armed, number=(i + 100 if big else None)) for i in range(n_up)]
    if prs_o and prs_u and r.random() < 0.4:
        prs_u[0]['number'] = prs_o[0]['number']
    n_lb = r.randint(0, 2) if s.bad else r.randint(0, 6)
    labels = [s.label(now, armed, k) for k in range(n_lb)]
    seen = []
    for p_ in prs_o + prs_u:
        for key in (f"pr:{repo}#{p_['number']}", f"draft:{repo}#{p_['number']}", f"checks:{repo}#{p_['number']}@{p_['oid']}"):
            if r.random() < 0.25:
                seen.append(key)
    seen += [f"label:{l['id']}" for l in labels if r.random() < 0.25]
    seen += [f'other:{k}' for k in range(r.randint(0, 2))]
    pending = [] if s.bad else [s.event(repo, now, armed) for _ in range(r.choice([0, 0, 1, 3, 19, 20, 21]) if r.random() < 0.5 else r.randint(0, 3))]
    for e in pending:
        if r.random() < 0.3:
            seen.append(e['key'])
    latest = s.event(repo, now, armed) if r.random() < 0.3 else None
    perms = [[l, r.randrange(3)] for l in LOGINS if r.random() < 0.6]
    authors = [r.choice(LOGINS)] if r.random() < 0.2 else []
    if authors and r.random() < 0.3:
        authors.append(r.choice(LOGINS))
    return {'p': 'E', 'repeat': {'event': event, 'drafts': r.random() < 0.4, 'anyone': r.random() < 0.3,
                                 'branch': r.choice(['', '', 'main', 'release']), 'authors': authors,
                                 'labels': r.sample(LABELS, r.randint(0, 3)) if event == 2 or r.random() < 0.2 else []},
            'repo': repo, 'state': {'seen': seen, 'pending': pending, 'latest': latest, 'partial': r.random() < 0.4, 'armed': armed,
                                    'primed': r.random() < 0.5},
            'poll': {'opened': prs_o, 'updated': prs_u, 'labels': labels, 'issueCount': r.choice([0, 5, 29, 30, 31]),
                     'issueLast': s.time(now, armed) if r.random() < 0.6 else None,
                     'windowFull': [s.time(now, armed) for _ in range(r.randint(0, 2))] if not s.bad else []},
            'now': now, 'nowIso': iso(now), 'since': (now - r.choice([600_000, 3600_000, DAY, 0, -5])) if r.random() < 0.6 else None,
            'perms': perms}


def E_pin(**kw):
    """a hand-built matchEvents case on top of a quiet default"""
    now = NOW0
    case = {'p': 'E', 'repeat': {'event': 0, 'drafts': False, 'anyone': True, 'branch': '', 'authors': [], 'labels': []},
            'repo': 'github.com/a/b', 'state': {'seen': [], 'pending': [], 'latest': None, 'partial': False, 'armed': now - DAY, 'primed': True},
            'poll': {'opened': [], 'updated': [], 'labels': [], 'issueCount': 0, 'issueLast': None, 'windowFull': []},
            'now': now, 'nowIso': iso(now), 'since': None, 'perms': []}
    for k, v in kw.items():
        if k in ('state', 'poll', 'repeat'):
            case[k].update(v)
        else:
            case[k] = v
    return case


def mk_pr(n, created, draft=False, author='alice', base='main', oid='aaa', rollup='', rollupOid=None, updated=None):
    return {'number': n, 'title': 't', 'url': 'u', 'draft': draft, 'created': created, 'updated': updated or created, 'author': author,
            'base': base, 'head': 'h', 'oid': oid, 'rollup': rollup, 'rollupOid': oid if rollupOid is None else rollupOid}


def mk_lb(i, created, label='bug', actor='alice', number=1):
    return {'id': i, 'created': created, 'label': label, 'actor': actor, 'number': number, 'title': 'i', 'url': 'u'}


def mk_ev(kind, n, key, at, actor='alice', ready=False, label=''):
    return {'kind': kind, 'repo': 'github.com/a/b', 'key': key, 'number': n, 'title': 't', 'url': 'u', 'actor': actor, 'at': at,
            'base': 'main' if kind < 2 else '', 'head': '', 'oid': '' if kind == 2 else 'aaa', 'ready': ready, 'label': label}


def pins():
    out = []
    now = NOW0
    ar = now - DAY
    P = lambda *a, **k: out.append(E_pin(*a, **k))
    # event ages: exactly 7 days, +1 ms, exactly 90 days, +1 ms (timed events only)
    for d in (0, 1):
        for age in (7 * DAY, 90 * DAY):
            P(state={'armed': now - 200 * DAY}, poll={'opened': [mk_pr(1, T(now - age - d))]})
    # armed boundary: created == armed (swallowed on prime), +1 (event)
    for d in (-1, 0, 1):
        for primed in (True, False):
            P(state={'armed': ar, 'primed': primed}, poll={'opened': [mk_pr(1, T(ar + d))]})
    # drafts, ready, known drafts
    for drafts in (False, True):
        for known in ([], ['draft:github.com/a/b#1'], ['pr:github.com/a/b#1']):
            for primed in (True, False):
                P(repeat={'drafts': drafts}, state={'seen': known, 'primed': primed},
                  poll={'opened': [mk_pr(1, T(ar - 1000), draft=True)], 'updated': [mk_pr(1, T(ar - 1000))]})
                P(repeat={'drafts': drafts}, state={'seen': known, 'primed': primed},
                  poll={'opened': [mk_pr(1, T(ar + 1000), draft=True), mk_pr(2, T(ar + 2000), draft=False)]})
    # checks-failed
    for rollup, ro, oid, draft in [('FAILURE', None, 'aaa', False), ('ERROR', None, 'aaa', False), ('SUCCESS', None, 'aaa', False), ('FAILURE', 'bbb', 'aaa', False),
                                   ('FAILURE', None, '', False), ('FAILURE', None, 'aaa', True), ('', None, 'aaa', False)]:
        for primed in (True, False):
            for known in ([], [f'checks:github.com/a/b#1@{oid}']):
                P(repeat={'event': 1}, state={'primed': primed, 'seen': known},
                  poll={'updated': [mk_pr(1, T(ar), draft=draft, oid=oid, rollup=rollup, rollupOid=ro)]})
    # duplicates across opened/updated: the updated copy wins
    P(poll={'opened': [mk_pr(1, T(ar + 1000), draft=True)], 'updated': [mk_pr(1, T(ar + 1000), draft=False, author='bob')]})
    P(poll={'opened': [mk_pr(1, T(ar + 1000), author='bob')], 'updated': [mk_pr(1, T(ar + 1000), author='carol[bot]')]},
      repeat={'authors': ['Bob']})
    # authors / branch filter, case folding, non-ASCII (KD-1)
    P(repeat={'authors': ['ALICE'], 'anyone': False}, poll={'opened': [mk_pr(1, T(ar + 5), author='alice'), mk_pr(2, T(ar + 6), author='bob')]})
    P(repeat={'branch': 'main'}, poll={'opened': [mk_pr(1, T(ar + 5), base='main'), mk_pr(2, T(ar + 6), base='release')]})
    P(repeat={'branch': 'x'}, poll={'opened': [mk_pr(1, T(ar + 5), base='x'), mk_pr(2, T(ar + 6), base='y'), mk_pr(3, T(ar + 7), base='')]})
    uni = E_pin(repeat={'authors': ['É한']}, poll={'opened': [mk_pr(1, T(ar + 5), author='é한')]})
    uni['uni'] = True
    out.append(uni)
    uni = E_pin(repeat={'event': 2, 'labels': ['É'], 'anyone': True}, poll={'labels': [mk_lb('a1', T(ar + 5), label='é')]})
    uni['uni'] = True
    out.append(uni)
    # labels
    P(repeat={'event': 2, 'labels': ['bug']}, poll={'labels': [mk_lb('a', T(ar + 5)), mk_lb('b', T(ar + 6), label='BUG'), mk_lb('c', T(ar + 7), label='x'),
                                                               mk_lb('d', T(ar), label='bug'), mk_lb('e', T(ar - 1)), mk_lb('f', ['soon', None])]})
    P(repeat={'event': 2, 'labels': ['bug']}, state={'seen': ['label:a']}, poll={'labels': [mk_lb('a', T(ar + 5)), mk_lb('b', T(ar + 6))]})
    # permissions
    for perms in ([], [['alice', 0]], [['alice', 1]], [['alice', 2]], [['alice', 0], ['bob', 1]]):
        P(repeat={'anyone': False}, perms=perms, poll={'opened': [mk_pr(1, T(ar + 5)), mk_pr(2, T(ar + 6), author='bob'), mk_pr(3, T(ar + 7), author='')]})
        P(repeat={'anyone': False}, perms=perms, state={'seen': ['pr:github.com/a/b#1', 'pr:github.com/a/b#2']},
          poll={'opened': [mk_pr(1, T(ar + 5)), mk_pr(2, T(ar + 6), author='bob')]})
    # pending: sorting ties, overflow at 20/21, latest staying the same object
    pend = lambda k, at: mk_ev(0, k, f'pr:github.com/a/b#{k}', at)
    for n in (19, 20, 21, 25):
        P(state={'pending': [pend(k, T(ar + 1000 * (n - k))) for k in range(1, n + 1)]},
          poll={'opened': [mk_pr(100, T(ar + 7)), mk_pr(101, T(ar + 7))]})
    P(state={'pending': [pend(3, T(ar + 9)), pend(2, T(ar + 9)), mk_ev(1, 2, 'checks:github.com/a/b#2@aaa', T(ar + 9))]})
    P(state={'latest': mk_ev(0, 1, 'pr:github.com/a/b#1', T(ar + 5), actor='zed'), 'seen': ['pr:github.com/a/b#1']},
      poll={'opened': [mk_pr(1, T(ar + 5))]})
    P(state={'latest': mk_ev(0, 9, 'pr:github.com/a/b#9', T(ar + 5)), 'seen': ['pr:github.com/a/b#1']}, poll={'opened': [mk_pr(1, T(ar + 5))]})
    # ready and checks events are sorted by the time noticed (now), not by the poll's createdAt
    P(state={'pending': [pend(5, T(now - 1000)), pend(7, T(now + 1000))], 'seen': ['draft:github.com/a/b#6']},
      poll={'opened': [mk_pr(6, T(ar - 5))]})
    P(repeat={'event': 1}, state={'pending': [mk_ev(0, 9, 'pr:github.com/a/b#9', T(now - 5)), mk_ev(0, 1, 'pr:github.com/a/b#1', T(now + 5))]},
      poll={'updated': [mk_pr(5, T(ar), oid='q', rollup='FAILURE')]})
    # partial windows
    for since in (None, now - 1000):
        for n in (29, 30):
            P(since=since, poll={'opened': [mk_pr(k + 1, T(now - 5000 + k)) for k in range(n)]}, state={'partial': False})
            P(since=since, poll={'updated': [mk_pr(k + 1, T(ar), updated=T(now - 500)) for k in range(n + 20)]}, state={'partial': True})
        P(since=since, poll={'issueCount': 30, 'issueLast': T(now - 500)})
        P(since=since, poll={'issueCount': 29, 'issueLast': T(now - 500)})
        P(since=since, poll={'issueCount': 30, 'issueLast': T(now - 5000)})
        P(since=since, poll={'issueCount': 30, 'issueLast': ['soon', None]})
        P(since=since, poll={'windowFull': [T(now - 5000), T(now - 500)]})
        P(since=since, poll={'windowFull': [T(now - 1000)]})
    # empty / large numbers
    P()
    P(poll={'opened': [mk_pr(9007199254740991, T(ar + 5)), mk_pr(-4, T(ar + 6)), mk_pr(0, T(ar + 7))]})
    return out


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'N', 'event': e, 'drafts': d} for e in range(3) for d in (False, True)]
    ns = [[o, u, l] for o in (0, 1) for u in (0, 1) for l in (0, 1)]
    cases += [{'p': 'M', 'list': []}] + [{'p': 'M', 'list': [x]} for x in ns] + [{'p': 'M', 'list': [ns[1], ns[2], ns[4]]}]
    cases += [{'p': 'Q', 'n': x} for x in ns]
    for repo in ['github.com/o/r', 'github.com/o/r/', 'github.com/o', 'github.com//r', '/o/r', 'github.com/o/r/x', '', 'a/b/c', 'g_h/o/r',
                 'github.com/o_o/r.r-r', 'github.com/o o/r', 'github.com/ö/r', 'github.com/o/r\n', 'x' * 253 + '/o/r', 'x' * 254 + '/o/r',
                 'h/' + 'o' * 100 + '/r', 'h/' + 'o' * 101 + '/r', 'h/o/' + 'r' * 100, 'h/o/' + 'r' * 101, 'h/./.', 'h/-/-', 'h/o/r/', '//', '/']:
        cases.append({'p': 'P', 'repo': repo})
    cases += [{'p': 'W', 's': s} for s in ['write', 'maintain', 'admin', 'read', 'triage', '', 'Write', 'ADMIN', 'write ', 'none']]
    cases += [{'p': 'D', 'repo': rp, 'number': n} for rp in ('github.com/a/b', '', '한글') for n in (0, 1, -1, 12345, 9007199254740991, -9007199254740991)]
    now = NOW0
    cur = lambda k, at: [f'pr:x#{k}', at]
    cases += [{'p': 'S', 'current': [], 'keys': [], 'now': now, 'stamp': iso(now)},
              {'p': 'S', 'current': [], 'keys': ['a', 'b', 'a'], 'now': now, 'stamp': iso(now)},
              {'p': 'S', 'current': [cur(1, T(now - 90 * DAY)), cur(2, T(now - 90 * DAY - 1)), cur(3, ['soon', None]), cur(4, T(now - DAY))],
               'keys': ['pr:x#1', 'new', 'new', 'pr:x#4'], 'now': now, 'stamp': iso(now)}]
    for n, k in [(1999, 1), (2000, 0), (2000, 1), (2001, 0), (1990, 30), (2500, 3)]:
        cases.append({'p': 'S', 'current': [cur(i, T(now - i)) for i in range(n)], 'keys': [f'k{i}' for i in range(k)], 'now': now, 'stamp': iso(now)})
    cases += pins()
    for _ in range(args.random):
        k = r.random()
        if k < 0.04:
            cases.append({'p': 'M', 'list': [[r.randrange(2), r.randrange(2), r.randrange(2)] for _ in range(r.randint(0, 6))]})
        elif k < 0.08:
            s = ''.join(r.choice(['a', 'B', '1', '.', '-', '_', '/', ' ', 'é']) for _ in range(r.randint(0, 12)))
            cases.append({'p': 'P', 'repo': r.choice([s, 'h/o/r', 'github.com/' + s[:5] + '/' + s[5:]])})
        elif k < 0.12:
            keys = [f'k{r.randint(0, 40)}' for _ in range(r.randint(0, 12))]
            cur = [[f'k{i}', T(now - r.choice([0, DAY, 89 * DAY, 90 * DAY, 91 * DAY]))] for i in range(r.randint(0, 30))]
            cases.append({'p': 'S', 'current': cur, 'keys': keys, 'now': now, 'stamp': iso(now)})
        else:
            cases.append(gen_E(r))
    return cases


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


GLUE_COMMON = '''
fn nd(n: sol::Needs) -> Needs { Needs { opened: n.opened, updated: n.updated, labels: n.labels } }
'''
GLUE_RUST = '''type EvL = Vec<sol::Event>; type PrL = Vec<sol::PolledPr>; type LbL = Vec<sol::PolledLabel>; type PmL = Vec<sol::Perm>;
type SnL = Vec<sol::SeenEntry>; type I64L = Vec<i64>;
fn ek(k: EventKind) -> sol::EventKind { match k { EventKind::PrOpened => sol::EventKind::PrOpened, EventKind::ChecksFailed => sol::EventKind::ChecksFailed, EventKind::IssueLabeled => sol::EventKind::IssueLabeled } }
fn ek_back(k: sol::EventKind) -> EventKind { match k { sol::EventKind::PrOpened => EventKind::PrOpened, sol::EventKind::ChecksFailed => EventKind::ChecksFailed, sol::EventKind::IssueLabeled => EventKind::IssueLabeled } }
fn vd(v: Verdict) -> sol::Verdict { match v { Verdict::Allow => sol::Verdict::Allow, Verdict::Deny => sol::Verdict::Deny, Verdict::Retry => sol::Verdict::Retry } }
fn sk_back(s: sol::Skip) -> Skip { match s { sol::Skip::TooOld => Skip::TooOld, sol::Skip::NoPermission => Skip::NoPermission, sol::Skip::TooMany => Skip::TooMany, sol::Skip::Partial => Skip::Partial } }
fn strs(v: &[String]) -> Vec<String> { v.to_vec() }
fn ev_s(e: &Event) -> sol::Event {
    sol::Event { kind: ek(e.kind), repo: e.repo.clone(), key: e.key.clone(), number: e.number, title: e.title.clone(),
        url: e.url.clone(), actor: e.actor.clone(), at: e.at.clone(), at_ms: e.at_ms, base_branch: e.base_branch.clone(),
        head_branch: e.head_branch.clone(), head_oid: e.head_oid.clone(), ready: e.ready, label: e.label.clone() }
}
fn ev_h(e: &sol::Event) -> Event {
    Event { kind: ek_back(e.kind), repo: e.repo.clone(), key: e.key.clone(), number: e.number, title: e.title.clone(), url: e.url.clone(),
        actor: e.actor.clone(), at: e.at.clone(), at_ms: e.at_ms, base_branch: e.base_branch.clone(), head_branch: e.head_branch.clone(),
        head_oid: e.head_oid.clone(), ready: e.ready, label: e.label.clone() }
}
fn ev_l(v: &[Event]) -> EvL { v.iter().map(ev_s).collect() }
fn pr_l(v: &[PolledPr]) -> PrL {
    v.iter().map(|p| sol::PolledPr { number: p.number, title: p.title.clone(), url: p.url.clone(), is_draft: p.is_draft, created_at: p.created_at.clone(),
        created_ms: p.created_ms, updated_ms: p.updated_ms, author: p.author.clone(), base_ref: p.base_ref.clone(), head_ref: p.head_ref.clone(),
        head_oid: p.head_oid.clone(), rollup: p.rollup.clone(), rollup_oid: p.rollup_oid.clone() }).collect()
}
fn lb_l(v: &[PolledLabel]) -> LbL {
    v.iter().map(|l| sol::PolledLabel { id: l.id.clone(), created_at: l.created_at.clone(), created_ms: l.created_ms,
        label: l.label.clone(), actor: l.actor.clone(), number: l.number, title: l.title.clone(), url: l.url.clone() }).collect()
}
fn pm_l(v: &[Perm]) -> PmL { v.iter().map(|p| sol::Perm { login: p.login.clone(), verdict: vd(p.verdict) }).collect() }
fn sn_l(v: &[SeenEntry]) -> SnL { v.iter().map(|e| sol::SeenEntry { key: e.key.clone(), at: e.at.clone(), at_ms: e.at_ms }).collect() }
fn mk_repeat(i: &MatchInput) -> sol::Repeat {
    sol::Repeat { event: ek(i.repeat.event), drafts: i.repeat.drafts, anyone: i.repeat.anyone, branch: i.repeat.branch.clone(),
        authors: strs(&i.repeat.authors), labels: strs(&i.repeat.labels) }
}
fn mk_state(i: &MatchInput) -> sol::State {
    sol::State { seen_keys: strs(&i.state.seen_keys), pending: ev_l(&i.state.pending), latest: i.state.latest.as_ref().map(ev_s),
        partial: i.state.partial, armed: i.state.armed, primed: i.state.primed }
}
fn mk_poll(i: &MatchInput) -> sol::PollResult {
    sol::PollResult { opened: pr_l(&i.poll.opened), updated: pr_l(&i.poll.updated), labels: lb_l(&i.poll.labels), issue_count: i.poll.issue_count,
        issue_last_updated_ms: i.poll.issue_last_updated_ms, label_window_full_ms: i.poll.label_window_full_ms.clone() }
}
fn ev_back(l: &EvL) -> Vec<Event> { l.iter().map(ev_h).collect() }
fn latest_back(o: Option<sol::Event>) -> Option<Event> { o.as_ref().map(ev_h) }
fn sn_back(l: &SnL) -> Vec<SeenEntry> { l.iter().map(|e| SeenEntry { key: e.key.clone(), at: e.at.clone(), at_ms: e.at_ms }).collect() }
fn skl_back(l: &Vec<sol::SkipLine>) -> Vec<SkipLine> {
    l.iter().map(|s| SkipLine { skip: sk_back(s.skip), count: s.count, event: s.event.as_ref().map(ev_h) }).collect()
}
fn out_back(o: &sol::MatchOutput) -> MatchOutput {
    MatchOutput { add: ev_back(&o.add), pending: ev_back(&o.pending), seen: o.seen.clone(), skipped: skl_back(&o.skipped), partial: o.partial,
        latest: latest_back(o.latest.clone()), need_permission: o.need_permission.clone() }
}
fn merged_back(m: &sol::MergedSeen) -> MergedSeen { MergedSeen { seen: sn_back(&m.seen), overflow: m.overflow } }
fn sol_needs_of(e: EventKind, d: bool) -> Needs { nd(sol::needs_of(ek(e), d)) }
fn sol_needs_k(k: usize, d: bool) -> Needs { sol_needs_of(kind_of((k % 3) as i64), d) }
fn sol_merge_needs(l: &[Needs]) -> Needs { let v: Vec<sol::Needs> = l.iter().map(sn).collect(); nd(sol::merge_needs(&v)) }
// The perf cell converts the list once outside the timed closure (hand takes the borrowed slice; a per-call copy was lane-only cost).
type SolNeedsList = Vec<sol::Needs>;
fn sol_needs_list(l: &[Needs]) -> SolNeedsList { l.iter().map(sn).collect() }
fn sol_merge_list(v: &SolNeedsList) -> Needs { nd(sol::merge_needs(v)) }
fn sol_poll_query(n: Needs) -> String { sol::poll_query(sn(&n)) }
fn sol_repo_parts(r: &str) -> Option<RepoParts> { let p = sol::repo_parts(r); if p.ok { Some(RepoParts { host: p.host, owner: p.owner, name: p.name }) } else { None } }
fn sol_draft_key(r: &str, n: i64) -> String { sol::draft_key(r, n) }'''
GLUE_LLVM = '''use sol::pruv_owned::PruvOwned;
use sol::pruv_elements as pe;
type EvL = PruvOwned<pe::Event>; type PrL = PruvOwned<pe::PolledPr>; type LbL = PruvOwned<pe::PolledLabel>; type PmL = PruvOwned<pe::Perm>;
type SnL = PruvOwned<pe::SeenEntry>; type I64L = PruvOwned<i64>;
fn owned(s: &str) -> PruvOwned<u8> { PruvOwned::from_slice(s.as_bytes()) }
fn back(o: &PruvOwned<u8>) -> String { String::from_utf8(o.as_slice().to_vec()).unwrap() }
fn ek(k: EventKind) -> pe::EventKind { match k { EventKind::PrOpened => pe::EventKind::PrOpened, EventKind::ChecksFailed => pe::EventKind::ChecksFailed, EventKind::IssueLabeled => pe::EventKind::IssueLabeled } }
fn ek_back(k: &pe::EventKind) -> EventKind { match k { pe::EventKind::PrOpened => EventKind::PrOpened, pe::EventKind::ChecksFailed => EventKind::ChecksFailed, pe::EventKind::IssueLabeled => EventKind::IssueLabeled } }
fn vd(v: Verdict) -> pe::Verdict { match v { Verdict::Allow => pe::Verdict::Allow, Verdict::Deny => pe::Verdict::Deny, Verdict::Retry => pe::Verdict::Retry } }
fn sk_back(s: &pe::Skip) -> Skip { match s { pe::Skip::TooOld => Skip::TooOld, pe::Skip::NoPermission => Skip::NoPermission, pe::Skip::TooMany => Skip::TooMany, pe::Skip::Partial => Skip::Partial } }
fn om(o: Option<i64>) -> pe::PruvOption<i64> { match o { Some(v) => pe::PruvOption::Some(v), None => pe::PruvOption::None } }
fn om_back(o: &pe::PruvOption<i64>) -> Option<i64> { match o { pe::PruvOption::Some(v) => Some(*v), pe::PruvOption::None => None } }
fn strs(v: &[String]) -> PruvOwned<PruvOwned<u8>> {
    let mut l = PruvOwned::with_capacity(v.len());
    for s in v { l.push(owned(s)); }
    l
}
fn ev_s(e: &Event) -> pe::Event {
    pe::Event { kind: ek(e.kind), repo: owned(&e.repo), key: owned(&e.key), number: e.number, title: owned(&e.title), url: owned(&e.url),
        actor: owned(&e.actor), at: owned(&e.at), at_ms: om(e.at_ms), base_branch: owned(&e.base_branch),
        head_branch: owned(&e.head_branch), head_oid: owned(&e.head_oid), ready: e.ready, label: owned(&e.label) }
}
fn ev_h(e: &pe::Event) -> Event {
    Event { kind: ek_back(&e.kind), repo: back(&e.repo), key: back(&e.key), number: e.number, title: back(&e.title),
        url: back(&e.url), actor: back(&e.actor), at: back(&e.at), at_ms: om_back(&e.at_ms), base_branch: back(&e.base_branch),
        head_branch: back(&e.head_branch), head_oid: back(&e.head_oid), ready: e.ready, label: back(&e.label) }
}
fn ev_l(v: &[Event]) -> EvL {
    let mut l = PruvOwned::with_capacity(v.len());
    for e in v { l.push(ev_s(e)); }
    l
}
fn pr_l(v: &[PolledPr]) -> PrL {
    let mut l = PruvOwned::with_capacity(v.len());
    for p in v {
        l.push(pe::PolledPr { number: p.number, title: owned(&p.title), url: owned(&p.url), is_draft: p.is_draft, created_at: owned(&p.created_at),
            created_ms: om(p.created_ms), updated_ms: om(p.updated_ms), author: owned(&p.author), base_ref: owned(&p.base_ref),
            head_ref: owned(&p.head_ref), head_oid: owned(&p.head_oid), rollup: owned(&p.rollup), rollup_oid: owned(&p.rollup_oid) });
    }
    l
}
fn lb_l(v: &[PolledLabel]) -> LbL {
    let mut l = PruvOwned::with_capacity(v.len());
    for x in v {
        l.push(pe::PolledLabel { id: owned(&x.id), created_at: owned(&x.created_at), created_ms: om(x.created_ms),
            label: owned(&x.label), actor: owned(&x.actor), number: x.number, title: owned(&x.title), url: owned(&x.url) });
    }
    l
}
fn pm_l(v: &[Perm]) -> PmL {
    let mut l = PruvOwned::with_capacity(v.len());
    for p in v { l.push(pe::Perm { login: owned(&p.login), verdict: vd(p.verdict) }); }
    l
}
fn sn_l(v: &[SeenEntry]) -> SnL {
    let mut l = PruvOwned::with_capacity(v.len());
    for e in v { l.push(pe::SeenEntry { key: owned(&e.key), at: owned(&e.at), at_ms: om(e.at_ms) }); }
    l
}
fn i64_l(v: &[i64]) -> I64L { PruvOwned::from_slice(v) }
fn mk_repeat(i: &MatchInput) -> pe::Repeat {
    pe::Repeat { event: ek(i.repeat.event), drafts: i.repeat.drafts, anyone: i.repeat.anyone, branch: owned(&i.repeat.branch),
        authors: strs(&i.repeat.authors), labels: strs(&i.repeat.labels) }
}
fn mk_state(i: &MatchInput) -> pe::State {
    pe::State { seen_keys: strs(&i.state.seen_keys), pending: ev_l(&i.state.pending),
        latest: match &i.state.latest { Some(e) => pe::PruvOption::Some(ev_s(e)), None => pe::PruvOption::None },
        partial: i.state.partial, armed: i.state.armed, primed: i.state.primed }
}
fn mk_poll(i: &MatchInput) -> pe::PollResult {
    pe::PollResult { opened: pr_l(&i.poll.opened), updated: pr_l(&i.poll.updated), labels: lb_l(&i.poll.labels), issue_count: i.poll.issue_count,
        issue_last_updated_ms: om(i.poll.issue_last_updated_ms), label_window_full_ms: i64_l(&i.poll.label_window_full_ms) }
}
fn ev_back(l: &EvL) -> Vec<Event> { l.as_slice().iter().map(ev_h).collect() }
fn pk_back(k: sol::EventKind) -> EventKind { match k { sol::EventKind::PrOpened => EventKind::PrOpened, sol::EventKind::ChecksFailed => EventKind::ChecksFailed, sol::EventKind::IssueLabeled => EventKind::IssueLabeled } }
fn latest_back(o: Option<sol::Event>) -> Option<Event> {
    o.map(|e| Event { kind: pk_back(e.kind), repo: e.repo, key: e.key, number: e.number, title: e.title, url: e.url, actor: e.actor, at: e.at,
        at_ms: e.at_ms, base_branch: e.base_branch, head_branch: e.head_branch, head_oid: e.head_oid, ready: e.ready, label: e.label })
}
fn sn_back(l: &SnL) -> Vec<SeenEntry> { l.as_slice().iter().map(|e| SeenEntry { key: back(&e.key), at: back(&e.at), at_ms: om_back(&e.at_ms) }).collect() }
fn skl_back(l: &PruvOwned<pe::SkipLine>) -> Vec<SkipLine> {
    l.as_slice().iter().map(|s| SkipLine { skip: sk_back(&s.skip), count: s.count,
        event: match &s.event { pe::PruvOption::Some(e) => Some(ev_h(e)), pe::PruvOption::None => None } }).collect()
}
fn out_back(o: &pe::MatchOutput) -> MatchOutput {
    MatchOutput { add: ev_back(&o.add), pending: ev_back(&o.pending), seen: o.seen.as_slice().iter().map(back).collect(), skipped: skl_back(&o.skipped),
        partial: o.partial, latest: match &o.latest { pe::PruvOption::Some(e) => Some(ev_h(e)), pe::PruvOption::None => None },
        need_permission: o.need_permission.as_slice().iter().map(back).collect() }
}
fn merged_back(m: &pe::MergedSeen) -> MergedSeen { MergedSeen { seen: sn_back(&m.seen), overflow: m.overflow } }
fn sol_needs_of(e: EventKind, d: bool) -> Needs { nd(sol::needs_of(match e { EventKind::PrOpened => sol::EventKind::PrOpened, EventKind::ChecksFailed => sol::EventKind::ChecksFailed, EventKind::IssueLabeled => sol::EventKind::IssueLabeled }, d)) }
fn sol_needs_k(k: usize, d: bool) -> Needs { sol_needs_of(kind_of((k % 3) as i64), d) }
fn sol_merge_needs(l: &[Needs]) -> Needs {
    let mut v = PruvOwned::with_capacity(l.len());
    for n in l { v.push(sn(n)); }
    nd(sol::merge_needs(&v))
}
// The perf cell converts the list once outside the timed closure (hand takes the borrowed slice; a per-call copy was lane-only cost).
type SolNeedsList = PruvOwned<pe::Needs>;
fn sol_needs_list(l: &[Needs]) -> SolNeedsList {
    let mut v = PruvOwned::with_capacity(l.len());
    for n in l { v.push(sn(n)); }
    v
}
fn sol_merge_list(v: &SolNeedsList) -> Needs { nd(sol::merge_needs(v)) }
fn sol_poll_query(n: Needs) -> String { back(&sol::poll_query(sn(&n))) }
fn sol_repo_parts(r: &str) -> Option<RepoParts> { let p = sol::repo_parts(r); if p.ok { Some(RepoParts { host: p.host, owner: p.owner, name: p.name }) } else { None } }
fn sol_draft_key(r: &str, n: i64) -> String { back(&sol::draft_key(r, n)) }'''


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend,
                         ['--manifest', str(manifest(root)), '--proof-cache', str(WORK / 'proof'), '--module-cache', str(WORK / 'modules')])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra = llvm_lto.bench_link_args(g.CLANG, sol['ll'], REPO / 'pruvc/runtime.c', 'gen')
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@SOLGLUE@', GLUE_LLVM if sol['ll'] else GLUE_RUST))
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
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:                    # the two rules of spec.ts (KD-1, KD-2)
            kd.append(cs['p'])
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            w = ts if (lane == 'hand' and cs.get('uni')) else want
            if res[lane] != w:
                diffs.append((lane, cs, w, res[lane]))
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
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; KD judged by spec: {len(kd)} {kinds}')
        for d in diffs[:6]:
            print('  DIFF', d[0], d[1]['p'], '\n    want', d[2][:400], '\n    got ', d[3][:400])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('pending_max', 'pub const PENDING_MAX: i64 = 20;', 'pub const PENDING_MAX: i64 = 21;'),
    ('old_ms', 'pub const EVENT_OLD_MS: i64 = 604800000;', 'pub const EVENT_OLD_MS: i64 = 604800001;'),
    ('forget_ms', 'pub const EVENT_FORGET_MS: i64 = 7776000000;', 'pub const EVENT_FORGET_MS: i64 = 7775999999;'),
    ('seen_max', 'pub const SEEN_MAX: i64 = 2000;', 'pub const SEEN_MAX: i64 = 1999;'),
    ('window_created', 'pub const PR_WINDOW_CREATED: i64 = 30;', 'pub const PR_WINDOW_CREATED: i64 = 31;'),
    ('needs_drafts', 'return Needs { opened: true, updated: !drafts, labels: false };', 'return Needs { opened: true, updated: drafts, labels: false };'),
    ('needs_checks', 'if event == EventKind::ChecksFailed { return Needs { opened: false, updated: true, labels: false }; }',
     'if event == EventKind::ChecksFailed { return Needs { opened: true, updated: true, labels: false }; }'),
    ('merge_labels', 'if vec_get::<Needs>(list, i).labels { labels = true; }', 'if vec_get::<Needs>(list, i).updated { labels = true; }'),
    ('writes_maintain', 'string_eq(permission, "maintain")', 'string_eq(permission, "maintainer")'),
    ('part_dot', '|| c == 46 || c == 45', '|| c == 45'),
    ('part_underscore', '|| (underscore && c == 95)', '|| (c == 95)'),
    ('by_time_dir', 'if x < y { return -1; }', 'if x > y { return -1; }'),
    ('by_time_number', 'if a.number < b.number { return -1; }', 'if a.number > b.number { return -1; }'),
    ('armed_le', 'created_le = c <= armed;', 'created_le = c < armed;'),
    ('armed_gt', 'created_gt = c > armed;', 'created_gt = c >= armed;'),
    ('primed_ready', 'if !primed && created_le {', 'if primed && created_le {'),
    ('branch_filter', 'if len(branch) > 0 && !string_eq(pr.base_ref, branch)', 'if len(branch) > 1 && !string_eq(pr.base_ref, branch)'),
    ('checks_draft', '  if pr.is_draft { return; }\n  if !(string_eq', '  if pr.is_draft && false { return; }\n  if !(string_eq'),
    ('rollup_error', 'string_eq(pr.rollup, "ERROR")', 'string_eq(pr.rollup, "ERRORS")'),
    ('rollup_oid', '|| !string_eq(pr.rollup_oid, pr.head_oid)', '|| string_eq(pr.rollup_oid, pr.head_oid)'),
    ('ready_time', 'now_iso, Some(now), true));', 'now_iso, None, true));'),
    ('checks_key', 'key_of("checks:", repo, pr.number, 2, pr.head_oid)', 'key_of("checks:", repo, pr.number, 1, pr.head_oid)'),
]


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        if args.mutant and name not in args.mutant:
            continue
        assert src.count(old) >= 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new, 1))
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


# ---------------------------------------------------------------- perf (smoke; one process per lane so RSS is per lane)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        reps = {}
        for n in args.sizes.split(','):
            for k in range(args.k):
                # hand and Pruv alternate, the first lane flips every repetition (one process per lane so RSS is per lane)
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    p = subprocess.run([str(exe), 'perf', str(args.rounds), n, lane], capture_output=True, text=True, timeout=3000)
                    if p.returncode:
                        print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
                    for line in p.stdout.splitlines():
                        j = json.loads(line)
                        reps.setdefault((j['cell'], j['n'], j['lane']), []).append(j)
        for key, js in reps.items():
            # the repetition with the median time; the memory columns are deterministic (RSS: the largest repetition)
            by_t = sorted(js, key=lambda j: j.get('median_ns', j.get('max_rss_raw', 0)))
            rows[key] = dict(by_t[len(by_t) // 2])
            if 'max_rss_raw' in rows[key]:
                rows[key]['max_rss_raw'] = max(j['max_rss_raw'] for j in js)
        print(f'\nrs/{backend} perf (median over K={args.k} alternating repetitions of {args.rounds} rounds, ns; ratio = Pruv / hand; allocs per round; peak heap bytes of the Rust allocator; RSS raw)')
        for (cell, n, lane), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane != 'pruv':
                continue
            h = rows[(cell, n, 'hand')]
            if cell == '_rss':
                print(f"  rss      n={n:<8} pruv {j['max_rss_raw']:>12} hand {h['max_rss_raw']:>12} ratio {j['max_rss_raw'] / max(h['max_rss_raw'], 1):6.3f}")
                continue
            print(f"  {cell:<12} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} "
                  f"allocs {j['allocs_per_round']}/{h['allocs_per_round']} heap {j['peak_heap_bytes']}/{h['peak_heap_bytes']}"
                  f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = check_limits() if args.only != 'perf' else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
