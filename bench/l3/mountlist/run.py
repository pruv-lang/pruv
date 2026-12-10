"""LMAP-BR runner: generated cases (boundaries + random) judged by Node on the Lair source at dc75b4738
(src/backend/system-resources/disks.ts: the skip tables, the two unescapes and the parse parts of discoverLinux /
discoverMac / discoverWindows), hand Rust and Pruv compared on rs/rust and rs/llvm (every entry runs on both); mutants of
root.pruv; a structure check; perf cells (M/L) against hand.
usage: run.py [--only cases|mutants|perf] [--seed N] [--random N] [--rounds N] [--cells M,L] [--lair-copy DIR]
          [--no-verify] [--mutants a:b]"""
import os
import sys
sys.dont_write_bytecode = True
import argparse, hashlib, importlib.util, json, random, re, shutil, subprocess
from pathlib import Path
HERE = Path(__file__).resolve().parent
WORK = HERE / 'work'
LAIR = Path(os.environ.get('LAIR_REPO', str(Path.home() / 'Projects/lair')))
LAIR_COMMIT = 'dc75b4738'
spec = importlib.util.spec_from_file_location('super_common', HERE.parent / 'supervisor/common.py')
c = importlib.util.module_from_spec(spec); spec.loader.exec_module(c)

ap = argparse.ArgumentParser(description=__doc__)
ap.add_argument('--only', choices=['cases', 'mutants', 'perf'])
ap.add_argument('--seed', type=int, default=1)
ap.add_argument('--random', type=int, default=4000)
ap.add_argument('--rounds', type=int, default=21)
ap.add_argument('--cells', default='M,L', help='perf cells: M (30 lines / 64 B / 1 path) and L (10,000 lines with '
                                               '2,000 labels / 64 KB / 10,000 paths)')
ap.add_argument('--lair-copy', help='a folder holding src/backend/system-resources/disks.ts at LAIR_COMMIT')
ap.add_argument('--mutants', help='a slice a:b of MUTANTS')
ap.add_argument('--no-verify', action='store_true', help='pass --no-verify to pruvc')
args = ap.parse_args()

WORK.mkdir(exist_ok=True)
g, run = c.configure(WORK)
ROOT, MANIFEST, HAND = HERE / 'root.pruv', HERE / 'pruv.json', HERE / 'hand/mountlist.rs'

# ---------------------------------------------------------------- the lair copy
DISKS = 'src/backend/system-resources/disks.ts'
# The judged lines of DISKS at LAIR_COMMIT: (first line, last line, sha256 of the lines joined by '\n', no trailing
# newline). Each range is asserted by number and hash, so a different file cannot pass.
RANGES = [
    (14, 14, 'afa211d7c18306781d1d586cb402f97fcd0f9bbf37af0f3706aab51bc8a4b475'),  # DiskEntry
    (19, 38, '09208ff639106882974bdc4b1a8ba11f80fff7e1f2229fbccf95b079d8bd6829'),  # discoverMac
    (40, 44, 'fa37bdd326f649599ec9ee0b6aa3cf925b3c12e405b0f6a8f4bb4bf871811b2f'),  # macSystemName
    (46, 57, 'fcfe2136897cf17fa21471bcfe54dade90dde0eb618aa253cf24895e97a51223'),  # discoverWindows
    (59, 64, '64cf65c365047e47b1b230a3f64ef1c4e7e69a2fa2f19d176aa985ee25799ff1'),  # skip tables, unescapeMount
    (66, 86, 'a5421cf119a5891891d01d08bafeaa9aa69a7781bb353eb33115a3b72f59ee13'),  # discoverLinux
    (88, 89, '03b1cd50b7ea9ccbce1aa6c299b7b7b64d838f84774c3c79eec335bfe53b51a8'),  # unescapeLabel
]
# stand-ins for the imports (lines 4-8): the real basename, the commands and files fed by setters
GLUE = '''import { basename } from 'node:path';
const POWERSHELL_TIMEOUT_MS = 0;
function systemPowerShellPath(): string { return 'powershell.exe'; }
let linuxText: string | null = null, linuxLabels: string[] = [], linuxTargets: (string | null)[] = [];
let macDf = '', macInfo = new Map<string, string>(), macSys: string | null = null, winOut = '';
async function runCommand(cmd: string, argv: string[], _timeout?: number): Promise<string | null> {
  if (cmd === '/bin/df') return macDf;
  if (cmd === '/usr/sbin/diskutil') return argv[1] === '/' ? macSys : (macInfo.get(argv[1]) ?? null);
  return winOut;
}
async function readFile(_path: string, _enc: string): Promise<string> {
  if (linuxText === null) throw new Error('ENOENT');
  return linuxText;
}
async function readdir(_path: string): Promise<string[]> { return linuxLabels; }
async function readlink(path: string): Promise<string> {
  const t = linuxTargets[linuxLabels.indexOf(path.slice('/dev/disk/by-label/'.length))];
  if (t === null || t === undefined) throw new Error('EINVAL');
  return t;
}
function setLinux(text: string, labels: string[], targets: (string | null)[]): void {
  linuxText = text; linuxLabels = labels; linuxTargets = targets;
}
function setMac(df: string, mounts: string[], infos: string[], sys: string | null): void {
  macDf = df; macSys = sys; macInfo = new Map();
  mounts.forEach((m, i) => macInfo.set(m, infos[i]));
}
function setWindows(out: string): void { winOut = out; }
'''
EXPORTS = ('export { LINUX_SKIP_MOUNT, LINUX_SKIP_FS, unescapeMount, unescapeLabel, discoverLinux, discoverMac, '
           'discoverWindows, setLinux, setMac, setWindows };')
