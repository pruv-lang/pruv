"""LMAP-EK runner: generated cases (setting lists of every JSON shape and raw URL, provider lists with per-request
answers of every outcome) judged by Node on the Lair source at 590e20c4, hand Rust and Pruv compared through the same
host (harness.rs `norm!` / `check!`) on rs/rust and rs/llvm; mutants of root.pruv; smoke perf cells
(provider_entries_code L, base_url_ok L, model_info_index M/L).
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '590e20c4'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)
LANES = c.PAIRS

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=20000, help='random cases (half norm, half check)')
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--lair-copy', help='a folder holding the two src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, HAND = HERE / 'root.pruv', HERE / 'hand/localprov.rs'

# The exact source lines judged, each asserted once against the files at LAIR_COMMIT: local-providers.ts lines 5-146
# (all of the file after its three import lines) and engine-model.ts line 29 (LOCAL_PROVIDER_KINDS). PRELUDE stands in
# for the three import lines: `wire` / `WireError` / `wireOf` as in shared/i18n/wire.ts (key + args, `i18n` on the
# error), and the two local-context.ts callees as host params (`contextWarnOf` gives no warning, `ollamaShowContexts`
# reads the `__ctx` answer field the case put on the /api/show answer).
PROVIDERS = 'src/backend/local-providers.ts'
ENGINE_MODEL = 'src/shared/engine-model.ts'
IMPORTS = r'''import { wire, WireError, wireOf, type WireText } from '../shared/i18n/wire';
import { contextWarnOf, ollamaShowContexts } from './local-context';
import { LOCAL_PROVIDER_KINDS, type LocalProviderSetting, type LocalProviderView, type LocalModelView, type EngineModel } from '../shared/contracts';'''
KINDS_LINE = "export const LOCAL_PROVIDER_KINDS: readonly LocalProviderKind[] = ['ollama', 'lmstudio', 'llamacpp'];"
PRELUDE = '''type WireText = { key: string; args?: Record<string, string | number> };
const wire = (key: string, args?: Record<string, string | number>): WireText => args ? { key, args } : { key };
class WireError extends Error { i18n: WireText; constructor(i18n: WireText, message: string) { super(message); this.i18n = i18n; } }
const wireOf = (e: unknown): WireText | undefined => e instanceof WireError ? e.i18n : undefined;
const contextWarnOf = (_context: number | undefined): undefined => undefined;
const ollamaShowContexts = (show: Record<string, any>): { max?: number; set?: number } => show.__ctx ?? {};
type LocalProviderKind = 'ollama' | 'lmstudio' | 'llamacpp';
type LocalProviderSetting = any; type LocalProviderView = any; type LocalModelView = any; type EngineModel = any;
'''


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (PRELUDE + the judged lines as of LAIR_COMMIT); spec.ts is the same text (no KD differs, README)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    providers = source_text(PROVIDERS)
    lines = providers.split('\n')
    assert '\n'.join(lines[:3]) == IMPORTS and lines[3] == '', 'imports moved'
    body = '\n'.join(lines[4:146])  # lines 5-146
    assert lines[4].startswith('const object = ') and lines[145] == '}' and not ''.join(lines[146:]).strip()
    em = source_text(ENGINE_MODEL).split('\n')
    assert em[28] == KINDS_LINE, 'LOCAL_PROVIDER_KINDS moved'
    assert providers.count(body) == 1
    print(f'source: {body.count(chr(10)) + 1} local-providers.ts lines (5-146) + engine-model.ts line 29 match {LAIR_COMMIT}')
    s = PRELUDE + KINDS_LINE + '\n' + body + '\n'
    (dst / 'lair.ts').write_text(s)
    (dst / 'spec.ts').write_text(s)
    return dst


# ---------------------------------------------------------------- cases
UNDEF = object()  # an absent key
IDS = ['local', 'ollama', 'lm-1', 'a', 'a' * 24, 'a' * 25, '', 'A', 'a_b', 'a b', 'ab\n', 'é', '0-9', '-', 'x' * 23 + '9',
       'café', 'id\u0000']
KIND_VALUES = ['ollama', 'lmstudio', 'llamacpp', 'Ollama', '', 'ollama ', 'llama.cpp', 'lmstudi']
URLS = ['http://localhost:11434', 'https://h.test', 'http://h.test/', 'http://h.test/v1', 'http://u@h.test',
        'http://u:p@h.test', 'http://:p@h.test', 'http://h.test?', 'http://h.test?x=1', 'http://h.test#', 'http://h.test#f',
        'ftp://h.test', 'HTTP://H.TEST', 'HtTpS://h.test:8443/', ' http://h.test', '\thttp://h.test\n',
        'http:\\\\@h.test', ' http://@h.test', 'http://@h.test', 'https://@h.test', 'hTtPS://@h.test', 'HTTP://@h.test', 'http://h.test/@x',
        'http://h.test:8080', 'http:/h.test', 'http:h.test', 'h.test', '', 'http://', 'http://[::1]:1234', 'http://h.test/.',
        'http://h.test/..', 'http://h.test/%2e', 'https://h.test:443', 'http://h.test:0', 'http://h.test@',
        'http://h@ost@x', 'httpſ://u@h.test', 'http://x\\y@z', 'http://x/@y', 'http://h.test:99999', 'file:///x',
        'data:text/plain,x', 'http://h.test ', 'http://한글.test', 'http://h.test:80/', 'https://h.test:443/']
STATUSES = [400, 404, 405, 418, 500, 501, 503]
POS_VALUES = [4096, 8192, 1, 0, -5, 2.5, 4096.0, 2 ** 53, 2 ** 53 - 1, '4096', None, True, 131072, 65536, 65537, 65539, 3]
NAMES = ['llama3:8b', 'qwen2.5:7b', 'mistral', '', 'a b', '모델', 'tools', 'x/y', 'm']
CAPS = ['completion', 'tools', 'vision', 'Tools', '', 'tool']
ITEM_TYPES = ['llm', 'vlm', 'embedding', 'embeddings', 'Embedding', 'embed', '']


def odd(r):
    return r.choice([None, 3, True, [], {}, 'x', [1]])


def gen_entry(r):
    if r.random() < 0.05:
        return odd(r)
    e = {}
    k = r.random()
    if k < 0.9:
        e['id'] = r.choice(IDS[:5]) if r.random() < 0.7 else r.choice(IDS)
    elif k < 0.95:
        e['id'] = odd(r)
    k = r.random()
    if k < 0.85:
        e['kind'] = r.choice(KIND_VALUES[:3]) if r.random() < 0.85 else r.choice(KIND_VALUES)
    elif k < 0.95:
        e['kind'] = odd(r)
    k = r.random()
    if k < 0.85:
        e['enabled'] = r.choice([True, False])
    elif k < 0.95:
        e['enabled'] = r.choice(['true', 1, 0, None])
    k = r.random()
    if k < 0.92:
        e['baseUrl'] = r.choice(URLS[:3]) if r.random() < 0.6 else r.choice(URLS)
    elif k < 0.97:
        e['baseUrl'] = odd(r)
    return e


def gen_norm(r):
    k = r.random()
    if k < 0.04:
        return None
    if k < 0.08:
        return odd(r)
    return [gen_entry(r) for _ in range(r.choice([0, 1, 1, 2, 2, 3, 4, 5, 7, 8, 8, 9, 12]))]


def answer(r, body, p_ok=0.85):
    """one request's answer: ok with `body`, or a failure"""
    if r.random() < p_ok:
        return {'j': body}
    return r.choice([{'u': 1}, {'s': r.choice(STATUSES)}, {'bad': 1}, {'j': r.choice([[1], 'x', None, 3])}])


