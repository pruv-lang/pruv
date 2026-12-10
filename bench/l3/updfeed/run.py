"""LMAP-EH runner: generated cases (boundaries + random) judged by Node on the Lair update feed lines at 654d6c67, hand
Rust and Pruv compared on rs/rust and rs/llvm; mutants of the Pruv source; smoke perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|structure|perf] [--seed N] [--random N] [--rounds N] [--lair-copy DIR]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, math, random, re, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = '654d6c67'
LAIR_FILES = ['src/desktop/update/feed.ts', 'src/desktop/update/asset-keys.ts', 'src/desktop/update/keys.ts',
              'src/desktop/update/types.ts', 'src/shared/release-notes.ts']
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'structure', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=800, help='random cases per piece')
ap.add_argument('--mutant', help='run only the mutants whose name holds this text')
ap.add_argument('--rounds', type=int, default=7)
ap.add_argument('--sizes', default='1000,100000', help='perf M and L call counts')
ap.add_argument('--lair-copy', help='a dir that already holds LAIR_FILES at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)


# ---------------------------------------------------------------- Lair copy and cuts
def lair_copy():
    if args.lair_copy:
        return Path(args.lair_copy).resolve()
    dst = WORK / 'lair'
    for f in LAIR_FILES:
        p = subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{f}'], capture_output=True, text=True)
        if p.returncode:
            raise RuntimeError(p.stderr)
        (dst / f).parent.mkdir(parents=True, exist_ok=True)
        (dst / f).write_text(p.stdout)
    return dst


def check_cuts(lair):
    """LMAP-O form: every line the judge runs is a line of a Lair copy, and each piece is a run of consecutive lines."""
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), '-', '--print-cuts'], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    files = [(lair / f).read_text().split('\n') for f in LAIR_FILES]
    cuts = json.loads(p.stdout)
    for piece in cuts:
        lines = piece.split('\n')
        hit = any(src[i:i + len(lines)] == lines for src in files for i in range(len(src)))
        assert hit, f'judge piece is not a run of Lair lines: {lines[0]}'
    return len(cuts), sum(len(x.split('\n')) for x in cuts)


def node(lair, path, flag=None):
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(path)] + ([flag] if flag else []),
                       capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    return p.stdout


# ---------------------------------------------------------------- JSON values and the host reading
SAFE = 2 ** 53 - 1
I64_MAX, I64_MIN = 2 ** 63 - 1, -2 ** 63
DESKTOP = ['darwin-arm64', 'win32-x64', 'linux-x64', 'linux-arm64']
LINK = ['linux-x64-deb', 'linux-arm64-deb']
SERVER = ['server-linux-x64', 'server-linux-arm64', 'server-darwin-arm64']
KEYS = DESKTOP + LINK + SERVER
KINDS = ['notice', 'new', 'improved', 'fixed']
PLATS = {'darwin': 0, 'win32': 1, 'linux': 2}
ARCHS = {'arm64': 0, 'x64': 1}
ASSET_ERR = ['ok', 'assetShape', 'assetUrl', 'assetSha', 'assetSize', 'assetBuild', 'assetBundleId', 'assetExecutable']
FEED_ERR = {1: 'feedUnreadable', 2: 'feedOuter', 3: 'feedKeyUnknown', 4: 'feedSignature', 5: 'feedPayload',
            11: 'feedFormat', 12: 'feedChannel', 13: 'feedRelease', 14: 'feedFields', 15: 'feedStoreVersion',
            16: 'feedNoAssets', 17: 'feedServerAssets'}


def no_constant(x):
    raise ValueError(x)


def loads(text):
    """The host's JSON.parse: Python json without the NaN / Infinity extensions; None when it throws."""
    try:
        return True, json.loads(text, parse_constant=no_constant)
    except (ValueError, RecursionError):
        return False, None


def is_num(v):
    return isinstance(v, (int, float)) and not isinstance(v, bool)


def safe(v):
    """`Number.isSafeInteger` -> (flag, i64)."""
    if is_num(v) and math.isfinite(v) and float(v).is_integer() and abs(v) <= SAFE:
        return 1, int(v)
    return 0, 0