# spec1.ts: KD-1, `trim()` is ASCII 9..13 and 32 (the Windows line, the Protocol / Volume Name values)
TRIM = "replace(/^[\\t\\n\\v\\f\\r ]+|[\\t\\n\\v\\f\\r ]+$/g, '')"
# spec.ts: + KD-2, `\s` / `\S` of the df line regex are ASCII (edited inside the regex literal of the loaded text)
DF_LITERAL = r'/\^\(\\/dev\\/disk[^\n]*?\$/'
WS, NWS = '[\\t\\n\\v\\f\\r ]', '[^\\t\\n\\v\\f\\r ]'
# fix.ts: + KD-3 / KD-4, what the TS meant: a run of `\ooo` (each <= 0o377) or of `\xhh` is the UTF-8 bytes of the
# name; switchable per unescape for the judge's X tagging
FIX = '''const utf8 = (codes: number[]): string => new TextDecoder().decode(new Uint8Array(codes));
let FIX = { mount: true, label: true };
export function setFixes(mount: boolean, label: boolean): void { FIX = { mount, label }; }
const unescapeMount = (value: string): string => !FIX.mount ? unescapeMountTs(value)
  : value.replace(/(?:\\\\[0-3][0-7]{2})+|\\\\[4-7][0-7]{2}/g, run => run[1] >= '4' ? String.fromCharCode(parseInt(run.slice(1), 8))
    : utf8(run.split('\\\\').slice(1).map(o => parseInt(o, 8))));
const unescapeLabel = (value: string): string => !FIX.label ? unescapeLabelTs(value)
  : value.replace(/(?:\\\\x[0-9a-f]{2})+/gi, run => utf8(run.split('\\\\').slice(1).map(h => parseInt(h.slice(1), 16))));
'''


def source_text(path):
    if args.lair_copy:
        return (Path(args.lair_copy) / path).read_text()
    return subprocess.run(['git', '-C', str(LAIR), 'show', f'{LAIR_COMMIT}:{path}'], capture_output=True, text=True,
                          check=True).stdout


def lair_copy():
    dst = WORK / 'lair'
    if dst.exists():
        shutil.rmtree(dst)
    dst.mkdir()
    lines = source_text(DISKS).split('\n')
    parts = []
    for a, b, h in RANGES:
        w = '\n'.join(lines[a - 1:b])
        assert hashlib.sha256(w.encode()).hexdigest() == h, (a, b)
        parts.append(w)
    s = GLUE + '\n' + '\n\n'.join(parts) + '\n\n' + EXPORTS + '\n'
    (dst / 'lair.ts').write_text(s)
    assert s.count('.trim()') == 4
    spec1 = s.replace('.trim()', '.' + TRIM)
    found = list(re.finditer(DF_LITERAL, spec1))
    assert len(found) == 1, len(found)
    literal = found[0].group(0)
    assert literal.count('\\S') == 1 and literal.count('\\s') == 5, literal
    spec_ = spec1[:found[0].start()] + literal.replace('\\S', NWS).replace('\\s', WS) + spec1[found[0].end():]
    (dst / 'spec1.ts').write_text(spec1)
    (dst / 'spec.ts').write_text(spec_)
    fix = spec_
    for name in ('unescapeMount', 'unescapeLabel'):
        fix, n = re.subn(rf'^const {name} = ', f'const {name}Ts = ', fix, flags=re.M)
        assert n == 1, name
    (dst / 'fix.ts').write_text(fix + FIX)
    print(f'source: {LAIR_COMMIT} {DISKS} {sum(b - a + 1 for a, b, _ in RANGES)} lines in {len(RANGES)} ranges')
    return dst


# ---------------------------------------------------------------- cases
def hx(s):
    return s.encode('utf-8').hex() or '-'


def lst(v):
    return ','.join('k' + s.encode('utf-8').hex() for s in v) if v else '-'


USPACES = [' ', '﻿', ' ', ' ', '　', ' ', ' ', ' ', ' ', ' ']
NEAR = ['\u0085', '​', '᠎']
ASCII_WS = ['\t', '\n', '\v', '\f', '\r', ' ']

PATHS = ['', '/', 'run', '/r', '/ru', '/run', '/run/', '/runx', '/run/x', '/run/media', '/run/media/', '/run/media2',
         '/run/mediax/y', '/run/media/ann/USB', '/run/user/1000', '/run\n', '/run/media\n', '/sys', '/sys\n', '/sys/',
         '/sysx', '/proc', '/proc/1', '/dev', '/dev/shm', '/devx', '/boot', '/boot/efi', '/bootx', '/snap', '/snap/core',
         '/var/snap', '/var/snapx', '/var/lib/docker', '/var/lib/docker/x', '/var/lib/dockerx', '/var/lib/snapd',
         '/var/lib/kubelet', '/var/lib/containers', '/var/lib/containers/', '/var/lib', '/var', '/home', '/mnt/run',
         '//run', '/RUN', '/Sys', ' /sys', '/media/ann', '/run/media\\040x', 'sys', '/run/medi', '/run/media/\n']
