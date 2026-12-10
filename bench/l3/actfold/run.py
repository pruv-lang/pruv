"""LMAP-DW / LMAP-ABQ differential gate: Node judges cases on the Lair source at the pinned commit; hand Rust and Pruv
are compared on rs/rust and rs/llvm; mutants of root.pruv; a structure check; an optional perf smoke.
usage: run.py [--only structure|cases|mutants|perf] [--seed N] [--random N] [--perf] [--rounds N] [--lair-copy DIR]"""
import argparse
import hashlib
import importlib.util
import json
import os
import random
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tempfile

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
HAND = HERE / "hand/actfold.rs"
ROOT = HERE / "root.pruv"
COMPILER = HERE.parents[2] / "pruvc-rs/target/release/pruvc"
LAIR = Path(os.environ.get("LAIR_REPO", str(Path.home() / "Projects/lair")))
LAIR_COMMIT = 'dc75b4738'

# Judged Lair files and the names judged in them:
#   src/backend/delegation-activity.ts: ActivityEvent, ActivityHooks, attachActivity, DelegationActivityTracker,
#     createDelegationActivity
#   src/shared/delegation-types.ts: DELEGATION_ACTIVITY_MAX, DELEGATION_ACTIVITY_TARGET_MAX,
#     DELEGATION_ACTIVITY_OUTPUT_MAX, DelegationActivity, DelegationActivitySummary, DelegationProgress
#   src/shared/schedule-lists.ts: WORKER_ACTIVITY_KINDS, WORKER_ACTIVITY_STATES, WorkerActivityKind, WorkerActivityState
# (path, first line, last line, sha256 of those lines joined by '\n'): asserted before the judge runs.
SRC = "src/backend/delegation-activity.ts"
TYPES = "src/shared/delegation-types.ts"
LISTS = "src/shared/schedule-lists.ts"
IMPORTS = (SRC, 3, 5, "36111738faf8222dcb2b7065fe6995b6c28dce145ddf014d275a65287aaf221a")
BODY = (SRC, 6, 141, "1230006b9cb3793b783998f5b9df74576e5981372b9e6b7e24f745f54653f3c8")
LIMITS = (TYPES, 66, 68, "923f2cbbff9deb6aff7db51078feb82da7bd6791664df60fd08591943a480a45")
KIND_LIST = (LISTS, 19, 19, "ee9b1be56c4381f5d7f8d9130b51f7cb543578e190e3b81ab17a59b1f7e458f8")
STATE_LIST = (LISTS, 20, 20, "08ed657f44f11fd64d052a04784a999f14b351ce5607714a64380a899cca878c")
RANGES = [IMPORTS, BODY, LIMITS, KIND_LIST, STATE_LIST]

# Host-side text (not Lair lines): the two cut helpers for the C cases and the port's rule on them
# (README.md "Intent / bug / accident", KD-1); KD1 names the slice calls the spec copy replaces.
# the cuts as written (for the C cases) and the port's rule (README.md "Intent / bug / accident", KD-1)
CUT_TS = ('export const headCut = (t: string, n: number): string => t.slice(0, n);\n'
          'export const tailCut = (t: string, n: number): string => t.slice(-n);\n')
CUT_SPEC = ('export function headCut(t: string, n: number): string { const r = t.slice(0, n); const c = r.charCodeAt(r.length - 1);\n'
            '  return r.length < t.length && c >= 0xd800 && c < 0xdc00 ? r.slice(0, -1) : r; }\n'
            'export function tailCut(t: string, n: number): string { const r = t.slice(-n); const c = r.charCodeAt(0);\n'
            '  return r.length < t.length && c >= 0xdc00 && c < 0xe000 ? r.slice(1) : r; }\n')
KD1 = [('item.title.slice(0, 200)', 'headCut(item.title, 200)', 1), ('item.title.slice(0, 100)', 'headCut(item.title, 100)', 1),
       ('item.target.slice(0, DELEGATION_ACTIVITY_TARGET_MAX)', 'headCut(item.target, DELEGATION_ACTIVITY_TARGET_MAX)', 2),
       ('item.outputTail.slice(-DELEGATION_ACTIVITY_OUTPUT_MAX)', 'tailCut(item.outputTail, DELEGATION_ACTIVITY_OUTPUT_MAX)', 2)]