def well(s):
    """The host's `str`: a lone surrogate becomes U+FFFD (KD-1)."""
    return ''.join('�' if 0xD800 <= ord(ch) <= 0xDFFF else ch for ch in s)


def hx(v):
    return 'x' + (well(v) if isinstance(v, str) else '').encode('utf-8').hex()


def b(x):
    return '1' if x else '0'


def js(v):
    """JSON text of a value (`1e400` for an infinite float)."""
    return json.dumps(v).replace('-Infinity', '-1e400').replace('Infinity', '1e400')


class Host:
    """Facts the judge's --host mode gives (URL parse, signature check), filled before the host lines are written."""
    urls = {}
    good = {}


def url_tokens(url):
    if not isinstance(url, str):
        return ['0', '0', '0', '0', 'x']
    p, u, s, h = Host.urls[url]
    return ['1', str(p), b(u), b(s), hx(h)]


def asset_tokens(v):
    d = v if isinstance(v, dict) else {}
    kind = lambda k: 0 if k not in d else 1 if isinstance(d[k], str) else 2
    ok, size = safe(d.get('size'))
    return [b(isinstance(v, dict))] + url_tokens(d.get('url')) + [hx(d.get('sha256')), str(size), b(ok),
                                                                     hx(d.get('build')), str(kind('bundleId')),
                                                                     str(kind('executable'))]


def changes_tokens(v, version):
    d = v if isinstance(v, dict) else {}
    items = d.get('items')
    same = isinstance(v, dict) and isinstance(d.get('version'), str) and d['version'] == version and isinstance(items, list)
    items = items if isinstance(items, list) else []
    out = [b(same), str(len(items))]
    for it in items:
        i = it if isinstance(it, dict) else {}
        k = i.get('kind')
        out += [str(KINDS.index(k) if isinstance(it, dict) and isinstance(k, str) and k in KINDS else -1),
                hx(i.get('ko')), hx(i.get('en'))]
    return out


def feed_line(text):
    """Host reading of a signed feed text: outer parse, shape, key id, signature, payload, then the info fields."""
    json_ok, outer = loads(text)
    o = outer if isinstance(outer, dict) else {}
    fmt = o.get('format')
    outer_ok = (json_ok and isinstance(outer, dict) and is_num(fmt) and fmt == 1 and isinstance(o.get('keyId'), str)
                and isinstance(o.get('payload'), str) and isinstance(o.get('signature'), str))
    key_id = o.get('keyId') if outer_ok else ''
    sig = outer_ok and Host.good[(o['payload'], o['signature'])]
    payload_ok, info = loads(o['payload']) if outer_ok else (False, None)
    v = info if isinstance(info, dict) else {}
    fmt = v.get('format')
    t = ['F', b(json_ok), b(outer_ok), hx(key_id), b(sig), b(payload_ok), b(isinstance(info, dict)),
         b(is_num(fmt) and fmt == 1), hx(v.get('channel'))]
    rok, rel = safe(v.get('release'))
    t += [str(rel), b(rok)] + [b(isinstance(v.get(k), str)) for k in ('version', 'publishedAt', 'notes')]
    sok, store = safe(v.get('storeVersion'))
    assets = v.get('assets')
    t += [str(store), b(sok), b(isinstance(assets, dict))]
    a = assets if isinstance(assets, dict) else {}
    for k in DESKTOP + LINK:
        t += ['1'] + asset_tokens(a[k]) if k in a else ['0']
    srv = v.get('serverAssets')
    t.append('0' if 'serverAssets' not in v else '1' if isinstance(srv, dict) else '2')
    s = srv if isinstance(srv, dict) else {}
    for k in SERVER:
        t += ['1'] + asset_tokens(s[k]) if k in s else ['0']
    t += changes_tokens(v.get('changes'), v.get('version'))
    return ' '.join(t)


