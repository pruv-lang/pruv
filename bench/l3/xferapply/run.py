#!/usr/bin/env python3
"""LMAP-TY runner: generated cases (boundaries + random) judged by Node on the exact Lair 5144fa1c7 source blocks of
transfer/sessions.ts (iso, convert, DelegationTextRow, textsFor, tagColor, tagFor, appendTo, createdTurns, applySessions, undoSessions)
and transfer/pane-sets.ts (read, isObject, panesOf, remapped, applyPaneSets, undoPaneSets); hand Rust and Pruv compared on rs/rust and
rs/llvm; mutants of root.pruv; structure check; smoke perf cells with allocs and peak heap.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR] [--pin]"""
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
PANES = 'src/backend/transfer/pane-sets.ts'
SESSIONS_SHA = 'f9734a87618951fce1c12b4c2b1b902a635cee606cbe8baa7adcae98f209c89d'
APPLY_SHA = '0e82ee5e23978bb5a711ed8018281ebf3e4b3cd15ea73fc9a4fed154c808eb0f'
PANES_SHA = '74b99a5e6eb459408047b8c2cc4fd6e8b3c0055b30151a103d9b7c4721107e9b'

SESSIONS_PREAMBLE = r'''import { join } from 'node:path';
type Session = any; type Turn = any; type Delegation = any; type TransferSession = any; type TransferSessionDeps = any; type ConversationColor = any;
type SessionApplyInput = any; type TransferPreviewItem = any; type TransferChoice = any; type TransferApplyResult = any; type Project = any;
const CONVERSATION_COLORS = ['red', 'orange', 'amber', 'yellow', 'lime', 'green', 'emerald', 'teal', 'sky', 'blue', 'indigo', 'violet', 'purple', 'pink', 'brown', 'gray'];
const CONVERSATION_LEGACY_COLORS = ['sand', 'moss', 'slate', 'lavender', 'rose', 'stone', 'clay', 'olive', 'plum'];
const CONVERSATION_HEX_PATTERN = /^#[0-9a-f]{6}$/;
const DEFAULT_CONVERSATION_COLOR = 'blue';
const CONVERSATION_TAG_NAME_MAX = 24;
const derivedId = (l: string, k: string, s: string) => `D|${l}|${k}|${s}`;
const transferTurn = (t: any) => structuredClone(t);
const transferDelegation = (d: any) => structuredClone(d);
let fresh = new Set<string>();
export const setUnreceived = (s: Set<string>) => { fresh = s; };
const unreceived = (_store: any, _computer: string, source: any, _local: any) => source.turns.filter((t: any) => fresh.has(t.id));
const stageFiles = (_input: any, _entries: any) => ({ root: '/x', dirs: new Map() });
const install = (_store: any, _stage: any, _local: string) => {};
const rmSync = (_p: string, _o: any) => {};
'''
SESSIONS_TAIL = '\nexport { iso, convert, textsFor, tagColor, tagFor, appendTo };\n'
APPLY_PREAMBLE = r'''type Session = any; type Turn = any; type SessionApplyInput = any; type TransferSession = any; type TransferSessionDeps = any;
type TransferChoice = any; type TransferApplyResult = any; type TransferPreviewItem = any; type Project = any; type UndoRow = any; type SessionTransferStore = any;
let plan: any[] = [];
let cursor = 0;
let log: string[] = [];
export const setPlan = (p: any[]) => { plan = p; cursor = 0; log = []; };
export const calls = () => log;
const appendTo = (_input: any, _source: any, localId: string | undefined, _now: number): boolean => {
  log.push('a:' + (localId ?? '-'));
  const o = plan[cursor++];
  if (o.err !== null) throw new Error(o.err);
  return o.rec;
};
const createFrom = (_input: any, _source: any, _title: string, _custom: boolean, parentId: string | undefined, project: any, _now: number): string => {
  log.push('c:' + (parentId ?? '-') + '|' + (project ? project.id : '-'));
  const o = plan[cursor++];
  if (o.err !== null) throw new Error(o.err);
  return o.id;
};
'''
APPLY_TAIL = '\nexport { applySessions, undoSessions };\n'
PANES_PREAMBLE = r'''import { applySessions } from './apply_ts.ts';
type PaneSetAccess = any; type PaneSetResult = any; type PaneSetRequest = any; type PaneSetRecord = any; type PaneSetApplyInput = any; type TransferPaneSet = any;
type UndoRow = any; type SessionStore = any; type PaneEntry = any;
const PANE_SET_NAME_MAX = 40;
let rnd = () => 'u';
export const setRandom = (f: () => string) => { rnd = f; };
const randomUUID = () => rnd();
'''
PANES_TAIL = '\nexport { remapped, applyPaneSets, undoPaneSets };\n'
SESSIONS_BLOCKS = [('const iso =', None), ('function convert', r'^}$'), ('type DelegationTextRow', None), ('function textsFor', r'^}$'),
                   ('function tagColor', r'^}$'), ('function tagFor', r'^}$'), ('function appendTo', r'^}$')]
