"""LMAP-BA runner: generated cases (boundaries + random) judged by Node on the Lair source at 5a1b2e62, hand Rust and
Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of root.pruv; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells ...] [--lair-copy DIR]"""
import sys
sys.dont_write_bytecode = True
import argparse, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path('/Users/spica4345/Projects/lair')
LAIR_COMMIT = '5a1b2e62'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=9)
ap.add_argument('--cells', default='gpus:8,gpus:1000,apps:64,apps:10000,fdinfo:1024,fdinfo:65536,ioreg:8192,ioreg:1048576',
                help='perf cells <cell>:<size> (gpus csv lines, apps XML blocks, fdinfo bytes, ioreg bytes; M then L)')
ap.add_argument('--lair-copy', help='a folder holding the three src/ files at LAIR_COMMIT (lanes without the Lair repo)')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/gpuparse.rs'

# The exact source lines judged, per file, in order; each asserted once against the file at LAIR_COMMIT:
# gpu-nvidia.ts line 5 (MIB) and lines 10-57 (mib, splitName, parseNvidiaGpus, NvidiaApp, xmlText, parseNvidiaApps; the
# retry state at 6-8 and the command runners after 57 not ported), gpu-mac.ts lines 5-18 (clampPercent, parseIoreg) and
# gpu-amd.ts lines 40-62 (UNIT, sizeOf, parseFdinfo). The private pieces get one export line (EXPORTS).
NVIDIA = 'src/backend/system-resources/gpu-nvidia.ts'
MAC = 'src/backend/system-resources/gpu-mac.ts'
AMD = 'src/backend/system-resources/gpu-amd.ts'
PIECES = [
    (NVIDIA, r'''const MIB = 1024 * 1024;'''),
    (NVIDIA, r'''const mib = (text: string): number | null => /^\d+$/.test(text.trim()) ? Number(text.trim()) * MIB : null;

/** csv 한 줄에서 앞 칸 수만큼과 뒤 칸 수만큼을 떼고 가운데를 이름으로 돌려준다(이름에 쉼표가 있어도 맞는다). */
function splitName(line: string, head: number, tail: number): { head: string[]; name: string; tail: string[] } | undefined {
  const cells = line.split(',').map(cell => cell.trim());
  if (cells.length < head + tail + 1) return undefined;
  return { head: cells.slice(0, head), name: cells.slice(head, cells.length - tail).join(', '), tail: cells.slice(cells.length - tail) };
}

export function parseNvidiaGpus(output: string): GpuSample[] {
  const found: GpuSample[] = [];
  for (const line of output.split('\n')) {
    const parts = line.trim() ? splitName(line, 0, 3) : undefined;
    if (!parts) continue;
    const [busy, used, total] = parts.tail;
    found.push({ name: parts.name, vendor: 'nvidia', busyPercent: /^\d+$/.test(busy) ? Math.min(100, Number(busy)) : null, memoryUsed: mib(used), memoryTotal: mib(total), unified: false });
  }
  return found;
}

export interface NvidiaApp { pid: number; name: string; /** 바이트. 모르면 null. */ memory: number | null }

const xmlText = (text: string): string => text.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&apos;/g, "'").replace(/&amp;/g, '&');

/**
 * nvidia-smi -q -x 출력의 <process_info> 들. --query-compute-apps 는 compute 앱만 주고 그래픽 앱(type G, C+G)은 빠지지만
 * 이 XML 은 둘 다 준다(--query-* 에는 그래픽 앱을 함께 얻는 길이 없어 -q -x 로 한 번에 읽는다). 같은 pid 가 장치 여럿에 나오면 메모리를 더한다.
 * used_memory 는 "1024 MiB" 모양이고 윈도우 WDDM 에서는 "N/A" 일 수 있다(그러면 null).
 */
export function parseNvidiaApps(output: string): NvidiaApp[] {
  const byPid = new Map<number, NvidiaApp>();
  for (const block of output.split('<process_info>').slice(1)) {
    const body = block.split('</process_info>')[0];
    const tag = (name: string): string => new RegExp(`<${name}>([^<]*)</${name}>`).exec(body)?.[1].trim() ?? '';
    const pid = tag('pid');
    if (!/^\d+$/.test(pid)) continue;
    const used = /^(\d+)\s*MiB$/i.exec(tag('used_memory'));
    const memory = used ? Number(used[1]) * MIB : null;
    const fullName = xmlText(tag('process_name'));
    const before = byPid.get(Number(pid));
    if (before) {
      if (memory !== null) before.memory = (before.memory ?? 0) + memory;
      continue;
    }
    byPid.set(Number(pid), { pid: Number(pid), name: /[^\\/]*$/.exec(fullName)?.[0] || fullName, memory });
  }
  return [...byPid.values()];
}'''),
    (MAC, r'''const clampPercent = (value: number): number => Math.min(100, Math.max(0, value));

/** ioreg -r -d 1 -c IOAccelerator 출력을 GPU 하나씩으로 읽는다. 항목은 "+-o " 줄로 나뉜다. */
export function parseIoreg(output: string): GpuSample[] {
  const found: GpuSample[] = [];
  for (const block of output.split(/\n(?=\s*\+-o )/)) {
    const busy = /"Device Utilization %"\s*=\s*(\d+)/.exec(block)?.[1];
    const used = /"In use system memory"\s*=\s*(\d+)/.exec(block)?.[1];
    if (busy === undefined && used === undefined) continue;
    const name = /"model"\s*=\s*"([^"]+)"/.exec(block)?.[1] ?? 'Apple GPU';
    found.push({ name, vendor: 'apple', busyPercent: busy === undefined ? null : clampPercent(Number(busy)), memoryUsed: used === undefined ? null : Number(used), memoryTotal: null, unified: true });
  }
  return found;
}'''),
    (AMD, r'''const UNIT: Record<string, number> = { '': 1, B: 1, KiB: 1024, MiB: 1024 ** 2, GiB: 1024 ** 3 };

/** "123 KiB" 같은 fdinfo 값을 바이트로. 모르는 단위는 null. */
function sizeOf(value: string | undefined): number | null {
  const match = value === undefined ? null : /^(\d+)\s*([A-Za-z]*)$/.exec(value.trim());
  const unit = match ? UNIT[match[2]] : undefined;
  return match && unit !== undefined ? Number(match[1]) * unit : null;
}

/**
 * fdinfo 파일 하나의 VRAM 바이트. amdgpu 항목이 아니면 null. drm-resident-vram 을 우선하고 없을 때만 옛 이름 drm-memory-vram 을 쓴다(둘을 더하지 않는다).
 * key 는 같은 장치·같은 클라이언트를 한 번만 세기 위한 (drm-pdev, drm-client-id) 짝이다.
 */
export function parseFdinfo(content: string): { key: string; vram: number } | null {
  const values = new Map<string, string>();
  for (const line of content.split('\n')) {
    const at = line.indexOf(':');
    if (at > 0) values.set(line.slice(0, at).trim(), line.slice(at + 1).trim());
  }
  if (values.get('drm-driver') !== 'amdgpu') return null;
  const vram = sizeOf(values.get('drm-resident-vram')) ?? sizeOf(values.get('drm-memory-vram'));
  return vram === null ? null : { key: `${values.get('drm-pdev') ?? ''}|${values.get('drm-client-id') ?? ''}`, vram };
}'''),
]
EXPORTS = 'export { MIB, mib, splitName, xmlText, clampPercent, sizeOf, UNIT };'

