"""LMAP-EM runner: generated cases (boundaries + random) judged by Node on the Lair source lines at 590e20c4, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; smoke perf cells.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--sizes M,L] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '590e20c4'
SRC = 'src/desktop/browser/site-permissions.ts'
KINDS_SRC = 'src/shared/preview-tab.ts'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,100000', help='perf n for the M and L cells (settle_plan runs n / 10 tabs x 20)')
ap.add_argument('--lair-copy', help=f'a folder holding {SRC} and {KINDS_SRC} at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
ROOT = HERE / 'root.pruv'
KINDS = ['camera', 'microphone', 'geolocation', 'notifications', 'clipboard-read', 'midi']

# The exact source lines judged, each asserted to occur once: (file, first line, last line, sha256 of the joined text).
# site-permissions.ts 13-42 (WAITING_LIMIT .. kindOfCheck), 63 (keyOf), 66-72 (the load row filter), 118-277 (the broker),
# 157 + 159-169 again (onceKey, decide), 269-270 (remove's suffix / prefix); preview-tab.ts:172 (the kind table).
LINES = [
    (KINDS_SRC, 172, 172, '@'),
    (SRC, 13, 42, '@'),
    (SRC, 63, 63, '@'),
    (SRC, 66, 72, '@'),
    (SRC, 118, 277, '@'),
    (SRC, 157, 157, '@'),
    (SRC, 159, 169, '@'),
    (SRC, 269, 270, '@'),
]
# line 272's test, a substring asserted once in the file
DROP_TEST = 'key.startsWith(prefix) && key.endsWith(suffix)'
# the imports (types, randomUUID) given as stand-ins; ids count from u1 per case (resetIds)
EXTRA_HEAD = ('type PreviewPermissionAnswer = string;\ntype PreviewSitePermission = any;\n'
              'type PreviewSitePermissionKind = string;\n'
              "let uuidN = 0;\nconst randomUUID = (): string => 'u' + (++uuidN);\nexport const resetIds = (): void => { uuidN = 0; };\n")
# KD-1 (spec.ts): askKey joins with "\n", so a partition / origin holding "\n" collides ('a' + 'b\no1' vs 'a\nb' + 'o1');
# the port compares the fields
KD1 = [("`${request.partition}\\n${request.origin}\\n${kinds.join(',')}`",
        "JSON.stringify([request.partition, request.origin, kinds.join(',')])")]


# ---------------------------------------------------------------- lair copy
def source(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    files = {p: source(p).split('\n') for p in (SRC, KINDS_SRC)}
    got = {}
    for path, a, b, digest in LINES:
        lines = files[path]
        w = '\n'.join(lines[a - 1:b])
        n = b - a + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, a, hits)
        h = hashlib.sha256(w.encode()).hexdigest()[:16]
        assert digest in ('@', h), (path, a, b, h)
        got[(path, a)] = w
    assert '\n'.join(files[SRC]).count(DROP_TEST) == 1
    s = (EXTRA_HEAD + got[(KINDS_SRC, 172)] + '\n' + got[(SRC, 13)] + '\n'
         + 'export function loadRows(raw: any) {\n  const rows = new Map<string, StoredRow>();\n'
         + got[(SRC, 63)] + '\n' + got[(SRC, 66)] + '\n  return rows;\n}\n'
         + 'interface StoredRow { partition: string; origin: string; kind: Kind; value: Value }\n'
         + got[(SRC, 118)] + '\n'
         + 'export function makeDecide(store: any, once: Map<string, Map<string, number>>) {\n'
         + got[(SRC, 157)] + '\n' + got[(SRC, 159)] + '\n  return decide;\n}\n'
         + 'export function onceKeyDrop(key: string, partition: string, origin: string, kind: string): boolean {\n'
         + got[(SRC, 269)] + '\n  return ' + DROP_TEST + ';\n}\n')
    (dst / 'perm.ts').write_text(s)
    for old, new in KD1:
        assert s.count(old) == 1, old
        s = s.replace(old, new)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
PERMS = ['media', 'midi', 'midiSysex', 'geolocation', 'notifications', 'clipboard-read', 'camera', 'microphone',
         'pointerLock', 'fullscreen', '', 'Media', 'MIDI', 'geolocation ', 'clipboard-sanitized-write']
MEDIA = ['video', 'audio', 'screen', '', 'Video', 'audio\n']
PARTS = ['a', 'a\nb', 'persist:p2', '']
ORIGINS = ['o1', 'b\no1', 'https://x.example', 'o1\n']
ANSWERS = ['allow', 'block', 'once', 'dismiss', '', 'Allow']


def gen_k(r):
    cases = []
    for p in PERMS:
        cases.append({'p': 'K', 'perm': p, 'media': None})
        cases.append({'p': 'K', 'perm': p, 'media': []})
        for m in MEDIA:
            cases.append({'p': 'K', 'perm': p, 'media': [m]})
        cases.append({'p': 'K', 'perm': p, 'media': ['video', 'audio', 'video']})
    for _ in range(600):
        n = r.choice([0, 1, 2, 3, 5, 8])
        cases.append({'p': 'K', 'perm': r.choice(PERMS[:3] + ['media'] * 4),
                      'media': None if r.random() < 0.05 else [r.choice(MEDIA[:2] * 6 + MEDIA) for _ in range(n)]})
    return cases


def gen_h():
    return [{'p': 'H', 'perm': p, 'media': m} for p in PERMS for m in [None] + MEDIA]


def gen_l(r):
    def item():
        u = r.random()
        if u < 0.06:
            return r.choice([None, 0, 'camera', [], True, 1.5])
        it = {}
        for f, pool in (('partition', PARTS + [1, None, ['a']]), ('origin', ORIGINS + [2, None]),
                        ('kind', KINDS + ['Camera', '', 'screen', 3, None]), ('value', ['allow', 'block', 'ask', '', 1, None])):
            if r.random() < 0.95:
                v = r.choice(pool[:4] * 3 + pool) if f != 'kind' else r.choice(KINDS * 2 + pool)
                it[f] = v
        return it

    cases = [{'p': 'L', 'raw': raw} for raw in (
        {}, {'version': 1}, {'version': 1, 'entries': []}, {'version': 2, 'entries': [{}]}, {'version': '1', 'entries': []},
        {'version': 1.0, 'entries': [{'partition': 'a', 'origin': 'o1', 'kind': 'camera', 'value': 'allow'}]},
        {'version': True, 'entries': [{'partition': 'a', 'origin': 'o1', 'kind': 'camera', 'value': 'allow'}]},
        {'version': 1, 'entries': {'0': {'partition': 'a', 'origin': 'o1', 'kind': 'camera', 'value': 'allow'}}},
        # the same key twice keeps the first place with the later value; '\n' joins collide in keyOf
        {'version': 1, 'entries': [{'partition': 'a', 'origin': 'o1', 'kind': 'midi', 'value': 'allow'},
                                   {'partition': 'p', 'origin': 'o1', 'kind': 'midi', 'value': 'block'},
                                   {'partition': 'a', 'origin': 'o1', 'kind': 'midi', 'value': 'block'},
                                   {'partition': 'a\nb', 'origin': 'o1', 'kind': 'camera', 'value': 'allow'},
                                   {'partition': 'a', 'origin': 'b\no1', 'kind': 'camera', 'value': 'block'}]})]
    for _ in range(500):
        raw = {'version': r.choice([1, 1, 1, 1, 0, '1']), 'entries': [item() for _ in range(r.choice([0, 1, 2, 4, 8, 16]))]}
        if r.random() < 0.04:
            raw['entries'] = 'x'
        cases.append({'p': 'L', 'raw': raw})
    return cases


def gen_o(r):
    cases = []
    for p in PARTS + ['a\n', 'a\nb\no1']:
        for o in ORIGINS + ['']:
            for k in ['camera', 'midi', '', 'camera\n']:
                for key in (f'{p}\n1\n{o}\n{k}', f'a\n1\no1\ncamera', f'{p}\n{o}\n{k}', f'{p}\n', f'\n{o}\n{k}', f'{p}{o}{k}',
                            f'{p}\n{k}', 'a\nb\no1\ncamera', ''):
                    cases.append({'p': 'O', 'key': key, 'part': p, 'origin': o, 'kind': k})
    for _ in range(500):
        p, o, k = r.choice(PARTS), r.choice(ORIGINS), r.choice(KINDS)
        key = f'{r.choice(PARTS)}\n{r.randint(0, 3)}\n{r.choice(ORIGINS)}\n{r.choice(KINDS)}'
        cases.append({'p': 'O', 'key': key, 'part': p, 'origin': o, 'kind': k})
    return cases


def gen_d(r):
    cases = [{'p': 'D', 'kinds': [], 'st': [None] * 6, 'on': [None] * 6, 'gen': 0}]
    for _ in range(1500):
        ks = r.sample(KINDS, r.randint(1, 6)) if r.random() < 0.9 else [r.choice(KINDS) for _ in range(r.randint(1, 6))]
        gen = r.choice([0, 0, 1, 2, 7])
        st = [r.choice([None, None, None, 'allow', 'block']) if r.random() < 0.97 else None for _ in KINDS]
        if r.random() < 0.5:
            st = [None if v == 'block' else v for v in st]
        on = [r.choice([None, None, gen, gen, gen - 1, gen + 1, 0]) for _ in KINDS]
        cases.append({'p': 'D', 'kinds': ks, 'st': st, 'on': on, 'gen': gen})
    return cases


def wop(k, tab='t1', doc=1, part='a', origin='o1', perm='', media=None, cur=1, id='', answer='', kind='camera'):
    return {'k': k, 'tab': tab, 'doc': doc, 'part': part, 'origin': origin, 'perm': perm, 'media': media, 'cur': cur,
            'id': id, 'answer': answer, 'kind': kind}


def q(perm='media', media=None, **kw):
    return wop('q', perm=perm, media=(['video'] if media is None and perm == 'media' else media), **kw)


def edge_w():
    W = []
    add = lambda ops: W.append({'p': 'W', 'ops': ops})
    p, a = wop('p'), lambda ans, **kw: wop('a', answer=ans, **kw)
    # the waiting limit: 19, 20, 21, 22 waiters (distinct origins); then dismiss one by one
    for n in (19, 20, 21, 22):
        add([q(origin=f'o{i}') for i in range(n)] + [p] + [a('dismiss'), p] * 3)
    # one key over many waiters: dismiss refuses all of them; allow answers all
    add([q(), q(), q(doc=2), q(perm='midi'), p, a('dismiss'), p, a('dismiss'), p])
    add([q(), q(media=['video', 'audio']), q(media=['audio']), p, a('allow'), p, a('allow'), p, wop('c', perm='media', media=['audio'])])
    # once: the same doc only, a new doc asks again; invalidate drops the mark (gen bump) and the stored rows
    add([q(), a('once'), wop('c', perm='media', media=['video']), q(), q(doc=2), p, wop('i'), wop('c', perm='media', media=['video']),
         q(), p, a('block'), q(), wop('c', perm='media', media=['video'])])
    # invalidate with a prompt of another partition kept / dropped; queues in Map order; stale answer after invalidate
    add([q(tab='t1', part='a'), q(tab='t2', part='persist:p2'), q(tab='t2', part='a'), q(tab='t3', part='a'), q(tab='t1', part='persist:p2'),
         wop('p', tab='t2'), wop('i', part='a'), wop('p', tab='t1'), wop('p', tab='t2'), wop('p', tab='t3'),
         a('allow', tab='t1'), a('allow', tab='t2')])
    add([q(), wop('a', cur=0, id='u1', answer='allow'), q(perm='geolocation'), wop('i'), wop('a', cur=0, id='u2', answer='allow'), p])
    add([q(), wop('a', cur=0, id='u9', answer='allow'), wop('a', cur=0, id='', answer='allow'), wop('a', tab='t2', answer='allow'), p])
    # remove: once marks across tabs with the prefix / suffix overlaps of '\n' parts
    add([q(tab='t1', part='a', origin='b\no1'), a('once', tab='t1'), q(tab='t2', part='a\nb', origin='o1'), a('once', tab='t2'),
         wop('c', tab='t1', part='a', origin='b\no1', perm='media', media=['video']),
         wop('x', part='a', origin='b\no1'), wop('c', tab='t1', part='a', origin='b\no1', perm='media', media=['video']),
         wop('c', tab='t2', part='a\nb', origin='o1', perm='media', media=['video']),
         wop('x', part='a\nb', origin='o1', kind='midi'), wop('c', tab='t2', part='a\nb', origin='o1', perm='media', media=['video']),
         q(tab='t3'), a('allow', tab='t3'), wop('x', part='a', origin='o1'), wop('x', part='a', origin='o1')])
    # KD-1: two waiters whose '\n' askKeys collide
    add([q(part='a', origin='b\no1'), q(part='a\nb', origin='o1'), p, a('dismiss'), p, a('allow'), p])
    add([q(part='a\nb', origin='o1'), q(part='a', origin='b\no1'), q(part='a', origin='b\no1', perm='midi'), p, a('once'), p, a('block'), p])
    # reset: once marks and waiters go; a prompt-less tab; block over ask
    add([q(), q(perm='notifications'), wop('r'), p, wop('r'), q(), a('once'), wop('r'), wop('c', perm='media', media=['video'])])
    add([q(media=['video', 'audio']), a('block'), q(media=['audio', 'video']), q(media=['audio']), q(perm='geolocation'), p])
    # the not-asked: null kinds, a check with no media
    add([q(perm='pointerLock'), q(perm='media', media=[]), wop('c', perm='media'), wop('c', perm='midiSysex'), p])
    return W


def gen_w(r):
    n = r.choice([1, 2, 3, 5, 8, 12, 20, 30, 45])
    ops = []
    for _ in range(n):
        k = r.choices('qcarixp', [40, 8, 25, 3, 4, 6, 12])[0]
        tab = r.choice(['t1', 't1', 't2', 't3'])
        part, origin = r.choice(PARTS[:3] * 2 + PARTS), r.choice(ORIGINS[:3] * 2 + ORIGINS)
        perm = r.choice(['media'] * 6 + PERMS)
        media = None if r.random() < 0.05 else [r.choice(MEDIA[:2] * 8 + MEDIA) for _ in range(r.choice([0, 1, 1, 1, 2, 3]))]
        cur = int(r.random() < 0.85)
        ops.append(wop(k, tab=tab, doc=r.choice([1, 1, 2]), part=part, origin=origin, perm=perm, media=media, cur=cur,
                       id=r.choice(['u1', 'u2', 'u3', '']), answer=r.choice(ANSWERS[:4] * 3 + ANSWERS), kind=r.choice(KINDS)))
    return {'p': 'W', 'ops': ops}


def gen_cases():
    r = random.Random(args.seed)
    return gen_k(r) + gen_h() + gen_l(r) + gen_o(r) + gen_d(r) + edge_w() + [gen_w(r) for _ in range(args.random)]


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def is_str(v):
    return isinstance(v, str)


def l_line(raw):
    v1 = isinstance(raw.get('version'), (int, float)) and not isinstance(raw.get('version'), bool) and raw['version'] == 1
    arr = isinstance(raw.get('entries'), list)
    items = []
    for it in raw['entries'] if arr else []:
        get = (lambda f: it.get(f)) if isinstance(it, dict) else (lambda f: None)
        p, o, k, v = get('partition'), get('origin'), get('kind'), get('value')
        items.append(','.join([str(int(is_str(p))), str(int(is_str(o)))]
                              + [hx(x if is_str(x) else '') for x in (p, o, k, v)]))
    return ' '.join(['L', str(int(v1)), str(int(arr))] + items)


def media_word(m):
    return '-' if not m else '.'.join(hx(x) for x in m)


def harness_line(cs):
    p = cs['p']
    if p == 'K':
        return ' '.join(['K', hx(cs['perm']), str(int(cs['media'] is not None))] + [hx(m) for m in cs['media'] or []])
    if p == 'H':
        return f"H {hx(cs['perm'])} {int(cs['media'] is not None)} {hx(cs['media'] or '')}"
    if p == 'L':
        return l_line(cs['raw'])
    if p == 'O':
        return f"O {hx(cs['key'])} {hx(cs['part'])} {hx(cs['origin'])} {hx(cs['kind'])}"
    if p == 'D':
        code = {None: 0, 'allow': 1, 'block': 2}
        return ' '.join(['D', str(cs['gen'])] + [f"{KINDS.index(k)},{code[cs['st'][KINDS.index(k)]]},"
                                                  f"{-1 if cs['on'][KINDS.index(k)] is None else cs['on'][KINDS.index(k)]}"
                                                  for k in cs['kinds']])
    return ' '.join(['W'] + [','.join([o['k'], hx(o['tab']), str(o['doc']), hx(o['part']), hx(o['origin']), hx(o['perm']),
                                       str(int(o['media'] is not None)), media_word(o['media']), str(o['cur']), hx(o['id']),
                                       hx(o['answer']), hx(o['kind'])]) for o in cs['ops']])


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, [])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'siteperm', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs'])
                       .replace('@HAND@', str(HERE / 'hand/siteperm.rs')))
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
    expect = [e.split('\t') for e in p.stdout.split('\n')[:-1]]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    kinds, logs = {}, {}
    for cs, e in zip(cases, expect):
        kinds[cs['p']] = kinds.get(cs['p'], 0) + 1
        if cs['p'] == 'W':
            for w in e[1].split(' '):
                key = 'R1' if w.endswith(':1') and w[0] == 'R' else w[0]
                logs[key] = logs.get(key, 0) + 1
    print(f'judged: {len(cases)} cases {kinds}; W log words {dict(sorted(logs.items()))}')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        if ts != want:
            kd[f"KD-1 {cs['p']}"] = kd.get(f"KD-1 {cs['p']}", 0) + 1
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
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences; judged by spec (ts != spec): {kd}')
        for d in diffs[:10]:
            print('  DIFF', d[0], 'want', d[2], 'got', d[3], json.dumps(d[1], ensure_ascii=False)[:1500])
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (string edits of root.pruv)
MUTANTS = [
    ('limit_21', '  return 20;\n}', '  return 21;\n}'),
    ('midi_sysex_off', 'string_eq(permission, "midi") || string_eq(permission, "midiSysex")', 'string_eq(permission, "midi")'),
    ('media_keep_bad', '      if k < 0 {\n        return vec_new::<i64>();\n      }', '      if k < 0 - 5 {\n        return vec_new::<i64>();\n      }'),
    ('media_dups', '      if !seen {\n        kinds', '      if true {\n        kinds'),
    ('check_no_media', '    if !has_media {\n      return 0 - 1;', '    if !has_media {\n      return 0;'),
    ('row_value_any', '  if string_eq(value, "block") {\n    return 2;\n  }\n  return 0;',
     '  if string_eq(value, "block") {\n    return 2;\n  }\n  return 1;'),
    ('row_kind_any', '|| !origin_is_str || kind_of_name(kind) < 0 {', '|| !origin_is_str {'),
    ('decide_block_skip', '    if stored[i] == 2 {\n      return 0 - 1;', '    if stored[i] == 3 {\n      return 0 - 1;'),
    ('decide_once_off', 'if stored[i] != 1 && once_gen[i] != at_gen {', 'if stored[i] != 1 {'),
    ('decide_allow_off', 'if stored[i] != 1 && once_gen[i] != at_gen {', 'if once_gen[i] != at_gen {'),
    ('ask_origin_off', '&& string_eq(partition, prompt_partition) && string_eq(origin, prompt_origin);',
     '&& string_eq(partition, prompt_partition);'),
    ('ask_kinds_prefix', '  return j == len(prompt_kinds) && string_eq(partition', '  return string_eq(partition'),
    ('settle_stale_off', '    if waiter_gen[w] != part_gen[w] {', '    if false {'),
    ('settle_keep_off', '  } else if keep {\n    out = vec_push::<i64>(move out, 1);', '  } else if false {\n    out = vec_push::<i64>(move out, 1);'),
    ('request_limit_gt', '  if waiting >= waiting_limit() {', '  if waiting > waiting_limit() {'),
    ('answer_gen_off', '|| !string_eq(prompt_id, id) || prompt_gen != part_gen {', '|| !string_eq(prompt_id, id) {'),
    ('answer_once_dismiss', '  if string_eq(answer, "once") {\n    return 3;', '  if string_eq(answer, "once") {\n    return 4;'),
    ('dismiss_all', '    if d > 0 && ask_matches(subview(kinds, lo, hi), d, vec_get::<String>(partitions, w), vec_get::<String>(origins, w),',
     '    if d > 0 || ask_matches(subview(kinds, lo, hi), d, vec_get::<String>(partitions, w), vec_get::<String>(origins, w),'),
    ('invalidate_keep_prompt', '  } else if has_prompt && string_eq(prompt_partition, partition) {', '  } else if false {'),
    ('invalidate_untouched_off', '  if !any {\n    out = vec_push::<i64>(move out, 0 - 1);', '  if false {\n    out = vec_push::<i64>(move out, 0 - 1);'),
    ('drop_no_newline', '|| !eq_range(key, 0, partition, 0, p) || key[p] != 10 {', '|| !eq_range(key, 0, partition, 0, p) {'),
    ('drop_origin_off', 'key[at] == 10 && eq_range(key, at + 1, origin, 0, o) && key', 'key[at] == 10 && key'),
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
            # only a verifier diagnostic kills; a compiler that did not run or crashed is BROKEN, not a kill
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code else f'BROKEN ({str(err)[:80]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loop / branch / push spots)
def run_structure():
    hand = (HERE / 'hand/siteperm.rs').read_text()
    root = ROOT.read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns hand {hf}\nfns root {rf}\nfn diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        j = src.find('\nfn ', i + 1)
        k = src.find('\npub fn ', i + 1)
        return src[i:min(x for x in (j, k, len(src)) if x > 0)]
    for f in hf:
        hb, rb = body(hand, f), body(root, f)
        h = (hb.count('while '), hb.count('if '), hb.count('.push('))
        r = (rb.count('while '), rb.count('if '), rb.count('vec_push'))
        if h != r:
            print(f'  {f}: hand loops/ifs/pushes {h}, root {r}')
        diffs += h != r
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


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
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][0], kv[0][1])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<8} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


failed = False
if args.only == 'structure':
    sys.exit(1 if run_structure() else 0)
g, run = c.configure(WORK)
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only is None:
    failed |= run_structure()
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
