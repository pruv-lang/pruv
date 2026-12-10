#!/usr/bin/env python3
"""LMAP-TX runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 source blocks of
transfer/sessions.ts (transferSessionDeps, collectSessions, localOf, unreceived, previewSessions), transfer/schema.ts
(plainFileName, transferFileName, ID) and transfer/pane-sets.ts (collectPaneSets, previewPaneSets); hand Rust and Pruv compared
on rs/rust and rs/llvm; mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import argparse, hashlib, json, os, random, re, shutil, statistics, subprocess, sys
from collections import Counter
from pathlib import Path

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
ROOT = HERE.parents[2]
WORK = HERE / 'work'
sys.path.insert(0, str(ROOT / 'tests'))
from llvm_lto import bench_link_args

LAIR = os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair'))
COMMIT = '5144fa1c7'
SESSIONS = 'src/backend/transfer/sessions.ts'
SCHEMA = 'src/backend/transfer/schema.ts'
PANES = 'src/backend/transfer/pane-sets.ts'
SESSIONS_SHA = '831566fe424b080dce8898f5f45e79a587b77eb6e37a5de6edcb4c7ce04e7034'
SCHEMA_SHA = 'd9e44be3b202a7a7e3d5436a24553f743c448402adfd9021388b170162149576'
PANES_SHA = '2aa23eb92ab73e197af0d059c806cf09364e820c1b0e076fa520b5effdf4b14c'

SESSIONS_PREAMBLE = r'''import { join, basename } from 'node:path';
type Session = any; type Turn = any; type Delegation = any; type Project = any; type SessionFolder = any; type ConversationTag = any;
type ConversationColor = any; type ConversationTagDraft = any; type AppRequest = any; type Snapshot = any; type CreateSessionRequest = any;
type TransferSessionInputs = any; type TransferSessionDeps = any; type SessionTransferStore = any; type TransferSelection = any;
type CollectedSessions = any; type TransferSession = any; type TransferDelegationText = any; type TransferPreviewItem = any;
type TransferProjectTargets = any; type TransferManifest = any; type Origin = any;
let disk = new Set<string>();
export const setDisk = (d: Set<string>) => { disk = d; };
const existsSync = (p: string) => disk.has(p);
const safeId = (id: string): string => { if (!ID.test(id)) throw new Error('transfer-invalid-id'); return id; };
const transferTurn = (t: any) => structuredClone(t);
const transferDelegation = (d: any) => structuredClone(d);
const derivedId = (l: string, k: string, s: string) => `D|${l}|${k}|${s}`;
const copyTitle = (t: string, _c: string, _l: string) => t;
const createConversationTagRequests = (_a: any) => ({ createTag(_n: string, _c: any) {} });
'''
SESSIONS_TAIL = '\nexport { transferSessionDeps, collectSessions, previewSessions, plainFileName, transferFileName };\n'
PANES_PREAMBLE = r'''type PaneSetAccess = any; type PaneSetResult = any; type PaneSetRequest = any; type SessionTransferStore = any; type TransferSessionDeps = any;
type TransferSelection = any; type CollectedPaneSets = any; type TransferPaneSet = any; type TransferPreviewItem = any; type TransferProjectTargets = any;
type TransferManifest = any;
const PANE_SETS_MAX = 9;
const ID = /^[a-zA-Z0-9_-]{1,200}$/;
const safeId = (id: string): string => { if (!ID.test(id)) throw new Error('transfer-invalid-id'); return id; };
const copyTitle = (t: string, _c: string, _l: string) => t;
let spy = (_ids: string[]) => {};
export const setSpy = (f: (ids: string[]) => void) => { spy = f; };
const collectSessions = (_s: any, _d: any, sel: any) => { spy(sel.ids); return { sessions: [], files: [] }; };
const previewSessions = (_s: any, _d: any, _m: any, _l: string) => ({ items: [], projectTargets: {} });
'''
PANES_TAIL = '\nexport { collectPaneSets, previewPaneSets };\n'
SESSIONS_BLOCKS = [('const FINISHED', None), ('const time =', None), ('export function transferSessionDeps', r'^}$'), ('export function collectSessions', r'^}$'),
                   ('function localOf', r'^}$'), ('function unreceived', r'^}$'), ('export function previewSessions', r'^}$')]
SCHEMA_BLOCKS = [('export const ID =', None), ('const UNSAFE_CHARS', None), ('const RESERVED', None), ('export function plainFileName', r'^}$'),
                 ('export function transferFileName', r'^}$')]
PANES_BLOCKS = [('const read =', None), ('const isObject', None), ('function panesOf', r'^}$'), ('export function collectPaneSets', r'^}$'),
                ('export function previewPaneSets', r'^}$')]

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files at the pinned commit (lanes without the Lair repo)')
args = ap.parse_args()


def lair_text(f):
    if args.lair_copy:
        return (Path(args.lair_copy) / f).read_text()
    return subprocess.run(['git', '-C', LAIR, 'show', f'{COMMIT}:{f}'], capture_output=True, text=True, check=True).stdout


def slice_blocks(text, blocks):
    lines = text.split('\n')
    out = []
    for start, end in blocks:
        i = next(k for k, l in enumerate(lines) if l.startswith(start))
        j = i
        if end is not None:
            while not re.search(end, lines[j]):
                j += 1
        out.append('\n'.join(lines[i:j + 1]).replace('export ', '', 1) + '\n')
    return '\n'.join(out)


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir(parents=True)
    got = {}
    for name, path, blocks, sha in (('sessions', SESSIONS, SESSIONS_BLOCKS, SESSIONS_SHA), ('schema', SCHEMA, SCHEMA_BLOCKS, SCHEMA_SHA), ('panes', PANES, PANES_BLOCKS, PANES_SHA)):
        text = slice_blocks(lair_text(path), blocks)
        digest = hashlib.sha256(text.encode()).hexdigest()
        assert digest == sha, (f'{name} blocks changed', digest)
        got[name] = text
    (dst / 'sessions_ts.ts').write_text(SESSIONS_PREAMBLE + got['schema'] + got['sessions'] + SESSIONS_TAIL)
    (dst / 'panes_ts.ts').write_text(PANES_PREAMBLE + got['panes'] + PANES_TAIL)
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return 'x' + s.encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def optx(v):
    return '-' if v is None else hx(v)


def lx(xs):
    return ' '.join([str(len(xs))] + [hx(x) for x in xs])


SAFE = ['a', 'b', 'c', 's1', 's2', 'x-y', 'Z_9', 'k' * 200]
UNSAFE = ['é', 'a b', '', 'k' * 201, 'a/b']
STATUS = ['completed', 'failed', 'interrupted', 'unknown', 'running', 'waiting-approval', 'stopping']
NAMES = ['a_b', 'a<b', 'f.txt', 'a:b.png', 'CON', 'x/y', '..', 'a.', 'é' * 130, 'z' * 256, 'ok.pdf', 'a?b', 'nul.txt', 'a b', 'x' * 255, '.', '한글.md', 'a\\b']


def pick_ids(r, n):
    pool = SAFE[:]
    r.shuffle(pool)
    out = pool[:n]
    if out and r.random() < 0.1:
        out[r.randrange(len(out))] = r.choice(UNSAFE)
    return out


def gen_collect(r):
    ns = r.choice([1, 1, 2, 3, 4, 6])
    ids = pick_ids(r, ns)
    sess = []
    for k, sid in enumerate(ids):
        parent = None
        q = r.random()
        if q < 0.5 and ns > 1:
            parent = r.choice([x for x in ids if x != sid])
        elif q < 0.6:
            parent = 'ghost'
        turns = []
        for t in range(r.choice([0, 1, 2, 3, 4])):
            atts = [{'id': r.choice(['a1', 'a2', 'b', 'é']), 'name': r.choice(NAMES), 'mode': 'copy' if r.random() < 0.75 else 'reference', 'disk': r.random() < 0.6}
                    for _ in range(r.choice([0, 0, 1, 2, 3]))]
            turns.append({'id': f't{t}', 'status': r.choice(STATUS[:4] if r.random() < 0.7 else STATUS), 'attachments': atts})
        dels, texts, tasks = [], {}, {}
        for d in range(r.choice([0, 1, 2, 3])):
            did = f'd{d}'
            dels.append({'id': did, 'turnId': r.choice([t['id'] for t in turns] + ['ghost']) if turns else 'ghost', 'status': r.choice(['running', 'completed', 'failed'])})
            if r.random() < 0.6:
                tx = {}
                if r.random() < 0.5:
                    tx['result'] = r.choice(['', 'r'])
                if r.random() < 0.4:
                    tx['partialResult'] = r.choice(['', 'p'])
                if tx or r.random() < 0.3:
                    texts[did] = tx
            if r.random() < 0.4:
                tasks[did] = r.choice(['', 'task'])
        sess.append({'id': sid, 'parent': parent, 'temporary': r.random() < 0.15, 'busy': r.random() < 0.15, 'turns': turns, 'delegations': dels, 'texts': texts, 'tasks': tasks})
    if ns > 1 and r.random() < 0.2:
        for k in range(ns):
            sess[k]['parent'] = ids[(k + 1) % ns]
    if r.random() < 0.2:
        # a later row with an id seen before: new Map(rows) keeps the first position and the LAST row
        base = r.choice(sess)
        sess.insert(r.randrange(len(sess) + 1), dict(base, parent=r.choice([None, 'ghost'] + ids), temporary=not base['temporary'], busy=r.random() < 0.2,
                                                     turns=base['turns'][:r.choice([0, 1, 2])]))
    sel = [r.choice(ids) for _ in range(r.choice([1, 1, 2, 3]))]
    if r.random() < 0.08:
        sel.append('missing')
    return {'k': 'C', 'sessions': sess, 'ids': sel, 'withChildren': r.random() < 0.6}


def collect_line(cs, aux):
    auxs = iter(aux.split(',') if aux else [])
    toks = ['C', b(cs['withChildren']), str(len(cs['sessions']))]
    for s in cs['sessions']:
        toks += [hx(s['id']), optx(s['parent']), b(s['temporary']), b(s['busy']), str(len(s['turns']))]
        for t in s['turns']:
            toks += [hx(t['id']), t['status'], str(len(t['attachments']))]
            for a in t['attachments']:
                sent, plain, disk = next(auxs).split(':')
                toks += [hx(a['id']), b(a['mode'] == 'copy'), hx(a['name']), sent, plain, disk]
        toks.append(str(len(s['delegations'])))
        for d in s['delegations']:
            toks += [hx(d['id']), hx(d['turnId']), d['status']]
        rows = [d['id'] for d in s['delegations'] if d['id'] in s['texts'] or d['id'] in s['tasks']]
        toks.append(str(len(rows)))
        for did in rows:
            tx = s['texts'].get(did, {})
            toks += [hx(did), b('result' in tx), b('partialResult' in tx), b(did in s['tasks'])]
    return ' '.join(toks + [lx(cs['ids'])])


def gen_view(r):
    ns = r.choice([0, 1, 2, 3, 4])
    ids = pick_ids(r, ns)
    locals_ = []
    for lid in r.sample(['L1', 'L2', 'L3'], r.choice([0, 1, 2, 3])):
        locals_.append({'id': lid, 'temporary': r.random() < 0.25, 'turns': []})
    blobs_pool = ['b/1/f', 'b/2/g', 'c/1/h', 'z']
    sources, origins, received = [], {}, {}
    for sid in ids:
        tids = [f't{i}' for i in range(r.choice([0, 1, 2, 3]))]
        src = {'sourceId': sid, 'title': 'T', 'updatedAt': r.choice([1, 2, 3]), 'projectPath': '/p', 'turns': tids, 'attachments': r.sample(blobs_pool, r.choice([0, 1, 2, 2]))}
        if r.random() < 0.4 and len(ids) > 1:
            src['parentSourceId'] = r.choice(ids)
        if r.random() < 0.5:
            src['projectName'] = r.choice(['P1', 'P2', 'p1', ''])
        if r.random() < 0.3:
            src['excluded'] = r.choice(['running', 'empty'])
        sources.append(src)
        origins[sid] = [{'local_id': r.choice(['L1', 'L2', 'L3', 'ghost']), 'source_updated_at': r.choice([1, 2, 3])} for _ in range(r.choice([0, 1, 2, 3]))]
        received[sid] = [t for t in tids if r.random() < 0.4]
    for l in locals_:
        pool = ['x1', 'x2']
        for src in sources:
            pool += [f'D|{l["id"]}|turn|{t}' for t in src['turns']]
        l['turns'] = [t for t in pool if r.random() < 0.35]
    blobs = [{'name': n, 'bytes': r.choice([0, 7, 1000])} for n in blobs_pool if r.random() < 0.8]
    if blobs and r.random() < 0.25:
        # manifest.blobs read into a Map: the LAST size of a repeated name
        blobs.insert(r.randrange(len(blobs) + 1), {'name': r.choice(blobs)['name'], 'bytes': r.choice([0, 7, 1000, 31])})
    projects = [{'id': f'pr{i}', 'name': n, 'path': '/p'} for i, n in enumerate(r.sample(['P1', 'P2', 'P1', ''], r.choice([0, 1, 2, 4])))]
    return {'k': 'V', 'sessions': sources, 'origins': origins, 'received': received, 'locals': locals_, 'blobs': blobs, 'projects': projects}


def view_line(cs, aux):
    jb = aux.split(',') if aux else []
    toks = ['V', str(len(cs['blobs']))]
    for x in cs['blobs']:
        toks += [hx(x['name']), str(x['bytes'])]
    toks.append(str(len(cs['projects'])))
    for x in cs['projects']:
        toks += [hx(x['id']), hx(x['name'])]
    toks.append(str(len(cs['locals'])))
    for x in cs['locals']:
        toks += [hx(x['id']), b(x['temporary']), lx(x['turns'])]
    toks.append(str(len(cs['sessions'])))
    for i, s in enumerate(cs['sessions']):
        toks += [hx(s['sourceId']), optx(s.get('parentSourceId')), str(s['updatedAt']), optx(s.get('projectName')), s.get('excluded', '-'), lx(s['turns']), lx(s['attachments']), jb[i]]
        og = cs['origins'][s['sourceId']]
        toks.append(str(len(og)))
        for o in og:
            toks += [hx(o['local_id']), str(o['source_updated_at'])]
        toks.append(lx(cs['received'][s['sourceId']]))
    return ' '.join(toks)


PANE_KEYS = ['10', '2', '1', '0', 'p0', 'p1', 'b', '01', '-1', '4294967295', '4294967294']


def pane_dict(r, n):
    return {k: pane_entry(r) for k in r.sample(PANE_KEYS, n)}


def js_entries(d):
    # Object.entries order: canonical array-index keys ascending, then the other keys in insertion order
    idx = sorted((k for k in d if k.isascii() and k.isdigit() and (k == '0' or not k.startswith('0')) and int(k) < 4294967295), key=int)
    return [d[k] for k in idx] + [d[k] for k in d if k not in idx]


def pane_entry(r):
    q = r.random()
    if q < 0.12:
        return r.choice([None, 5, [], 'str'])
    if q < 0.27:
        e = {'terminal': r.choice([{}, None, 1])}
        if r.random() < 0.5:
            e['sessionId'] = r.choice(['a', 'b'])
        return e
    e = {}
    if r.random() < 0.9:
        e['sessionId'] = r.choice(['a', 'a', 'b', 'c', 'x y', None, 7, 'é', ''])
    if r.random() < 0.3:
        e['dest'] = {'x': 1}
    return e


def pane_tokens(entry):
    if not isinstance(entry, dict):
        return ['n', '-']
    kind = 't' if 'terminal' in entry else 'p'
    sid = entry.get('sessionId')
    return [kind, hx(sid) if isinstance(sid, str) else '-']


def gen_panes(r):
    sets = []
    for sid in r.sample(['s1', 's2', 's3', 'bad id'], r.choice([0, 1, 2, 3, 4])):
        sets.append({'id': sid, 'panes': pane_dict(r, r.choice([0, 1, 2, 4, 5]))})
    if sets and r.random() < 0.25:
        # a repeated set id: the LAST set is the one found
        sets.insert(r.randrange(len(sets) + 1), {'id': r.choice(sets)['id'], 'panes': pane_dict(r, r.choice([1, 2, 4]))})
    sess = [{'id': i, 'temporary': r.random() < 0.3} for i in r.sample(['a', 'b', 'c', 'x y', 'é'], r.choice([0, 2, 3, 5]))]
    if sess and r.random() < 0.25:
        # a repeated session id: the LAST row decides temporary
        sess.insert(r.randrange(len(sess) + 1), {'id': r.choice(sess)['id'], 'temporary': r.random() < 0.5})
    ids = [r.choice([s['id'] for s in sets] + ['missing']) if sets or True else 'missing' for _ in range(r.choice([0, 1, 2, 3]))]
    return {'k': 'P', 'sets': sets, 'sessions': sess, 'ids': ids}


def pane_line(cs):
    toks = ['P', str(len(cs['sets']))]
    for s in cs['sets']:
        toks += [hx(s['id']), str(len(s['panes']))]
        for e in js_entries(s['panes']):
            toks += pane_tokens(e)
    toks.append(lx(cs['ids']))
    toks.append(str(len(cs['sessions'])))
    for s in cs['sessions']:
        toks += [hx(s['id']), b(s['temporary'])]
    return ' '.join(toks)


def gen_items(r):
    sets = [{'id': f's{i}', 'panes': pane_dict(r, r.choice([0, 1, 3, 6]))} for i in range(r.choice([0, 1, 3, 9, 10, 12]))]
    return {'k': 'W', 'current': r.choice([0, 1, 5, 8, 9, 10, 15]), 'sets': sets, 'carried': r.sample(['a', 'b', 'c', 'é'], r.choice([0, 1, 2, 4]))}


def items_line(cs):
    toks = ['W', str(cs['current']), str(len(cs['sets']))]
    for s in cs['sets']:
        toks.append(str(len(s['panes'])))
        for e in js_entries(s['panes']):
            toks += pane_tokens(e)
    return ' '.join(toks + [lx(cs['carried'])])


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # boundaries
    cases.append({'k': 'C', 'sessions': [], 'ids': [], 'withChildren': True})
    cases.append({'k': 'C', 'sessions': [], 'ids': ['a'], 'withChildren': False})
    cases.append({'k': 'W', 'current': 9, 'sets': [{'id': 's1', 'panes': {}}], 'carried': []})
    cases.append({'k': 'W', 'current': 8, 'sets': [{'id': 's1', 'panes': {}}, {'id': 's2', 'panes': {}}], 'carried': []})
    cases.append({'k': 'W', 'current': 0, 'sets': [], 'carried': []})
    cases.append({'k': 'P', 'sets': [], 'sessions': [], 'ids': []})
    cases.append({'k': 'V', 'sessions': [], 'origins': {}, 'received': {}, 'locals': [], 'blobs': [], 'projects': []})
    for gen, n in ((gen_collect, 700), (gen_view, 400), (gen_panes, 250), (gen_items, 150)):
        cases += [gen(r) for _ in range(int(n * args.random / 1500))]
    return cases


def harness_line(cs, aux):
    return {'C': lambda: collect_line(cs, aux), 'V': lambda: view_line(cs, aux), 'P': lambda: pane_line(cs), 'W': lambda: items_line(cs)}[cs['k']]()


# ---------------------------------------------------------------- build / run
def command(a, **kw):
    return subprocess.run(a, text=True, capture_output=True, timeout=900, **kw)


def checked(a, **kw):
    p = command(a, **kw)
    if p.returncode:
        raise RuntimeError(f'{a[0]} failed ({p.returncode})\n{p.stdout[-3000:]}\n{p.stderr[-3000:]}')
    return p.stdout


def build(backend, tag, source=None):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    root, manifest = HERE / 'root.pruv', HERE / 'pruv.json'
    if source is not None:
        root = out / 'root.pruv'
        root.write_text(source)
        manifest = out / 'pruv.json'
        manifest.write_text((HERE / 'pruv.json').read_text())
    generated = out / 'sol.rs'
    pruvc = os.environ.get('PRUVC_RS', str(ROOT / 'pruvc-rs/target/release/pruvc'))
    a = [pruvc, str(root), '--manifest', str(manifest), '--backend', backend]
    extra = []
    rustc = os.environ.get('RUSTC', shutil.which('rustc') or str(Path.home() / '.cargo/bin/rustc'))
    if backend == 'llvm':
        ll = out / 'sol.ll'
        checked(a + ['--emit', 'll', '-o', str(ll), '--rust-bindings', str(generated)])
        clang = os.environ.get('CLANG', shutil.which('clang') or 'clang')
        extra = ['--cfg', 'llvm', *bench_link_args(clang, ll, ROOT / 'pruvc/runtime.c', rustc=rustc)]
    else:
        checked(a + ['--emit', 'rs', '-o', str(generated)])
    main = out / 'main.rs'
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/xfercollect.rs')))
    exe = out / 'runner'
    checked([rustc, '-O', '--edition', '2021', str(main), '-o', str(exe), *extra])
    return exe


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = command(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')])
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    for cs, e in zip(cases, expect):
        want, spec_row, kd, aux = e.split('\t')
        assert want == spec_row
        cs['line'] = harness_line(cs, aux)
        cs['want'] = spec_row
        cs['kd'] = kd
    return cases


def output(exe, lane, lines, n=1):
    text = checked([str(exe), lane, str(n)], input=''.join(l + '\n' for l in lines))
    rows = [l.split('\t') for l in text.splitlines()]
    if len(rows) != len(lines):
        raise RuntimeError(f'{lane}: {len(rows)} answers for {len(lines)} cases')
    return rows


def diffs(exe, lane, cases):
    rows = output(exe, lane, [c['line'] for c in cases])
    def window(want, got):
        k = next((j for j in range(min(len(want), len(got))) if want[j] != got[j]), min(len(want), len(got)))
        return want[max(0, k - 30):k + 40], got[max(0, k - 30):k + 40]
    return [(i, c['k'], *window(c['want'], r[0])) for i, (c, r) in enumerate(zip(cases, rows)) if c['want'] != r[0]]


MUTANTS = {
    'order_no_children': ('if with_children {\n    let mut r: usize = 0;', 'if false {\n    let mut r: usize = 0;'),
    'order_temp_ok': ('if vec_get::<SRow>(sessions, r).temporary {\n        return Order', 'if false {\n        return Order'),
    'kids_temp': ('if q < n && !vec_get::<SRow>(sessions, q).temporary {\n      match vec_get::<SRow>(sessions, q).parent {\n        Some(p) => {\n          if p < n && vec_get::<usize>(start', 'if q < n {\n      match vec_get::<SRow>(sessions, q).parent {\n        Some(p) => {\n          if p < n && vec_get::<usize>(start'),
    'walk_seen_late': ('if x < n && !vec_get::<bool>(seen, x) {', 'if x < n {'),
    'place_all_roots': ('if p < n && vec_get::<bool>(in_picked, p) {\n            root = false;', 'if false {\n            root = false;'),
    'parent_at_pos': ('parent_at = Some(vec_get::<usize>(pos, p));', 'parent_at = Some(vec_get::<usize>(pos, p) / 2);'),
    'parent_at_any': ('&& vec_get::<usize>(pos, p) < index {', '{'),
    'finished_failed': ('TStatus::Failed => { return true; }', 'TStatus::Failed => { return false; }'),
    'finished_unknown': ('TStatus::Unknown => { return true; }', 'TStatus::Unknown => { return false; }'),
    'finished_stopping': ('TStatus::Stopping => { return false; }', 'TStatus::Stopping => { return true; }'),
    'busy_empty': ('excluded: Some(Excluded::Running) };', 'excluded: Some(Excluded::Empty) };'),
    'dels_running': ('if !vec_get::<DelS>(delegations, d).running && set_contains', 'if set_contains'),
    'dels_turn': (' && set_contains::<String>(ids, vec_get::<DelS>(delegations, d).turn_id) {', ' {'),
    'empty_when_one': ('if len(kept) == 0 {\n    excluded', 'if len(kept) <= 1 {\n    excluded'),
    'text_task': (' || vec_get::<DText>(texts, i).has_task {', ' {'),
    'text_partial': ('|| vec_get::<DText>(texts, i).has_partial ', ''),
    'att_copy_only': ('if !vec_get::<Att>(atts, i).copy {', 'if false {'),
    'att_units': ('name_units > 255', 'name_units > 256'),
    'att_slash': ('has_slash(vec_get::<Att>(atts, i).name) || renamed', 'renamed'),
    'att_renamed': ('|| renamed || len(', '|| len('),
    'att_plain': ('|| !vec_get::<Att>(atts, i).sent_plain', ''),
    'att_id': ('|| !safe_id(vec_get::<Att>(atts, i).id)', ''),
    'att_session': ('if !session_ok || ', 'if '),
    'att_disk': ('!set_contains::<String>(files, blob) && !vec_get::<Att>(atts, i).on_disk', '!vec_get::<Att>(atts, i).on_disk'),
    'att_new_file': ('new_file = set_insert::<String>(inout files, move blob);', 'let _x: bool = set_insert::<String>(inout files, move blob);\n            new_file = true;'),
    'att_namemap': ('if len(name_of) < 1099511627775 {', 'if false {'),
    'has_slash_dot': ('if text[i] == 47 {', 'if text[i] == 46 {'),
    'local_temp': ('vec_get::<LocalRow>(rows, i).live && !vec_get::<LocalRow>(rows, i).temporary', 'vec_get::<LocalRow>(rows, i).live'),
    'local_live': ('vec_get::<LocalRow>(rows, i).live && !vec_get::<LocalRow>(rows, i).temporary', '!vec_get::<LocalRow>(rows, i).temporary'),
    'unrec_received': ('!set_contains::<ref str>(got, vec_get::<String>(turn_ids, i)) && ', ''),
    'unrec_present': (' && !set_contains::<ref str>(here, vec_get::<String>(derived, i))', ''),
    'pick_zero': ('if turns == 0 {', 'if turns == 1 {'),
    'pick_changed': ('if same_updated {\n    state', 'if !same_updated {\n    state'),
    'pick_append': ('if new_turns > 0 {', 'if new_turns > 1 {'),
    'proj_exact': ('if string_eq(vec_get::<ProjN>(projects, i).name, name) {', 'if true {'),
    'pane_known': ('&& vec_get::<Pane>(panes, i).known &&', '&&'),
    'pane_safe': ('if safe_id(id) && vec_get::<Pane>(panes, i).known', 'if vec_get::<Pane>(panes, i).known'),
    'pane_dedup': ('if set_insert::<String>(inout seen, copy_text(id)) {', 'if set_insert::<String>(inout seen, copy_text(id)) || true {'),
    'pane_plain': ('if vec_get::<Pane>(panes, i).kind == PaneKind::Plain {', 'if vec_get::<Pane>(panes, i).kind != PaneKind::NotObject {'),
    'items_room': ('over_limit: s >= room', 'over_limit: s > room'),
    'items_current': ('room = pane_sets_max() - current;', 'room = pane_sets_max() - current + 1;'),
    'items_object': ('!= PaneKind::NotObject {\n      pane_count', '== PaneKind::Plain {\n      pane_count'),
    'items_bundle': ('if set_contains::<ref str>(in_bundle, id) {\n            session_panes', 'if true {\n            session_panes'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        hits = len(diffs(exe, 'pruv', cases))
        print(f'mutant {name}: {"detected (%d cases)" % hits if hits else "SURVIVED"}', flush=True)
        failed |= hits == 0
    return failed


def structure():
    def shapes(file):
        src = (HERE / file).read_text()
        fns = []
        for vis, name, params in re.findall(r'^(pub )?fn (\w+)\(([^)]*)\)', src, re.M):
            if vis:
                fns.append((name, re.findall(r'(?:^|,)\s*(?:(?:mut|take) )?(\w+)\s*:', params)))
        types = []
        for kind, name, body in re.findall(r'^pub (enum|struct) (\w+)\s*\{([^}]*)}', src, re.M):
            types.append((kind, name, re.findall(r'(\w+)\s*:', body) if kind == 'struct' else re.findall(r'(\w+)\s*(?:\([^)]*\))?\s*(?:,|$)', body.strip())))
        return fns, types
    h, p = shapes('hand/xfercollect.rs'), shapes('root.pruv')
    print(f'structure: {len(p[0])} entries, {len(p[1])} types; entry shape/order diff = {int(h != p)}')
    if h != p:
        for a, b2 in zip(h[0] + h[1], p[0] + p[1]):
            if a != b2:
                print('  hand', a, '\n  pruv', b2)
                break
    return h != p


# ---------------------------------------------------------------- perf (smoke)
def perf_cells():
    r = random.Random(7)
    cells = []

    def order(ns, npick):
        sess = []
        for i in range(ns):
            sess += ['-' if i == 0 or r.random() < 0.3 else str(r.randrange(i)), b(r.random() < 0.03)]
        picks = r.sample(range(ns), npick)
        return ' '.join(['O', '1', str(ns)] + sess + [str(npick)] + [str(x) for x in picks])
    cells.append(('collect_order_M', order(2000, 500), 100))
    cells.append(('collect_order_L', order(20000, 5000), 5))
    turns = [(f't{i}', r.choice(STATUS)) for i in range(2000)]
    dels = [(f't{r.randrange(2000)}', r.random() < 0.2) for _ in range(500)]
    cells.append(('session_content_M', ' '.join(['K', '0', str(len(turns))] + [f'{hx(t)} {s}' for t, s in turns] + [str(len(dels))] + [f'{hx(t)} {b(x)}' for t, x in dels]), 400))
    atts = []
    for i in range(2000):
        aid = f'a{r.randrange(1400)}'
        atts += [hx(aid), hx(f'f{i % 7}.txt'), hx(f'f{i % 7}.txt'), '1', '1', b(r.random() < 0.8)]
    cells.append(('attachments_M', ' '.join(['A', hx('sess-1'), '2000'] + atts), 400))
    rec = [f't{i}' for i in range(0, 2000, 2)]
    present = [f'D|L|turn|t{i}' for i in range(0, 2000, 5)]
    tids = [f't{i}' for i in range(2000)]
    der = [f'D|L|turn|t{i}' for i in range(2000)]
    cells.append(('unreceived_M', ' '.join(['Q', lx(rec), lx(present), lx(tids), lx(der)]), 400))
    sets = [[('p' if j % 5 else 't', f'S{(i * 7 + j) % 300}' if j % 3 else None) for j in range(200)] for i in range(9)]
    toks = ['W', '0', '9']
    for s in sets:
        toks.append(str(len(s)))
        for kind, sid in s:
            toks += [kind, hx(sid) if sid else '-']
    cells.append(('set_items_M', ' '.join(toks + [lx([f'S{i}' for i in range(100)])]), 400))
    return cells


def smoke(binaries, rounds):
    rows = []
    for backend, exe in binaries.items():
        for name, line, n in perf_cells():
            samples = {'hand': [], 'pruv': []}
            for i in range(rounds):
                for lane in (('hand', 'pruv') if i % 2 == 0 else ('pruv', 'hand')):
                    ans, *nums = output(exe, lane, [line], n)[0]
                    samples[lane].append((ans, list(map(int, nums))))
            if len({a for lane in samples.values() for a, _ in lane}) != 1:
                raise RuntimeError(f'smoke answers differ {backend}/{name}')
            for metric, h, p in zip(('ns', 'allocs', 'peak_bytes'), *[map(statistics.median, zip(*[x for _, x in samples[l]])) for l in ('hand', 'pruv')]):
                ratio = p / h if h else (float('inf') if p else 1)
                rows.append(dict(backend=backend, cell=name, metric=metric, hand=h, pruv=p, ratio=ratio if ratio != float('inf') else 'inf'))
                print(f'smoke {backend}/{name} {metric}: {p}/{h} = {ratio:.4f}x', flush=True)
    (WORK / 'smoke.json').write_text(json.dumps(rows, indent=1) + '\n')


def main():
    WORK.mkdir(exist_ok=True)
    (WORK / 'tmp').mkdir(exist_ok=True)
    os.environ['TMPDIR'] = str(WORK / 'tmp')
    failed = False
    if args.only in (None, 'structure'):
        failed |= structure()
    if args.only == 'structure':
        return failed
    cases = judged_cases() if args.only != 'perf' else []
    if cases:
        print(f'judged: {len(cases)} cases {dict(Counter(c["k"] for c in cases))}', flush=True)
    binaries = {}
    for backend in (('rust',) if args.only == 'mutants' else ('rust', 'llvm')):
        try:
            binaries[backend] = build(backend, backend)
        except RuntimeError as err:
            print(f'rs/{backend}: {err}', flush=True)
            failed = True
            continue
        if args.only in (None, 'cases'):
            for lane in ('hand', 'pruv'):
                d = diffs(binaries[backend], lane, cases)
                print(f'rs/{backend}/{lane}: {len(cases)} cases, {len(d)} unexplained differences', d[:5], flush=True)
                failed |= bool(d)
    if args.only in (None, 'mutants') and 'rust' in binaries:
        failed |= run_mutants(cases)
    if args.only in (None, 'perf') and binaries:
        smoke(binaries, args.rounds)
    return failed


if __name__ == '__main__':
    sys.exit(main())