def put_pos(r, d, key, p=0.75):
    if r.random() < p:
        d[key] = r.choice(POS_VALUES)


def gen_view(r, i):
    kind = r.choice(['ollama', 'lmstudio', 'llamacpp'])
    setting = {'id': r.choice(IDS[:5]) if r.random() < 0.9 else r.choice(['dup', 'local']), 'kind': kind,
               'baseUrl': f'http://p{i}.test', 'enabled': r.random() < 0.85}
    resp = {}
    if kind == 'ollama':
        resp['/api/version'] = answer(r, {'version': '0.5.1'} if r.random() < 0.8 else {}, 0.9)
        tags = []
        for _ in range(r.choice([0, 1, 2, 3, 5])):
            t = {}
            if r.random() < 0.85:
                t['name'] = r.choice(NAMES) if r.random() < 0.9 else odd(r)
            if r.random() < 0.6:
                t['model'] = r.choice(NAMES) if r.random() < 0.9 else odd(r)
            tags.append(t if r.random() < 0.95 else odd(r))
        resp['/api/tags'] = answer(r, {'models': tags} if r.random() < 0.93 else r.choice([{}, {'models': 'x'}, {'models': {}}]), 0.9)
        ps = []
        for _ in range(r.choice([0, 1, 2, 3])):
            p = {}
            if r.random() < 0.8:
                p['name'] = r.choice(NAMES) if r.random() < 0.9 else odd(r)
            if r.random() < 0.5:
                p['model'] = r.choice(NAMES)
            put_pos(r, p, 'context_length')
            ps.append(p if r.random() < 0.95 else odd(r))
        resp['/api/ps'] = answer(r, {'models': ps} if r.random() < 0.9 else r.choice([{}, {'models': 'x'}]), 0.92)
        shows = {}
        for n in NAMES:
            if r.random() < 0.9:
                body = {}
                if r.random() < 0.8:
                    body['capabilities'] = [r.choice(CAPS) for _ in range(r.choice([0, 1, 2, 3]))] if r.random() < 0.9 else r.choice(['tools', {}, None])
                ctx = {}
                for key in ('max', 'set'):
                    if r.random() < 0.6:
                        ctx[key] = r.choice([4096, 8192, 131072, 65536, 65539, 3, 2 ** 53 - 1])
                body['__ctx'] = ctx
                shows[n] = answer(r, body, 0.92)
        resp['/api/show'] = shows
    elif kind == 'lmstudio':
        def body():
            items = []
            for _ in range(r.choice([0, 1, 2, 3, 4])):
                it = {}
                if r.random() < 0.7:
                    it['type'] = r.choice(ITEM_TYPES) if r.random() < 0.9 else odd(r)
                k = r.random()
                if k < 0.6:
                    it['key'] = r.choice(NAMES)
                elif k < 0.7:
                    it['key'] = odd(r)
                elif k < 0.75:
                    it['key'] = None
                if r.random() < 0.6:
                    it['id'] = r.choice(NAMES) if r.random() < 0.9 else odd(r)
                put_pos(r, it, 'max_context_length')
                if r.random() < 0.8:
                    li = []
                    for _ in range(r.choice([0, 1, 2, 3])):
                        inst = {}
                        if r.random() < 0.9:
                            cfg = {}
                            if r.random() < 0.85:
                                cfg['context_length'] = r.choice([4096, 4096, 8192, 0, '4096', 4096.0, 2.5, None])
                            inst['config'] = cfg if r.random() < 0.95 else odd(r)
                        li.append(inst if r.random() < 0.95 else odd(r))
                    it['loaded_instances'] = li if r.random() < 0.95 else odd(r)
                items.append(it if r.random() < 0.95 else odd(r))
            k = r.random()
            if k < 0.5:
                return {'models': items}
            if k < 0.85:
                return {'data': items}
            if k < 0.93:
                return {'models': None, 'data': items}
            return r.choice([{}, {'models': 'x'}, {'models': None}, {'data': {}}])
        k = r.random()
        resp['/api/v1/models'] = {'j': body()} if k < 0.6 else {'s': r.choice([404, 405, 501])} if k < 0.85 else answer(r, body(), 0)
        if r.random() < 0.9:
            resp['/api/v0/models'] = answer(r, body(), 0.85)
    else:
        items = []
        for _ in range(r.choice([0, 1, 2, 3])):
            it = {}
            if r.random() < 0.9:
                it['id'] = r.choice(NAMES) if r.random() < 0.9 else odd(r)
            if r.random() < 0.7:
                meta = {}
                put_pos(r, meta, 'n_ctx_train', 0.8)
                it['meta'] = meta if r.random() < 0.9 else odd(r)
            items.append(it if r.random() < 0.95 else odd(r))
        resp['/v1/models'] = answer(r, {'data': items} if r.random() < 0.93 else r.choice([{}, {'data': 'x'}]), 0.9)
        props = {}
        k = r.random()
        if k < 0.8:
            dg = {}
            put_pos(r, dg, 'n_ctx', 0.85)
            props['default_generation_settings'] = dg
        elif k < 0.9:
            props['default_generation_settings'] = odd(r)
        resp['/props'] = answer(r, props, 0.9)
    return setting, resp