APPLY_BLOCKS = [('function createdTurns', r'^}$'), ('export function applySessions', r'^}$'), ('export function undoSessions', r'^}$')]
PANES_BLOCKS = [('const read =', None), ('const isObject', None), ('function panesOf', r'^}$'), ('function remapped', r'^}$'),
                ('export function applyPaneSets', r'^}$'), ('export function undoPaneSets', r'^}$')]

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--mutant', help='run only the mutants whose name contains this')
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=1500)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the Lair files at the pinned commit (lanes without the Lair repo)')
ap.add_argument('--pin', action='store_true', help='print the sha256 sums of the sliced blocks and stop')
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
    for name, path, blocks, sha in (('sessions', SESSIONS, SESSIONS_BLOCKS, SESSIONS_SHA), ('apply', SESSIONS, APPLY_BLOCKS, APPLY_SHA), ('panes', PANES, PANES_BLOCKS, PANES_SHA)):
        text = slice_blocks(lair_text(path), blocks)
        digest = hashlib.sha256(text.encode()).hexdigest()
        if args.pin:
            print(name, digest)
        else:
            assert digest == sha, (f'{name} blocks changed', digest)
        got[name] = text
    (dst / 'sessions_ts.ts').write_text(SESSIONS_PREAMBLE + got['sessions'] + SESSIONS_TAIL)
    (dst / 'apply_ts.ts').write_text(APPLY_PREAMBLE + got['apply'] + APPLY_TAIL)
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


def ox(xs):
    return '-' if xs is None else lx(xs)


def il(xs):
    return ' '.join([str(len(xs))] + [str(x) for x in xs])


def jraw(v):
    return json.dumps(v, separators=(',', ':'), ensure_ascii=False)


LOCALS = ['L1', 'é', 'a|b', 'x/y']

NAME_POOL = ['set', 'a' * 45, '😀' * 25, 'a' + '😀' * 21, 'é' * 41, '한글' * 30, '', 'x"y', 'w\\z']
TAG_NAMES = ['work', '  work  ', '', '   ', 'a' * 30, 'é' * 30, '😀' * 13, 'a' + '😀' * 13, ' x　', '﻿x', '​x', '\u0085x', '᠎x',
             'x ', '\t\nq\r', '\rx', 'x\u00a0', '\u2029x', 'x\u2029', '\u2028x', 'x\u2028', '\u000bx', 'x\u000b\u000c', '😀', 'ab퟿', ' x ', 'x  ']
TAG_COLORS = [None, 'red', 'plum', '#a1b2c3', '#A1B2C3', '#abc', 'blue ', '', 'gray', 'Red', '#12345g', '#1234567', 'sand', 'lavender', 'indigo', 'pink', 'zzz']


def pick_some(r, n):
    k = r.randrange(0, n + 1)
    return sorted(r.sample(range(n), k))


def gen_graph(r):
    nt = r.choice([0, 1, 2, 3, 4, 6])
    tid = [f't{i}' for i in range(nt)]
    if tid and r.random() < 0.08:
        tid[r.randrange(nt)] = 'é'
    if len(tid) > 1 and r.random() < 0.15:
        tid[r.randrange(1, nt)] = tid[0]
    nd = r.choice([0, 1, 2, 3, 5])
    did = [f'd{i}' for i in range(nd)]
    tref = lambda: r.choice([None, None] + tid + ['tz'])
    dref = lambda: r.choice([None, None] + did + ['dz'])
    turns = []
    for t in tid:
        deliv = None if r.random() < 0.5 else [r.choice(did + ['dz']) for _ in range(r.choice([0, 1, 2, 3]))]
        child = None if deliv is None or r.random() < 0.5 else [r.choice(did + ['dz']) for _ in range(r.choice([0, 1, 2]))]
        turns.append({'id': t, 'plan': tref(), 'revise': tref(), 'auto': tref(), 'deliv': deliv, 'child': child})
    dels = [{'id': d, 'turn': r.choice(tid + ['tz']), 'delivered': tref(), 'corrected': tref(), 'retry': dref(), 'followup': dref()} for d in did]
    return turns, dels


def texts_for(r, dels):
    out = []
    for d in [x['id'] for x in dels] + ['dz']:
        if r.random() < 0.55:
            out.append({'id': d, 'result': r.choice([None, '', 'r']), 'partial': r.choice([None, '', 'p']), 'task': r.choice([None, '', 'task'])})
    return out