def command(*args, allowed=(0,)):
    result = subprocess.run(list(map(str, args)), capture_output=True, timeout=1800)
    if result.returncode not in allowed:
        details = (result.stdout + result.stderr).decode(errors="replace")
        raise RuntimeError(f"{args[0]} exited {result.returncode}\n{details}")
    return result


def lair_copy(work, given):
    """The pinned sources (from --lair-copy or git), every judged range checked by number and sha256; writes the
    judge's activity.ts (the constant lines without `export`, then the body) and spec.ts (KD-1) into work/judge."""
    source = given.resolve() if given else work / "lair"
    if not given:
        for path in dict.fromkeys(r[0] for r in RANGES):
            (source / path).parent.mkdir(parents=True, exist_ok=True)
            (source / path).write_bytes(command("git", "-C", LAIR, "show", f"{LAIR_COMMIT}:{path}").stdout)
    text = {}
    for key in RANGES:
        path, first, last, digest = key
        lines = (source / path).read_text(encoding="utf-8").split("\n")
        text[key] = "\n".join(lines[first - 1:last])
        got = hashlib.sha256(text[key].encode()).hexdigest()
        if got != digest:
            raise RuntimeError(f"{path} {first}-{last}: sha256 {got} differs from the pin")
    consts = [line.removeprefix("export ") for key in (LIMITS, KIND_LIST, STATE_LIST) for line in text[key].split("\n")]
    ts = "\n".join(consts) + "\n" + text[BODY] + "\n"
    out = work / "judge"
    out.mkdir()
    (out / "activity.ts").write_text(ts + CUT_TS, encoding="utf-8")
    for old, new, n in KD1:
        if ts.count(old) != n:
            raise RuntimeError(f"KD-1 anchor count differs: {old}")
        ts = ts.replace(old, new)
    (out / "spec.ts").write_text(ts + CUT_SPEC, encoding="utf-8")
    check_orders(text[KIND_LIST], text[STATE_LIST])
    return out


# ---------------------------------------------------------------- cases
KINDS = ['read', 'search', 'list', 'command', 'web', 'edit', 'other']
STATES = ['started', 'ok', 'error', 'unknown']
PIECES = ['a', 'Z', ' ', '/', 'é', '한', '😀', '𝄞', 'ß']


def text(r, units):
    """a text of about `units` UTF-16 units, mixed widths (1-4 UTF-8 bytes, astral = 2 units)."""
    out, u = [], 0
    w = r.random()
    while u < units:
        p = r.choice(PIECES) if w < 0.6 else ('😀' if w < 0.8 else 'a')
        out.append(p)
        u += 2 if ord(p) > 0xffff else 1
    return ''.join(out)


def boundary_text(r, units):
    """a text that puts an astral char across `units` (or ends just before / after it)."""
    k = r.choice([-2, -1, 0, 1])
    pre = ''.join(r.choice(['a', 'é', '한']) for _ in range(max(units + k, 0)))
    return pre + '😀' + ''.join(r.choice(['a', '😀', '한']) for _ in range(r.randint(0, 4)))


def boundary_tail(r, units):
    k = r.choice([-2, -1, 0, 1])
    return ''.join(r.choice(['a', '😀', '한']) for _ in range(r.randint(0, 4))) + '😀' + \
        ''.join(r.choice(['a', 'é', '한']) for _ in range(max(units + k, 0)))


def cut_cases(r):
    cs = []
    fixed = ['', 'a', '😀', 'a😀', '😀a', '😀😀', 'é', '한', 'ab한😀cd', '𝄞' * 3]
    for u in (1, 2, 3, 4, 100, 200, 500, 600):
        for t in fixed:
            cs.append({'p': 'C', 'units': u, 'text': t})
        for _ in range(20):
            cs.append({'p': 'C', 'units': u, 'text': boundary_text(r, u)})
            cs.append({'p': 'C', 'units': u, 'text': boundary_tail(r, u)})
            cs.append({'p': 'C', 'units': u, 'text': text(r, r.randint(max(u - 3, 0), u + 3))})
    return cs