def host_line(cs):
    p = cs['p']
    if p == 'U':
        return 'U ' + ' '.join(url_tokens(cs['v'])[1:])
    if p == 'A':
        return 'A ' + ' '.join(asset_tokens(cs['val']))
    if p == 'F':
        return feed_line(cs['v'])
    if p == 'C':
        return 'C ' + ' '.join(changes_tokens(cs['val'], cs['ver']))
    if p == 'I':
        return 'I ' + hx(cs['v'])
    if p == 'K':
        return f"K {PLATS.get(cs['plat'], -1)} {ARCHS.get(cs['arch'], -1)}"
    if p == 'P':
        info = cs['infov']
        box = info.get('serverAssets') if cs['srv'] else info['assets']
        cur = cs.get('cur')
        known = cur is not None and (cur in ('nan', 'inf', '-inf') or is_num(json.loads(cur)))
        if not known:
            x = 0
        elif cur in ('nan', 'inf'):
            x = I64_MAX
        elif cur == '-inf':
            x = I64_MIN
        else:
            f = json.loads(cur)
            x = I64_MAX if f == math.inf or f >= 2 ** 63 else I64_MIN if f < -2 ** 63 else math.floor(f)
        has = isinstance(box, dict) and cs['key'] in box
        return f"P {hx(info['channel'])} {b(has)} {b(known)} {x} {info['release']}"
    raise ValueError(p)


def answer(cs, code):
    """The judge's answer form from the harness output."""
    p = cs['p']
    if p in ('U', 'I'):
        return code
    if p == 'A':
        return ASSET_ERR[int(code)] + ('' if code == '0' else ':k')
    if p == 'F':
        if code.startswith('0:'):
            return 'ok:changes' if code == '0:1' else 'ok:nochanges'
        n = int(code)
        if n >= 100:
            return f'{ASSET_ERR[n % 100]}:{KEYS[n // 100 - 1]}'
        return FEED_ERR[n]
    if p == 'C':
        return 'ok' if code == '1' else 'undef'
    if p == 'K':
        return ','.join('null' if x == '-1' else KEYS[int(x)] for x in code.split(','))
    if p == 'P':
        return 'asset' if code == 'true' else 'null'
    raise ValueError(p)


# ---------------------------------------------------------------- case generation
URLS = ['https://dl.example/lair.zip', 'https://a', 'http://127.0.0.1:9000/x.zip', 'http://localhost/x', 'http://LOCALHOST/x',
        'http://localhost.:1/x', 'http://127.1/x', 'http://0x7f.0.0.1/x', 'http://[::1]/x', 'http://127.0.0.2/x',
        'http://example.com/x', 'https://u@a/x', 'https://:p@a/x', 'https://u:p@a/x', 'http://u@localhost/x',
        'http://127.0.0.1@evil.example/x', 'ftp://a/x', 'file:///tmp/x', 'not a url', '', 'HTTPS://A.EXAMPLE/x',
        ' https://a/ ', 'https:a', 'https:/a', 'http:localhost', 'javascript:alert(1)', 'https://a/😀', 'http://xn--localhost/',
        'ws://localhost/', 'https://@a/', 'https://:@a/', 'http://localhost:99999/', 'http://%6c%6fcalhost/',
        'http://loc%61lhost/', 'blob:https://a/x', 'https://a\u0000b/', 'https://한국.example/x', 'http://127.0.0.1./x']
SHA_OK = '0123456789abcdef' * 4