FS_TABLE = ['squashfs', 'tmpfs', 'devtmpfs', 'overlay', 'iso9660', 'udf', 'efivarfs', 'ramfs']
FS_NEAR = ['', 'ext4', 'vfat', 'btrfs', 'tmpf', 'tmpfs ', ' tmpfs', 'TMPFS', 'squashfs2', 'udfx', 'ud', 'overlayfs',
           'ramfs\n', 'efivarf', 'iso966', 'devtmp', 'fuse.sshfs', 'squash', 'u']
MOUNT_VALS = ['', '\\', '\\0', '\\04', '\\040', '\\0400', '\\400', '\\777', '\\377', '\\378', '\\8', '\\0407', 'a\\040b',
              '\\\\040', '\\134', '\\134040', '\\011\\012\\134', '\\352\\270\\200', '\\303\\251', '\\303', '\\200',
              '/run/media/ann/My\\040Disk', '\\x20', '\\040\\040', '\\000', 'é\\040é', '😀\\040', '\\0', '\\12', '\\1234',
              '\\057run', '/run\\057media', '\\177\\200\\377']
LABEL_VALS = ['', '\\', '\\x', '\\x2', '\\x20', '\\X20', '\\x2G', '\\xg0', '\\xFF', '\\xff', '\\xAa', '\\x00', '\\x7f',
              '\\x80', '\\xe2\\x80\\xa8', '\\xea\\xb8\\x80', '\\xc3\\xa9', '\\xc3', 'My\\x20Disk', '\\\\x41', '\\x5cx41',
              '\\x41\\x', 'DATA', '데이터', '😀\\x20', '\\x20\\x20\\x20', '\\u0041', '\\x205']

DEVICES = ['/dev/sda1', '/dev/sda1', '/dev/sdb1', '/dev/nvme0n1p2', '/dev/loop0', '/dev/loopback', '/dev/ram1',
           '/dev/ramdisk', '/dev/zram0', '/dev/', '/dev', 'dev/sda', '/devx/sda', '/dev/mapper/vg-root', '/dev/sdb1/',
           '/dev/disk/by-uuid/x/', 'tmpfs', '', '/dev/sd\\040a', '/DEV/sda', '/dev/sdc1', '/dev/sdc1//', '/dev//sdd']
MOUNTS = ['/', '/home', '/run/media/ann/USB', '/run', '/run/media', '/run/user/1000', '/mnt/My\\040Disk',
          '/media/\\352\\270\\200', '/boot/efi', '/snap/x', '/var/lib/docker', '/var/lib/dockerx', '/srv/\\777',
          '/x\\40y', '/x\\0400', '', '/sys\\012', '/run\\057media', '/run\\057x', '/proc\\057', '/data', '/mnt/é',
          '/mnt/a\r', 'relative', '/\\134']
FSS = ['ext4', 'ext4', 'tmpfs', 'squashfs', 'vfat', '', 'tmpfs2', 'overlay', 'udf', 'btrfs', 'ramfs', 'iso9660']
LABELS = ['DATA', 'My\\x20Disk', '\\xea\\xb8\\x80', '\\xzz', 'a\\x4', 'USB', 'root', 'EFI', '\\xc3\\xa9t\\xc3\\xa9',
          'x\\x2fy']
TARGETS = ['../../sda1', '../../nvme0n1p2', 'sda1', '../../sda1/', '', None, '/', '../../mapper/vg-root', '../../sdb1',
           '../../sdc1', 'sdc1//', 'vg-root', '../../loop0', 'by-uuid']


def x_line(r):
    dev, mnt, fs = r.choice(DEVICES), r.choice(MOUNTS), r.choice(FSS)
    k = r.random()
    if k < 0.65:
        line = f'{dev} {mnt} {fs} rw,relatime 0 0'
    elif k < 0.75:
        line = f'{dev} {mnt} {fs}'
    elif k < 0.82:
        line = f'{dev} {mnt}'
    elif k < 0.87:
        line = dev
    elif k < 0.92:
        line = f'{dev}  {mnt} {fs} rw 0 0'
    else:
        line = f'{dev} {mnt} {fs} rw 0 0' + r.choice(['\r', ' ', '\t', ' '])
    return line


def x_case(text, labels=(), targets=()):
    return {'p': 'X', 'text': hx(text), 'labels': lst(list(labels)),
            'targets': [None if t is None else hx(t) for t in targets]}


def r_x(r):
    sep = r.choice(['\n', '\n', '\r\n'])
    text = sep.join(x_line(r) for _ in range(r.randint(0, 10))) + r.choice(['', '\n'])
    labels = r.sample(LABELS, r.randint(0, 5))
    return x_case(text, labels, [r.choice(TARGETS) for _ in labels])