def r_event(r, pool, k_titles=True):
    e = {'id': r.choice(pool)}
    k = r.random()
    e['title'] = '' if k < 0.05 else boundary_text(r, r.choice([100, 200])) if k < 0.3 else text(r, r.randint(1, 30))
    if r.random() < 0.8:
        e['kind'] = r.choice(KINDS)
    if r.random() < 0.85:
        e['state'] = r.choices(STATES, [4, 3, 1, 1])[0]
    k = r.random()
    if k < 0.5:
        e['tool'] = r.choice(['Read', 'Bash', 'web_search', '', '도구'])
    k = r.random()
    if k < 0.2:
        e['target'] = ''
    elif k < 0.5:
        e['target'] = boundary_text(r, 500) if r.random() < 0.4 else text(r, r.randint(1, 40))
    if r.random() < 0.3:
        e['exitCode'] = r.choice([0, 1, 2, 127, -1, 255])
    k = r.random()
    if k < 0.15:
        e['outputTail'] = ''
    elif k < 0.45:
        e['outputTail'] = boundary_tail(r, 600) if r.random() < 0.4 else text(r, r.randint(1, 50))
    if r.random() < 0.15:
        e['outputTruncated'] = True
    return e


def gen_fold(r):
    n = r.choice([0, 1, 2, 3, 4, 5, 6, 8, 10, 12])
    pool = [f'c{i}' for i in range(r.choice([1, 2, 3, 5, 8]))] + (['', '😀id'] if r.random() < 0.2 else [])
    return {'p': 'F', 'dropped': int(r.random() < 0.1), 'events': [r_event(r, pool) for _ in range(n)]}


def edge_folds(r):
    E = []
    ev = lambda i, **kw: {'id': i, 'title': f't{i}', **kw}
    add = lambda events, dropped=0: E.append({'p': 'F', 'dropped': dropped, 'events': events})
    add([])
    add([], 1)
    add([ev('a')], 1)
    # state merge: started -> ok, ok -> started (stays ok), unknown -> started (stays unknown), started -> started,
    # error -> ok, no state (keeps), kind change and no kind (keeps)
    for s0, s1 in [('started', 'ok'), ('ok', 'started'), (None, 'started'), ('started', 'started'), ('error', 'ok'),
                   ('started', None), ('unknown', 'error')]:
        e0 = ev('a', kind='read', **({'state': s0} if s0 else {}))
        e1 = ev('a', **({'state': s1} if s1 else {}))
        add([e0, e1, ev('b', kind='edit', state='started'), ev('b', kind='command', state='error')])
    # tool merge: '' tool kept, later '' does not replace; empty title; title cut at 100 / 200 over an astral char
    add([ev('a', tool=''), ev('a', tool='', target='', outputTail=''), ev('a', tool='X', exitCode=0), ev('a', exitCode=3)])
    add([{'id': 'x', 'title': ''}, {'id': 'y', 'title': 'a' * 99 + '😀b'}, {'id': 'z', 'title': 'a' * 199 + '😀'}])
    add([{'id': 'y', 'title': 'a' * 199 + '😀'}, {'id': 'y', 'title': 'other'}])
    # last: set by the last new id only, a later duplicate does not move it; an empty last title drops `last`
    add([ev('a'), ev('b'), ev('a', state='ok')])
    add([ev('a'), {'id': 'b', 'title': ''}, ev('a', state='ok')])
    # the 300-detail cap: 299 / 300 / 301 ids, events for kept and not-kept ids after the cap
    for m in (299, 300, 301, 305):
        events = [ev(f'i{i}', kind=KINDS[i % 7], state='started') for i in range(m)]
        events += [ev(f'i{i}', state=STATES[i % 4], kind=KINDS[(i + 1) % 7], tool='T', target='tg', exitCode=i,
                      outputTail='o' + '😀' * 300, outputTruncated=True) for i in (0, 1, 298, 299, 300, 303) if i < m]
        add(events)
    # SEEN_MAX: 9,999 / 10,000 / 10,001 / 10,003 ids, events after the cap for an ignored id (again ignored), a kept id
    # and a counted id past the details
    for m in (9_999, 10_000, 10_001, 10_003):
        events = [{'id': f'u{i}', 'title': 't', 'state': 'started', **({'kind': KINDS[i % 7]} if i % 3 else {})}
                  for i in range(m)]
        events += [{'id': i, 'title': 'late', 'state': 'ok', 'kind': 'web'} for i in ('u0', 'u500', 'u9999', 'u10000', 'new')]
        add(events, int(m == 10_003))
    return E