# The known differences (README KD rows), each one copy of lair.ts the judge runs; spec.ts holds all three.
# KD-1: JS `trim()` / `\s` also take Unicode white space (NBSP, U+2028, BOM, U+3000, ...); the port takes ASCII only.
WS = r'[\t\n\v\f\r ]'
KD1 = [('.trim()', rf".replace(/^{WS}+|{WS}+$/g, '')"), (r'\s', WS)]
# KD-2: `UNIT[unit]` also reads inherited keys (`constructor`, `toString`, `__proto__` -> NaN); the port reads own keys.
KD2 = [('const unit = match ? UNIT[match[2]] : undefined;',
        'const unit = match ? (Object.hasOwn(UNIT, match[2]) ? UNIT[match[2]] : undefined) : undefined;')]
# KD-3: `Number(digits)` is a double; the port's i64 counts saturate at 2^53 (MiB counts at 2^33 before the scale).
KD3 = [('Number(text.trim()) * MIB', 'Math.min(Number(text.trim()), 2 ** 33) * MIB'),
       ('Number(used[1]) * MIB', 'Math.min(Number(used[1]), 2 ** 33) * MIB'),
       ('before.memory = (before.memory ?? 0) + memory', 'before.memory = Math.min((before.memory ?? 0) + memory, 2 ** 53)'),
       ('Number(pid)', 'Math.min(Number(pid), 2 ** 53)'),
       ('memoryUsed: used === undefined ? null : Number(used)', 'memoryUsed: used === undefined ? null : Math.min(Number(used), 2 ** 53)'),
       ('Number(match[1]) * unit', 'Math.min(Number(match[1]) * unit, 2 ** 53)')]