def gen_check(r):
    n = r.choice([0, 1, 1, 2, 2, 3, 4, 6])
    views = [gen_view(r, i) for i in range(n)]
    lst = [v[0] for v in views]
    em = [f"lair-{s['id']}/{x}" for s in lst for x in NAMES]
    asked = [r.choice(em) if em and r.random() < 0.8 else r.choice(['lair-x/m', '', 'lair-local/', 'local/m'])
             for _ in range(r.choice([0, 1, 2, 3]))]
    return {'t': 'check', 'list': lst, 'resp': [v[1] for v in views], 'asked': asked}


def gen_cases():
    r = random.Random(args.seed)
    cases = []
    # boundaries: every URL and id alone in a kept entry, the list sizes 8 / 9, a duplicate id
    for u in URLS:
        cases.append({'t': 'norm', 'value': [{'id': 'local', 'kind': 'ollama', 'baseUrl': u, 'enabled': True}]})
    for i in IDS:
        cases.append({'t': 'norm', 'value': [{'id': i, 'kind': 'lmstudio', 'baseUrl': 'http://h.test', 'enabled': False}]})
    for n in (8, 9):
        cases.append({'t': 'norm', 'value': [{'id': f'p{k}', 'kind': 'llamacpp', 'baseUrl': 'http://h.test', 'enabled': True}
                                             for k in range(n)]})
    cases.append({'t': 'norm', 'value': [{'id': 'a', 'kind': 'ollama', 'baseUrl': 'http://h.test', 'enabled': True}] * 2})
    for _ in range(args.random // 2):
        cases.append({'t': 'norm', 'value': gen_norm(r)})
    for _ in range(args.random - args.random // 2):
        cases.append(gen_check(r))
    return cases


# ---------------------------------------------------------------- harness encoding: the host's reads
def hx(s):
    return s.encode('utf-8').hex() or '-'


def texts(v):
    return ','.join(hx(x) for x in v) if v else '_'


def ints(v):
    return ','.join(str(x) for x in v) if v else '_'


def b(v):
    return '1' if v else '0'


def st(v):
    return v if isinstance(v, str) else ''


def obj(v):
    """`object(v)`"""
    return v if isinstance(v, dict) else {}


def arr(v):
    """`array(v)`: the items as objects, [] for a non-array"""
    return [obj(x) for x in v] if isinstance(v, list) else []


def pos(v):
    """(Number.isSafeInteger(v), v) for `positive`"""
    if isinstance(v, bool) or not isinstance(v, (int, float)):
        return 0, 0
    if isinstance(v, float) and not v.is_integer():
        return 0, 0
    if abs(v) > 2 ** 53 - 1:
        return 0, 0
    return 1, int(v)


def outcome(a):
    """a request answer as the host classifies it: 0 ok, -1 unreachable, -2 other error, N HTTP status"""
    if a is None:
        return 404
    if 'u' in a:
        return -1
    if 's' in a:
        return a['s']
    if 'bad' in a or not isinstance(a['j'], dict):
        return -2
    return 0


def body_of(a):
    return a['j'] if a is not None and outcome(a) == 0 else {}


def norm_line(value, urls):
    is_arr = isinstance(value, list)
    out = ['N', b(value is None), b(is_arr), len(value) if is_arr else 0]
    if is_arr:
        info = urls.split(',')
        for entry, u in zip(value, info):
            v = obj(entry)
            kind = v.get('kind', UNDEF)
            en = v.get('enabled', UNDEF)
            parts = u.split(':') if u != '0' else None
            out += [hx(st(v.get('id'))), b(isinstance(kind, str)), hx(st(kind)), b(isinstance(en, bool)), b(en is True),
                    b(parts), parts[1] if parts else '-', parts[2] if parts else 0, parts[3] if parts else '-',
                    parts[4] if parts else '-', hx(st(v.get('baseUrl')))]
    return ' '.join(str(x) for x in out)


def show_fields(shows, name):
    a = shows.get(name) if name else None
    o = outcome(a)
    s = body_of(a)
    caps = s.get('capabilities')
    ctx = obj(s.get('__ctx'))
    return [o, b(isinstance(caps, list)), texts([st(x) for x in caps] if isinstance(caps, list) else []),
            ctx.get('max', 0), ctx.get('set', 0)]


def lm_fields(a):
    s = body_of(a)
    m = s.get('models')
    lst = m if m is not None else s.get('data')
    out = [b(isinstance(lst, list)), len(lst) if isinstance(lst, list) else 0]
    for it in (lst if isinstance(lst, list) else []):
        it = obj(it)
        key = it.get('key')
        ctx = [pos(obj(inst.get('config')).get('context_length', UNDEF)) for inst in arr(it.get('loaded_instances'))]
        mx = pos(it.get('max_context_length', UNDEF))
        out += [hx(st(it.get('type'))), b(key is not None), b(isinstance(key, str)), hx(st(key)),
                b(isinstance(it.get('id'), str)), hx(st(it.get('id'))), mx[0], mx[1], ints([x[0] for x in ctx]),
                ints([x[1] for x in ctx])]
    return out


def check_line(cs):
    out = ['C', len(cs['list'])]
    for s, resp in zip(cs['list'], cs['resp']):
        kind = ['ollama', 'lmstudio', 'llamacpp'].index(s['kind'])
        out += [hx(s['id']), kind, b(s['enabled']), hx(s['baseUrl'])]
        if kind == 0:
            tags_a, ps_a, shows = resp.get('/api/tags'), resp.get('/api/ps'), resp.get('/api/show', {})
            tags = body_of(tags_a).get('models')
            out += [outcome(resp.get('/api/version')), outcome(tags_a), b(isinstance(tags, list)),
                    len(tags) if isinstance(tags, list) else 0]
            for t in (tags if isinstance(tags, list) else []):
                t = obj(t)
                name, model = t.get('name'), t.get('model')
                out += [b(isinstance(name, str)), hx(st(name)), b(isinstance(model, str)), hx(st(model))]
                out += show_fields(shows, st(name)) + show_fields(shows, st(model))
            ps = arr(body_of(ps_a).get('models'))
            ctx = [pos(p.get('context_length', UNDEF)) for p in ps]
            out += [outcome(ps_a), texts([st(p.get('name')) for p in ps]) if ps else '_',
                    texts([st(p.get('model')) for p in ps]) if ps else '_', ints([x[0] for x in ctx]), ints([x[1] for x in ctx])]
        elif kind == 1:
            v1, v0 = resp.get('/api/v1/models'), resp.get('/api/v0/models')
            out += [outcome(v1)] + lm_fields(v1) + [outcome(v0)] + lm_fields(v0)
        else:
            ma, pa = resp.get('/v1/models'), resp.get('/props')
            data = body_of(ma).get('data')
            out += [outcome(ma), b(isinstance(data, list)), len(data) if isinstance(data, list) else 0]
            for it in (data if isinstance(data, list) else []):
                it = obj(it)
                m = pos(obj(it.get('meta')).get('n_ctx_train', UNDEF))
                out += [b(isinstance(it.get('id'), str)), hx(st(it.get('id'))), m[0], m[1]]
            p = pos(obj(body_of(pa).get('default_generation_settings')).get('n_ctx', UNDEF))
            out += [outcome(pa), p[0], p[1]]
    out += [len(cs['asked'])] + [hx(a) for a in cs['asked']]
    return ' '.join(str(x) for x in out)


OUTIMPL = ('impl Text for sol::pruv_owned::PruvOwned<u8> { fn s(self) -> String { String::from_utf8(self.as_slice().to_vec()).unwrap() } }\n'
           'impl Ints for sol::pruv_owned::PruvOwned<i64> { fn v(self) -> Vec<i64> { self.as_slice().to_vec() } }')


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
        extra, err = g.build_llvm_objects(sol['ll'], 'localprov', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if sol['ll'] else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    cases = gen_cases()
    (WORK / 'cases.json').write_text(json.dumps(cases, ensure_ascii=False))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [x.split('\t') for x in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    lines = [norm_line(cs['value'], r[2]) if cs['t'] == 'norm' else check_line(cs) for cs, r in zip(cases, rows)]
    (WORK / 'cases.txt').write_text('\n'.join(lines) + '\n')
    return cases, [(r[0], r[1]) for r in rows]


# KD rows (README): accidents of the TS kept by the port; spec.ts = lair.ts, so the count of cases where they differ is 0
# by construction; the cases that hit each one are counted from the inputs.
def kd_hits(cases):
    k = {'KD-1': 0, 'KD-2': 0, 'KD-3': 0}
    for cs in cases:
        if cs['t'] == 'norm':
            if isinstance(cs['value'], list):
                for e in cs['value']:
                    u = obj(e).get('baseUrl')
                    if isinstance(u, str) and re.match(r'^\s|^https?:\\', u, re.I) and '@' in u:
                        k['KD-3'] += 1
            continue
        for s, resp in zip(cs['list'], cs['resp']):
            if not s['enabled']:
                continue
            if s['kind'] == 'ollama':
                tags = body_of(resp.get('/api/tags')).get('models')
                k['KD-1'] += sum(1 for t in tags if obj(t).get('name') == '' and isinstance(obj(t).get('model'), str)
                                 and obj(t).get('model')) if isinstance(tags, list) else 0
            elif s['kind'] == 'lmstudio':
                for a in (resp.get('/api/v1/models'), resp.get('/api/v0/models')):
                    bd = body_of(a)
                    lst = bd.get('models') if bd.get('models') is not None else bd.get('data')
                    if isinstance(lst, list):
                        k['KD-2'] += sum(1 for it in lst if obj(it).get('key') is not None and not isinstance(obj(it).get('key'), str)
                                         and isinstance(obj(it).get('id'), str) and obj(it).get('id'))
    return k


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases), (len(got), len(cases))
    diffs, kd = [], 0
    for cs, (ts, want), line in zip(cases, expect, got):
        h, s = line.split('\t')
        kd += ts != want
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def outcome_kind(cs, want):
    if cs['t'] == 'norm':
        return 'norm:' + want.split(':')[0]
    return 'check'


def run_cases(cases, expect):
    failed = False
    shape = {}
    for cs, (_, want) in zip(cases, expect):
        k = outcome_kind(cs, want) if cs['t'] == 'norm' else 'check:' + ('views' if cs['list'] else 'empty')
        if cs['t'] == 'norm' and want.startswith('E:'):
            k = 'norm:' + want.split('.')[-1]
        shape[k] = shape.get(k, 0) + 1
    states = {}
    for cs, (_, want) in zip(cases, expect):
        if cs['t'] == 'check' and cs['list']:
            for v in want.split('|')[0].split(';'):
                st_ = v.split(':')[0]
                states[st_] = states.get(st_, 0) + 1
    print(f'cases: {len(cases)} {dict(sorted(shape.items()))}; view states {states}; KD hits {kd_hits(cases)}')
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        res, err = compare(exe, cases, expect)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        by = {}
        for lane, cs, _, _ in diffs:
            k = f"{lane}:{cs['t']}"
            by[k] = by.get(k, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}; judged by spec (= lair.ts): '
              f'{kd} where spec and TS differ')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, json.dumps(cs, ensure_ascii=False)[:900], '\n    want', want[:400], '\n    got ', got[:400])
        failed |= bool(diffs) or kd != 0
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('positive_unsafe', 'if safe_int && v > 0 { return v; }', 'if v > 0 { return v; }'),
    ('list_max9', 'if n > 8 { return 3; }', 'if n > 9 { return 3; }'),
    ('id_len25', 'if len(id) < 1 || len(id) > 24 { return false; }', 'if len(id) < 1 || len(id) > 25 { return false; }'),
    ('id_upper', 'return (b >= 97 && b <= 122) || (b >= 48 && b <= 57) || b == 45;',
     'return (b >= 65 && b <= 122) || (b >= 48 && b <= 57) || b == 45;'),
    ('dedup_off', 'if !id_ok(vec_get::<String>(ids, i)) || seen_before(ids, i) { return i * 8 + 1; }',
     'if !id_ok(vec_get::<String>(ids, i)) { return i * 8 + 1; }'),
    ('kind_order', 'if kinds[i] < 0 || enabled_bool[i] != 1 { return i * 8 + 2; }', 'if kinds[i] < 0 { return i * 8 + 2; }'),
    ('hash_byte', 'if raw[i] == 63 || raw[i] == 35 { return false; }', 'if raw[i] == 63 { return false; }'),
    ('at_off', 'return !userinfo_at(raw);', 'return true;'),
    ('at_https', 'if byte_ci(raw[4], 115) { i = 5; }', 'if raw[4] == 115 { i = 5; }'),
    ('path_slash', 'return len(p) == 0 || (len(p) == 1 && p[0] == 47);', 'return len(p) <= 1;'),
    ('fallback_405', 'return status == 404 || status == 405 || status == 501;', 'return status == 404 || status == 501;'),
    ('embeddings', 'return string_eq(item_type, "embedding") || string_eq(item_type, "embeddings");',
     'return string_eq(item_type, "embedding");'),
    ('lm_v1', 'if !v1 || len(contexts) == 0 { return 0; }', 'if len(contexts) == 0 { return 0; }'),
    ('lm_every', 'if contexts[i] <= 0 || contexts[i] != first { return 0; }', 'if contexts[i] <= 0 { return 0; }'),
    ('output_cap', 'if q < 16384 { return q; }', 'if q < 16383 { return q; }'),
    ('source_kind', 'if kind == 1 { return 2; }\n  return 3;', 'if kind == 1 { return 3; }\n  return 3;'),
    ('views_state', 'if enabled[i] == 1 && states[i] == 0 { out = vec_push::<i64>(move out, i); }',
     'if enabled[i] == 1 { out = vec_push::<i64>(move out, i); }'),
    ('name_lm', 'if string_eq(raw, "lmstudio") { return 1; }', 'if string_eq(raw, "lmstudio") { return 2; }'),
    ('provider_name', 'return string_from("LM Studio (Lair)");', 'return string_from("LM-Studio (Lair)");'),
    ('pick_present', 'if kind == 1 { use_first = first_present; }', 'if kind == 1 { use_first = first_is_str; }'),
    ('tools_word', 'if string_eq(vec_get::<String>(caps, i), "tools") { return 1; }',
     'if string_eq(vec_get::<String>(caps, i), "tool") { return 1; }'),
    ('running_model', 'string_eq(vec_get::<String>(ps_names, i), name) || string_eq(vec_get::<String>(ps_models, i), name)',
     'string_eq(vec_get::<String>(ps_names, i), name)'),
    ('info_last', 'if string_eq(vec_get::<String>(engine_models, i), asked) { return i; }',
     'if string_eq(vec_get::<String>(engine_models, i), asked) && i > 0 { return i; }'),
    ('unreachable', 'if unreachable { return 1; }', 'if unreachable { return 2; }'),
    ('engine_slash', 'out = string_push_str(move out, "/");', 'out = string_push_str(move out, ":");'),
]