def fixed_cases():
    """the named boundaries, apart from the generated sets"""
    F = []
    ev = lambda i, **kw: {'id': i, 'title': f't{i}', **kw}
    add = lambda events, dropped=0: F.append({'p': 'F', 'dropped': dropped, 'events': events})
    add([])
    add([], 1)
    for k in KINDS:
        add([ev('a', kind=k, state='ok')])
    for s in STATES:
        add([ev('a', kind='read', state=s)])
    add([ev('a', state='ok')])
    add([ev('a', kind='read')])
    for s0, s1 in [('started', 'ok'), ('started', 'error'), ('started', 'unknown'), ('ok', 'started'),
                   ('unknown', 'started')]:
        add([ev('a', kind='read', state=s0), ev('a', state=s1)])
    add([ev('a', kind='read', state='started'), ev('a', kind='edit')])
    for m in (299, 300, 301, 9_999, 10_000, 10_001):
        add([{'id': f'd{i}', 'title': 't', 'kind': 'read', 'state': 'ok'} for i in range(m)])
    for t in ('', 'a' * 100, 'a' * 101, 'a' * 99 + '\U0001F600', '\U0001F600' + 'a' * 99):
        F.append({'p': 'C', 'units': 100, 'text': t})
    for total in (0, 1):
        for kept in (0, 1):
            F.append({'p': 'A', 'total': total, 'kept': kept})
    return F


def gen_cases(seed, count):
    r = random.Random(seed)
    cases = cut_cases(r)
    cases += edge_folds(r)
    cases += [gen_fold(r) for _ in range(count)]
    return cases


# ---------------------------------------------------------------- harness lines (README.md "Entries")
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def lst(xs):
    return ','.join(xs) if xs else '_'


def harness_line(cs):
    if cs['p'] == 'A':
        return f"A {cs['total']} {cs['kept']}"
    if cs['p'] == 'C':
        return f"C {cs['units']} {hx(cs['text'])}"
    E = cs['events']
    cols = [[hx(e['id']) for e in E], [hx(e['title']) for e in E],
            [str(int('kind' in e)) for e in E], [str(KINDS.index(e['kind'])) if 'kind' in e else '0' for e in E],
            [str(int('state' in e)) for e in E], [str(STATES.index(e['state'])) if 'state' in e else '0' for e in E],
            [str(int('tool' in e)) for e in E], [hx(e.get('tool', '')) for e in E], [hx(e.get('target', '')) for e in E],
            [str(int('exitCode' in e)) for e in E], [str(e.get('exitCode', 0)) for e in E],
            [hx(e.get('outputTail', '')) for e in E], [str(int(bool(e.get('outputTruncated')))) for e in E]]
    return ' '.join(['F', str(cs['dropped'])] + [lst(x) for x in cols])


def judged_cases(work, copy, seed, count):
    fixed = fixed_cases()
    cases = fixed + gen_cases(seed, count)
    (work / "cases.json").write_text(json.dumps(cases))
    out = command(os.getenv("NODE", "node"), HERE / "judge.mjs", copy, work / "cases.json").stdout.decode()
    expect = [e.split("\t") for e in out.split("\n")[:-1]]
    if len(expect) != len(cases):
        raise RuntimeError(f"judge answered {len(expect)} of {len(cases)} cases")
    (work / "cases.txt").write_text("\n".join(harness_line(cs) for cs in cases) + "\n")
    kinds = {}
    for cs in cases:
        kinds[cs["p"]] = kinds.get(cs["p"], 0) + 1
    events = sum(len(cs["events"]) for cs in cases if cs["p"] == "F")
    print(f"judged: {len(cases)} cases ({len(fixed)} fixed) {kinds}; {events} events in F cases", flush=True)
    return cases, expect