KD_COUNTS = {'.trim()': None, r'\s': None, 'Number(pid)': 3}


def edit(s, edits):
    for old, new in edits:
        n = s.count(old)
        assert n == KD_COUNTS.get(old, 1) or (KD_COUNTS.get(old, 1) is None and n > 0), (old, n)
        s = s.replace(old, new)
    return s


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    """lair.ts (the judged lines as of LAIR_COMMIT + EXPORTS), kd1.ts / kd2.ts / kd3.ts (one KD each), spec.ts (all)"""
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    texts = {}
    for path, w in PIECES:
        if path not in texts:
            texts[path] = source_text(path).split('\n')
        lines = texts[path]
        n = w.count('\n') + 1
        hits = sum(1 for i in range(len(lines)) if '\n'.join(lines[i:i + n]) == w)
        assert hits == 1, (path, w[:60], hits)
    print(f'source: {sum(w.count(chr(10)) + 1 for _, w in PIECES)} lines in {len(PIECES)} pieces match {LAIR_COMMIT} once each')
    s = '\n\n'.join(w for _, w in PIECES) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    (dst / 'kd1.ts').write_text(edit(s, KD1))
    (dst / 'kd2.ts').write_text(edit(s, KD2))
    (dst / 'kd3.ts').write_text(edit(s, KD3))
    (dst / 'spec.ts').write_text(edit(edit(edit(s, KD3), KD2), KD1))
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


UWS = ['\u00a0', '\u2028', '\ufeff', '\u3000', '\u1680', '\u200b', '\x85']   # \u200b and NEL are not JS white space
BIG = ['9007199254740992', '9007199254740993', '8589934592', '8589934593', '8796093022207', '8796093022208',
       '99999999999999999999', '1' + '0' * 30, '0' * 40 + '7', '9223372036854775807', '18446744073709551616']
NUMS = ['0', '1', '7', '00', '007', '42', '99', '100', '101', '150', '255', '1024', '65535', '4294967296'] + BIG
SP = ['', ' ', '  ', '\t', '\r', '\n', '\v', '\f'] + UWS


def pins_m():
    vals = ['', ' ', 'x', '1.5', '-1', '+1', '1e3', '0x10', '1 2', '[N/A]', 'N/A', '١٢', '７', '12a', 'a12']
    vals += NUMS + [a + n + b for n in ('5', '1024', BIG[3]) for a in SP for b in ('', ' ', '\n', '\u00a0', '\u3000')]
    return [{'p': 'M', 't': hx(v)} for v in vals]


UNITS = ['', 'B', 'KiB', 'MiB', 'GiB', 'b', 'kib', 'KIB', 'KB', 'MB', 'TiB', 'Ki', 'K', 'constructor', 'toString',
         '__proto__', 'valueOf', 'hasOwnProperty', 'iB', 'GiBB', 'é']


def size_texts():
    vals = ['', ' ', 'KiB', '-1 KiB', '1.5 KiB', '1,024 KiB', '12 34', '١٢ KiB', 'KiB 12', '0x10']
    vals += [n + sp + u for n in ('0', '5', '123', '1024') for sp in ('', ' ') for u in UNITS]
    vals += [n + ' ' + u for n in BIG for u in ('', 'B', 'KiB', 'MiB', 'GiB', 'constructor')]
    vals += [a + '7' + m + 'MiB' + b for a in ('', ' ', '\u00a0', '\ufeff') for m in ('', ' ', '\t', '  ', '\u00a0', '\u2028')
             for b in ('', ' ', '\r', '\u3000')]
    return vals


def pins_s():
    out = [{'p': 'S', 'has': 0, 't': '-'}, {'p': 'S', 'has': 0, 't': hx('5 KiB')}]
    return out + [{'p': 'S', 'has': 1, 't': hx(v)} for v in size_texts()]


def pins_p():
    return [{'p': 'P', 'v': v} for v in (-2 ** 53, -101, -1, 0, 1, 50, 99, 100, 101, 1000, 2 ** 53)]


