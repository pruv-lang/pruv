"""LMAP-J runner: generated cases (boundaries + random) judged by Node on the Lair sources at 657ef63e, hand Rust and
Pruv compared on rs/rust and rs/llvm; mutants of root.pruv; a small perf cell (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '657ef63e'
LAIR_FILES = ['src/desktop/transfer/settings-compare.ts', 'src/desktop/targets/window-registry.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--sizes', default='10000,1000000', help='perf n for the M and L cells')
ap.add_argument('--lair-copy', help='a folder holding the two LAIR_FILES at LAIR_COMMIT (for lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
FLAGS = ['--manifest', str(HERE / 'pruv.json')]

# The settings file's one value import pulls the backend store; the judge never reaches sameValue (no snapshot rows).
KEYS_IMPORT = "import { sameValue } from '../../backend/settings-compare/keys';"
KEYS_STUB = "const sameValue = (_a: unknown, _b: unknown): boolean => { throw new Error('sameValue is not judged'); };"
# KD-1 (README.md): a self-replacing activate leaves an `order` rank for a contents that has no entry any more.
KD1_OLD = '    if (rank !== undefined) order.set(ctx.contentsId, rank);'
KD1_NEW = '    if (rank !== undefined && entries.has(ctx.contentsId)) order.set(ctx.contentsId, rank);'


# ---------------------------------------------------------------- cases
def lair_copy():
    """The two files as of LAIR_COMMIT (git show, or --lair-copy), the keys import stubbed, plus spec/ with KD-1 fixed."""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    for f in LAIR_FILES:
        if args.lair_copy:
            text = (Path(args.lair_copy) / f).read_text()
        else:
            p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True, check=True)
            text = p.stdout
        if f.endswith('settings-compare.ts'):
            assert text.count(KEYS_IMPORT) == 1
            text = text.replace(KEYS_IMPORT, KEYS_STUB)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(text)
        if f.endswith('window-registry.ts'):
            assert text.count(KD1_OLD) == 1
            (dst / 'spec').mkdir(exist_ok=True)
            (dst / 'spec/window-registry.ts').write_text(text.replace(KD1_OLD, KD1_NEW))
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


def hx(s):
    return '-' if not s else s.encode().hex()


def joined(words):
    text, ends = '', []
    for w in words:
        text += w
        ends.append(str(len(text.encode())))
    return text, ','.join(ends) or '-'


def harness_line(cs):
    if cs['p'] == 'S':
        text, ends = joined(cs['features'] or [])
        return ' '.join(['S', str(int(cs['local'])), str(int(cs['present'])), hx(cs['phase']), hx(text), ends,
                         hx(cs['permission'] or ''), str(int(cs['participant']))])
    if cs['p'] == 'E':
        return f"E {hx(cs['app'] or '')} {cs['serr']}"
    ev = cs['events']
    text, ends = joined([e['s'] for e in ev])
    col = lambda k: ','.join(str(e[k]) for e in ev) or '-'
    return ' '.join(['R', col('op'), col('a'), col('b'), col('c'), col('d'), hx(text), ends])


def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, FLAGS)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'transfer', str(out))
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
    ('phase_any', '  if !present || !same(phase, "connected") {\n    return Err(SettingsError::PeerOffline);',
     '  if !present {\n    return Err(SettingsError::PeerOffline);'),
    ('feature_skip', '  if !includes(features, "settings-compare") {\n    return Err(SettingsError::PeerOutdated);',
     '  if len(features) == 0 {\n    return Err(SettingsError::PeerOutdated);'),
    ('participant_ok', '  if !same(permission, "full") || participant {', '  if !same(permission, "full") {'),
    ('local_peer', '  if local {\n    return Err(SettingsError::PeerOffline);\n  }\n', ''),
    ('includes_last', '    if same(vec_get::<String>(list, i), value) {\n      return true;\n    }\n    i = i + 1;',
     '    if same(vec_get::<String>(list, i), value) && i + 1 == len(list) {\n      return true;\n    }\n    i = i + 1;'),
    ('error_order', '  match settings_error {\n    Some(e) => { return e; }', '  match settings_error {\n    Some(e) => { return SettingsError::Failed; }'),
    ('denied_code', '  if same(app_code, "remote-denied") {\n    return SettingsError::Denied;',
     '  if same(app_code, "remote-denied") {\n    return SettingsError::Failed;'),
    ('focus_strict', '      reg.sequence = reg.sequence + 1;\n      let next: i64 = reg.sequence;',
     '      let next: i64 = reg.sequence;'),
    ('tie_last', 'vec_get::<Entry>(reg.entries, i).rank > best_rank {', 'vec_get::<Entry>(reg.entries, i).rank >= best_rank {'),
    ('no_inherit', '        if let Some(v) = rank { e.rank = v; }\n', ''),
    ('keep_replaced', '      if vec_get::<Entry>(reg.entries, j).page_id == r.page_id {\n        remove(inout reg, r.contents_id);\n      }\n', ''),
    ('staged_listed', '    if wanted && !vec_get::<Entry>(reg.entries, i).staged && ', '    if wanted && '),
    ('readd_keeps', '  remove(inout reg, contents_id);\n  reg.sequence = reg.sequence + 1;', '  reg.sequence = reg.sequence + 1;'),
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


# ---------------------------------------------------------------- perf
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
        print(f'\nrs/{backend} perf (median ns over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in sorted(rows.items(), key=lambda kv: (kv[0][1], kv[0][0])):
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<12} n={n:<8} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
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