def gen_convert(r):
    turns, dels = gen_graph(r)
    return {'k': 'T', 'local': r.choice(LOCALS), 'turns': turns, 'dels': dels, 'pickT': pick_some(r, len(turns)), 'pickD': pick_some(r, len(dels))}


def gen_texts(r):
    dels = [{'id': f'd{i}'} for i in range(r.choice([0, 1, 2, 4]))]
    texts = texts_for(r, dels)
    r.shuffle(texts)
    return {'k': 'X', 'local': r.choice(LOCALS), 'texts': texts, 'included': [d for d in [x['id'] for x in dels] + ['dz', 'dq'] if r.random() < 0.55]}


def gen_tag(r):
    tag = None if r.random() < 0.1 else {'name': r.choice(TAG_NAMES), 'color': r.choice(TAG_COLORS)}
    return {'k': 'G', 'tag': tag, 'throws': r.random() < 0.06}


def gen_append(r):
    turns, dels = gen_graph(r)
    local = r.choice(LOCALS)
    local_dels = [f'D|{local}|delegation|{d["id"]}' for d in dels if r.random() < 0.35] + (['other'] if r.random() < 0.3 else [])
    return {'k': 'D', 'local': local, 'turns': turns, 'dels': dels, 'texts': texts_for(r, dels), 'localDels': local_dels,
            'missing': r.random() < 0.06, 'busy': r.random() < 0.06, 'newTurns': [turns[i]['id'] for i in pick_some(r, len(turns))]}


RECORDS = ['obj', 'obj', 'obj', 'empty', 'array', 'str', 'mixed']


def created_record(r, created, mode):
    if mode == 'obj':
        return json.dumps({'turns': created}), list(created)
    if mode == 'empty':
        return '{}', []
    if mode == 'array':
        return '[]', []
    if mode == 'str':
        return '{"turns":"x"}', []
    return json.dumps({'turns': [1, 'a', None, 't0']}), ['a', 't0']


def gen_undo(r):
    sids = r.sample(['s1', 's2', 's3', 'a b', 'é'], r.choice([0, 1, 2, 3, 4]))
    sess = [{'id': sid, 'busy': r.random() < 0.15, 'turns': [f't{i}' for i in range(r.choice([0, 1, 2, 3]))]} for sid in sids]
    rows = []
    for sid in sids + (['gone'] if r.random() < 0.3 else []):
        have = next((x['turns'] for x in sess if x['id'] == sid), ['t0', 't1'])
        mode = r.choice(['turns', 'created', 'both', 'none'])
        if mode in ('turns', 'both'):
            for t in r.sample(have + ['tx'], r.randrange(0, len(have) + 2)):
                rows.append({'kind': 'turn', 'id': f'{sid}/{t}', 'record': '{}', 'created': []})
        if mode in ('created', 'both'):
            created = [t for t in have if r.random() < 0.75] + (['extra'] if r.random() < 0.15 else [])
            rec, got = created_record(r, created, r.choice(RECORDS))
            rows.append({'kind': 'session', 'id': sid, 'record': rec, 'created': got})
    if r.random() < 0.06:
        rows.append({'kind': 'turn', 'id': r.choice(['noslash', '/x', 'é']), 'record': '{}', 'created': []})
    if r.random() < 0.15:
        rows.append({'kind': 'pane-set', 'id': 'u1', 'record': '{}', 'created': []})
    if rows and r.random() < 0.1:
        rows.append(dict(r.choice(rows)))
    if r.random() < 0.5:
        r.shuffle(rows)
    return {'k': 'U', 'sessions': sess, 'rows': rows}


def pane_spec(r):
    q = r.random()
    if q < 0.12:
        return {'kind': 'n', 'value': r.choice([None, 5, [], 'str', 0])}
    if q < 0.27:
        return {'kind': 't', 'sid': r.choice(['a', 'b']) if r.random() < 0.5 else None, 'has_sid': r.random() < 0.5, 'dest': r.random() < 0.3}
    spec = {'kind': 'p', 'dest': r.random() < 0.3}
    if r.random() < 0.9:
        spec['sid'] = r.choice(['a', 'a', 'b', 'c', 'é', 'q"r', '', 'ghost', None, 7])
    return spec


def pane_tokens(spec):
    if spec['kind'] == 'n':
        return ['n', '-', hx(jraw(spec['value']))]
    if spec['kind'] == 't':
        return ['t', optx(spec['sid'] if spec.get('has_sid') else None), hx('')]
    sid = spec.get('sid', 'absent')
    frag = '' if sid == 'absent' else f'"sessionId":{jraw(sid)},'
    return ['p', optx(sid if isinstance(sid, str) else None), hx(frag)]