def gpu_line(r):
    cells = r.choice([0, 1, 2, 3, 4, 4, 4, 5, 5, 6, 8])
    out = []
    for _ in range(cells):
        k = r.random()
        if k < 0.35:
            v = r.choice(NUMS[:14]) if r.random() < 0.85 else r.choice(BIG)
        elif k < 0.5:
            v = r.choice(['[N/A]', 'N/A', '', '1.5', '-1', '[Not Supported]', '12 MiB'])
        else:
            v = r.choice(['NVIDIA GeForce RTX 4090', 'Tesla T4', 'A', '', '한글 GPU', 'Quadro "P"', 'x|y', '😀'])
        out.append(r.choice(SP[:3] + [r.choice(SP)]) + v + r.choice(['', ' ', ' ', r.choice(SP)]))
    return ','.join(out)


def gpu_text(r):
    lines = [gpu_line(r) for _ in range(r.choice([0, 1, 1, 2, 3, 6]))]
    return r.choice(['\n', '\r\n', '\n\n']).join(lines) + r.choice(['', '\n', '\r\n'])


GPU_PINS = ['', '\n', '\n\n', ' ', '\u00a0', '\u00a0\n', 'a,1,2,3', 'GPU, 50, 1024, 8192', 'GPU,50,1024,8192\n',
            'NVIDIA GeForce RTX 4090, Founders, 7, 100, 24564', 'a, b , c,,1,2,3', ',,,', ',,', 'x,1,2', '1,2,3',
            'GPU, 150, 0, 0', 'GPU, 100, [N/A], [N/A]', 'GPU, 101, 1.5, -1', 'GPU, 99999999999999999999, 8589934593, 1e3',
            'GPU, 7\u00a0, 1024, 1024', 'GPU\u00a0, 7, \u20281024, 1024\u3000', '\u00a0GPU, 7, 1, 2\r\n\r\nB, 8, 3, 4',
            'GPU, 7, 1, 2\n\u00a0\nB, 8, 3, 4', 'GPU, 007, 0001, 00', '😀, 1, 2, 3', '\t \v, 1, 2, 3']


def app_block(r):
    def tag(name, val):
        if r.random() < 0.06:
            return ''
        if r.random() < 0.04:
            return f'<{name}>{val}'                       # unclosed
        if r.random() < 0.04:
            return f'<{name} x="1">{val}</{name}>'        # attributes: not the tag
        if r.random() < 0.03:
            return f'<{name}><{name}>{val}</{name}>'
        return f'<{name}>{val}</{name}>'
    pid = r.choice(['12', '12', '13', '007', '7', ' 12 ', '\n44\n', '', 'x', '1.5', '-1', '\u00a012'] + BIG[:4])
    mem = r.choice(['1024 MiB', '1024MiB', '1024 mib', '1024 MIB', 'N/A', '1024  MiB', '1024\tMiB', '1024 MB', '',
                    ' 5 MiB ', '1024 MiB x', '1024\u00a0MiB', '8589934592 MiB', '8589934593 MiB', '99999999999999999999 MiB',
                    '0 MiB', '1 Mib'])
    name = r.choice(['C:\\Program Files\\App\\app.exe', '/usr/bin/Xorg', 'Xorg', '', 'a/', 'a\\', '/', '\\', '&amp;',
                     'C:\\a &amp; b\\c&lt;d&gt;.exe', 'x/&quot;y&apos;', '&amp;lt;', '&lt;/x', 'a/b\\c/d', 'é/가/😀',
                     ' /a/b ', '&#47;x', 'a&gt;/b'])
    parts = [tag('pid', pid), tag('type', r.choice(['C', 'G', 'C+G'])), tag('process_name', name), tag('used_memory', mem)]
    r.shuffle(parts) if r.random() < 0.2 else None
    sep = r.choice(['\n', '', '\n\t\t\t'])
    return sep.join(parts)


def app_text(r):
    out = r.choice(['', '<?xml version="1.0" ?>\n<nvidia_smi_log>\n<processes>\n', '<pid>9</pid>'])
    for _ in range(r.choice([0, 1, 2, 3, 4, 8])):
        open_, close = r.choice([('<process_info>', '</process_info>')] * 6 + [('<process_info>', ''), ('<process_info >', '</process_info>')])
        out += open_ + '\n' + app_block(r) + '\n' + close + r.choice(['\n', '', '<pid>99</pid>'])
    return out + r.choice(['', '</processes>\n</nvidia_smi_log>\n'])


def pi(*inner):
    return ''.join(f'<process_info>{x}</process_info>' for x in inner)