DF_HEADER = 'Filesystem 1024-blocks Used Available Capacity Mounted on'
DF_LINES = ['/dev/disk3s5  488245288 300000000 150000000    67%    /System/Volumes/Data',
            '/dev/disk3s1s1  488245288 10000000 150000000     7%    /', 'devfs 1 1 0 100% /dev',
            'map auto_home 0 0 0 100% /System/Volumes/Data/home', '/dev/disk4s1 100 50 50 50% /Volumes/My Disk',
            '/dev/disk4s1 100 50 50 50% /Volumes/x\r', '/dev/disk5s1 1 2 3 4% /Volumes/USB',
            '/dev/disk5s2 1 2 3 4% /Volumes/Installer', '/dev/disk6 1 2 3 4% /Volumes/Data',
            '/dev/disk 1 2 3 4% /Volumes/a', '/dev/disk1 1 2 3 4%  ', '/dev/disk1 1 2 3 4%   ', '/dev/disk1 1 2 3 4% ',
            '/dev/disk1 1 2 3 4%', '/dev/disk1 1 2 3 4%\t/Volumes/t', '/dev/disk1 1 2 3 4%/Volumes/t',
            '/dev/disk1 1 2 3 4% /Volumes/a b', '/dev/disk1 1 2 3 4% /Volumes/a ', '/dev/disk1 1 2 3 % /Volumes/a',
            '/dev/disk1 1 2 3 4 /Volumes/a', '/dev/disk1 1 2 3 4% 5% /Volumes/a', '/dev/disk1 x 2 3 4% /Volumes/a',
            '/dev/disk1 x 1 2 3 4% /Volumes/a', '/dev/disk1 1 2 3 4 5% /Volumes/a',
            '/dev/disk1 1 2 3 4% /Volumes/a', '/dev/disk1 1 2 3 4%  ', '/dev/disk1 1 2 3 4% 　/Volumes/k',
            '/dev/disk1\t1\t2\t3\t4%\t/Volumes/tab', ' /dev/disk1 1 2 3 4% /Volumes/a', '/dev/disk1 1 2 3 4% /Volumes/',
            '/dev/disk1 1 2 3 4% /Volumes', '/dev/disk1 1 2 3 4% /System/Volumes/Data', '/dev/disk1 1 2 3 4% /Volumes/a/',
            '/dev/disk1 1 2 3 4% /Volumes/한글 디스크', '/dev/disk1 01 2 3 100% /Volumes/z', '/dev/disk1 1 2 3 4%\v/Volumes/v',
            '/dev/disk1 1 2 3 4% /Volumes/a\v', '/dev/disk1s1 1 2 3 4% /Volumes/a %', '/dev/disk9 1 2 3 4%\r',
            '/dev/disk9 1 2 3 4% \r', '/dev/disk9 1 2 3 4%  \r', '/dev/disk1 1 2 3 4% /Volumes/\U0001F600',
            '/dev/disk1 1 2 3 4% /System/Volumes/Data2', '/dev/disk1 1 2 3 4% /VolumesX', '/dev/disk1 1 2 3 4% /Volumes2/a', '/dev/disk1 1 2 3 4% /Volumes/a\x85']
PROTOS = ['USB', 'SATA', 'PCI-Express', 'Disk Image', 'DISK IMAGE', 'disk  image', 'Virtual', 'virtualx', 'xVIRTUAL',
          'Apple Fabric', '', ' ', ' ', ' USB', 'USB　', ' x', 'Disk Image', 'SD Card', 'Virtua',
          'disk imag', 'Thunderbolt Disk Image']
NAMES = ['Backup', '', ' ', '　', ' X ', '한글', 'My Disk ', 'A\rB', 'T U', '\U0001F600', 'Data']


def info_text(r):
    lines = []
    for _ in range(r.randint(0, 5)):
        k = r.random()
        pad = r.choice(['', '   ', '\t', ' \t ', ' '])
        if k < 0.35:
            lines.append(f"{pad}Protocol:{r.choice(['', ' ', '   ', chr(9)])}{r.choice(PROTOS)}")
        elif k < 0.7:
            lines.append(f"{pad}Volume Name:{r.choice(['', ' ', '   ', chr(9)])}{r.choice(NAMES)}")
        elif k < 0.8:
            lines.append(r.choice(['volume name: x', 'Protocol', 'Device Node: /dev/disk4s1', 'Volume  Name: z',
                                   'Protocol:', 'Volume Name:', 'xProtocol: USB']))
        else:
            lines.append(r.choice(['   Device Identifier:        disk4s1', '', '   Solid State:  Yes']))
    return r.choice(['\n', '\n', '\r\n', '\r', ' ']).join(lines) + r.choice(['', '\n'])


def m_case(df, mounts, infos, sys):
    return {'p': 'M', 'df': hx(df), 'mounts': lst(mounts), 'infos': lst(infos), 'sys': None if sys is None else hx(sys)}


def df_mount_py(line):
    """the mount the df regex gives for the line in spec.ts terms, for picking mounts to give diskutil infos to"""
    m = re.match(r'^(/dev/disk[^\t\n\v\f\r ]+)[\t\n\v\f\r ]+\d+[\t\n\v\f\r ]+\d+[\t\n\v\f\r ]+\d+[\t\n\v\f\r ]+\d+%'
                 r'[\t\n\v\f\r ]+([^\n\r  ]+)\Z', line)
    return m.group(2) if m else None


SYSES = [None, '', 'Volume Name: Macintosh HD', 'Volume Name: 맥', 'Volume Name:  ', 'Volume Name:  ',
         '   Volume Name:   SSD  \n   Protocol: Apple Fabric', 'Volume Name:', 'Volume Name:\tX\r\nVolume Name: Y']