def units_text(n, ch='a'):
    w = 2 if ord(ch) > 0xFFFF else 1
    return ch * (n // w) + 'b' * (n % w)


def text_near(r, limit):
    return units_text(r.choice([limit, limit + 1, limit - 1, 0, 1, r.randint(0, limit + 2)]),
                      r.choice(['a', '한', '😀', 'é', '\ud800']))


def sha(r):
    return r.choice([SHA_OK, SHA_OK.upper(), SHA_OK[:63], SHA_OK + '0', SHA_OK[:63] + 'g', SHA_OK[:63] + 'F', '',
                     SHA_OK[:63] + '٠', 'a' * 64, '0' * 64, 'f' * 64, SHA_OK[:62] + '/0', SHA_OK[:63] + ':',
                     ''.join(r.choice('0123456789abcdef') for _ in range(64)), 5, None])


def number(r, lo_ok=1):
    return r.choice([1, 0, -1, lo_ok, 2, 123456, SAFE, SAFE + 1, -SAFE, 1.5, 1.0, 2.0, 0.0, -0.0, math.inf, -math.inf,
                     9007199254740991.0, 1e16, '5', None, True, [], {}])


def junk(r):
    return r.choice([None, True, False, 0, 1, '', 'x', [], {}, [1], {'a': 1}, 1.5])


def asset_value(r):
    v = {'url': r.choice(URLS[:3]), 'sha256': SHA_OK, 'size': r.choice([1, 2048, SAFE]),
         'build': r.choice(['b1', '2026.12.05-1', '빌드'])}
    if r.random() < 0.4:
        v['bundleId'] = 'dev.lair.preview'
    if r.random() < 0.4:
        v['executable'] = 'Lair'
    for _ in range(r.choice([0, 0, 1, 1, 2])):
        k = r.choice(['url', 'sha256', 'size', 'build', 'bundleId', 'executable', 'drop'])
        if k == 'url':
            v['url'] = r.choice(URLS + [5, None])
        elif k == 'sha256':
            v['sha256'] = sha(r)
        elif k == 'size':
            v['size'] = number(r)
        elif k == 'build':
            v['build'] = r.choice(['', 'x', 0, None, '\ud800', ' '])
        elif k in ('bundleId', 'executable'):
            v[k] = r.choice(['', 'x', None, 1, [], {}])
        else:
            v.pop(r.choice(list(v)), None)
    if r.random() < 0.05:
        return junk(r)
    return v


def changes_value(r, version):
    n = r.choice([0, 1, 1, 2, 3, 5, 29, 30, 31, r.randint(1, 12)])
    items = []
    for _ in range(n):
        it = {'kind': r.choice(KINDS), 'ko': r.choice(['고침', 'a', '새 기능 😀']), 'en': r.choice(['Fix', 'New thing'])}
        roll = r.random()
        if roll < 0.08:
            it['kind'] = r.choice(['New', '', 'notices', None, 1, 'fix'])
        elif roll < 0.18:
            it[r.choice(['ko', 'en'])] = text_near(r, 300)
        elif roll < 0.22:
            it[r.choice(['ko', 'en'])] = r.choice([None, 1, '', ['a']])
        elif roll < 0.25:
            it.pop(r.choice(['kind', 'ko', 'en']))
        elif roll < 0.27:
            it = junk(r)
        items.append(it)
    v = {'version': version, 'items': items}
    roll = r.random()
    if roll < 0.06:
        v['version'] = r.choice([version + ' ', '', None, 1])
    elif roll < 0.1:
        v['items'] = junk(r)
    elif roll < 0.12:
        v = junk(r)
    elif roll < 0.14:
        v.pop('version')
    return v


def info_value(r):
    version = r.choice(['0.9.1', '1.0.0-preview.3', '판 2'])
    v = {'format': 1, 'channel': r.choice(['preview', 'preview', 'stable']), 'release': r.choice([1, 42, 1000, SAFE]),
         'version': version, 'storeVersion': r.choice([0, 3]), 'publishedAt': '2026-12-05T00:00:00.000Z',
         'notes': r.choice(['', 'notes', '노트'])}
    v['assets'] = {k: asset_value(r) for k in r.sample(DESKTOP + LINK, r.randint(0, 6))}
    if r.random() < 0.4:
        v['serverAssets'] = {k: asset_value(r) for k in r.sample(SERVER, r.randint(0, 3))}
    if r.random() < 0.6:
        v['changes'] = changes_value(r, version)
    if r.random() < 0.1:
        v['assets']['other-key'] = junk(r)
    for _ in range(r.choice([0, 0, 0, 1, 1, 2])):
        k = r.choice(['format', 'channel', 'release', 'version', 'storeVersion', 'publishedAt', 'notes', 'assets',
                      'serverAssets', 'drop'])
        if k == 'format':
            v[k] = r.choice([0, 2, '1', 1.0, True, None])
        elif k == 'channel':
            v[k] = r.choice(['', 'preview', 'x', 1, None, '\ud800'])
        elif k == 'release':
            v[k] = number(r)
        elif k == 'storeVersion':
            v[k] = number(r, 0)
        elif k in ('version', 'publishedAt', 'notes'):
            v[k] = r.choice(['', 'x', 1, None, []])
        elif k in ('assets', 'serverAssets'):
            v[k] = r.choice([None, [], 'x', 1, {}, [{}]])
        else:
            v.pop(r.choice(list(v)), None)
    return v


def signed(r, payload, sigs, i):
    """An outer feed text over `payload` (its signature is sigs[i]); sometimes a broken outer / signature / key id."""
    o = {'format': 1, 'keyId': 'preview-1', 'payload': payload, 'signature': sigs[i]}
    roll = r.random()
    if roll < 0.08:
        o['signature'] = sigs[(i + 1) % len(sigs)] if len(sigs) > 1 else 'AAAA'
    elif roll < 0.12:
        o['signature'] = r.choice(['', 'AAAA', '!!!', sigs[i][:-4], sigs[i] + 'AA', sigs[i].replace('+', '-')])
    elif roll < 0.18:
        o['keyId'] = r.choice(['preview-2', '__proto__', 'toString', 'hasOwnProperty', '', 'Preview-1', 'preview-1 ',
                               'preview-10', 'constructor'])
    elif roll < 0.24:
        k = r.choice(['format', 'keyId', 'payload', 'signature'])
        if r.random() < 0.5:
            o.pop(k)
        else:
            o[k] = r.choice([None, 1, 2, '1', [], {}, True])
    elif roll < 0.26:
        o = junk(r)
    text = json.dumps(o)
    roll = r.random()
    if roll < 0.03:
        text = r.choice(['', '{', 'NaN', 'nul', '{"format":1,}', text[:-1], '﻿' + text])
    elif roll < 0.05:
        text = ' \n' + text + '\t'
    return text


def gen_cases(lair):
    r = random.Random(args.seed)
    n = args.random
    cases = [{'p': 'U', 'v': u} for u in URLS]
    hosts = ['a', 'localhost', '127.0.0.1', 'LocalHost', '127.0.0.01', '[::1]', 'localhost.', '0', 'evil']
    for _ in range(n):
        cases.append({'p': 'U', 'v': r.choice(['http', 'https', 'HTTP', 'ftp', 'Https', 'ws']) + r.choice(['://', ':', ':/'])
                      + r.choice(['', 'u@', ':p@', 'u:p@', '@']) + r.choice(hosts) + r.choice(['', ':80', ':0', ':x'])
                      + r.choice(['', '/', '/a?b#c'])})
    for v in [{}, [], None, 'x', 1, {'url': 'https://a', 'sha256': SHA_OK, 'size': 1, 'build': 'b'}]:
        cases.append({'p': 'A', 'val': v})
    for _ in range(n):
        cases.append({'p': 'A', 'val': asset_value(r)})
    for _ in range(n):
        ver = r.choice(['1.0', '판', 'v\ud800'])
        cases.append({'p': 'C', 'val': changes_value(r, ver), 'ver': ver})
    for k in ['preview-1', 'preview-2', '__proto__', 'toString', 'hasOwnProperty', 'valueOf', '', 'Preview-1',
              'preview-1\u0000', 'preview-10', 'preview-', 'constructor']:
        cases.append({'p': 'I', 'v': k})
    for p in ['darwin', 'win32', 'linux', 'freebsd', 'aix', 'android', '']:
        for a in ['arm64', 'x64', 'ia32', 'arm', '']:
            cases.append({'p': 'K', 'plat': p, 'arch': a})
    for _ in range(n):
        srv = r.random() < 0.4
        info = {'channel': r.choice(['preview'] * 6 + ['stable', 'Preview', 'preview ', '']),
                'release': r.choice([1, 5, 42, 43, SAFE]),
                'assets': {k: {'url': 'https://a'} for k in r.sample(DESKTOP + LINK, r.randint(0, 3))}}
        if r.random() < 0.6:
            info['serverAssets'] = {k: {'url': 'https://a'} for k in r.sample(SERVER, r.randint(0, 2))}
        box = info.get('serverAssets') if srv else info['assets']
        key = (r.choice(list(box)) if isinstance(box, dict) and box and r.random() < 0.7
               else r.choice(SERVER if srv else DESKTOP + LINK))
        cs = {'p': 'P', 'srv': srv, 'infov': info, 'info': json.dumps(info), 'key': key}
        cur = r.choice([None, '0', '1', '4', '5', '42', '43', '4.5', '42.5', '-1', '1e300', '-1e300', 'nan', 'inf',
                        '-inf', '"5"', 'null', 'true', str(SAFE), str(info['release']), str(info['release'] - 1)])
        if cur is not None:
            cs['cur'] = cur
        cases.append(cs)
    # signed feeds: the judge's --sign signs the payloads with the test key
    payloads = []
    for _ in range(n):
        roll = r.random()
        payloads.append(r.choice(['{', 'NaN', '', '[]', '1', '"x"', 'null', '{"format":1']) if roll < 0.04
                        else js(info_value(r)))
    (WORK / 'sign.json').write_text(json.dumps(payloads))
    sigs = json.loads(node(lair, WORK / 'sign.json', '--sign'))['sigs']
    for i, p in enumerate(payloads):
        cases.append({'p': 'F', 'v': signed(r, p, sigs, i)})
    return cases


def judge_json(cases):
    out = []
    for cs in cases:
        j = {k: v for k, v in cs.items() if k not in ('val', 'infov')}
        if 'val' in cs:
            j['v'] = js(cs['val'])
        out.append(j)
    return out


def host_facts(lair, cases):
    urls = set()
    verify = set()
    for cs in cases:
        if cs['p'] == 'U':
            urls.add(cs['v'])
        vals = [cs['val']] if cs['p'] == 'A' else []
        if cs['p'] == 'F':
            ok, o = loads(cs['v'])
            if ok and isinstance(o, dict) and isinstance(o.get('payload'), str) and isinstance(o.get('signature'), str):
                verify.add((o['payload'], o['signature']))
                pok, info = loads(o['payload'])
                if isinstance(info, dict):
                    for box in (info.get('assets'), info.get('serverAssets')):
                        if isinstance(box, dict):
                            vals += list(box.values())
        for v in vals:
            if isinstance(v, dict) and isinstance(v.get('url'), str):
                urls.add(v['url'])
    urls, verify = sorted(urls), sorted(verify)
    (WORK / 'host.json').write_text(json.dumps({'urls': urls, 'verify': verify}))
    got = json.loads(node(lair, WORK / 'host.json', '--host'))
    Host.urls = dict(zip(urls, got['urls']))
    Host.good = dict(zip(verify, got['good']))


def judged_cases():
    lair = lair_copy()
    pieces, lines = check_cuts(lair)
    print(f'judge: {pieces} pieces, {lines} lines, each a run of lines of the Lair copies at {LAIR_COMMIT}')
    cases = gen_cases(lair)
    (WORK / 'cases.json').write_text(json.dumps(judge_json(cases)))
    ts = node(lair, WORK / 'cases.json').splitlines()
    sp = node(lair, WORK / 'cases.json', '--spec').splitlines()
    assert len(ts) == len(cases) == len(sp)
    host_facts(lair, cases)
    (WORK / 'cases.txt').write_text('\n'.join(host_line(cs) for cs in cases) + '\n')
    for cs, t, s in zip(cases, ts, sp):
        cs['ts'] = t
        cs['spec'] = s
    return cases


# ---------------------------------------------------------------- build and compare
def build(backend, src, tag):
    out = WORK / tag
    out.mkdir(exist_ok=True)
    built = g.compile_pruv('rs', str(src), str(out), backend, ['--manifest', str(Path(src).parent / 'pruv.json')])
    if built['rc']:
        return None, built['errors'] or built['stderr']
    extra = []
    if backend == 'llvm':
        extra, err = g.build_llvm_objects(built['ll'], 'updfeed', str(out))
        if err:
            raise RuntimeError(err)
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', built['rs'])
                       .replace('@HAND@', str(HERE / 'hand' / 'updfeed.rs')))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def compare(exe, cases, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=900)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.splitlines()
    if len(got) != len(cases):
        return None, f'runner printed {len(got)} lines for {len(cases)} cases'
    diffs, kd = [], {}
    for cs, line in zip(cases, got):
        h, s = line.split('|')
        res = {'hand': answer(cs, h), 'pruv': answer(cs, s)}
        if h != s and 'hand' in lanes and 'pruv' in lanes:
            diffs.append(('code', cs['p'], h, s, cs.get('v', '')[:160]))
        for lane in lanes:
            if res[lane] == cs['ts']:
                continue
            if res[lane] == cs['spec']:
                if lane == 'pruv':
                    kd[cs['p']] = kd.get(cs['p'], 0) + 1
                continue
            diffs.append((lane, cs['p'], cs['ts'], res[lane], str(cs.get('v') or cs.get('val'))[:200]))
    return (diffs, kd), None