APP_PINS = ['', '<process_info>', pi(''), pi('<pid>1</pid>'), pi('<pid>1</pid><used_memory>5 MiB</used_memory>'),
            pi('<pid>1</pid><used_memory>N/A</used_memory>', '<pid>1</pid><used_memory>3 MiB</used_memory>'),
            pi('<pid>1</pid><used_memory>2 MiB</used_memory>', '<pid>01</pid><used_memory>3 MiB</used_memory><process_name>b</process_name>'),
            pi('<pid>1</pid><process_name>a/b/c.exe</process_name>', '<pid>2</pid><process_name>C:\\x\\y.exe</process_name>'),
            pi('<pid>3</pid><process_name>a/</process_name>', '<pid>4</pid><process_name>&amp;/</process_name>'),
            pi('<pid>5</pid><process_name>&amp;lt;</process_name>', '<pid>6</pid><process_name>&lt;&gt;&quot;&apos;&amp;</process_name>'),
            pi('<pid><pid>7</pid>'), pi('<pid>7</pidx></pid>'), pi('<pid>7</pid></pid><pid>8</pid>'),
            '<process_info><pid>9</pid>', '<pid>1</pid>' + pi('<pid>2</pid>'), pi('<pid>10</pid>') + '</process_info>' + pi('<pid>11</pid>'),
            pi('<pid>12</pid><used_memory>8589934592 MiB</used_memory>', '<pid>12</pid><used_memory>8589934592 MiB</used_memory>'),
            pi('<pid>9007199254740993</pid>', '<pid>9007199254740992</pid><used_memory>1 MiB</used_memory>'),
            pi('<pid>\u00a013</pid>', '<pid>14</pid><used_memory>1\u00a0MiB</used_memory><process_name>\u3000a\u3000</process_name>'),
            pi('<pid>15</pid><process_name>a</process_name><process_name>b</process_name>')]


def ioreg_block(r):
    lines = []
    for _ in range(r.choice([0, 1, 2, 3, 4])):
        k = r.random()
        sp = r.choice(['', ' ', ' ', '  ', '\t', '\n', '\u00a0'])
        if k < 0.3:
            lines.append(f'"Device Utilization %"{sp}={r.choice(SP[:3])}{r.choice(NUMS[:12] + BIG[:3] + ["x", "-1", ""])}')
        elif k < 0.6:
            lines.append(f'"In use system memory"{sp}={r.choice(SP[:3])}{r.choice(NUMS + ["x", ""])}')
        elif k < 0.8:
            model = r.choice(['Apple M2 Max', '', 'a\\b', '가', 'x y'])
            lines.append(f'"model"{sp}={r.choice(SP[:3])}"{model}"')
        else:
            lines.append(r.choice(['"In use system memory (driver)"=5', '"Device Utilization %%"=5', '"model" = Apple',
                                   '"PerformanceStatistics" = {', '}', '"model" = "a"b"', '"MODEL" = "x"']))
    return r.choice([',', '\n', '\n  ']).join(lines)


def ioreg_text(r):
    out = []
    for _ in range(r.choice([0, 1, 1, 2, 3, 5])):
        head = r.choice(['+-o AGXAcceleratorG14X  <class AGXAcceleratorG14X>', '+-o X', '+-oX', ' +-o Y', '\u00a0+-o Z',
                         '\t+-o W', '', '| +-o V'])
        out.append(head + '\n' + ioreg_block(r))
    return r.choice(['\n', '\n\n', '\n \n']).join(out)


IOREG_PINS = ['', '+-o X', '"Device Utilization %"=5', '"In use system memory"=0', '"Device Utilization %" = 150',
              '+-o A\n"model" = "M1"\n"Device Utilization %"=5\n+-o B\n"In use system memory"=7',
              '+-o A\n"model" = "M1"\n"Device Utilization %"=5\n\u00a0+-o B\n"In use system memory"=7',
              '+-o A\n"Device Utilization %"=5\n\n  \n  +-o B\n"model"="x"', '"model" = ""\n"Device Utilization %"=1',
              '"model"="a"\n"model"="b"\n"Device Utilization %"=1\n"Device Utilization %"=2',
              '"In use system memory"=99999999999999999999\n"Device Utilization %"=99999999999999999999',
              '"In use system memory"\n=\n5', '"In use system memory"=\u00a05', '"model" = "a\nb"\n"In use system memory"=1',
              '"In use system memory (driver)"=5', '"Device Utilization %" :5', '"In use system memory"x7\n"model"="m"', '"model" : "m"\n"Device Utilization %"=1', '"Device Utilization %"=007', '+-o \n+-o \n']


FD_KEYS = ['drm-driver', 'drm-resident-vram', 'drm-memory-vram', 'drm-pdev', 'drm-client-id', 'pos', 'drm-memory-gtt',
           'drm-engine-gfx', '', 'drm-driver ', ' drm-pdev', 'DRM-DRIVER', 'drm-driver\u00a0', 'drm-resident-vram:x']
