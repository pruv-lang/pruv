"""LMAP-J / LMAP-AAE runner: generated cases (boundaries + random + fixed) judged by Node on the Lair sources at
dc75b4738, hand Rust and Pruv compared on rs/rust and rs/llvm; a structure check; mutants of root.pruv; a small perf
cell (M/L) against hand. The Lair repo is $LAIR_REPO (default ~/Projects/lair), or --lair-copy DIR (DIR/src/...).
usage: run.py [--only cases|mutants|perf|structure] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--pruvc PATH]"""
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, os, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
REPO = HERE.parents[2]
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
LAIR_COMMIT = 'dc75b4738'
SETTINGS = 'src/desktop/transfer/settings-compare.ts'
REGISTRY = 'src/desktop/targets/window-registry.ts'
LAIR_FILES = [SETTINGS, REGISTRY]
# The judged lines at LAIR_COMMIT: (file, first line, last line, sha256 of the lines joined by '\n').
RANGES = [
    (SETTINGS, 1, 1, '0ee6821b0e7612a44e8455af5ccef6c722c9cf36c1df32f6def7f2c4eaf26fe1'),
    (SETTINGS, 14, 14, '2515ac3ec210532b7fc29d4516e9056b1bc0f468c6aada6174400c8b76813243'),
    (SETTINGS, 23, 28, 'd0ec85f79a14419d367843a07156ca0da4e922061aae56d2feb635fb5cdb0d3c'),
    (SETTINGS, 30, 36, '5d8a4feb4b7d4e34c018d94b42de732d0d5aaea82917e72e82b27b008f6df290'),
    (SETTINGS, 39, 44, 'ede35a5a44e91ba92282440cf3c91c6296092fccf11b90f43fc5b44f73d4a28e'),
    (SETTINGS, 129, 130, 'c2b4d556ccba3f03e7cafd93df2bdb7b154fdd006ed188f4f2b124c59b684da3'),
    (REGISTRY, 28, 41, '3cab702399861a2326f03d98f1830c2bd83feb47f5ad9353223a4eba7f3c42f7'),
    (REGISTRY, 44, 54, '7aabf273822893fd5603d70411a0fc679498d69e07d11799130de77f23b93334'),
    (REGISTRY, 56, 64, 'fa1619c95aba38bd705f3ff891d8c5177f10bcf5b964dc167c632ba9ad3f8c0b'),
    (REGISTRY, 88, 91, '9bdfd8783a7d83857cb1838907c894d28263312628fb99d8541561727f14599a'),
    (REGISTRY, 98, 104, 'c9e6fdafcb60fda0aa3a6ac1d022b34a0d2d2d75e5a6b62e839099b90f9956ed'),
    (REGISTRY, 110, 117, '23653a7b9d99f5a67d442f7e0ef41cc05cfb80f3fa779a83525bdf2d61aa64d0'),
    (REGISTRY, 135, 143, '516d9f1807ae761b5a3c98636db650506302865a0676774db3934d297ffa22ef'),
]
sys.path.insert(0, str(REPO / 'tests'))
import llvm_lto
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf', 'structure'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
ap.add_argument('--pruvc', help='pruvc-rs binary (default: this tree, or PRUVC_RS)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
pruvc = args.pruvc or os.environ.get('PRUVC_RS')
if pruvc:
    g.COMPILERS['rs'] = [pruvc]
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# The settings file's one value import (line 1) pulls the backend store; the judge never reaches sameValue (no
# snapshot rows), so that checked line is replaced by a stub.
KEYS_STUB = "const sameValue = (_a: unknown, _b: unknown): boolean => { throw new Error('sameValue is not judged'); };"
KEYS_LINE = 1
# KD-1 (README.md): a self-replacing activate leaves an `order` rank for a contents that has no entry any more. The
# spec copy adds a condition after this token on this line.
KD1_LINE, KD1_AFTER, KD1_ADD = 115, 'rank !== undefined', ' && entries.has(ctx.contentsId)'


# ---------------------------------------------------------------- cases
def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """The two files as of LAIR_COMMIT with every judged range checked by number and sha256, the keys import stubbed,
    plus spec/ with KD-1 fixed."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    lines = {path: source_text(path).split('\n') for path in LAIR_FILES}
    for path, first, last, digest in RANGES:
        text = '\n'.join(lines[path][first - 1:last])
        assert hashlib.sha256(text.encode()).hexdigest() == digest, (path, first, last)
    lines[SETTINGS][KEYS_LINE - 1] = KEYS_STUB
    for path in LAIR_FILES:
        (dst / path).parent.mkdir(parents=True, exist_ok=True)
        (dst / path).write_text('\n'.join(lines[path]))
    spec_lines = list(lines[REGISTRY])
    assert spec_lines[KD1_LINE - 1].count(KD1_AFTER) == 1
    spec_lines[KD1_LINE - 1] = spec_lines[KD1_LINE - 1].replace(KD1_AFTER, KD1_AFTER + KD1_ADD)
    (dst / 'spec').mkdir()
    (dst / 'spec/window-registry.ts').write_text('\n'.join(spec_lines))
    print(f'source: {sum(b - a + 1 for _, a, b, _ in RANGES)} lines in {len(RANGES)} ranges match {LAIR_COMMIT}')
    return dst


PHASES = ['connected', 'connecting', 'disconnected', 'Connected', 'connected ', '', 'connecte', 'connectedd', 'reconnecting']
FEATS = ['settings-compare', 'settings-compare', 'remote-screen', 'files', 'Settings-compare', 'settings-compare ',
         'settings-compar', 'settings-comparee', '', 'settings', 'compare', 'settings-comparé', '설정']
PERMS = [None, 'full', 'full', 'view-only', 'Full', 'full ', '', 'ful', 'fulll', 'none']
APPS = [None, '', 'computer-disconnected', 'computer-not-found', 'computer-version-mismatch', 'remote-denied',
        'computer-disconnecte', 'computer-not-found ', 'Computer-disconnected', 'computer-version-mismatcH', 'remote-denie',
        'remote-deniedd', 'unconfirmed', 'remote-deny', 'computer-version-mismatches', 'computer-not-founD']
TARGETS = ['local', 'host-a', 'host-b', '', '호스트']


def settings_case(r):
    # weighted so that every branch of peer() is reached often: half the phases are exactly 'connected'
    return {'p': 'S', 'local': r.random() < 0.1, 'present': r.random() < 0.9,
            'phase': 'connected' if r.random() < 0.5 else r.choice(PHASES),
            'features': None if r.random() < 0.1 else [r.choice(FEATS) for _ in range(r.randint(0, 4))],
            'permission': 'full' if r.random() < 0.5 else r.choice(PERMS), 'participant': r.random() < 0.25}


def registry_case(r):
    """A session over a few windows and contents. Like Electron: no add or focus on a destroyed window, no add of a
    destroyed contents, contents ids never come back after destroy."""
    nw, nc = r.randint(1, 3), r.randint(1, 5)
    dead_w, dead_c, page, next_page, events = set(), set(), {}, 0, []
    for _ in range(r.randint(1, 24)):
        k = r.random()
        w, b = r.randint(1, nw), r.randint(1, nc)
        if k < 0.3:
            if w in dead_w or b in dead_c:
                continue
            next_page += 1
            page[b] = next_page
            events.append({'op': 0, 'a': w, 'b': b, 'c': int(r.random() < 0.5), 'd': 0, 's': r.choice(TARGETS[:3])})
        elif k < 0.37:
            events.append({'op': 1, 'a': 0, 'b': b, 'c': 0, 'd': 0, 's': ''})
        elif k < 0.52:
            if w in dead_w:
                continue
            events.append({'op': 2, 'a': w, 'b': 0, 'c': 0, 'd': 0, 's': ''})
        elif k < 0.75:
            pid = page.get(b, 0) if r.random() < 0.8 else r.randint(0, next_page + 1)
            m = r.random()
            if m < 0.25:
                c_, d_ = -1, 0
            elif m < 0.4:                          # self replacement (KD-1)
                c_, d_ = pid, b
            else:
                o = r.randint(1, nc)
                c_, d_ = (page.get(o, 0) if r.random() < 0.8 else r.randint(0, next_page + 1)), o
            events.append({'op': 3, 'a': pid, 'b': b, 'c': c_, 'd': d_, 's': ''})
        elif k < 0.79:
            dead_c.add(b)
            events.append({'op': 4, 'a': 0, 'b': b, 'c': 0, 'd': 0, 's': ''})
        elif k < 0.82:
            dead_w.add(w)
            events.append({'op': 5, 'a': w, 'b': 0, 'c': 0, 'd': 0, 's': ''})
        else:
            has = r.random() < 0.5
            events.append({'op': 6, 'a': 0, 'b': 0, 'c': int(has), 'd': 0, 's': r.choice(TARGETS) if has else ''})
    return {'p': 'R', 'events': events}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # settings: every flag combination on the exact and near-miss words
    for local in (False, True):
        for present in (False, True):
            for phase in ['connected', 'connecting', 'connected ', '']:
                for feats in [None, [], ['settings-compare'], ['files', 'settings-compare'], ['settings-compar'], ['Settings-compare', 'files']]:
                    for perm in [None, 'full', 'view-only', 'Full', '']:
                        for part in (False, True):
                            cases.append({'p': 'S', 'local': local, 'present': present, 'phase': phase, 'features': feats,
                                          'permission': perm, 'participant': part})
    for _ in range(args.random):
        cases.append(settings_case(r))
    # errorResult: every code against every settings error, plus a null rejection
    for app in APPS:
        for serr in range(-1, 4):
            cases.append({'p': 'E', 'app': app, 'serr': serr, 'isNull': False})
    cases.append({'p': 'E', 'app': None, 'serr': -1, 'isNull': True})
    # registry: hand-made boundaries, then random sessions
    E = lambda op, a=0, b=0, c=0, d=0, s='': {'op': op, 'a': a, 'b': b, 'c': c, 'd': d, 's': s}
    cases += [{'p': 'R', 'events': ev} for ev in [
        [E(6)],
        [E(0, 1, 1, 0, s='local'), E(6), E(6, c=1, s='local'), E(6, c=1, s='host-a')],
        [E(0, 1, 1, 1, s='local'), E(6), E(3, 1, 1, -1), E(3, 1, 1, -1), E(6)],                     # staged, activate once
        [E(0, 1, 1, 0), E(0, 2, 2, 0), E(6), E(2, 1), E(6), E(2, 2), E(6)],                           # focus order
        [E(0, 1, 1, 0), E(0, 1, 2, 0), E(6), E(2, 1), E(6)],                                          # one window, two pages
        [E(0, 1, 1, 0), E(0, 2, 2, 0), E(2, 1), E(0, 3, 3, 1), E(3, 3, 3, 1, 1), E(6), E(2, 2), E(6)],  # rank inherit
        [E(0, 1, 1, 0), E(0, 2, 1, 0), E(6), E(2, 1), E(6), E(2, 2), E(6)],                           # re-add moves page
        [E(0, 1, 1, 0), E(4, b=1), E(6), E(0, 2, 2, 1), E(3, 2, 2, 1, 1), E(6)],                      # dead contents
        [E(0, 1, 1, 0), E(0, 2, 2, 0), E(5, 2), E(6), E(2, 1), E(6)],                                 # dead window
        [E(0, 1, 1, 1), E(3, 1, 1, 1, 1), E(0, 2, 2, 0), E(0, 3, 3, 1), E(3, 3, 3, 1, 1), E(6)],     # KD-1
        [E(0, 1, 1, 1), E(3, 2, 1, -1), E(3, 1, 2, -1), E(3, 1, 1, 7, 1), E(6)],                       # stale ids
    ]]
    for _ in range(args.random):
        cases.append(registry_case(r))
    return cases


def fixed_cases():
    """Inputs the generators rarely or never make (GAPS LMAPWXWY-T1)."""
    out = []
    E = lambda op, a=0, b=0, c=0, d=0, s='': {'op': op, 'a': a, 'b': b, 'c': c, 'd': d, 's': s}

    def peer(phase='connected', features=('settings-compare',), permission='full'):
        out.append({'p': 'S', 'local': False, 'present': True, 'phase': phase, 'features': list(features),
                    'permission': permission, 'participant': False})

    def reg(*events):
        out.append({'p': 'R', 'events': list(events)})

    def around(word):
        for b in range(32):
            ch = chr(b)
            yield from (ch + word, word[:3] + ch + word[3:], word + ch)

    for v in around('connected'):
        peer(phase=v)
    for v in around('full'):
        peer(permission=v)
    for v in around('settings-compare'):
        peer(features=[v])
        peer(features=['files', v, 'settings-compare'])
    for code in ('computer-disconnected', 'computer-not-found', 'computer-version-mismatch', 'remote-denied'):
        for v in around(code):
            out.append({'p': 'E', 'app': v, 'serr': 2 if code != 'remote-denied' else 0, 'isNull': False})
    for target in ('local', 'host-a', 'host-b'):
        for v in around(target):
            reg(E(0, 1, 1, s=target), E(6, c=1, s=v), E(0, 2, 2, s=v), E(6, c=1, s=target), E(6, c=1, s=v))
    peer(features=[])
    peer(features=['settings-compare'])
    peer(features=['settings-compare\0'])
    reg()
    reg(E(6))
    reg(E(0, 1, 1, 1, s='local'), E(6), E(6, c=1, s='local'))                    # staged is never last focused
    reg(E(0, 1, 1, 0), E(0, 2, 2, 1), E(3, 2, 2, -1), E(6))                      # activate, replacing none
    reg(E(0, 1, 1, 0), E(0, 2, 2, 1), E(3, 2, 2, 9, 1), E(6), E(7, 1, 1))        # replacing a stale page id
    reg(E(0, 1, 1, 0), E(0, 2, 2, 1), E(3, 2, 2, 1, 7), E(6), E(7, 1, 1))        # replacing a foreign contents
    reg(E(0, 1, 1, 1), E(3, 1, 1, 1, 1), E(6), E(7, 1, 1))                       # replacing itself (KD-1)
    reg(E(0, 1, 1, 0), E(2, 5), E(6))                                            # focus a window with no page
    reg(E(0, 1, 1, 0), E(0, 2, 2, 0), E(0, 1, 1, 0), E(6), E(7, 1, 1), E(7, 3, 1), E(7, 1, 2))  # re-add
    reg(E(0, 1, 1, 0), E(0, 1, 1, 0), E(0, 1, 2, 0), E(6))
    big = 2 ** 53 - 1
    for i in (1, big):
        reg(E(0, i, i, 1), E(7, 1, i), E(3, 1, i, -1), E(2, i), E(6), E(4, b=i), E(7, 1, i), E(6))
        reg(E(0, i, i, 0), E(5, i), E(6), E(1, b=i), E(7, 1, i))
        reg(E(7, i, i), E(3, i, i, i, i), E(1, b=i), E(4, b=i), E(5, i), E(6))
    return out


def hx(s):
    return '-' if not s else s.encode().hex()


def event_token(e):
    """The harness spelling of one judge event: op,window,contents,page,target,replacing page,replacing contents."""
    op, a, b, c_, d, s = (e[k] for k in 'op a b c d s'.split())
    window = contents = page = 0
    target, rep = '', (-1, 0)
    if op == 0:
        name, window, contents, target = ('AddStaged' if c_ == 1 else 'Add'), a, b, s
    elif op == 1:
        name, contents = 'Remove', b
    elif op == 2:
        name, window = 'Focus', a
    elif op == 3:
        name, page, contents = 'Activate', a, b
        if c_ >= 0:
            rep = (c_, d)
    elif op == 4:
        name, contents = 'DestroyContents', b
    elif op == 5:
        name, window = 'DestroyWindow', a
    elif op == 6:
        name, target = ('LastFocusedOf', s) if c_ == 1 else ('LastFocused', '')
    else:
        assert op == 7
        name, page, contents = 'IsLive', a, b
    return f'{name},{window},{contents},{page},{hx(target)},{rep[0]},{rep[1]}'


def harness_line(cs):
    if cs['p'] == 'S':
        features = cs['features'] or []
        return ' '.join(['S', str(int(cs['local'])), str(int(cs['present'])), hx(cs['phase']), hx(cs['permission'] or ''),
                         str(int(cs['participant'])), str(len(features))] + [hx(f) for f in features])
    if cs['p'] == 'E':
        return f"E {hx(cs['app'] or '')} {cs['serr']}"
    return ' '.join(['R', str(len(cs['events']))] + [event_token(e) for e in cs['events']])


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        clang = os.environ.get('PRUV_CLANG') or shutil.which('clang') or 'clang'
        extra, err = llvm_lto.host_objects(g.RUSTC, clang, built['ll'], REPO / 'pruvc/runtime.c', str(out), 'gen')
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'transfer.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    fixed = fixed_cases()
    by = {p: sum(cs['p'] == p for cs in cases) for p in 'SER'}
    print(f'cases: {len(cases)} generated {by} + {len(fixed)} fixed')
    cases += fixed
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.splitlines()
    assert len(expect) == len(cases)
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=600)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd = [], {}
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('|')
        ts, want = e.split('|')
        if ts != want:                    # only KD-1 makes the spec column differ (judge.mjs)
            kd['KD-1'] = kd.get('KD-1', 0) + 1
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for _, cs, _, _ in diffs:
            by[cs['p']] = by.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; known differences judged by '
              f'spec: {kd}')
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('phase_any', '  if !present || !string_eq(phase, "connected") {\n    return Err(SettingsError::PeerOffline);',
     '  if !present {\n    return Err(SettingsError::PeerOffline);'),
    ('feature_skip', '  if !includes(features, "settings-compare") {\n    return Err(SettingsError::PeerOutdated);',
     '  if len(features) == 0 {\n    return Err(SettingsError::PeerOutdated);'),
    ('participant_ok', '  if !string_eq(permission, "full") || participant {', '  if !string_eq(permission, "full") {'),
    ('local_peer', '  if local {\n    return Err(SettingsError::PeerOffline);\n  }\n', ''),
    ('includes_last', '    if string_eq(vec_get::<String>(list, i), value) {\n      return true;',
     '    if string_eq(vec_get::<String>(list, i), value) && i + 1 == len(list) {\n      return true;'),
    ('error_order', '    Some(e) => { return e; }', '    Some(e) => { return SettingsError::Failed; }'),
    ('denied_code', '  if string_eq(app_code, "remote-denied") {\n    return SettingsError::Denied;',
     '  if string_eq(app_code, "remote-denied") {\n    return SettingsError::Failed;'),
    ('focus_strict', '        self.sequence = self.sequence + 1;\n        let next: u64 = self.sequence;',
     '        let next: u64 = self.sequence;'),
    ('tie_last', 'e.rank > best_rank {', 'e.rank >= best_rank {'),
    ('no_inherit', '          if let Some(v) = rank { e.rank = v; }\n', ''),
    ('keep_replaced', '        if vec_get::<Entry>(self.entries, j).page_id == r.page_id {\n          self.remove(r.contents_id);\n        }\n', ''),
    ('staged_listed', 'if wanted && !e.staged && ', 'if wanted && '),
    ('readd_keeps', '    self.remove(contents_id);\n    self.sequence = self.sequence + 1;', '    self.sequence = self.sequence + 1;'),
    # LMAP-AAE
    # `find` returning the last match is equivalent (`add` removes the contents first, so ids are unique); this one
    # makes `find` miss the newest entry.
    ('find_skips_newest', '      if vec_get::<Entry>(self.entries, i).contents_id == contents_id {',
     '      if vec_get::<Entry>(self.entries, i).contents_id == contents_id && i + 1 < len(self.entries) {'),
    ('staged_last_of_target', 'if wanted && !e.staged && ', 'if wanted && (!e.staged || has_target) && '),
    ('readd_same_page_id', '    self.next_page_id = self.next_page_id + 1;\n    let page_id',
     '    if !is_some(self.find(contents_id)) {\n      self.next_page_id = self.next_page_id + 1;\n    }\n    let page_id'),
    ('rank_after_remove', """        rank = Some(vec_get::<Entry>(self.entries, j).rank);
        if vec_get::<Entry>(self.entries, j).page_id == r.page_id {
          self.remove(r.contents_id);
        }
""", """        if vec_get::<Entry>(self.entries, j).page_id == r.page_id {
          self.remove(r.contents_id);
        }
        if let Some(m) = self.find(r.contents_id) {
          rank = Some(vec_get::<Entry>(self.entries, m).rank);
        }
"""),
    ('not_found_outdated', """  if string_eq(app_code, "computer-disconnected") || string_eq(app_code, "computer-not-found") {
    return SettingsError::PeerOffline;
  }
  if string_eq(app_code, "computer-version-mismatch") {""", """  if string_eq(app_code, "computer-disconnected") {
    return SettingsError::PeerOffline;
  }
  if string_eq(app_code, "computer-version-mismatch") || string_eq(app_code, "computer-not-found") {"""),
]


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        global FLAGS
        saved, FLAGS = FLAGS, ['--manifest', str(mdir / 'pruv.json')]
        try:
            exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        finally:
            FLAGS = saved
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


# ---------------------------------------------------------------- perf (smoke)
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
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
        print(f'\nrs/{backend} perf, smoke (median ns over {args.rounds} alternating rounds; ratio = Pruv / hand; '
              f'Pruv/hand allocs and peak heap bytes of one run)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<10} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs']}/{h['allocs']} "
                      f"peak {j['peak']}/{h['peak']}{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


# ---------------------------------------------------------------- structure
def check_structure():
    """root.pruv against the hand: the same fns and the same types (with their member names) in file order, and per fn
    the same count of loops, vector reservations and pushes."""
    hand = re.sub(r'//[^\n]*', '', (HERE / 'hand/transfer.rs').read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', (HERE / 'root.pruv').read_text())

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
        r = tuple(len(re.findall(p, body(root, name))) for p in (r'\bwhile ', r'vec_reserve::', r'vec_push::'))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/reservations/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure() if args.only in (None, 'structure') else False
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