def r_m(r):
    lines = ([DF_HEADER] if r.random() < 0.7 else []) + [r.choice(DF_LINES) for _ in range(r.randint(0, 6))]
    df = '\n'.join(lines) + r.choice(['', '\n'])
    mounts, infos = [], []
    for line in df.split('\n'):
        m = df_mount_py(line)
        if m is not None and r.random() < 0.85:
            mounts.append(m); infos.append(info_text(r))
    if r.random() < 0.2:
        mounts.append('/Volumes/USB'); infos.append(info_text(r))
    return m_case(df, mounts, infos, r.choice(SYSES))


W_LINES = ['C:;Local Disk', 'D:;', 'e:;데이터', ' C:;x ', ' C:;x', 'C:;x　', 'C:;　', 'C:;a\rb', 'CC:;x',
           'C;x', 'C:x', '1:;x', 'C:;a;b', 'C:; ', 'C:;a ', '\tZ:;tab\t', 'C:', 'C:;', ':;x', 'c:;\v',
           'C:;  ', 'C:;\U0001F600', '﻿C:;bom', 'C:; x ', 'É:;x', '[:;x', '@:;x', 'Z:;z', 'a:;a', 'C:;\x85']


def r_w(r):
    seps = ['\n', '\r\n', '\r', '\n\n']
    out = ''
    for _ in range(r.randint(0, 6)):
        out += r.choice(W_LINES) + r.choice(seps)
    return {'p': 'W', 'out': hx(out[:-1] if out and r.random() < 0.5 else out)}


def gen_cases():
    r = random.Random(args.seed)
    cases = [{'p': 'T'}]
    cases += [{'p': 'S', 'v': hx(p)} for p in PATHS + [p + '/x' for p in PATHS if p]]
    cases += [{'p': 'F', 'v': hx(f)} for f in FS_TABLE + FS_NEAR]
    cases += [{'p': 'U', 'v': hx(v)} for v in MOUNT_VALS + [a + b for a in MOUNT_VALS[:12] for b in MOUNT_VALS[:12]]]
    cases += [{'p': 'B', 'v': hx(v)} for v in LABEL_VALS + [a + b for a in LABEL_VALS[:12] for b in LABEL_VALS[:12]]]
    # discoverLinux: one line per device / mount / fs, the field shapes, dups, labels and their targets
    for dev in DEVICES:
        for mnt in MOUNTS:
            cases.append(x_case(f'{dev} {mnt} ext4 rw 0 0\n', ['DATA'], ['../../sda1']))
    for fs in FSS + FS_NEAR:
        cases.append(x_case(f'/dev/sda1 /data {fs} rw 0 0'))
    fixed = ['', '\n', ' ', '/dev/sda1', '/dev/sda1 ', '/dev/sda1  /x', '/dev/sda1 /x', '/dev/sda1 /x ', '/dev/sda1 /x tmpfs',
             '/dev/sda1 /x\n/dev/sda1 /y', '/dev/sda1 /run/x ext4\n/dev/sda1 /y ext4', '/dev/sda1 /x ext4\r\n/dev/sdb1 /y ext4\r',
             '/dev/sda1\t/x ext4', '/dev/sda1 /x\text4', ' /dev/sda1 /x ext4', '/dev/sda1 /x ext4 rw 0 0\n\n\n']
    for t in fixed:
        cases.append(x_case(t))
        cases.append(x_case(t, ['DATA', 'My\\x20Disk'], ['../../sda1', '../../sda1']))
    for labels, targets in [(['A', 'B'], ['../../sda1', '../../sda1']), (['A', 'B'], ['../../sda1', None]),
                            (['A', 'B'], [None, '../../sda1']), (['A'], ['']), (['A'], ['/']), (['A'], ['sda1/']),
                            (['A', 'B'], ['../../sda1', '']), (['\\xea\\xb8\\x80'], ['../../sda1']), (['\\xzz'], ['sda1']),
                            (['A', 'B', 'C'], ['../../sdb1', '../../sda1', '../../sdb1'])]:
        cases.append(x_case('/dev/sda1 /a ext4\n/dev/sdb1/ /b ext4\n/dev/sda1 /c ext4', labels, targets))
    # discoverMac: each df line alone with each protocol / name, the data volume with each system name
    for line in DF_LINES:
        m = df_mount_py(line)
        cases.append(m_case(DF_HEADER + '\n' + line + '\n', [], [], None))
        if m is not None:
            for p in PROTOS:
                cases.append(m_case(line, [m], [f'   Protocol:   {p}\n   Volume Name:   Vol'], 'Volume Name: Mac'))
            for n in NAMES:
                cases.append(m_case(line, [m], [f'Protocol: USB\nVolume Name: {n}'], 'Volume Name: ' + n))
    for sys_ in SYSES:
        cases.append(m_case(DF_LINES[0], [], [], sys_))
        cases.append(m_case(DF_LINES[0] + '\n' + DF_LINES[4], ['/Volumes/My Disk', '/Volumes/My Disk'],
                            ['Protocol: USB', 'Protocol: Disk Image'], sys_))
    # discoverWindows: each line alone and with each separator
    for line in W_LINES:
        for sep in ('', '\n', '\r\n', '\r'):
            cases.append({'p': 'W', 'out': hx(line + sep + 'D:;next')})
        for sp in USPACES + NEAR + ASCII_WS:
            cases.append({'p': 'W', 'out': hx(sp + line + sp)})
    # random
    for _ in range(args.random):
        k = r.random()
        if k < 0.35:
            cases.append(r_x(r))
        elif k < 0.65:
            cases.append(r_m(r))
        elif k < 0.8:
            cases.append(r_w(r))
        elif k < 0.87:
            cases.append({'p': 'U', 'v': hx(''.join(r.choice(MOUNT_VALS + ['a', '/', ' ']) for _ in range(r.randint(0, 6))))})
        elif k < 0.94:
            cases.append({'p': 'B', 'v': hx(''.join(r.choice(LABEL_VALS + ['a', ' ']) for _ in range(r.randint(0, 6))))})
        else:
            cases.append({'p': 'S', 'v': hx(r.choice(PATHS) + r.choice(['', '/', 'x', '/media', '/media/x']))})
    return cases