def show_err(err):
    for e in (err if isinstance(err, list) else [err]):
        print('  ', json.dumps(e)[:400] if not isinstance(e, dict) else
              f"{e.get('line')} {e.get('code')} {e.get('message', '')[:110]} {json.dumps(e.get('counterexample', {}))[:240]}")


def run_cases(cases):
    failed = False
    by_piece = {}
    for cs in cases:
        by_piece[cs['p']] = by_piece.get(cs['p'], 0) + 1
    ts_spec = sum(1 for cs in cases if cs['ts'] != cs['spec'])
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed:'); failed = True; show_err(err)
            continue
        res, err = compare(exe, cases)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        diffs, kd = res
        print(f'rs/{backend}: {len(cases)} cases {by_piece}, {len(diffs)} unexplained differences; TS and spec judge '
              f'differ on {ts_spec}; differing from TS but equal to the spec judge (KD rows): {kd}')
        for d in diffs[:15]:
            print('  DIFF', d)
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants
# (name, [(old, new, count)]) on root.pruv: every occurrence of `old` is replaced; `count` pins how many there are.
MUTANTS = [
    ('url_pass_ok', [('  if has_user || has_pass {\n    return false;', '  if has_user {\n    return false;', 1)]),
    ('url_no_loopback_ip', [('(string_eq(host, "127.0.0.1") || string_eq(host, "localhost"))', 'string_eq(host, "localhost")', 1)]),
    ('url_http_any', [('return protocol == 2 && (string_eq(host, "127.0.0.1") || string_eq(host, "localhost"));', 'return protocol == 2;', 1)]),
    ('sha_upper_ok', [('    if !((c >= 48 && c <= 57) || (c >= 97 && c <= 102)) {', '    if !((c >= 48 && c <= 57) || (c >= 97 && c <= 102) || (c >= 65 && c <= 70)) {', 1)]),
    ('size_zero_ok', [('  if !size_ok || size <= 0 {', '  if !size_ok || size < 0 {', 1)]),
    ('bundle_other_ok', [('  if bundle_kind == 2 {\n    return 6;', '  if bundle_kind == 3 {\n    return 6;', 1)]),
    ('info_fields_before_release', [('  if !release_ok || release <= 0 {\n    return 13;\n  }\n  if !version_str || !published_str || !notes_str {\n    return 14;\n  }',
                                     '  if !version_str || !published_str || !notes_str {\n    return 14;\n  }\n  if !release_ok || release <= 0 {\n    return 13;\n  }', 1)]),
    ('info_store_zero_bad', [('  if !store_ok || store < 0 {', '  if !store_ok || store < 1 {', 1)]),
    ('info_asset_key_index', [('      return 100 * (i + 1) + c;', '      return 100 * i + 100 + c + 100 * (i / 4);', 1)]),
    ('info_server_offset', [('      return 100 * (n + j + 1) + c;', '      return 100 * (j + 1) + c;', 1)]),
    ('info_server_after', [('  if server_kind == 2 {\n    return 17;\n  }\n', '', 1)]),
    ('changes_31', [('  if n < 1 || n > changes_max_items() {', '  if n < 1 || n > changes_max_items() + 1 {', 1)]),
    ('change_text_301', [('  return u >= 1 && u <= changes_max_text();', '  return u >= 1 && u <= changes_max_text() + 1;', 1)]),
    ('change_text_bytes', [('  let u: i64 = units(text);', '  let u: i64 = len(text);', 1)]),
    ('changes_en_free', [(' || !change_text_ok(vec_get::<String>(en, i))', '', 1)]),
    ('units_4byte_1', [('  if c >= 240 {\n    return 2;', '  if c >= 240 {\n    return 1;', 1)]),
    ('key_any_9', [('  return string_eq(key_id, "preview-1");', '  return true;', 1)]),
    ('feed_payload_first', [('  if !sig_good {\n    return 4;\n  }\n  if !payload_ok {\n    return 5;\n  }',
                             '  if !payload_ok {\n    return 5;\n  }\n  if !sig_good {\n    return 4;\n  }', 1)]),
    ('pick_channel_len', [('  if !is_update_channel(channel) {', '  if len(channel) != 7 {', 1)]),
    ('pick_unknown_ok', [('  if !has_asset || !current_known {', '  if !has_asset {', 1)]),
    ('platform_swap', [('  if platform == 2 && arch == 1 {\n    return 2;', '  if platform == 2 && arch == 1 {\n    return 3;', 1)]),
]