def set_tokens(source, name, panes):
    toks = [hx(source), hx(name), b(panes is not None)]
    if panes is not None:
        toks.append(str(len(panes)))
        for sp in panes:
            toks += pane_tokens(sp)
    return toks


def gen_panes(r):
    panes = None if r.random() < 0.1 else [pane_spec(r) for _ in range(r.choice([0, 1, 2, 4, 6]))]
    locs = [[s, r.choice(['L1', 'é', 'q"r', None])] for s in r.sample(['a', 'b', 'c', 'é'], r.choice([0, 1, 2, 3, 4]))]
    if locs and r.random() < 0.25:
        locs.append([r.choice(locs)[0], r.choice(['L1', 'é', 'q"r', None])])
    return {'k': 'R', 'name': r.choice(NAME_POOL), 'panes': panes, 'auto': r.random() < 0.3, 'locals': locs}


def gen_apply(r, with_sets):
    ids = r.sample(['a', 'b', 'c', 'd', 'é'], r.choice([0, 1, 2, 3, 5]))
    sources = [{'sourceId': sid, 'parent': None if r.random() < 0.5 else r.choice(ids + ['ghost'])} for sid in ids]
    choices = ['create', 'create', 'append', 'copy', 'skip', 'skip', 'bogus']
    items = []
    extra = [r.choice(ids)] * r.choice([1, 2, 2]) if ids and r.random() < 0.2 else []
    for sid in ids + extra + (['zz'] if r.random() < 0.1 else []):
        if r.random() < 0.9:
            items.append({'key': f'session:{sid}', 'def': r.choice(choices), 'sel': r.choice(choices) if r.random() < 0.4 else None,
                          'existing': r.choice([None, None, 'E1', 'E2'])})
    sets = []
    if with_sets:
        for i in range(r.choice([0, 1, 2, 3, 4])):
            q = r.choice(ids) if ids and r.random() < 0.3 else f'q{i}'
            items.append({'key': f'paneSet:{q}', 'def': r.choice(['create', 'create', 'create', 'skip', 'append']), 'sel': r.choice(choices) if r.random() < 0.3 else None, 'existing': None})
            if r.random() < 0.9:
                panes = None if r.random() < 0.1 else [pane_spec(r) for _ in range(r.choice([0, 1, 3]))]
                sets.append({'sourceId': q, 'name': r.choice(NAME_POOL), 'panes': panes, 'auto': r.random() < 0.3})
            if r.random() < 0.05 and sets:
                sets.append(dict(sets[-1], name=r.choice(NAME_POOL)))
    if extra and r.random() < 0.5:
        for src in sources:
            if src['sourceId'] == extra[0]:
                src['parent'] = extra[0]
        items.sort(key=lambda i: 0 if i['key'] == f'session:{extra[0]}' else 1)
    else:
        r.shuffle(items)
    outcomes = [{'err': None if r.random() < 0.75 else r.choice(['hash-mismatch', 'missing-file', 'limit', 'boom', '']), 'rec': r.random() < 0.85, 'id': f'N{i}'} for i in range(len(items) + 1)]
    projects = ['p1', 'p2']
    c = {'k': 'L' if with_sets else 'A', 'sources': sources, 'items': items, 'projects': projects, 'outcomes': outcomes,
         'projectTarget': r.choice(['none', 'none', 'none', 'p1', 'p2', 'p9'])}
    if with_sets:
        c.update({'paneSets': sets, 'failImport': r.random() < 0.08, 'overflow': pick_some(r, 4), 'undoFail': pick_some(r, 4)})
    return c


def gen_undo_sets(r):
    rows = [{'kind': r.choice(['pane-set', 'pane-set', 'turn', 'session']), 'id': f'u{i % 5}'} for i in range(r.choice([0, 1, 3, 5, 7]))]
    return {'k': 'S', 'present': [f'u{i}' for i in range(5) if r.random() < 0.5], 'rows': rows}


def apply_tokens(c):
    toks = [hx(c['projectTarget']), lx(c['projects']), str(len(c['sources']))]
    for s in c['sources']:
        toks += [hx(s['sourceId']), optx(s['parent'])]
    toks.append(str(len(c['items'])))
    for i in c['items']:
        toks += [hx(i['key']), hx(i['def']), optx(i['sel']), optx(i['existing'])]
    toks.append(str(len(c['outcomes'])))
    for o in c['outcomes']:
        toks += [optx(o['err']), b(o['rec']), hx(o['id'])]
    return toks


def turn_tokens(turns):
    toks = [str(len(turns))]
    for t in turns:
        toks += [hx(t['id']), optx(t['plan']), optx(t['revise']), optx(t['auto']), ox(t['deliv']), ox(t['child'])]
    return toks