def fixed_cases():
    """the boundaries the random generator rarely makes (counted apart from the generated cases)"""
    u = lambda v: {'p': 'U', 'v': hx(v)}
    b = lambda v: {'p': 'B', 'v': hx(v)}
    w = lambda v: {'p': 'W', 'out': hx(v)}
    line = '/dev/sda1 /mnt/a\\040b\\011c\\134d\\09e ext4 rw 0 0'
    cases = [u(''), b(''), x_case(''), x_case('   \n'), x_case(line), u('\\040\\011\\134\\09x\\0'),
             b('a\\x20b'), b('a\\x2gb'), b('a\\x'), b('\\x'),
             x_case('/dev/sda1 /a ext4\n'), x_case('/dev/sda1 /a ext4\n', ['ONE'], ['sda1']),
             x_case('/dev/sda1 /a ext4\n', ['ONE'], ['sdz9']),
             x_case('/dev/sda1 /a tmpfs\n/dev/sdb1 /snap/x ext4\n/dev/sdc1 /c ext4\n'),
             m_case('', [], [], None), m_case('   ', [], [], ''),
             m_case('/dev/disk4s1 100 50 50 50% /Volumes/My Own Disk', ['/Volumes/My Own Disk'], [''], None),
             m_case('/dev/disk4s1 100 50 50 50% /Volumes/My Own Disk', ['/Volumes/My Own Disk'],
                    ['Device Node: /dev/disk4s1'], None),
             m_case('/dev/disk4s1 100 50 50 %  /Volumes/x', [], [], None),
             m_case('/dev/disk4s1 100 50 50 50% /System/Volumes/Data', ['/System/Volumes/Data'], [''], ''),
             w(''), w('C:;One'), w('C:;'), w('C:;\r\n'), w('\n')]
    return cases


def harness_line(cs, host):
    p = cs['p']
    if p in 'SFUB':
        return f"{p} {cs['v']}"
    if p == 'X':
        return f"X {cs['text']} {cs['labels']} {host}"
    if p == 'M':
        return f"M {cs['df']} {cs['mounts']} {cs['infos']} {cs['sys'] or '-'}"
    if p == 'W':
        return f"W {cs['out']}"
    return p


def manifest(root):
    root = Path(root)
    if root == ROOT:
        return MANIFEST
    m = root.parent / 'pruv.json'
    m.write_text(json.dumps({**json.loads(MANIFEST.read_text()), 'root': root.name}))
    return m


# the owned text result type of the compiled module, when it has one (its `pruv_owned` module)
OUTIMPL = 'impl Text for sol::pruv_owned::PruvText { fn text(&self) -> &[u8] { self.as_slice() } }'


def build(backend, tag, root=None):
    root = root or ROOT
    out = WORK / tag
    out.mkdir(exist_ok=True)
    flags = ['--manifest', str(manifest(root))] + (['--no-verify'] if args.no_verify else [])
    sol = g.compile_pruv('rs', str(root), str(out), backend, flags)
    if sol['rc']:
        return None, sol['errors'] or sol['stderr']
    extra = []
    if sol['ll']:
        extra, err = g.build_llvm_objects(sol['ll'], 'mountlist', str(out))
        if err:
            raise RuntimeError(err)
    owned = 'pruv_owned' in Path(sol['rs']).read_text()
    harness = out / 'main.rs'
    harness.write_text((HERE / 'harness.rs').read_text().replace('@SOL@', sol['rs']).replace('@HAND@', str(HAND))
                       .replace('@OUTIMPL@', OUTIMPL if owned else ''))
    exe = out / 'runner'
    p = subprocess.run([g.RUSTC, '-O', '--edition', '2021', str(harness), '-o', str(exe), *extra], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-3000:])
    return exe, None


def judged_cases():
    generated = gen_cases()
    cases = generated + fixed_cases()
    print(f'cases: {len(generated)} generated + {len(cases) - len(generated)} fixed')
    (WORK / 'cases.json').write_text(json.dumps(cases))
    lair = lair_copy()
    p = subprocess.run(['node', str(HERE / 'judge.mjs'), str(lair), str(WORK / 'cases.json')], capture_output=True, text=True)
    if p.returncode:
        raise RuntimeError(p.stderr[-2000:])
    rows = [line.split('\t') for line in p.stdout.split('\n')[:-1]]
    assert len(rows) == len(cases), (len(rows), len(cases))
    (WORK / 'cases.txt').write_text('\n'.join(harness_line(cs, row[3]) for cs, row in zip(cases, rows)) + '\n')
    kd, by_p = {}, {}
    gkd = {}
    for row in rows[:len(generated)]:
        gkd[row[2]] = gkd.get(row[2], 0) + 1
    print(f'generated kd column {gkd}')
    for cs, row in zip(cases, rows):
        kd[row[2]] = kd.get(row[2], 0) + 1
        by_p[cs['p']] = by_p.get(cs['p'], 0) + 1
    print(f'judge: {len(cases)} cases {by_p}; kd column {kd}')
    assert 'KD?' not in ''.join(kd), 'a spec / fix difference no fix explains'
    return cases, rows