def compare(exe, wire, cases, expect, lanes=("hand", "pruv")):
    """-> (differences, KD-1 counts); None when the runner fails"""
    p = subprocess.run([str(exe), "cases", str(wire)], capture_output=True, text=True, timeout=1800)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split("\n")[:-1]
    if len(got) != len(cases):
        raise RuntimeError(f"runner answered {len(got)} of {len(cases)} cases")
    diffs, kd = [], {}
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split("\t")
        if ts != want:
            kd[f"KD-1 {cs['p']}"] = kd.get(f"KD-1 {cs['p']}", 0) + 1
        for lane, v in (("hand", h), ("pruv", s)):
            if lane in lanes and v != want:
                diffs.append((lane, cs, want, v))
    return (diffs, kd), None


# name -> edits of root.pruv, each (text that occurs once, replacement)
MUTANTS = (
    ("seen_cap", (("        if len(slots) >= seen_max() {\n", "        if len(slots) > seen_max() {\n"),)),
    ("detail_cap_le", (("          if slot < activity_max() {\n            seen = vec_push::<Seen>(move seen, Seen::Kept(slot));\n          } else {\n            capped = true;\n",
                        "          if slot <= activity_max() {\n            seen = vec_push::<Seen>(move seen, Seen::Kept(slot));\n          } else {\n            capped = true;\n"),)),
    ("no_cap_flag", (("          } else {\n            capped = true;\n            seen = vec_push::<Seen>(move seen, Seen::NoDetail);",
                      "          } else {\n            seen = vec_push::<Seen>(move seen, Seen::NoDetail);"),)),
    ("default_state", (("let mut s: State = State::Unknown;", "let mut s: State = State::Started;"),)),
    ("no_started_guard", (("if v != State::Started || old_state == State::Started {", "if true {"),)),
    ("kind_no_move", (("              kinds[from] = kind_from - 1;\n", ""),)),
    ("dup_counts_tool", (("          if s != old_state {\n", "          tools = tools + 1;\n          if s != old_state {\n"),)),
    ("last_on_dup", (("          let mut k: Kind = old_kind;\n", "          let mut k: Kind = old_kind;\n          last = Some(i);\n"),)),
    ("unconfirmed", (("unconfirmed: vec_get::<usize>(states, 0) + vec_get::<usize>(states, 3)",
                      "unconfirmed: vec_get::<usize>(states, 3)"),)),
    ("width_astral", (("  if c >= 240 {\n    w = 2;", "  if c >= 248 {\n    w = 2;"),)),
    ("head_ge", (("      if u + w > units {\n        return i;", "      if u + w >= units {\n        return i;"),)),
    ("tail_start", (("      start = i;\n", "      start = i + 1;\n"),)),
    ("attach_kept", (("  if kept > 0 {\n    return Attach::Details;", "  if kept > 1 {\n    return Attach::Details;"),)),
    ("ignored_not_capped", (("          capped = true;\n          seen = vec_push::<Seen>(move seen, Seen::Ignored);",
                             "          seen = vec_push::<Seen>(move seen, Seen::Ignored);"),)),
)


def types_of(source):
    """(kind, name, members): struct fields with their types, enum variants with their payload types."""
    out = []
    for kind, name, body in re.findall(r"^(?:pub )?(struct|enum) (\w+) \{(.*?)\}", source, re.M | re.S):
        body = re.sub(r"\(([^)]*)\)", lambda m: "(" + re.sub(r"\w+: ", "", m[1]) + ")", body)
        out.append((kind, name, tuple(m.strip().removeprefix("pub ") for m in body.split(",") if m.strip())))
    return out


def flatten_summary(types):
    """the one forced difference: Pruv's Fold carries the hand's Summary fields flat (LMAPPLAN110-G2)"""
    summary = next(m for k, n, m in types if (k, n) == ("struct", "Summary"))
    out = []
    for kind, name, members in types:
        if (kind, name) == ("struct", "Summary"):
            continue
        if name == "Fold":
            at = members.index("summary: Summary")
            members = members[:at] + summary + members[at + 1:]
        out.append((kind, name, members))
    return out, len(summary)