def del_tokens(dels):
    toks = [str(len(dels))]
    for d in dels:
        toks += [hx(d['id']), hx(d['turn']), optx(d['delivered']), optx(d['corrected']), optx(d['retry']), optx(d['followup'])]
    return toks


def text_tokens(texts):
    toks = [str(len(texts))]
    for t in texts:
        toks += [hx(t['id']), optx(t['result']), optx(t['partial']), optx(t['task'])]
    return toks


def harness_line(c):
    k = c['k']
    if k == 'T':
        return ' '.join(['T', hx(c['local'])] + turn_tokens(c['turns']) + del_tokens(c['dels']) + [il(c['pickT']), il(c['pickD'])])
    if k == 'X':
        return ' '.join(['X', hx(c['local'])] + text_tokens(c['texts']) + [lx(c['included'])])
    if k == 'G':
        tag = c['tag']
        return ' '.join(['G', b(c['throws']), b(tag is not None), hx(tag['name'] if tag else ''), optx(tag['color'] if tag else None)])
    if k == 'D':
        new = [i for i, t in enumerate(c['turns']) if t['id'] in set(c['newTurns'])]
        return ' '.join(['D', hx(c['local']), b(c['missing']), b(c['busy'])] + turn_tokens(c['turns']) + del_tokens(c['dels']) + text_tokens(c['texts']) + [lx(c['localDels']), il(new)])
    if k == 'U':
        toks = ['U', str(len(c['sessions']))]
        for s in c['sessions']:
            toks += [hx(s['id']), b(s['busy']), lx(s['turns'])]
        toks.append(str(len(c['rows'])))
        for r_ in c['rows']:
            toks += [{'turn': 't', 'session': 's'}.get(r_['kind'], 'o'), hx(r_['id']), lx(r_['created'])]
        return ' '.join(toks)
    if k == 'A':
        return ' '.join(['A'] + apply_tokens(c))
    if k == 'R':
        toks = ['R'] + set_tokens('', c['name'], c['panes']) + [str(len(c['locals']))]
        for s, v in c['locals']:
            toks += [hx(s), optx(v)]
        return ' '.join(toks)
    if k == 'L':
        toks = ['L'] + apply_tokens(c) + [str(len(c['paneSets']))]
        for s in c['paneSets']:
            toks += set_tokens(s['sourceId'], s['name'], s['panes'])
        return ' '.join(toks + [b(c['failImport']), il(c['overflow']), il(c['undoFail'])])
    if k == 'S':
        toks = ['S', lx(c['present']), str(len(c['rows']))]
        for r_ in c['rows']:
            toks += ['set' if r_['kind'] == 'pane-set' else 'other', hx(r_['id'])]
        return ' '.join(toks)
    raise KeyError(k)