def compare(exe, cases, rows, lanes=('hand', 'pruv')):
    p = subprocess.run([str(exe), 'cases', str(WORK / 'cases.txt')], capture_output=True, text=True, timeout=1200)
    if p.returncode:
        return None, p.stderr[-800:]
    got = p.stdout.split('\n')[:-1]
    assert len(got) == len(cases)
    diffs = []
    for cs, row, line in zip(cases, rows, got):
        h, s = line.split('\t')
        res = {'hand': h, 'pruv': s}
        for lane in lanes:
            if res[lane] != row[1]:          # judged by spec.ts (the TS column differs only on KD1 / KD2 rows)
                diffs.append((lane, cs, row, res[lane]))
    return diffs, None


def dec(h):
    try:
        return bytes.fromhex(h).decode() if h not in ('-', '') else ''
    except ValueError:
        return h


def show(cs, out):
    keep = {k: (dec(v)[:160] if isinstance(v, str) and k in ('v', 'text', 'df', 'out', 'sys') else v) for k, v in cs.items()}
    return f'{keep} -> {out[:300]!r}'


def run_cases(cases, rows):
    failed = False
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); failed = True; continue
        diffs, err = compare(exe, cases, rows)
        if err:
            print(f'rs/{backend}: runner failed: {err}'); failed = True; continue
        by = {}
        for lane, _, _, _ in diffs:
            by[lane] = by.get(lane, 0) + 1
        print(f'rs/{backend}: {len(cases)} cases, {len(diffs)} unexplained differences {by}')
        for lane, cs, row, got in diffs[:10]:
            print('  DIFF', lane, row[2], '\n    want', show(cs, row[1]), '\n    got ', show(cs, got))
        failed |= bool(diffs)
    return failed


# ---------------------------------------------------------------- mutants (q_mutants style: string edits of root.pruv)
MUTANTS = [
    ('run_media_kept', 'return under(path, "/run") && !under(path, "/run/media");', 'return under(path, "/run");'),
    ('under_no_slash', 'return len(p) == len(pre) || p[len(pre)] == 47;', 'return true;'),
    ('table_entry', 'return "efivarfs";', 'return "efivarf";'),
    ('has_entry', 'if string_eq(fs, "udf") {', 'if string_eq(fs, "ufd") {'),
    ('octal_eight', 'return c >= 48 && c <= 55;', 'return c >= 48 && c <= 56;'),
    ('hex_lower_only', '(value[i + 1] == 120 || value[i + 1] == 88)', 'value[i + 1] == 120'),
    ('seen_off', 'if !skip_mount(mount) && !found {', 'if !skip_mount(mount) {'),
    ('label_zero', 'if string_eq(vec_get::<String>(targets, i64(i) - 1), key) {',
     'if i > 1 && string_eq(vec_get::<String>(targets, i64(i) - 1), key) {'),
    ('label_last_only', 'while i > 0\n    invariant i <= len(targets)', 'while i > 0 && i == len(targets)\n    invariant i <= len(targets)'),
    ('no_basename', 'let base: Span = base_span(text, a, s1);', 'let base: Span = Span { start: a, end: s1 };'),
    ('loop_kept', '(d >= 9 && eq_range(text, i64(a), "/dev/loop", 0, 9)) || ', ''),
    ('percent', 'line[k] != 37', 'line[k] != 38'),
    ('no_backtrack', 'if w - k < 2 {', 'if w - k < 1 {'),
    ('protocol_empty_kept', '&& v.start == v.end {', '&& v.start > v.end {'),
    ('disk_image_kept', 'fold_at(info, i, v.end, "disk image") || ', ''),
    ('fold_no_a', 'if c >= 65 && c <= 90 {', 'if c >= 66 && c <= 90 {'),
    ('key_no_tab', 'while k < e && (info[k] == 32 || info[k] == 9)', 'while k < e && info[k] == 32'),
    ('mac_hd', 'string_from("Macintosh HD")', 'string_from("Macintosh HX")'),
    ('volumes_prefix', 'eq_range(mount, 0, "/Volumes/", 0, 9)', 'eq_range(mount, 0, "/Volumes/", 0, 8)'),
    ('paren', 'name = string_push_str(move name, " (");', 'name = string_push_str(move name, "(");'),
    ('backslash', 'path = string_push_char(move path, 92);', 'path = string_push_char(move path, 47);'),
    ('drive_upper_only', ' || (output[lo] >= 97 && output[lo] <= 122)', ''),
    ('hex_g', 'if c >= 97 && c <= 102 {', 'if c >= 97 && c <= 103 {'),
    ('df_empty', 'if k == 9 {\n    return None;', 'if k == 9 {\n    return Some(string_new());'),
]