def fns_of(source, pruv):
    """(visibility, name, params, result, body form) per fn; contracts are Pruv-only text. The hand's `&[T]` is
    Pruv's read `Vec<T>` parameter."""
    if pruv:
        source = re.sub(r"^ +(?:ensures|requires|invariant|decreases) .*\n", "", source, flags=re.M)
    out = []
    for public, name, params, result, body in re.findall(
            r"^(pub )?fn (\w+)\((.*?)\) -> ([^\n{]+?)\s*\{(.*?)^\}", source, re.M | re.S):
        params = re.sub(r"\[(\w+)\]", r"Vec<\1>", params.replace("&", ""))
        form = tuple(len(re.findall(p, body)) for p in (
            r"\bwhile\b", r"\bif\b", r"\bmatch\b", r"=>", r"\breturn\b", r"&&", r"\|\|", r"\.push\(|vec_push",
            r"\.insert\(|map_insert"))
        out.append((public, name, params, result.removesuffix(" ! alloc"), form))
    return out


def check_structure():
    """root.pruv against the hand: the same types (Summary flattened) and fns (visibility, signatures, `&` aside) in
    file order, and per fn the same count of loops, ifs, matches, arms, returns, && / ||, pushes and map inserts."""
    hand = re.sub(r"(?m)^[ \t]*(?://|#!?\[).*\n", "", HAND.read_text())
    root = re.sub(r"(?m)^[ \t]*//.*\n", "", ROOT.read_text())
    differences = 0
    counts = []
    hand_types, flattened = flatten_summary(types_of(hand))
    for label, h, p in (("types", hand_types, types_of(root)), ("fns", fns_of(hand, False), fns_of(root, True))):
        counts.append(len(h))
        for index in range(max(len(h), len(p))):
            a = h[index] if index < len(h) else None
            b = p[index] if index < len(p) else None
            if a != b:
                differences += 1
                print(f"{label} differ: hand {a}\n  root {b}")
    declared = len(re.findall(r"^(?:pub )?fn ", hand, re.M))
    if counts != [7, declared]:
        differences += 1
        print(f"parser read {counts[0]} of 7 types, {counts[1]} of {declared} fns")
    print(f"structure diff vs hand: {differences} ({counts[0]} types, {counts[1]} fns; "
          f"{flattened} Summary fields flat in Fold, LMAPPLAN110-G2)", flush=True)
    return differences == 0


def check_orders(kind_line, state_line):
    for name, line in (("Kind", kind_line), ("State", state_line)):
        lair = [w.capitalize() for w in re.findall(r"'(\w+)'", line)]
        ours = next(m for k, n, m in types_of(HAND.read_text()) if n == name)
        if list(ours) != lair:
            raise RuntimeError(f"{name} order {list(ours)} differs from Lair {lair}")


def mutate(original, changes):
    for old, new in changes:
        if original.count(old) != 1:
            raise RuntimeError(f"nonunique mutation anchor: {old}")
        original = original.replace(old, new, 1)
    return original