def run_mutants(cases):
    mdir = WORK / 'mutants'
    mdir.mkdir(parents=True, exist_ok=True)
    (mdir / 'pruv.json').write_text((HERE / 'pruv.json').read_text())
    results = []
    for name, edits in MUTANTS:
        if args.mutant and args.mutant not in name:
            continue
        m = (HERE / 'root.pruv').read_text()
        for old, new, count in edits:
            assert m.count(old) == count, (name, old, m.count(old))
            m = m.replace(old, new)
        (mdir / 'root.pruv').write_text(m)
        exe, err = build('rust', mdir / 'root.pruv', f'mut_{name}')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, lanes=('pruv',))
            status = ('detected (runner failed)' if rerr else f'detected ({len(res[0])} cases)' if res[0] else 'SURVIVED')
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- structure (fn names, order, loops / ifs / returns)
def run_structure():
    """The same fns in the same order and, per fn, the same count of loops, ifs and returns (a tail expression in the
    hand Rust is a `return` in Pruv)."""
    hand = (HERE / 'hand/updfeed.rs').read_text()
    root = (HERE / 'root.pruv').read_text()
    hf = re.findall(r'^(?:pub )?fn (\w+)', hand, re.M)
    rf = re.findall(r'^(?:pub )?fn (\w+)', root, re.M)
    diffs = 0 if hf == rf else 1
    print(f'fns {len(hf)} hand / {len(rf)} root, name and order diff {diffs}')

    def body(src, name):
        i = src.index(f'fn {name}(')
        i = src.index('\n{', i) if '\n{' in src[i:src.find('\n}', i)] else src.index('{', i)
        return src[i:src.index('\n}', i)]
    for f in hf if hf == rf else []:
        hb, rb = body(hand, f), body(root, f)
        tail = 0 if re.search(r'return [^;]*;\s*$', hb) else 1
        h = (hb.count('while '), len(re.findall(r'\bif ', hb)), hb.count('return ') + tail)
        r = (rb.count('while '), len(re.findall(r'\bif ', rb)), rb.count('return '))
        if h != r:
            print(f'  {f}: hand loops/ifs/returns {h}, root {r}')
            diffs += 1
    print(f'structure diff vs hand: {diffs}')
    return bool(diffs)