def gen_cases():
    r = random.Random(args.seed)
    cases = [
        {'k': 'T', 'local': 'L1', 'turns': [], 'dels': [], 'pickT': [], 'pickD': []},
        {'k': 'X', 'local': 'L1', 'texts': [], 'included': []},
        {'k': 'G', 'tag': None, 'throws': False},
        {'k': 'U', 'sessions': [], 'rows': []},
        {'k': 'A', 'sources': [], 'items': [], 'projects': [], 'outcomes': [], 'projectTarget': 'none'},
        {'k': 'A', 'sources': [], 'items': [], 'projects': [], 'outcomes': [], 'projectTarget': 'p1'},
        {'k': 'R', 'name': '', 'panes': [], 'auto': False, 'locals': []},
        {'k': 'S', 'present': [], 'rows': []},
        {'k': 'L', 'sources': [], 'items': [], 'projects': [], 'outcomes': [], 'projectTarget': 'none', 'paneSets': [], 'failImport': False, 'overflow': [], 'undoFail': []},
    ]
    plan = (gen_convert, 260), (gen_texts, 140), (gen_tag, 200), (gen_append, 260), (gen_undo, 260), (gen_panes, 200), (gen_undo_sets, 60)
    for gen, n in plan:
        cases += [gen(r) for _ in range(int(n * args.random / 1500))]
    cases += [gen_apply(r, False) for _ in range(int(220 * args.random / 1500))]
    cases += [gen_apply(r, True) for _ in range(int(220 * args.random / 1500))]
    return cases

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
    main.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', str(generated)).replace('@HAND@', str(HERE / 'hand/xferapply.rs')))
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
        cs['line'] = harness_line(cs)
        cs['want'] = spec_row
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
    'plan_none': ('match r.plan_of {\n    Some(x) => { return map_get::<ref str, usize>(known, x); },', 'match r.plan_of {\n    Some(_x) => { return None; },'),
    'plan_from_revise': ('fn plan_look(known: HashMap<ref str, usize>, r: ref TurnRef) -> Option<usize> {\n  match r.plan_of {', 'fn plan_look(known: HashMap<ref str, usize>, r: ref TurnRef) -> Option<usize> {\n  match r.revise_of {'),
    'revise_none': ('match r.revise_of {\n    Some(x) => { return map_get::<ref str, usize>(known, x); },', 'match r.revise_of {\n    Some(_x) => { return None; },'),
    'auto_none': ('match r.auto_of {\n    Some(x) => { return map_get::<ref str, usize>(known, x); },', 'match r.auto_of {\n    Some(_x) => { return None; },'),
    'drop_auto_always': ('if has_auto(vec_get::<TurnRef>(refs, p)) {', 'if true {'),
    'drop_auto_never': ('None => { drop_auto = true; },', 'None => {},'),
    'turn_first_index': ('if !map_contains::<ref str, usize>(known, vec_get::<String>(ids, k)) && len(known) < 1099511627775 {', 'if len(known) < 1099511627775 {'),
    'turn_picked_oob': ('if p < len(refs) {', 'if p <= len(refs) {'),
    'del_turn_known': ('return map_contains::<ref str, usize>(turns, r.turn_id);', 'return true;'),
    'del_corrected_delivered': ('fn del_corrected(turns: HashMap<ref str, usize>, r: ref DelRef) -> Option<usize> {\n  match r.corrected {', 'fn del_corrected(turns: HashMap<ref str, usize>, r: ref DelRef) -> Option<usize> {\n  match r.delivered {'),
    'del_retry_followup': ('fn del_retry(dels: HashMap<ref str, usize>, r: ref DelRef) -> Option<usize> {\n  match r.retry_of {', 'fn del_retry(dels: HashMap<ref str, usize>, r: ref DelRef) -> Option<usize> {\n  match r.followup_of {'),
    'del_followup_none': ('match r.followup_of {\n    Some(x) => { return map_get::<ref str, usize>(dels, x); },', 'match r.followup_of {\n    Some(_x) => { return None; },'),
    'del_delivered_none': ('match r.delivered {\n    Some(x) => { return map_get::<ref str, usize>(turns, x); },', 'match r.delivered {\n    Some(_x) => { return None; },'),
    'id_ref_at': ('Some(at) => { out = vec_push::<IdRef>(move out, IdRef { known: true, at: at }); },', 'Some(at) => { out = vec_push::<IdRef>(move out, IdRef { known: true, at: at / 2 }); },'),
    'id_ref_unknown': ('IdRef { known: true, at: at }', 'IdRef { known: false, at: at }'),
    'text_record_and': ('has_result || vec_get::<TextRef>(rows, i).has_partial }', 'has_result && vec_get::<TextRef>(rows, i).has_partial }'),
    'text_record_partial': ('record: vec_get::<TextRef>(rows, i).has_result || vec_get::<TextRef>(rows, i).has_partial', 'record: vec_get::<TextRef>(rows, i).has_result'),
    'text_included': ('if set_contains::<ref str>(set, vec_get::<String>(text_ids, i)) {', 'if !set_contains::<ref str>(set, vec_get::<String>(text_ids, i)) {'),
    'color_legacy': ('if is_preset(v) || is_legacy(v) || is_lower_hex_color(v) {', 'if is_preset(v) || is_lower_hex_color(v) {'),
    'color_preset': ('if is_preset(v) || is_legacy(v) || is_lower_hex_color(v) {', 'if is_legacy(v) || is_lower_hex_color(v) {'),
    'color_hex': ('if is_preset(v) || is_legacy(v) || is_lower_hex_color(v) {', 'if is_preset(v) || is_legacy(v) {'),
    'space_nbsp': ('if b == 194 && i + 1 < len(s) && s[i + 1] == 160 {', 'if b == 194 && i + 1 < len(s) && s[i + 1] == 161 {'),
    'space_ctl': ('if (b >= 9 && b <= 13) || b == 32 {\n    return 1;\n  }\n  if b == 194', 'if (b >= 9 && b <= 12) || b == 32 {\n    return 1;\n  }\n  if b == 194'),
    'space_end_nbsp': ('if j >= 2 && s[j - 2] == 194 && b == 160 {', 'if j >= 2 && s[j - 2] == 194 && b == 161 {'),
    'space_bom': ('|| (b0 == 239 && b1 == 187 && b2 == 191)', ''),
    'space_2028': ('|| b2 == 168 || b2 == 169 ||', '|| b2 == 168 ||'),
    'tag_max_zero': ('if start >= stop || max_units == 0 {', 'if start >= stop {'),
    'tag_trim_end': ('if w == 0 || w > stop - start {\n      break;', 'if w == 0 || w > stop - start || true {\n      break;'),
    'cut_split': ('if w == 2 && units + 1 == max_units {', 'if w == 2 && units + 2 == max_units {'),
    'cut_units': ('if units + w > max_units {', 'if units + w > max_units + 1 {'),
    'pick_turn': ('(set_contains::<ref str>(a, vec_get::<String>(del_turns, i)) || set_contains::<ref str>(r, vec_get::<String>(del_ids, i))) && !vec_get::<bool>(present, i)', '(set_contains::<ref str>(r, vec_get::<String>(del_ids, i))) && !vec_get::<bool>(present, i)'),
    'pick_referenced': ('(set_contains::<ref str>(a, vec_get::<String>(del_turns, i)) || set_contains::<ref str>(r, vec_get::<String>(del_ids, i))) && !vec_get::<bool>(present, i)', '(set_contains::<ref str>(a, vec_get::<String>(del_turns, i))) && !vec_get::<bool>(present, i)'),
    'pick_present': ('set_contains::<ref str>(r, vec_get::<String>(del_ids, i))) && !vec_get::<bool>(present, i)', 'set_contains::<ref str>(r, vec_get::<String>(del_ids, i)))'),
    'route_missing_source': ('if choice == Choice::Skip || !has_source {', 'if choice == Choice::Skip {'),
    'route_selected': ('Some(c) => { choice = c; },', 'Some(_c) => {},'),
    'route_copy': ('if choice == Choice::Copy {\n    return Route::Copy;', 'if choice == Choice::Copy {\n    return Route::Create;'),
    'route_invalid': ('  return Route::Invalid;', '  return Route::Skip;'),
    'parent_not_equal': ('if string_eq(vec_get::<String>(done, i), p) {', 'if !string_eq(vec_get::<String>(done, i), p) {'),
    'parent_first': ('let mut i: usize = len(done);\n      while i > 0\n        invariant i <= len(done)\n        decreases i\n      {\n        i = i - 1;', 'let mut i: usize = len(done);\n      while i > 0\n        invariant i <= len(done)\n        decreases i\n      {\n        i = i - 1;\n        if i > 0 && string_eq(vec_get::<String>(done, i - 1), p) {\n          i = i - 1;\n        }'),
    'project_at': ('return Target { ok: true, none: false, at: i };', 'return Target { ok: true, none: false, at: 0 };'),
    'project_none': ('if string_eq(target, "none") {', 'if string_eq(target, "nonx") {'),
    'error_limit': ('string_eq(code, "limit")', 'string_eq(code, "limits")'),
    'error_hash': ('string_eq(code, "hash-mismatch")', 'string_eq(code, "hash")'),
    'error_missing': ('string_eq(code, "missing-file")', 'string_eq(code, "missing")'),
    'undo_cut_zero': ('if cut == len(id) || cut == 0 || !is_char_boundary(id, cut) {', 'if cut == len(id) || !is_char_boundary(id, cut) {'),
    'undo_cut_end': ('if cut == len(id) || cut == 0 ||', 'if cut == 0 ||'),
    'undo_group_new': ('Some(found) => { g = found; },', 'Some(_found) => {},'),
    'undo_restored': ('restored = restored + 1;', 'restored = restored;'),
    'undo_touched': ('let _t: bool = set_insert::<ref str>(inout touched, vec_get::<String>(local_ids, j));', 'let _t: bool = false;'),
    'undo_session_kind': ('if vec_get::<bool>(is_session, j) && len(touched)', 'if !vec_get::<bool>(is_turn, j) && len(touched)'),
    'blocked_group_busy': ('if vec_get::<Live>(groups, g).present && vec_get::<Live>(groups, g).busy {', 'if false {'),
    'blocked_busy': ('if vec_get::<Live>(sessions, s).busy {\n        return true;', 'if false {\n        return true;'),
    'blocked_found': ('if !found {\n            return true;', 'if found {\n            return true;'),
    'blocked_same_session': ('if vec_get::<usize>(created_row, c) == s && string_eq(', 'if string_eq('),
    'blocked_name': ('&& string_eq(vec_get::<String>(created_ids, c), vec_get::<String>(live_ids, k)) {', '{'),
    'sets_remove': ('remove: set_contains::<ref str>(have, vec_get::<String>(ids, i))', 'remove: true'),
    'sets_kind': ('if vec_get::<bool>(is_set, i) {', 'if !vec_get::<bool>(is_set, i) {'),
    'link_existing': ('} else if vec_get::<bool>(skipped, e) && vec_get::<bool>(has_existing, e) {', '} else if vec_get::<bool>(skipped, e) {'),
    'link_skipped': ('} else if vec_get::<bool>(skipped, e) && vec_get::<bool>(has_existing, e) {', '} else if vec_get::<bool>(has_existing, e) {'),
    'link_prefix': ('string_eq(subview(key, 0, 8), "session:")', 'true'),
    'link_first': ('kind[s] = k;\n            entry[s] = e;', 'if kind[s] == 0 {\n              kind[s] = k;\n              entry[s] = e;\n            }'),
    'link_local_first': ('if vec_get::<bool>(has_local, e) {\n              k = 1;', 'if vec_get::<bool>(has_local, e) && !vec_get::<bool>(skipped, e) {\n              k = 1;'),
    'pane_terminal': ('} else if vec_get::<Pane>(panes, i).kind == PaneKind::Terminal {', '} else if vec_get::<Pane>(panes, i).kind == PaneKind::Plain {'),
    'pane_dest': ('None => { out = vec_push::<PaneOut>(move out, PaneOut { out: PaneOutKind::Dest, at: 0 }); },', 'None => { out = vec_push::<PaneOut>(move out, PaneOut { out: PaneOutKind::Keep, at: 0 }); },'),
    'pane_notobject': ('PaneOut { out: PaneOutKind::Keep, at: 0 });\n    } else if', 'PaneOut { out: PaneOutKind::Dest, at: 0 });\n    } else if'),
    'pane_route': ('return choice == Choice::Create && has_source;', 'return choice == Choice::Create;'),
    'pane_route_choice': ('return choice == Choice::Create && has_source;', 'return choice != Choice::Skip && has_source;'),
    'set_code_order': ('if failed {\n    return SetCode::WriteFailed;\n  }\n  if overflow {\n    return SetCode::Limit;', 'if overflow {\n    return SetCode::Limit;\n  }\n  if failed {\n    return SetCode::WriteFailed;'),
    'set_code_made': ('return SetCode::Made;', 'return SetCode::Limit;'),
}