VERIFY_CODES = {'ensures', 'assert', 'requires', 'invariant_entry', 'invariant_preserved', 'decreases', 'call_requires'}


def run_mutants(cases, expect):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    for name, old, new in MUTANTS:
        assert src.count(old) == 1, name
        d = mdir / name
        if d.exists():
            shutil.rmtree(d)
        d.mkdir(parents=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else None
            status = f'rejected ({code})' if code in VERIFY_CODES else f'BROKEN ({str(err)[:160]})'
        else:
            res, rerr = compare(exe, cases, expect, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED'
        shutil.rmtree(WORK / f'mut_{name}', ignore_errors=True)
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' or r['status'].startswith('BROKEN') for r in results)


# ---------------------------------------------------------------- perf (smoke, loaded)
def run_perf():
    failed = False
    for _, backend in LANES:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: no perf cell (root refused: {str(err)[:160]})'); failed = True; continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds)], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); failed = True; continue
        rows = {}
        for line in p.stdout.splitlines():
            j = json.loads(line)
            rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke, loaded (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                print(f"  {lane[:-5]:<22} {n:<2} calls {j['calls']:<7} pruv {j['per_call_ns']:>8} hand {h['per_call_ns']:>8} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {j['allocs_per_round']}/{h['allocs_per_round']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")
                failed |= j['check'] != h['check']
    return failed


def check_structure():
    """the pub fn names of root.pruv and the hand, in file order (same entries, same order)"""
    pat = re.compile(r'^pub fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} pub fns in root.pruv, {len(hd)} in hand, '
          + ('same names in the same order' if pv == hd else f'DIFFER {pv} != {hd}'))
    return pv != hd


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, expect = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, expect)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, expect)
if args.only in (None, 'perf'):
    failed |= run_perf()
sys.exit(1 if failed else 0)