FD_VALS = {'drm-driver': ['amdgpu', 'amdgpu', ' amdgpu ', 'i915', 'AMDGPU', 'amdgpu\u00a0', ''],
           'drm-resident-vram': None, 'drm-memory-vram': None,
           'drm-pdev': ['0000:03:00.0', '', ' 0000:03:00.0 ', 'a|b', '가'],
           'drm-client-id': ['1234', '', '7', 'x:y']}


def fd_text(r):
    lines = []
    for _ in range(r.choice([0, 1, 3, 5, 7, 10])):
        key = r.choice(FD_KEYS)
        base = key.strip(' \u00a0').lower() if key else key
        vals = FD_VALS.get(base)
        if vals is None and base in ('drm-resident-vram', 'drm-memory-vram'):
            val = r.choice(size_texts()) if r.random() < 0.5 else r.choice(['5 KiB', '131072 KiB', '7 MiB', '1 GiB', '3'])
        elif vals is None:
            val = r.choice(['0', '1 ns', 'x', ''])
        else:
            val = r.choice(vals)
        lines.append(key + r.choice([':', ':\t', ': ', ':: ']) + val if r.random() < 0.95 else key + ' ' + val)
    if r.random() < 0.6:
        lines.insert(r.randint(0, len(lines)), 'drm-driver:\tamdgpu')
    if r.random() < 0.5:
        lines.insert(r.randint(0, len(lines)), r.choice(['drm-memory-vram', 'drm-resident-vram']) + ': ' + r.choice(['5 KiB', '7 MiB', '3', '1 GiB', '2 TiB']))
    return r.choice(['\n', '\r\n']).join(lines) + r.choice(['', '\n'])


FD_PINS = ['', 'drm-driver: amdgpu', 'drm-driver: amdgpu\ndrm-resident-vram: 5 KiB',
           'drm-driver: amdgpu\ndrm-memory-vram: 5 KiB', 'drm-driver: amdgpu\ndrm-resident-vram: 5 KiB\ndrm-memory-vram: 7 KiB',
           'drm-driver: amdgpu\ndrm-resident-vram: 5 TiB\ndrm-memory-vram: 7 KiB',
           'drm-driver: amdgpu\ndrm-resident-vram: 5 constructor\ndrm-memory-vram: 7 KiB',
           'drm-driver: amdgpu\ndrm-resident-vram: 5 __proto__', 'drm-driver: amdgpu\ndrm-memory-vram: 5 toString',
           'drm-pdev: p\ndrm-client-id: c\ndrm-driver: amdgpu\ndrm-memory-vram: 1',
           'drm-driver: i915\ndrm-memory-vram: 1', 'drm-driver: i915\ndrm-driver: amdgpu\ndrm-memory-vram: 1',
           'drm-driver: amdgpu\ndrm-driver: i915\ndrm-memory-vram: 1', ':drm-driver: amdgpu\ndrm-memory-vram: 1',
           ' drm-driver :  amdgpu \r\n drm-memory-vram : 1 MiB \r\n', 'drm-driver\u00a0: amdgpu\ndrm-memory-vram: 1',
           'drm-driver: amdgpu\u3000\ndrm-memory-vram: 1', 'drm-driver: amdgpu\ndrm-memory-vram: \u00a01 KiB',
           'drm-driver: amdgpu\ndrm-memory-vram: 99999999999999999999 GiB', 'drm-driver: amdgpu\ndrm-memory-vram: 8796093022208 KiB',
           'drm-driver: amdgpu\ndrm-memory-vram: 8796093022209 MiB', 'drm-driver: amdgpu\ndrm-pdev: a:b\ndrm-memory-vram: 2',
           'drm-driver: amdgpu\ndrm-pdev: 1\ndrm-pdev: 2\ndrm-client-id:\ndrm-memory-vram: 2', 'drm-driver:amdgpu:x\ndrm-memory-vram:1']