def run_mutants(cases, rows):
    mdir = WORK / 'mutants'
    mdir.mkdir(exist_ok=True)
    results = []
    src = ROOT.read_text()
    sel = MUTANTS
    if args.mutants:
        a, b = args.mutants.split(':')
        sel = MUTANTS[int(a or 0):int(b) if b else None]
    for name, old, new in sel:
        assert src.count(old) == 1, name
        d = mdir / name
        d.mkdir(exist_ok=True)
        (d / 'root.pruv').write_text(src.replace(old, new))
        exe, err = build('rust', f'mut_{name}', d / 'root.pruv')
        if err:
            code = err[0].get('code') if isinstance(err, list) and err and isinstance(err[0], dict) else str(err)[:60]
            status = f'rejected ({code})'
        else:
            res, rerr = compare(exe, cases, rows, lanes=('pruv',))
            status = 'detected (runner failed)' if rerr else f'detected ({len(res)} cases)' if res else 'SURVIVED'
        results.append({'mutant': name, 'status': status})
        print(f'mutant {name}: {status}', flush=True)
    (WORK / 'mutants.json').write_text(json.dumps(results, indent=1))
    return any(r['status'] == 'SURVIVED' for r in results)


# ---------------------------------------------------------------- perf
def memory(exe, cell, lane):
    """allocations and peak heap of one lane run, and the max RSS (KB) of that process"""
    p = subprocess.Popen([str(exe), 'mem', cell, lane], stdout=subprocess.PIPE, text=True)
    out = p.stdout.read()
    _, status, usage = os.wait4(p.pid, 0)
    p.returncode = os.waitstatus_to_exitcode(status)
    assert p.returncode == 0, (cell, lane, p.returncode)
    rss = usage.ru_maxrss // 1024 if sys.platform == 'darwin' else usage.ru_maxrss
    return {**json.loads(out), 'rss_kb': rss}


def run_perf():
    for _, backend in c.PAIRS:
        exe, err = build(backend, f'rs_{backend}')
        if err:
            print(f'rs/{backend}: compile/verify failed: {err}'); continue
        rows = {}
        for cell in args.cells.split(','):
            p = subprocess.run([str(exe), 'perf', str(args.rounds), cell], capture_output=True, text=True, timeout=1800)
            if p.returncode:
                print(f'rs/{backend}: perf failed {p.stderr[-500:]}'); break
            for line in p.stdout.splitlines():
                j = json.loads(line)
                rows[(j['lane'], j['n'])] = j
        print(f'\nrs/{backend} perf, smoke (median ns per round over {args.rounds} alternating rounds; ratio = '
              f'Pruv / hand; Pruv/hand allocs, peak heap bytes, max RSS KB)')
        for (lane, n), j in rows.items():
            if lane.endswith('_pruv'):
                h = rows[(lane[:-5] + '_hand', n)]
                mp, mh = memory(exe, n, lane), memory(exe, n, lane[:-5] + '_hand')
                print(f"  {lane[:-5]:<6} {n:<2} pruv {j['median_ns']:>12} hand {h['median_ns']:>12} "
                      f"ratio {j['median_ns'] / max(h['median_ns'], 1):6.3f} allocs {mp['allocs']}/{mh['allocs']} "
                      f"peak {mp['peak_bytes']}/{mh['peak_bytes']} rss {mp['rss_kb']}/{mh['rss_kb']}"
                      f"{'' if j['check'] == h['check'] else '  CHECK MISMATCH'}")


def check_structure():
    """root.pruv against the hand: the same fns and the same types (structs / enums with their member names) in file
    order, and per fn the same count of loops and vector pushes."""
    hand = re.sub(r'//[^\n]*', '', HAND.read_text())
    root = re.sub(r'(?m)^\s*//[^\n]*', '', ROOT.read_text())

    def fns(src):
        return re.findall(r'^(?:pub )?fn (\w+)', src, re.M)

    def types(src):
        out = []
        for kind, name, body in re.findall(r'^(?:pub )?(struct|enum) (\w+) \{(.*?)\}', src, re.M | re.S):
            out.append((kind, name, tuple(re.sub(r'^pub ', '', m.strip()).split(':')[0] for m in body.split(',') if m.strip())))
        return out

    def body(src, name):
        m = re.search(rf'^(?:pub )?fn {name}\b', src, re.M)
        return src[m.start():src.index('\n}\n', m.start())]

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
        hb, rb = body(hand, name), body(root, name)
        h = (len(re.findall(r'\bwhile |\bloop \{', hb)), len(re.findall(r'\b(?:out|seen)\.push\((?!char)', hb)))
        r = (len(re.findall(r'\bwhile ', rb)), len(re.findall(r'\bvec_push::', rb)))
        if h != r:
            diffs += 1
            print(f'  {name}: hand loops/pushes {h}, root {r}')
    print(f'structure diff vs hand: {diffs} ({len(hf)} fns, {len(ht)} types)')
    return bool(diffs)


failed = check_structure()
if args.only in (None, 'cases', 'mutants'):
    cases, rows = judged_cases()
    if args.only in (None, 'cases'):
        failed |= run_cases(cases, rows)
    if args.only in (None, 'mutants'):
        failed |= run_mutants(cases, rows)
if args.only in (None, 'perf'):
    run_perf()
sys.exit(1 if failed else 0)