def run_mutants(cases):
    src = (HERE / 'root.pruv').read_text()
    failed = False
    for name, (before, after) in MUTANTS.items():
        if args.mutant and args.mutant not in name:
            continue
        assert src.count(before) == 1, (name, src.count(before))
        try:
            exe = build('rust', f'mut_{name}', src.replace(before, after))
        except RuntimeError as err:
            print(f'mutant {name}: rejected ({str(err)[-80:]!r})')
            continue
        try:
            hits = len(diffs(exe, 'pruv', cases))
        except RuntimeError:
            print(f'mutant {name}: detected (runner panicked)', flush=True)
            continue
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
    h, p = shapes('hand/xferapply.rs'), shapes('root.pruv')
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

    def turn_cell(n):
        toks = ['m', str(n)]
        for i in range(n):
            known = lambda: f't{r.randrange(n)}'
            foreign = lambda: f'z{r.randrange(n)}'
            toks += [hx(f't{i}')] + [optx(known() if r.random() < 0.5 else foreign()) for _ in range(3)]
        return ' '.join(toks + [il(list(range(n)))])
    cells.append(('turn_maps_M', turn_cell(2000), 200))
    cells.append(('turn_maps_L', turn_cell(20000), 10))
    nt, nd = 2000, 2000
    toks = ['e', lx([f't{i}' for i in range(nt)]), str(nd)]
    for i in range(nd):
        t = lambda: optx(f't{r.randrange(nt)}' if r.random() < 0.5 else f'z{i}')
        d = lambda: optx(f'd{r.randrange(nd)}' if r.random() < 0.5 else f'y{i}')
        toks += [hx(f'd{i}'), hx(f't{r.randrange(nt)}' if r.random() < 0.9 else 'tz'), t(), t(), d(), d()]
    cells.append(('delegation_maps_M', ' '.join(toks + [il(list(range(nd)))]), 200))
    toks = ['a', '2000']
    for i in range(2000):
        toks += [hx(r.choice(['create', 'create', 'append', 'copy', 'skip'])), '-', b(r.random() < 0.95), optx(f's{r.randrange(997)}' if r.random() < 0.7 else None)]
    cells.append(('apply_plan_M', ' '.join(toks), 50))
    toks = ['u', '5000']
    for i in range(4800):
        toks += ['t', hx(f's{i % 200}/t{i}')]
    for j in range(200):
        toks += ['s', hx(f's{j}')]
    cells.append(('undo_groups_M', ' '.join(toks), 200))
    toks = ['r', '9']
    for i in range(9):
        toks.append('200')
        for j in range(200):
            toks += ['p' if j % 5 else 't', optx(f'S{(i * 7 + j) % 300}' if j % 3 else None)]
    cells.append(('remap_panes_M', ' '.join(toks + [lx([f'S{i}' for i in range(150)])]), 200))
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
    if args.pin:
        lair_copy()
        return 0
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