XML_PIECES = ['&', 'amp;', 'lt;', 'gt;', 'quot;', 'apos;', '&amp;', '&lt;', '&gt;', '&quot;', '&apos;', 'a', '<', ';', '&#39;',
              '&AMP;', 'é', '😀', '&am', 'p']


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'C'}] + pins_m() + pins_s() + pins_p()
    cases += [{'p': 'G', 't': hx(t)} for t in GPU_PINS]
    cases += [{'p': 'A', 't': hx(t)} for t in APP_PINS]
    cases += [{'p': 'I', 't': hx(t)} for t in IOREG_PINS]
    cases += [{'p': 'F', 't': hx(t)} for t in FD_PINS]
    cases += [{'p': 'X', 't': hx(t)} for t in ['', '&amp;lt;', '&amp;amp;', '&&lt;;', '&lt;&gt;&quot;&apos;&amp;', '&amp',
                                              'a&lt', '&lt;lt;', '&&amp;amp;;']]
    for _ in range(args.random):
        k = r.random()
        if k < 0.2:
            cases.append({'p': 'G', 't': hx(gpu_text(r))})
        elif k < 0.45:
            cases.append({'p': 'A', 't': hx(app_text(r))})
        elif k < 0.65:
            cases.append({'p': 'I', 't': hx(ioreg_text(r))})
        elif k < 0.85:
            cases.append({'p': 'F', 't': hx(fd_text(r))})
        elif k < 0.92:
            cases.append({'p': 'X', 't': hx(''.join(r.choice(XML_PIECES) for _ in range(r.randint(0, 12))))})
        elif k < 0.97:
            cases.append({'p': 'S', 'has': 1, 't': hx(r.choice(SP) + r.choice(NUMS) + r.choice(SP) + r.choice(UNITS) + r.choice(SP))})
        else:
            cases.append({'p': 'M', 't': hx(r.choice(SP) + r.choice(NUMS + ['x', '']) + r.choice(SP))})
    return cases


def harness_line(cs):
    p = cs['p']
    if p == 'C':
        return 'C'
    if p == 'P':
        return f"P {cs['v']}"
    if p == 'S':
        return f"S {cs['has']} {cs['t']}"
    return f"{p} {cs['t']}"


def manifest(root):
    """pruvc wants the manifest's root to be the input file, so a copied root.pruv gets its own pruv.json."""
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


OUTIMPL = '''impl Ints for sol::pruv_owned::PruvOwned<i64> { fn ints(self) -> Vec<i64> { self.as_slice().to_vec() } }
impl Bools for sol::pruv_owned::PruvOwned<bool> { fn bools(self) -> Vec<bool> { self.as_slice().to_vec() } }
impl Text for sol::pruv_owned::PruvOwned<u8> { fn text(self) -> String { self.into_string().unwrap() } }'''


def build(backend, tag, root=None):
    """root: optional mutant root.pruv. Returns (exe, err)."""
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    sol = g.compile_pruv('rs', str(root), str(out), backend, ['--manifest', str(manifest(root))])
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'gpuparse', str(out))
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
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    expect = p.stdout.split('\n')[:-1]
    assert len(expect) == len(cases), (len(expect), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs) for cs in cases) + '\n')
    return cases, expect


KDS = ['KD-1', 'KD-2', 'KD-3']


def kd_kind(cols):
    """the KD rows a case belongs to when lair.ts and spec.ts differ: the single-KD copies that differ from lair.ts"""
    tags = [k for k, col in zip(KDS, cols[1:4]) if col != cols[0]]
    return '+'.join(tags) or '?'


