"""LMAP-BT runner: generated cases (boundaries + random) judged by Node on the Lair source at e148099a, hand Rust and
Pruv compared bit-exactly on rs/rust and rs/llvm; mutants of root.pruv; the structure check against hand; perf M/L
against hand (rounds alternate hand / Pruv).
usage: run.py [--only verify|cases|mutants|structure|perf] [--seed N] [--random N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, math, random, re, struct, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'e148099a5d44c5884150c11bc2dd87253b4459cd'
# (file, first line, last line, sha256[:16] of the lines, first line text)
LAIR_LINES = [
    ('src/shared/automation-frame.ts', 5, 6, '40e6ed2a038d7744', 'export const TASK_FRAME_THUMB_WIDTH = 96;'),
    ('src/backend/automation/filter.ts', 4, 57, '776031f8cf6913f7', 'export interface SceneState {'),
]
# KD-1: a non-finite frame count is stored as no count (README).
SPEC_EDITS = [('  state.frames = input.frames;\n',
               '  state.frames = Number.isFinite(input.frames) ? input.frames : undefined;\n')]
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['verify', 'cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=3000)
ap.add_argument('--lair-copy', help='a folder holding the two Lair files at e148099a (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
LLVM_LEFT = re.compile(r'// @LLVM_LEFT_BEGIN.*?// @LLVM_LEFT_END\n', re.S)
VERDICT_SOL = {
    'rust': 'let v = sol::test_verdict(bytes, text_hash, st, scene_has, scene, ex_thumbs, ex_ends, ex_hashes, hash_ends, '
            'scene_set, threshold, watch_text); format!("{} {} {}", v.result, v.reason, bits(v.similarity))',
    'llvm': '"skip".to_string()',
}
g, run = c.configure(WORK)


def bits(x):
    return struct.pack('>d', x).hex()


# ---------------------------------------------------------------- Lair copy (LMAP-O)
def lair_copy():
    src = Path(args.lair_copy) if args.lair_copy else None
    parts = []
    for f, a, b, sha, first in LAIR_LINES:
        if src:
            text = (src / f).read_text()
        else:
            p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
            if p.returncode:
                raise RuntimeError(p.stderr)
            text = p.stdout
        lines = text.split('\n')[a - 1:b]
        block = '\n'.join(lines) + '\n'
        assert lines[0].startswith(first), (f, lines[0])
        assert hashlib.sha256(block.encode()).hexdigest()[:16] == sha, f
        parts.append(block)
    dst = WORK / 'lair'
    dst.mkdir(exist_ok=True)
    body = ''.join(parts)
    (dst / 'filter.mts').write_text(body)
    for old, new in SPEC_EDITS:
        assert body.count(old) == 1, old
        body = body.replace(old, new)
    (dst / 'filter.spec.mts').write_text(body)
    return dst


# ---------------------------------------------------------------- cases
N = 20736
RGB = N // 4 * 3
LIMIT = 79329          # the most R, G, B difference that is still >= .98 on a full thumb


def th(seed=7, aseed=9, ln=N, m=0, d=0, e=0):
    return f'{seed}.{aseed}.{ln}.{m}.{d}.{e}'


def sim_of(m, d, e):
    """similarity of th(s, a, N, m, d, e) against th(s, a2, N) (same RGB seed), as the TS computes it."""
    return 1 - (m * d + e) / (N / 4 * 3 * 255)


def hexs(s):
    return s.encode().hex() if s else '-'


TEXTS = ['', 'a', 'ab', 'abc', '장면', '화면 장면 끝', 'xa', 'aab', 'é', 'é', '🙂x']


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # similarity: empty, unequal, not whole pixels, alpha only, equal, max difference, the .98 edge
    lens = [0, 1, 3, 4, 8, 12, 16, N - 4, N, N + 1, N + 4]
    for la in lens:
        for lb in lens:
            if la == lb or r.random() < 0.3:
                cases.append(f'V {th(ln=la)} {th(1, 2, lb)}')
    for m, d, e in [(0, 0, 0), (0, 0, 1), (1, 1, 0), (LIMIT // 6, 6, 3), (LIMIT // 6, 6, 4), (RGB - 1, 128, 128),
                    (RGB, 128, 0), (RGB // 2, 1, 0)]:
        cases.append(f'V {th()} {th(7, 11, N, m, d, e)}')
        cases.append(f'V {th(7, 11, N, m, d, e)} {th()}')
        cases.append(f'V {th(ln=8)} {th(7, 11, 8, min(m, 6), d, e)}')
    for _ in range(args.random // 3):
        ln = r.choice([4, 8, 4 * r.randint(1, 50), N, r.randint(0, 40)])
        cases.append(f'V {th(r.randint(0, 99), r.randint(0, 99), ln)} '
                     f'{th(r.randint(0, 99) if r.random() < .5 else 7, r.randint(0, 99), r.choice([ln, ln, ln + 4]), r.randint(0, RGB), r.randint(0, 128), r.randint(0, 128))}')
    # testSample: size, excluded (hash rule and .98 rule), scene set / found / threshold, text rule
    thumbs = [th(), th(ln=N - 4), th(ln=0), th(ln=N + 4), th(7, 11, N, LIMIT // 6, 6, 3), th(7, 11, N, LIMIT // 6, 6, 4),
              th(3, 4), th(7, 5, N, RGB, 128, 0)]
    hashes = ['', 'h1', 'h2', 'h12', '해시']

    def t_case(bytes_, thash, stext, st_has, scene_has, scene, ex, scene_set, threshold, wtext):
        exw = ' '.join(f'{t} {hexs(hh)}' for t, hh in ex)
        return (f'T {bytes_} {hexs(thash)} {hexs(stext)} {int(st_has)} {int(scene_has)} {scene} {len(ex)}'
                + (f' {exw}' if ex else '') + f' {int(scene_set)} {bits(threshold)} {hexs(wtext)}')
    edge = sim_of(LIMIT // 6, 6, 3)
    thresholds = [0.0, 0.5, 0.98, 1.0, edge, math.nextafter(edge, 2), math.nextafter(edge, -2), sim_of(1, 1, 0), 1.5]
    for b_ in [th(), th(ln=N - 4), th(ln=0)]:
        for scene_has in (False, True):
            for scene_set in (False, True):
                for wtext in ['', 'ab', '장면']:
                    for scene in [th(), th(7, 11, N, LIMIT // 6, 6, 3), th(ln=4)]:
                        for thr in thresholds:
                            cases.append(t_case(b_, 'h1', r.choice(TEXTS), r.random() < .8, scene_has, scene, [],
                                                scene_set, thr, wtext))
    for ex_t in thumbs:
        for ex_h in hashes:
            for thash in hashes:
                cases.append(t_case(th(), thash, 'abc', True, False, '-', [(th(3, 4), 'h9'), (ex_t, ex_h)], False, 0.5, ''))
    for wt in TEXTS:
        for st in TEXTS:
            for st_has in (True, False):
                cases.append(t_case(th(), 'x', st, st_has, True, th(), [], r.random() < .5, 0.9, wt))
    for _ in range(args.random):
        ex = [(r.choice(thumbs + [th(r.randint(0, 50), 1, N)]), r.choice(hashes)) for _ in range(r.choice([0, 0, 1, 2, 5]))]
        cases.append(t_case(r.choice(thumbs[:6]), r.choice(hashes), r.choice(TEXTS), r.random() < .9, r.random() < .7,
                            r.choice(thumbs), ex, r.random() < .6, r.choice(thresholds + [r.random()]), r.choice(TEXTS)))
    # filterFrame: every previous shape x every input shape, then random
    holds = [0.0, 0.5, 1.0, 2.0, 1.2345, 0.0015, 60.0]
    now0 = 1_764_000_000_000

    def f_case(value, since, outside, failures, frames, unobs, valid, fin, matches, now, mode, hold):
        return (f'F {value} {0 if since is None else 1} {since or 0} {outside} {failures} '
                f'{0 if frames is None else 1} {frames or 0} {unobs} {int(valid)} {fin} {int(matches)} {now} {mode} '
                f'{bits(hold)} {math.ceil(hold * 1000)}')
    for value in (0, 1, 2):
        for since in (None, now0 - 2000, now0 - 1000, now0):
            for frames in (None, 5):
                for unobs in ('U', '0', '1'):
                    for failures in (0, 2):
                        for valid in (True, False):
                            for fin in ('U', 'N', 'I', 'J', '4', '5', '6'):
                                for matches in (True, False):
                                    cases.append(f_case(value, since, r.choice([0, 1, 2]), failures, frames, unobs, valid,
                                                        fin, matches, now0, r.choice([0, 1]), r.choice(holds)))
    for outside in (0, 1, 2, 5):
        for mode in (0, 1):
            for value in (0, 1, 2):
                cases.append(f_case(value, None, outside, 0, 3, 'U', True, '4', False, now0, mode, 1.0))
    for hold in holds:
        for d in (0, 1, 999, 1000, 1234, 1235, 1500, 2000, 60000):
            cases.append(f_case(1, now0 - d, 0, 0, 3, '0', True, '4', True, now0, 0, hold))
    for _ in range(args.random):
        since = r.choice([None, now0 - r.randint(0, 5000)])
        frames = r.choice([None, r.randint(0, 20)])
        cases.append(f_case(r.randint(0, 2), since, r.randint(0, 4), r.randint(0, 4), frames, r.choice('U01'),
                            r.random() < .85, r.choice(['U', 'N', 'I', str(r.randint(0, 22))]), r.random() < .6,
                            now0, r.randint(0, 1), r.choice(holds + [r.uniform(0, 60)])))
    return cases


def known(line):
    """KD-1: a non-finite frame count (NaN / ±Infinity) reaches the stored state."""
    w = line.split(' ')
    return 'KD-1' if w[0] == 'F' and w[10] in ('N', 'I', 'J') else None


def build(backend, src, tag, verify=False):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    text = src.read_text()
    if backend == 'llvm':
        text = LLVM_LEFT.sub('', text)
    cut = out / 'root.pruv'
    cut.write_text(text)
    (out / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    flags = ['--manifest', str(out / 'pruv.json')] + ([] if verify else ['--no-verify'])
    built = g.compile_pruv('rs', str(cut), str(out), backend, flags)
    if built['rc']:
        return None, built['errors'] or built['stderr']
    if verify:
        return True, None
    extra = []
    if built['ll']:
        extra, err = g.build_llvm_objects(built['ll'], 'scenefilter', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'scenefilter.rs')).replace('@VERDICT_SOL@', VERDICT_SOL[backend]))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.txt').write_text('\n'.join(cases) + '\n')
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.txt')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = [l.split('\t') for l in p.stdout.splitlines()]
    assert len(expect) == len(cases)
    return cases, expect


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    diffs, kd, unexplained_spec, skipped = [], {}, 0, 0
    for line, (t, s), out in zip(cases, expect, got):
        hv, pv = out.split('|')
        why = known(line)
        if t != s:
            if why:
                kd[why] = kd.get(why, 0) + 1
            else:
                unexplained_spec += 1
        want = s if why else t
        if pv == 'skip':
            skipped += 1
        for lane, v in (('hand', hv), ('pruv', pv)):
            if lane == 'pruv' and v == 'skip':
                continue
            if lane in lanes and v != want:
                diffs.append((lane, line[:160], want, v))
    return (diffs, kd, unexplained_spec, skipped), None


def run_verify():
    for _, backend in c.PAIRS:
        ok, err = build(backend, HERE / 'root.pruv', f'verify_{backend}', verify=True)
        if ok:
            print(f'rs/{backend}: verified', flush=True); continue
        if not isinstance(err, list):
            print(f'rs/{backend}: compile failed: {str(err)[:1500]}', flush=True); continue
        by = {}
        for e in err:
            m = re.search(r'in crate::(\w+)', e.get('message', ''))
            key = (e.get('code'), m.group(1) if m else '?')
            by[key] = by.get(key, 0) + 1
        print(f'rs/{backend}: {len(err)} obligations not proved: ' + ', '.join(f'{f} {code} x{n}' for (code, f), n in sorted(by.items(), key=lambda kv: kv[0][1])), flush=True)
        (WORK / f'verify_{backend}.json').write_text(json.dumps(err, indent=1))


def run_cases(cases, expect):
    failed = False
    for _, backend in c.PAIRS:
        try:
            exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        except RuntimeError as e:
            print(f'rs/{backend}: build failed: {str(e)[:1500]}'); failed = True; continue
        if err:
            print(f'rs/{backend}: compile failed: {str(err)[:1500]}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd, us, skipped = res
        by = {}
        for _, line, _, _ in diffs:
            by[line[0]] = by.get(line[0], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; '
              f'TS vs spec differences: KD {kd}, unexplained {us}; Pruv cases left (LMAPBT-G1): {skipped}', flush=True)
        for d in diffs[:10]:
            print('  DIFF', d)
        failed |= bool(diffs) or bool(us)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('sim_alpha_in', 'difference = difference + (d0 + d1 + d2);', 'difference = difference + (d0 + d1);'),
    ('sim_no_pixel_check', 'if n == 0 || n != len(b) || n % 4 != 0 {', 'if n == 0 || n != len(b) {'),
    ('sim_denominator', 'f64(n / 4 * 3 * 255)', 'f64(n / 4 * 4 * 255)'),
    ('size_lt', 'if len(bytes) != thumb_bytes() {', 'if len(bytes) < thumb_bytes() {'),
    ('excluded_gt', '>= 0.98 {', '> 0.98 {'),
    ('hash_empty_matches', 'if (len(text_hash) != 0 && h1 - h0', 'if (h1 - h0'),
    ('hash_prefix', 'h1 - h0 == len(text_hash) && eq_range', 'h1 - h0 >= len(text_hash) && eq_range'),
    ('scene_unset_text', 'if !scene_set && len(watch_text) == 0 {', 'if !scene_set {'),
    ('threshold_le', 'score < threshold', 'score <= threshold'),
    ('scene_missing', 'if scene_set && (!scene_has || score < threshold) {', 'if scene_set && (score < threshold) {'),
    ('includes_last', 'let last: i64 = len(hay) - len(nd);', 'let last: i64 = len(hay) - len(nd) - 1;'),
    ('frames_lt', 'frames <= state.frames);', 'frames < state.frames);'),
    ('failures_2', 'if state.failures >= 3 {', 'if state.failures >= 2 {'),
    ('unobservable_keeps', 'state = initial_scene_state();', 'state.outside = 0;'),
    ('each_outside_1', '(mode == 1 && state.outside >= 2)', '(mode == 1 && state.outside >= 1)'),
    ('hold_le', 'if now - state.since < hold_ms {', 'if now - state.since <= hold_ms {'),
    ('outside_keeps_since', '    state.since_has = false;\n    state.since = 0;\n    state.outside = state.outside + 1;',
     '    state.outside = state.outside + 1;'),
    ('in_recaptures', '  if state.value == 0 {\n    return FrameStep', '  if state.value == 3 {\n    return FrameStep'),
]


# Equivalent on the domain: only a 20,736-byte excluded thumb compares above 0 (bytes passed the size check), and no
# difference count x in 0..3,966,480 gives 1 - x / 3,966,480 == .98 exactly, so >= and > agree (checked here).
EQUIVALENT = {'excluded_gt': lambda: not any(1 - x / (N / 4 * 3 * 255) == .98 for x in range(N // 4 * 3 * 255 + 1))}


def run_mutants(cases, expect):
    src = (HERE / 'root.pruv').read_text()
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        (mdir / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
            if status == 'SURVIVED' and name in EQUIVALENT and EQUIVALENT[name]():
                status = 'equivalent (no thumb reaches exactly .98)'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure: same functions in the same order
def run_structure():
    pruv = re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hand = [f for f in re.findall(r'^(?:pub )?fn (\w+)', (HERE / 'hand' / 'scenefilter.rs').read_text(), re.M)]
    pstructs = re.findall(r'^pub struct (\w+)', (HERE / 'root.pruv').read_text(), re.M)
    hstructs = re.findall(r'^pub struct (\w+)', (HERE / 'hand' / 'scenefilter.rs').read_text(), re.M)
    # the hand's find_byte is the memchr wrapper the Pruv builtin find_byte stands for
    hand = [f for f in hand if f != 'find_byte']
    diff = [x for x in (set(pruv) ^ set(hand))] + ([] if pruv == hand else ['order'])
    diff += [x for x in set(pstructs) ^ set(hstructs)]
    print(f'structure: pruv fns {pruv}; hand fns {hand}; structs {pstructs}/{hstructs}; differences {len(diff)} {diff}')
    return bool(diff)


# ---------------------------------------------------------------- perf (Mac only, PC remeasure owed)
# (cell, rounds, reps per round, similarity thumbs, frames): M repeats its single item 1000 times per round (timer grain)
CELLS = [('M', 501, 1000, 1, 1), ('L', 31, 1, 1000, 100000)]


def run_perf():
    for _, backend in c.PAIRS:
        try:
            exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        except RuntimeError as e:
            print(f'rs/{backend}: build failed: {str(e)[:800]}'); continue
        if err:
            print(f'rs/{backend}: compile failed: {str(err)[:800]}'); continue
        print(f'\nrs/{backend} perf, Mac only, PC remeasure owed (median ns; hand / Pruv rounds alternate; ratio = Pruv / hand)')
        for cell, rounds, reps, ns, nf in CELLS:
            p = subprocess.run([str(exe), 'perf', str(rounds), str(reps), str(ns), str(nf)], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'  perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            for name in ('similarity', 'filter_frame'):
                h, s = rows[name + '_hand'], rows[name + '_pruv']
                print(f"  {cell} {name:<12} n={s['n']:<7} rounds={rounds:<5} pruv {s['median_ns']:>11.1f} hand {h['median_ns']:>11.1f} "
                      f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if s['check'] == h['check'] else '  CHECK DIFFERS'}", flush=True)


failed = False
if args.only in (None, 'structure'):
    failed |= run_structure()
if args.only in (None, 'verify'):
    run_verify()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