# ---------------------------------------------------------------- perf
def run_perf():
    m, l = args.sizes.split(',')
    for _, backend in c.PAIRS:
        exe, err = build(backend, HERE / 'root.pruv', f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {json.dumps(err)[:500]}'); continue
        p = subprocess.run([str(exe), 'perf', str(args.rounds), m, l], capture_output=True, text=True, timeout=1800)
        if p.returncode:
            print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); continue
        rows = dict(line.split() for line in p.stdout.splitlines())
        print(f'rs/{backend} perf, smoke (loaded host), median ns over {args.rounds} rounds, ratio = Pruv / hand')
        for k, v in rows.items():
            if k.endswith('_pruv'):
                h = float(rows[k[:-5] + '_hand'])
                print(f'  {k[:-5]}: hand {h:.0f} pruv {float(v):.0f} ratio {float(v) / h:.2f}')


if __name__ == '__main__':
    bad = False
    if args.only in (None, 'cases', 'mutants'):
        cases = judged_cases()
        if args.only in (None, 'cases'):
            bad |= run_cases(cases)
        if args.only in (None, 'mutants'):
            bad |= run_mutants(cases)
    if args.only in (None, 'structure'):
        bad |= run_structure()
    if args.only in (None, 'perf'):
        run_perf()
    sys.exit(1 if bad else 0)