def compare(exe, cases, expect, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-500:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs, kd = [], []
    for cs, e, line in zip(cases, expect, got):
        h, s = line.split('\t')
        cols = e.split('\t')
        want = cols[4]
        if cols[0] != want:
            kd.append(kd_kind(cols))
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != want:
                diffs.append((lane, cs, want, res[lane]))
    return (diffs, kd), None


def short(cs):
    t = dict(cs)
    if 't' in t and isinstance(t['t'], str) and t['t'] != '-':
        t['t'] = bytes.fromhex(t['t']).decode('utf-8')[:160]
    return t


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
        by, kinds, per = {}, {}, {}
        for lane, cs, _, _ in diffs:
            by[f"{lane}:{cs['p']}"] = by.get(f"{lane}:{cs['p']}", 0) + 1
        for k in kd:
            kinds[k] = kinds.get(k, 0) + 1
        for cs in cases:
            per[cs['p']] = per.get(cs['p'], 0) + 1
        print(f'rs/{backend}: {len(cases)} cases {per}, {len(diffs)} unexplained differences {by}; '
              f'KD judged by spec: {len(kd)} {dict(sorted(kinds.items()))}')
        for lane, cs, want, got in diffs[:10]:
            print('  DIFF', lane, repr(short(cs))[:300], '\n    want', want[:200], '\n    got ', got[:200])
        failed |= bool(diffs) or '?' in kinds
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('name_sep', 'out = string_push_str(move out, ", ");', 'out = string_push_str(move out, ",");'),
    ('name_trim', '    let b: i64 = trim_hi(t, a, end);\n    if is_char_boundary(t, a)', '    let b: i64 = end;\n    if is_char_boundary(t, a)'),
    ('busy_cap', 'if busy > 100 {\n              busy = 100;', 'if busy > 101 {\n              busy = 100;'),
    ('total_cell', 'if c3 < hi {\n            d3 = c3 + 1;', 'if c3 < hi {\n            d3 = c3;'),
    ('xml_amp', '        c = 38;\n        w = 5;', '        c = 38;\n        w = 4;'),
    ('xml_apos', '        c = 39;\n        w = 6;', '        c = 34;\n        w = 6;'),
    ('tag_retry', 'at = find(t, at + 1, hi, open);', 'at = hi;'),
    ('tag_trim', 'return Span { lo: x, hi: trim_hi(t, x, e) };', 'return Span { lo: x, hi: e };'),
    ('mib_case', "(t[s] | 32) != 109", "t[s] != 77"),
    ('mib_space', 'let s: i64 = trim_lo(t, d, hi);\n  if s + 3', 'let s: i64 = d;\n  if s + 3'),
    ('base_bslash', 't[k - 1] != 47 && t[k - 1] != 92', 't[k - 1] != 47'),
    ('base_empty', 'if base < name.hi {', 'if base <= name.hi {'),
    ('dup_add', '                rec.memory = rec.memory + m;', '                rec.memory = m;'),
    ('dup_first', 'if k >= 0 {\n      match memory', 'if k > 0 {\n      match memory'),
    ('key_eq', '    if e < hi && t[e] == 61 {\n      let d', '    if e < hi {\n      let d'),
    ('key_next', 'at = find(t, at + 1, hi, key);', 'at = hi;'),
    ('model_empty', 'if z < hi && z > q + 1 {', 'if z < hi && z >= q + 1 {'),
    ('ioreg_or', 'if present(busy) || present(used) {', 'if present(busy) {'),
    ('fd_value_trim', 'let vb: i64 = trim_hi(content, va, hi);', 'let vb: i64 = hi;'),
    ('fd_last', '      if slot == 0 {\n        driver', '      if slot == 0 && driver.lo == driver.hi {\n        driver'),
    ('fd_fallback', 'if !present(vram) {\n    vram = size_of(content, has_memory', 'if present(vram) {\n    vram = size_of(content, has_memory'),
    ('count_sat', '    if v > COUNT_CAP {\n      v = COUNT_CAP;\n    }\n    k = k + 1;', '    if v > COUNT_CAP {\n      v = 0;\n    }\n    k = k + 1;'),
    ('mib_cap', 'let mut v: i64 = count(t, a, b);\n  if v > MIB_CAP {', 'let mut v: i64 = count(t, a, b);\n  if v > MIB_CAP + 1 {'),
    ('used_cap', 'let mut v: i64 = count(t, lo, d);\n  if v > MIB_CAP {', 'let mut v: i64 = count(t, lo, d);\n  if v > MIB_CAP + 1 {'),
    ('size_cap', 'if v > COUNT_CAP / unit {', 'if v > COUNT_CAP / unit + 1 {'),
    ('pdev_slot', '      } else if slot == 3 {\n        pdev', '      } else if slot == 4 {\n        pdev'),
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
def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        print(f'\nrs/{backend} perf (median ns per call over {args.rounds} rounds; ratio = Pruv / hand; allocs per round)')
        for cell in args.cells.split(','):
            name, size = cell.split(':')
            p = subprocess.run([str(exe), 'perf', str(args.rounds), name, size], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            rows = {j['lane']: j for j in map(json.loads, p.stdout.splitlines())}
            h, s = rows['hand'], rows['pruv']
            print(f"  {s['cell']:<16} {s['bytes']:>8} B  pruv {s['per_call_ns']:>12} hand {h['per_call_ns']:>12} "
                  f"ratio {s['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {s['allocs_per_round']}/{h['allocs_per_round']}"
                  f"{'' if s['check'] == h['check'] else '  CHECK MISMATCH'}", flush=True)


def check_structure():
    """the fn names of root.pruv and the hand, in file order (same pieces, same order)"""
    pat = re.compile(r'^(?:pub )?fn (\w+)', re.M)
    pv, hd = pat.findall(ROOT.read_text()), pat.findall(HAND.read_text())
    print(f'structure: {len(pv)} fns in root.pruv, {len(hd)} in hand, '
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
    run_perf()
sys.exit(1 if failed else 0)