def perf(exe, label, rounds):
    print(label + "\n" + command(exe, "perf", rounds).stdout.decode(), end="", flush=True)
    for cell in range(3):
        row = []
        for lane in ("pruv", "hand"):
            p = subprocess.Popen([str(exe), "mem", str(cell), lane], stdout=subprocess.PIPE, text=True)
            name, allocs, peak = p.stdout.read().split()
            _, status, usage = os.wait4(p.pid, 0)
            p.returncode = os.waitstatus_to_exitcode(status)
            if p.returncode:
                raise RuntimeError(f"mem {cell} {lane} exited {p.returncode}")
            rss = usage.ru_maxrss // 1024 if sys.platform == "darwin" else usage.ru_maxrss
            row.append((allocs, peak, rss))
        (pa, pp, pr), (ha, hp, hr) = row
        print(f"memory {name.replace('_', ' ')}: allocs {pa}/{ha} peak heap {pp}/{hp} max RSS KB {pr}/{hr} (pruv/hand)",
              flush=True)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--only", choices=["structure", "cases", "mutants", "perf"])
    parser.add_argument("--lair-copy", type=Path)
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--random", type=int, default=3000)
    parser.add_argument("--perf", action="store_true")
    parser.add_argument("--rounds", type=int, default=9)
    args = parser.parse_args()
    if args.rounds < 1 or args.random < 0:
        parser.error("rounds must be positive and random must be nonnegative")

    failed = False
    if args.only in (None, "structure"):
        failed = not check_structure()
        if args.only == "structure":
            return int(failed)

    if COMPILER.is_file():
        os.environ.setdefault("PRUVC_RS", str(COMPILER))
    explicit_compiler = os.getenv("PRUVC_RS")
    if explicit_compiler and not Path(explicit_compiler).is_file():
        raise RuntimeError(f"PRUVC_RS does not name a compiler: {explicit_compiler}")
    spec = importlib.util.spec_from_file_location("common", HERE.parent / "supervisor/common.py")
    common = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(common)

    with tempfile.TemporaryDirectory(prefix=".gate-", dir=HERE) as tmp:
        work = Path(tmp)
        wire = work / "cases.txt"
        if args.only != "perf":
            copy = lair_copy(work, args.lair_copy)
            cases, expect = judged_cases(work, copy, args.seed, args.random)
        g2, run = common.configure(work)
        harness = (HERE / "harness.rs").read_text().replace("@HAND@", str(HAND))

        def build(backend, source, dest, extra=()):
            return common.build(g2, run, "rs", backend, source, dest, harness, "actfold",
                                ["--manifest", str(source.with_name("pruv.json")),
                                 "--proof-cache", str(work / "proof-cache"), *extra])

        for backend in ("rust", "llvm"):
            if args.only == "mutants":
                break
            label = f"rs/{backend}"
            try:
                exe = build(backend, ROOT, work / backend)
                if args.only != "perf":
                    result, error = compare(exe, wire, cases, expect)
                    if error:
                        raise RuntimeError(f"runner failed: {error}")
                    diffs, kd = result
                    print(f"{label}: {len(cases)} cases, {len(diffs)} unexplained differences; "
                          f"judged by spec (ts != spec): {kd}", flush=True)
                    for d in diffs[:10]:
                        print("  DIFF", d[0], "want", d[2][:300], "got", d[3][:300], json.dumps(d[1])[:600])
                    failed |= bool(diffs)
                if args.perf or args.only == "perf":
                    perf(exe, label, args.rounds)
            except (RuntimeError, OSError, subprocess.SubprocessError) as error:
                print(f"{label}: {error}", file=sys.stderr, flush=True)
                failed = True

        if args.only in (None, "mutants"):
            original = ROOT.read_text()
            killed = rejected = dead = 0
            for name, changes in MUTANTS:
                directory = work / name
                directory.mkdir()
                mutant = directory / "root.pruv"
                mutant.write_text(mutate(original, changes))
                shutil.copyfile(HERE / "pruv.json", directory / "pruv.json")
                try:
                    build("rust", mutant, directory / "verified")
                    verdict = "verifier accepts"
                    accepted = True
                except RuntimeError as error:
                    if not str(error).startswith("compile/verify failed"):
                        raise
                    rejected += 1
                    verdict = "rejected by the verifier"
                    accepted = False
                # Also run it unverified: a mutant must fall to the verifier or to a case (`ignored_not_capped` is not
                # observable: the detail cap has set `capped` long before SEEN_MAX, so only the contract catches it).
                exe = build("rust", mutant, directory / "unverified", ("--no-verify",))
                result, error = compare(exe, wire, cases, expect, lanes=("pruv",))
                found = len(result[0]) if result else "runner failed"
                found_by_case = bool(error or result[0])
                killed += found_by_case
                dead += found_by_case or not accepted
                print(f"{name}: {verdict}; cases: {found}", flush=True)
            print(f"Mutants: {dead}/{len(MUTANTS)} killed ({killed} by cases, {rejected} rejected by the verifier)",
                  flush=True)
            failed |= dead != len(MUTANTS)
        return int(failed)


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.SubprocessError) as error:
        sys.exit(str(error))
