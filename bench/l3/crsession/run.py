"""LMAP-FI / LMAP-ZF runner: generated cases (boundaries + random) judged by Node on
src/backend/app-action-create-session.ts at dc75b4738 (with the inputs/sessions.ts and inputs/common.ts lines it calls), hand Rust and Pruv compared on rs/rust and
rs/llvm; mutants of root.pruv; a perf smoke (smoke, loaded) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]
       run.py --hand-only   (dev: judge the hand alone, @SOL@ = hand)"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto  # noqa: E402
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=5)
ap.add_argument('--lair-copy', help='a folder holding src/backend/{app-action-create-session,inputs/sessions,inputs/common}.ts')
ap.add_argument('--hand-only', action='store_true', help='dev: run the cases with the hand on both lanes')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand'

# The exact source lines judged at LAIR_COMMIT (path, first, last, sha256 of the lines joined by '\n'), asserted in
# lair_copy: app-action-create-session.ts 13-309 (all but the comment head and the imports), inputs/sessions.ts 21-26
# (SESSION_TITLE_MAX, sessionTitleProblem), inputs/common.ts 24-26 (CONTROL_CHARS) and 38-39 (TEXT_MAX).
PIECES = [
    ('src/backend/inputs/common.ts', 24, 26, '8e3f55649271bc03d29a449a0afd2385c2e2e89341161547e4632f76757801a9'),
    ('src/backend/inputs/common.ts', 38, 39, 'c3794646b94dfe9979540a9d7f3b2284f452f2be39a535378fed613f9b17e536'),
    ('src/backend/inputs/sessions.ts', 21, 26, '9f69e1d93bdd2da0aa1bd275970ab6b964f41b005103d32611e54bc9d904a4db'),
    ('src/backend/app-action-create-session.ts', 13, 309, '604d832d0064c16dd3a90c65ad105d95a5d48a6f738228da0e3a39ef40b415f6'),
]
# Host stand-ins for the imports (wire, limits, inputs/sessions, no-folder, schedules), driven by the case through
# globalThis: limitBlocksPicked answers info.lim, isLimitedNow info.limNow; createSessionIssue gives the case's issue; cleanWebPolicy /
# assertFolderChoice pass (0), throw a wire error (1) or throw another error (2, marked `rethrown`); joinCardLines hands
# the lines back; wireLocal gives the key.
PRELUDE = r'''type EngineLanguage = string;
type EngineId = string;
type EngineInfo = any;
type WireText = { key: string; args?: Record<string, unknown> };
type CardParts = any;
class WireError extends Error { i18n: WireText; constructor(i18n: WireText) { super(i18n.key); this.i18n = i18n; } }
const wire = (key: string, args?: Record<string, unknown>): WireText => args ? { key, args } : { key };
const wireOf = (v: any): WireText | undefined => v instanceof WireError ? v.i18n : undefined;
const wireLocal = (t: WireText, _fallback: string, _language: string): string => t.key;
const limitBlocksPicked = (_engine: string, info: any, _credit: boolean): boolean => !!info.lim;
const isLimitedNow = (info: any): boolean => !!info.limNow;
const createSessionIssue = (_args: Record<string, unknown>): any => (globalThis as any).__ISSUE;
function check(kind: number, key: string): void {
  if (kind === 1) throw new WireError({ key });
  if (kind === 2) throw Object.assign(new Error(key), { rethrown: true });
}
const cleanWebPolicy = (_web: unknown): void => check((globalThis as any).__WK, 'wireWork.web.bad');
const assertFolderChoice = (_args: unknown): void => check((globalThis as any).__FK, 'wireWork.folder.bad');
const joinCardLines = (lines: any[]): any => lines;'''

# spec.ts = lair.ts with the port's rules (README KD rows): KD-1 `same` folds ASCII A-Z only; KD-2 a clip cut inside a
# surrogate pair drops the pair (UTF-8 cannot hold the lone high surrogate the TS keeps).
SPEC_EDITS = [
    ('KD-1', 'const same = (a: string, b: string): boolean => a.trim().toLowerCase() === b.trim().toLowerCase();',
     'const same = (a: string, b: string): boolean => a.trim().replace(/[A-Z]/g, ch => ch.toLowerCase()) === '
     'b.trim().replace(/[A-Z]/g, ch => ch.toLowerCase());'),
    ('KD-2', '`${value.slice(0, Math.max(0, max - 1))}…`',
     "`${value.slice(0, Math.max(0, max - 1)).replace(/[\\uD800-\\uDBFF]$/, '')}…`"),
]


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (prelude + the judged lines as of LAIR_COMMIT), spec.ts (lair.ts + SPEC_EDITS)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    parts = []
    for path, first, last, sha in PIECES:
        w = '\n'.join(source_text(path).split('\n')[first - 1:last])
        assert hashlib.sha256(w.encode()).hexdigest() == sha, (path, first, last)
        print(f'source: {path} {first}-{last} ({last - first + 1} lines) match {LAIR_COMMIT}')
        parts.append(w)
    s = PRELUDE + '\n\n' + '\n\n'.join(parts) + '\n'
    (dst / 'lair.ts').write_text(s)
    for _, old, new in SPEC_EDITS:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
# A value field: '-' absent, '#' not a string, 's<hex>' a string. A list: '.' or items by ','.
NS = object()


def v(x):
    return '-' if x is None else '#' if x is NS else 's' + x.encode('utf-8').hex()


def vl(xs):
    return ','.join(v(x) for x in xs) if xs else '.'


def nl(xs):
    return ','.join(str(x) for x in xs) if xs else '.'


CREATE = 'request.create-session'
ENGINES = ['codex', 'claude', 'agy', 'grok', 'opencode', 'kiro', 'qwen', 'gemini', 'copilot', 'cursor']
E = '😀'
WS = ['\t', '\n', '\v', '\f', '\r', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ', ' ',
      '　', '﻿']
NOT_WS = ['᠎', '​', '\x85']
WORDS = ['a', 'A', 'work', 'Work', 'WORK', 'wörk', 'WÖRK', 'É', 'é', 'İ', 'ß', 'Zz', E, '한글', 'x y', 'this', 'default']


def r_text(r, units_target=None):
    """a short text mixing words and white space (sometimes padded around)"""
    s = ''.join(r.choice(WORDS + WS + NOT_WS + [' ']) for _ in range(r.randint(0, 6)))
    if r.random() < 0.3:
        s = r.choice(WS) + s + r.choice(WS)
    return s


def long_text(r, units, emoji_at_end=False):
    """`units` UTF-16 units of mixed one- and two-unit characters"""
    out, n = [], 0
    while n < units:
        ch = r.choice(['a', 'Z', 'é', '한', E]) if not emoji_at_end else 'a'
        if ch == E and n + 2 > units:
            ch = 'a'
        out.append(ch); n += 2 if ch == E else 1
    return ''.join(out)


def edge_texts(r, m):
    """texts around a length m in UTF-16 units, cut points inside / outside a surrogate pair, white space padding"""
    xs = []
    for d in (-2, -1, 0, 1, 2):
        n = m + d
        if n < 0:
            continue
        xs.append('a' * n)
        if n >= 2:
            xs.append('a' * (n - 2) + E)
            xs.append('a' * (m - 2) + E + 'a' * max(0, n - m) if n >= m else 'a' * (n - 2) + E)
        xs.append(long_text(r, n))
    xs.append(' ' + 'a' * m + ' ')
    xs.append('　' + 'a' * (m + 1))
    xs.append('a' * (m - 1) + E)          # cut inside the pair (KD-2) when max = m
    xs.append('a' * (m - 2) + E + 'b')
    return xs


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    add = cases.append
    # M createSessionParams
    add(dict(p='M'))
    # R resolveThisParent
    for name in [CREATE, 'request.send', CREATE + ' ', '']:
        for psid in [None, NS, 'this', 'This', '', ' this', 'abc']:
            add(dict(p='R', name=v(name), psid=v(psid)))
    # E fillCreateEngine
    eng_vals = [None, NS, '', 'other', 'Codex'] + ENGINES[:4]
    model_vals = [None, NS, '', 'gpt', 'opus']
    owner_sets = [[], ['codex'], ['claude'], ['codex', 'claude'], ['claude', 'codex', 'agy'], ENGINES]
    for engine in eng_vals:
        for model in model_vals:
            for owners in owner_sets:
                for pe, fb in [(None, None), ('claude', None), (None, 'codex'), ('agy', 'claude'), ('', 'codex'),
                               ('other', 'claude'), ('', None), (None, ''), ('codex', 'other')]:
                    add(dict(p='E', engine=v(engine), model=v(model), owners=vl(owners), psid=v('p'), pexists=1,
                             pengine=v(pe), fallback=v(fb)))
    for psid in [None, NS, 'p']:
        for pexists in (0, 1):
            add(dict(p='E', engine='-', model=v('m'), owners=vl(['codex', 'claude']), psid=v(psid), pexists=pexists,
                     pengine=v('claude'), fallback=v('codex')))
            add(dict(p='E', engine='-', model='-', owners='.', psid=v(psid), pexists=pexists, pengine=v('claude'),
                     fallback=v('codex')))
    for _ in range(args.random // 6):
        add(dict(p='E', engine=v(r.choice(eng_vals + ENGINES)), model=v(r.choice(model_vals)),
                 owners=vl(r.sample(ENGINES, r.randint(0, 4))), psid=v(r.choice([None, NS, 'p', 'p'])),
                 pexists=int(r.random() < .8), pengine=v(r.choice([None, '', 'other'] + ENGINES)),
                 fallback=v(r.choice([None, '', 'other'] + ENGINES))))
    # A fillCreateAccount
    ids = ['a1', 'a2', 'a3']

    def a_case(account, engine, psid, pexists, pengine, paccount, fallback, uses, login, preauto=0):
        return dict(p='A', account=v(account), engine=v(engine), psid=v(psid), pexists=pexists, pengine=v(pengine),
                    paccount=v(paccount), fallback=v(fallback), ukeys=vl(list(uses)), uvals=nl(list(uses.values())),
                    login=login, preauto=preauto)
    for account in [None, NS, '', 'a1']:
        for engine in [None, NS, 'codex', 'claude', '']:
            for pengine, paccount in [(None, None), ('codex', None), ('codex', ''), ('codex', 'a1'), ('claude', 'a1'),
                                      ('', 'a3')]:
                for fallback in [None, NS, '', 'a2', 'a1']:
                    add(a_case(account, engine, 'p', 1, pengine, paccount, fallback, {}, 0))
    for u1 in range(4):
        for u2 in range(4):
            for login in range(4):
                add(a_case(None, 'codex', 'p', 1, 'codex', 'a1', 'a2', {'a1': u1, 'a2': u2}, login))
                add(a_case(None, None, 'p', 1, 'codex', 'a1', 'a1', {'a1': u1}, login))
    for _ in range(args.random // 6):
        uses = {i: r.randint(0, 3) for i in ids if r.random() < .7}
        add(a_case(r.choice([None, None, None, NS, '', 'a1']), r.choice([None, NS, 'codex', 'claude']),
                   r.choice([None, NS, 'p', 'p']), int(r.random() < .8), r.choice([None, '', 'codex', 'claude']),
                   r.choice([None, '', 'a1', 'a3']), r.choice([None, NS, '', 'a1', 'a2', 'a3']), uses, r.randint(0, 3)))
    # accountAuto: set / cleared / kept on the given-account, same-engine-parent-without-account and candidate paths
    for preauto in (0, 1):
        for account in [None, NS, '', 'a1', 'default']:
            for pengine, paccount in [(None, None), ('codex', None), ('codex', 'a1'), ('claude', 'a1')]:
                for uses in [{}, {'a1': 1, 'a2': 0}, {'a1': 2, 'a2': 3}]:
                    add(a_case(account, 'codex', 'p', 1, pengine, paccount, 'a2', uses, 3, preauto))
    # U accountUse
    for engine in ['codex', 'claude']:
        for account in [None, '', 'a1']:
            for login in range(3):
                for state in (0, 1):
                    for lim in (0, 1):
                        for found in (0, 1):
                            for fengine in ['codex', 'claude']:
                                for blocked in (0, 1):
                                    for limnow in (0, 1):
                                        add(dict(p='U', engine=v(engine), account=v(account), login=login, state=state,
                                                 lim=lim, found=found, fengine=v(fengine), blocked=blocked,
                                                 limnow=limnow))
    # W createSessionLimitWarning
    for engine in [None, NS, 'codex', 'claude', '']:
        for account in [None, NS, 'default', 'Default', 'a1', '', ' default']:
            for lu in range(4):
                for au in range(4):
                    add(dict(p='W', engine=v(engine), account=v(account), lu=lu, au=au))
    # H hasCreateExtras / stripCreateExtras
    keys = ['title', 'tag', 'text', 'engine', 'model', 'Title', 'web', '', 'texts', 'tag ']
    for name in [CREATE, 'request.send', NS]:
        for key in keys:
            for val in ('1', 'u'):
                add(dict(p='H', name=v(name), keys=vl([key]), vals=val))
        add(dict(p='H', name=v(name), keys='.', vals='.'))
    for _ in range(args.random // 6):
        ks = r.sample(keys, r.randint(0, 6))
        add(dict(p='H', name=v(r.choice([CREATE, CREATE, 'request.send'])), keys=vl(ks),
                 vals=nl([r.choice('11u') for _ in ks])))

    # P createSessionPrecheck (+ pick_tag)
    def p_case(title, text, tag, read=1, rows=()):
        return dict(p='P', title=v(title), text=v(text), tag=v(tag), read=read, ids=vl([x[0] for x in rows]),
                    names=vl([x[1] for x in rows]), shown=vl([x[2] for x in rows]))
    titles = [None, NS, '', ' ', 'ok', ' ok ', 'a\nb', 'a\x7fb', 'a b', 'a\x85b', 'a' * 80, 'a' * 81,
              ' ' + 'a' * 80 + ' ', E * 40, E * 40 + 'a', '　' * 3 + 'x', 'a\tb']
    for t in titles:
        add(p_case(t, None, None))
    texts = [None, NS, '', ' ', '　﻿', '​', 'hi', 'a' * 50000, 'a' * 50001, E * 25000, E * 25000 + 'a',
             ' ' * 50001, ' ' * 49999 + 'x', '᠎']
    for t in texts:
        add(p_case('ok', t, None))
        add(p_case(NS, t, NS))
    tags = [NS, '', ' ', '　', 'work', 'x' * 200, 'x' * 201, E * 100, E * 100 + 'x', ' ' * 199 + 'x',
            ' ' * 200 + 'x']
    for t in tags:
        add(p_case(None, None, t, 1, [('t1', 'work', None)]))
        add(p_case(None, 'hi', t, 0, []))
    rows_pool = [('t1', 'Work', None), ('t2', None, 'work'), ('t3', ' WORK ', 'Other'), ('work', 'x', None),
                 ('t4', 'wörk', None), ('t5', 'WÖRK', None), ('t6', 'é', 'É'), ('t7', '', ''), ('t8', None, None),
                 ('T1', 'zz', None), ('', 'blank-id', None), ('t9', 'İ', 'ß'), ('t10', '　work﻿', None),
                 ('t11', 'work​', None)]
    tag_pool = ['work', 'Work', ' work ', 'WORK', 'wörk', 'WÖRK', 'é', 'É', 't1', 'T1', 'zz', 'blank-id', 'i', 'İ',
                'ss', 'ß', 'Other', 'x', '　WORK', 'work​']
    for t in tag_pool:
        for row in rows_pool:
            add(p_case(None, None, t, 1, [row]))
        add(p_case(None, None, t, 1, rows_pool))
    for _ in range(args.random // 3):
        rows = [r.choice(rows_pool) if r.random() < .6 else
                (r.choice(['t1', 't2', 'w', 'work', '']), r.choice([None, ''] + WORDS + tag_pool),
                 r.choice([None, ''] + WORDS + tag_pool)) for _ in range(r.randint(0, 6))]
        add(p_case(r.choice([None, None, None, r_text(r)]), r.choice([None, None, r_text(r)]),
                   r.choice([None, r.choice(tag_pool), r_text(r)]), int(r.random() < .9), rows))
    # C createSessionCardLines
    for t in [None, NS, '', ' ', 'x', ' x ', '　﻿']:
        add(dict(p='C', title=v(t), tag=v(t), text=v(t)))
    for t in edge_texts(r, 120):
        add(dict(p='C', title=v(t), tag=v(None), text=v(None)))
        add(dict(p='C', title=v(None), tag=v(t), text=v(None)))
    for t in edge_texts(r, 300):
        add(dict(p='C', title=v(None), tag=v(None), text=v(t)))
    for _ in range(args.random // 6):
        def pick():
            x = r.random()
            return None if x < .3 else NS if x < .35 else r_text(r) if x < .7 else \
                r.choice(WS) + long_text(r, r.choice([118, 119, 120, 121, 122, 298, 299, 300, 301, 302])) + r.choice(WS)
        add(dict(p='C', title=v(pick()), tag=v(pick()), text=v(pick())))
    # Q createSessionShapeProblem
    path_keys = ['model', 'web', 'isolation', 'base', '0', 'a.b', '', E]
    exps = [None, '', 'string', 'x' * 299, 'x' * 300, 'x' * 301, 'x' * 298 + E, 'x' * 299 + E, E * 150, E * 151]
    recs = [None, '', '5', 'y' * 80, 'y' * 81, 'y' * 79 + E, 'y' * 78 + E + 'z', E * 40, E * 41]
    for name in [CREATE, 'request.send']:
        for keys_ in ['n', [], ['model'], ['isolation', 'base'], ['model', 'x'], ['a.b', '0'], ['']]:
            for exp in exps:
                for rec in recs[:4] if exp not in (None, '') else recs:
                    add(dict(p='Q', name=v(name), issue=1, keys=keys_ if keys_ == 'n' else vl(keys_), exp=v(exp),
                             rec=v(rec), web='-', wk=0, fk=0))
        for web in [None, NS, 'w']:
            for wk in range(3):
                for fk in range(3):
                    add(dict(p='Q', name=v(name), issue=0, keys='n', exp='-', rec='-', web=v(web), wk=wk, fk=fk))
    for _ in range(args.random // 6):
        add(dict(p='Q', name=v(CREATE), issue=int(r.random() < .6),
                 keys=r.choice(['n', vl(r.sample(path_keys, r.randint(0, 3)))]), exp=v(r.choice(exps)),
                 rec=v(r.choice(recs)), web=v(r.choice([None, NS, 'w'])), wk=r.randint(0, 2), fk=r.randint(0, 2)))
    # L createSessionPlace
    for created in (0, 1):
        for pp in [None, '', '/p']:
            for nf in (0, 1):
                for cf in (0, 1):
                    for made in (0, 1):
                        for fb in [None, '', 'f']:
                            for iso in (0, 1):
                                add(dict(p='L', created=created, pp=v(pp), nf=nf, cf=cf, made=made, fb=v(fb), iso=iso))
    # F createSessionFollow
    for title in [None, NS, 't', '']:
        for tagid in [None, '', 'g1']:
            for text in [None, NS, 'hi']:
                for res in ['ooo', 'foo', 'ofo', 'oof', 'uoo', 'ouo', 'oou', 'ioo', 'oio', 'ooi']:
                    for st in [None, NS, 'queued', '']:
                        add(dict(p='F', title=v(title), tagid=v(tagid), text=v(text), res=res, st=v(st)))
    n = len(cases)
    fixed_cases(add, a_case, p_case)
    FIXED.append(len(cases) - n)
    return cases


# Inputs random generators rarely make (GAPS LMAPWXWY-T1): each of U+0000-U+001F, `"`, `\`, U+2028, U+2029 and U+FEFF
# before and after every text input and every table name; empty texts and lists. A lone surrogate cannot reach the
# module (a Rust str is UTF-8), so it stays host-side.
ODD = [chr(i) for i in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
FIXED = []


def odd(base):
    return [x for c in ODD for x in (c + base, base + c)]


def fixed_cases(add, a_case, p_case):
    for base in ['ok', '']:
        for t in odd(base):
            add(p_case(t, None, None))
            add(p_case(None, t, None))
            add(p_case(None, None, t, 1, [('ok', 'ok', None)]))
            add(p_case(None, None, 'ok', 1, [(t, t, t)]))
            add(dict(p='C', title=v(t), tag=v(t), text=v(t)))
            add(dict(p='Q', name=v(CREATE), issue=1, keys=vl([t]), exp=v(t), rec=v(t), web='-', wk=0, fk=0))
    for name in ENGINES + ['this']:
        for t in odd(name):
            add(dict(p='E', engine=v(t), model=v('m'), owners=vl(ENGINES), psid=v('p'), pexists=1, pengine=v(t),
                     fallback=v(t)))
            add(dict(p='E', engine='-', model=v('m'), owners=vl(['codex', 'claude']), psid=v('p'), pexists=1,
                     pengine=v(t), fallback=v(t)))
    for t in odd('this'):
        add(dict(p='R', name=v(CREATE), psid=v(t)))
        add(dict(p='R', name=v(t), psid=v('this')))
    for t in odd(CREATE):
        add(dict(p='R', name=v(t), psid=v('this')))
        add(dict(p='H', name=v(t), keys=vl(['title']), vals='1'))
    for key in ['title', 'tag', 'text', 'model']:
        for t in odd(key):
            add(dict(p='H', name=v(CREATE), keys=vl([t]), vals='1'))
    for t in odd('a1'):
        add(a_case(t, 'codex', 'p', 1, 'codex', 'a1', 'a2', {}, 0))
        add(a_case(None, 'codex', 'p', 1, 'codex', t, 'a1', {t: 1, 'a1': 0}, 0))
        add(a_case(None, 'codex', 'p', 1, 'codex', 'a1', t, {t: 0, 'a1': 3}, 0))
        add(a_case(None, t, 'p', 1, 'codex', 'a1', 'a2', {'a1': 1, 'a2': 0}, 0))
        add(dict(p='U', engine=v(t), account=v(t), login=0, state=0, lim=1, found=1, fengine=v(t), blocked=0, limnow=1))
        add(dict(p='U', engine=v('codex'), account=v('a1'), login=0, state=0, lim=1, found=1, fengine=v(t), blocked=0,
                 limnow=0))
    for t in odd('default'):
        add(dict(p='W', engine=v(t), account=v(t), lu=0, au=1))
    # empty lists / texts, flag-only records, the exact title limit
    add(dict(p='E', engine='-', model=v('m'), owners='.', psid=v('p'), pexists=1, pengine='-', fallback='-'))
    add(a_case(None, 'codex', None, 0, None, None, None, {}, 3))
    add(p_case(None, None, 'x', 1, []))
    add(p_case('', '', ''))
    for t in ['a' * 80, 'a' * 81, E * 40, E * 40 + 'a', 'a' * 79 + E, 'a' * 78 + E]:
        add(p_case(t, None, None))
        add(p_case(' ' + t + '\u3000', None, None))


ORDER = {'M': '', 'R': 'name psid', 'E': 'engine model owners psid pexists pengine fallback',
         'A': 'account engine psid pexists pengine paccount fallback ukeys uvals login preauto',
         'U': 'engine account login state lim found fengine blocked limnow', 'W': 'engine account lu au', 'H': 'name keys vals',
         'P': 'title text tag read ids names shown', 'C': 'title tag text',
         'Q': 'name issue keys exp rec web wk fk', 'L': 'created pp nf cf made fb iso', 'F': 'title tagid text res st'}


def harness_line(cs):
    return ' '.join([cs['p']] + [str(cs[k]) for k in ORDER[cs['p']].split()])


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    out = WORK / tag
    out.mkdir(exist_ok=True)
    if args.hand_only:
        sol = {'rs': str(HAND / 'crsession.rs'), 'll': None}
    else:
        root = root or ROOT
        sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
        if sol['rc']:
            return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra = llvm_lto.bench_link_args(clang, sol['ll'], REPO / 'pruvc/runtime.c', 'crsession', g.RUSTC)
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
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        ts, want = e.split('\t')
        if ts != want:
            kd[cs['p']] = kd.get(cs['p'], 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def show(cs):
    def one(x):
        return None if x == '-' else '#' if x == '#' else bytes.fromhex(x[1:]).decode('utf-8')
    out = {}
    for k, x in cs.items():
        if isinstance(x, str) and k != 'p' and x not in ('.', 'n') and (x[0] in 's-#'):
            x = [one(y) for y in x.split(',')] if ',' in x else one(x)
        out[k] = x
    return out


def run_cases(cases, expect):
    failed = False
    per = {}
    for cs in cases:
        per[cs['p']] = per.get(cs['p'], 0) + 1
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
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        print(f'rs/{backend}: {len(cases)} cases (fixed {FIXED[-1]}) {per}, {len(diffs)} unexplained differences {by}; '
              f'lair.ts != spec.ts (KD) on {sum(kd.values())} cases {kd}', flush=True)
        for lane, cs, want, got in diffs[:12]:
            print('  DIFF', lane, str(show(cs))[:400], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs)
        if args.hand_only:
            break
    return failed


# ---------------------------------------------------------------- mutants
# (name, old, new): each old text is in root.pruv once.
MUTANTS = [
    ('engine_keep_owned', '      Some(o) => { return EnginePick::Keep; }', '      Some(o) => { return EnginePick::Mismatch; }'),
    ('engine_empty_truthy', '    EngineArg::Empty => { return false; }\n  }\n}\n\n// `engine`',
     '    EngineArg::Empty => { return true; }\n  }\n}\n\n// `engine`'),
    ('engine_empty_as_absent', '  if engine != EngineArg::Absent {', '  if engine != EngineArg::Absent && engine != EngineArg::Empty {'),
    ('engine_parent_first_off', '    Some(p) => { return EnginePick::Owner(p); }', '    Some(p) => {}'),
    ('engine_fallback_off', '    Some(f) => { return EnginePick::Owner(f); }', '    Some(f) => {}'),
    ('account_stop_blank_parent', '  if parent_same && len(parent_account) == 0 {', '  if false {'),
    ('account_auto_unset_parent', '    return AccountPlan::ParentLogin;', '    return AccountPlan::Given;'),
    ('account_login_ok_falls_back', '  if login_use == AccountUse::Unusable || login_use == AccountUse::LoggedOut {',
     '  if login_use == AccountUse::Unusable || login_use == AccountUse::LoggedOut || login_use == AccountUse::Limited {'),
    ('account_ok_before_limited', '    if usable(vec_get::<AccountUse>(uses, k)) {', '    if vec_get::<AccountUse>(uses, k) == AccountUse::Ok {'),
    ('use_engine_unchecked', '    if !f.found || !string_eq(f.found_engine, f.engine) || f.blocked {', '    if !f.found || f.blocked {'),
    ('use_limit_first', '  if f.login_required {', '  if f.login_required && !f.limited {'),
    ('use_limited_without_now', '  if f.limited && f.limited_now {', '  if f.limited {'),
    ('warn_default_kept', '  return is_str && !string_eq(account, "default");', '  return is_str;'),
    ('extra_text_kept', 'string_eq(key, "tag") || string_eq(key, "text");', 'string_eq(key, "tag");'),
    ('text_max_off', '  return 50000;', '  return 49999;'),
    ('tag_max_off', '  return 200;', '  return 201;'),
    ('text_blank_ok', '    if text_kind == ArgKind::NotString || trim_lo(text) == len(text) || units(text) > text_max() {',
     '    if text_kind == ArgKind::NotString || len(text) == 0 || units(text) > text_max() {'),
    ('units_pairs_one', '    if s[k] >= 240 {\n      n = n + 1;', '    if s[k] >= 250 {\n      n = n + 1;'),
    ('same_no_trim_end', '  let xh: usize = trim_hi(a, xl);', '  let xh: usize = len(a);'),
    ('same_case_kept', '    if lower(u8(a[xl + k])) != lower(u8(b[yl + k])) {', '    if a[xl + k] != b[yl + k] {'),
    ('tag_id_off', '    if string_eq(vec_get::<String>(ids, k), tag) {', '    if false {'),
    ('tag_shown_off', ' || same(vec_get::<String>(shown, m), tag) {', ' {'),
    ('tag_ambiguous_off', '  if count > 1 {\n    return TagPick::Ambiguous;', '  if count > 1 {\n    return TagPick::Missing;'),
    ('clip_keep_all', '      if n <= keep {', '      if n <= max {'),
    ('clip_strict', '  if n <= max {\n    return string_from(value);', '  if n < max {\n    return string_from(value);'),
    ('card_untrimmed', '  return clip(subview(value, i64(lo), i64(hi)), max);', '  return clip(value, max);'),
    ('join_no_dot', '    s = string_push_char(move s, 46);', '    s = string_push_char(move s, 47);'),
    ('hint_any', '  return string_eq(path, "model");', '  return len(path) > 0;'),
    ('value_web_dropped', '        return Some(ValueProblem::Web);', '        return None;'),
    ('place_iso_ignores_nofolder', '(f.isolation && !f.no_folder)', '(f.isolation)'),
    ('place_nofolder_path', '  if f.project_path && !f.no_folder {', '  if f.project_path {'),
    ('steps_tag_first', '  if has_title {\n    out = vec_push::<Step>(move out, Step::Title);\n  }\n  if has_tag {\n    out = vec_push::<Step>(move out, Step::Tag);\n  }',
     '  if has_tag {\n    out = vec_push::<Step>(move out, Step::Tag);\n  }\n  if has_title {\n    out = vec_push::<Step>(move out, Step::Title);\n  }'),
    ('action_tag_send', '    Step::Tag => { return string_from("request.set-session-tag"); }', '    Step::Tag => { return string_from("request.send"); }'),
    ('failure_swapped', '  if unknown {\n    return FollowFailure::Unknown;', '  if !unknown {\n    return FollowFailure::Unknown;'),
    ('this_any_case', '  return is_str && string_eq(value, "this");', '  return is_str && len(value) == 4;'),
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
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def perf_run(exe, rounds, cell, lane):
    """one lane in its own process: its JSON line plus the process max RSS in MiB"""
    with open(WORK / 'perf.out', 'w+') as f:
        p = subprocess.Popen([str(exe), 'perf', str(rounds), cell, lane], stdout=f, stderr=subprocess.STDOUT)
        _, status, ru = os.wait4(p.pid, 0)
        p.returncode = status
        f.seek(0)
        out = f.read()
    if status:
        raise RuntimeError(out[-500:])
    j = json.loads(out)
    j['rss_mib'] = ru.ru_maxrss / (1 << 20 if sys.platform == 'darwin' else 1 << 10)
    return j


def run_perf():
    head = subprocess.run(['git', '-C', str(REPO), 'rev-parse', '--short', 'HEAD'], capture_output=True, text=True).stdout.strip()
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf smoke on {sys.platform}, tree {head}, load {os.getloadavg()[0]:.1f} '
              f'(median of {args.rounds} alternating processes of 3 timed passes; ratio = Pruv / hand)')
        for cell in ['pick_tag', 'pick_account', 'card_line', 'account_use']:
            got = {'hand': [], 'pruv': []}
            for k in range(args.rounds):
                for lane in (('hand', 'pruv') if k % 2 == 0 else ('pruv', 'hand')):
                    got[lane].append(perf_run(exe, 3, cell, lane))
            med = lambda lane, key: sorted(j[key] for j in got[lane])[args.rounds // 2]
            check = '' if got['hand'][0]['check'] == got['pruv'][0]['check'] else '  CHECK MISMATCH'
            parts = []
            for key, label in [('median_ns', 'ns'), ('allocs_per_round', 'allocs'), ('peak_heap', 'peak_heap'), ('rss_mib', 'maxrss_mib')]:
                h, s = med('hand', key), med('pruv', key)
                parts.append(f'{label} {s:.1f}/{h:.1f}' + (f' = {s / h:.3f}x' if h else ''))
            print(f'  {cell:<13} ' + '; '.join(parts) + check, flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall((HAND / 'crsession.rs').read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = False if args.hand_only else check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants') and not args.hand_only:
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
