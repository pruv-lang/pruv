"""LMAP-VF differential cases, mutation checks, and performance smoke (Lair src/backend/files.ts)."""
import argparse
import hashlib
import importlib.util
import json
import math
import os
from pathlib import Path
import random
import re
import shutil
import statistics
import subprocess
import sys
from tempfile import TemporaryDirectory

sys.dont_write_bytecode = True
HERE = Path(__file__).resolve().parent
REPO = HERE.parents[2]
COMMIT = 'dc75b4738'
LAIR = Path(os.environ.get('LAIR_REPO', Path.home() / 'Projects/lair'))
BACKEND = 'src/backend/files.ts'
OFFICE = 'src/backend/office-thumbnail.ts'
FILE_TYPES = 'src/shared/file-types.ts'
RANGES = [
    (FILE_TYPES, 16, 16, 'bd20d15b6fe2de19a9ac62dd7451de4eccbfd002f0508ca947d3502f0b68d2f0'),
    (OFFICE, 21, 23, '6dcc25680f49778586788c1b2f12632bce905d9788eabcf67c878b2c4fd0468b'),
    (BACKEND, 23, 23, '185907f325ed8fd9561da8c4e46620ac757bfb950efcadc1ab781b6a5564cb3b'),
    (BACKEND, 36, 36, '29f4d38a3bd310e77d3e35c9e141728b6baf3b90b2e5622e2a36c7342418db1e'),
    (BACKEND, 38, 50, '3b68d37673cabc5b34889b86f18766c6a6b2c343854a5f8043a8cc74432ce2bd'),
    (BACKEND, 60, 62, '4a907acd3a5fbb9fb490f059c4ab0aba1200c0720645aaf9d2f6bb2528023c68'),
    (BACKEND, 80, 87, 'a031a9c11d9ae98d2b7c7b2a1d3e6c8c7c94711ec87eaa5fc35837bd9933c365'),
    (BACKEND, 172, 172, '5091f474add2d97aa9a24c429ebbe22b84aa01aa58f69b53b5f0735f1b2d1c57'),
    (BACKEND, 210, 217, 'b3c7929bc1ca94391800893fb44a044b1613934e4100111b41e24d779eeee59e'),
    (BACKEND, 224, 259, '9186a49348b738d81ae16250c6c03f40395aeb7be6cd2f2f153a0d1fd4a84ff4'),
    (BACKEND, 262, 264, '36971380f647953bc548e1be9e9c00630fd7a0a7a2562bed523e8e2fa2703741'),
    (BACKEND, 266, 279, '538e2d1ab21be57207105044e281dac9949663592f0eb049060bd82a8c9b5a45'),
    (BACKEND, 282, 288, 'c97070e9af747be6676697beb9e1a237d6cce23cc428825718a5b369f5ad4d97'),
    (BACKEND, 409, 421, 'b3da221f60ea8b4c7a31698baa3bf8b478b5d02b8710642e6af1e948052c8343'),
    (BACKEND, 427, 454, '895e580952672e9b37ba0b401e555102390f010e58640a4718d87f1f6e6ba7bb'),
    (BACKEND, 461, 466, '9d60d5aaa3af73eeeef2f58af8ecd23eab1a28edff343ca60bedacfd7a5734c8'),
    (BACKEND, 468, 497, '1b801679d39a1aed46c0ee070dbde75238b96d1ab4b4208e7d2ea4d710576d52'),
]
PREFIX = "import { basename, extname } from 'node:path';"
EXPORTS = ('export { copyName, safeName, completeUtf8End, memoryHead, mpegFrame, audioHeader, thumbnailMedia, '
           'headerMedia };')
PIECES = {
    'root': dict(root='root.pruv', manifest='pruv.json', harness='harness.rs', hand='hand/mediahead.rs'),
}
TEXT_LIMIT = 2 * 1024 * 1024


def command(argv, **kwargs):
    result = subprocess.run([str(arg) for arg in argv], text=True, encoding='utf-8',
                            capture_output=True, timeout=1200, **kwargs)
    if result.returncode:
        raise RuntimeError(f'{argv[0]} exit {result.returncode}\n{result.stdout[-2000:]}{result.stderr[-2000:]}')
    return result


def source(copy, path):
    if copy:
        return (copy / path).read_text(encoding='utf-8')
    if not LAIR.is_dir():
        raise RuntimeError(f'Lair checkout missing at {LAIR}. Pass --lair-copy DIR with {path} from {COMMIT}.')
    return command(['git', '-C', LAIR, 'show', f'{COMMIT}:{path}']).stdout


def oracle(work, copy):
    files = {path: source(copy, path).split('\n') for path in (BACKEND, OFFICE, FILE_TYPES)}

    def block(path, first, last, digest):
        text = '\n'.join(files[path][first - 1:last])
        if hashlib.sha256(text.encode()).hexdigest() != digest:
            raise RuntimeError(f'{path}:{first}-{last} differs from Lair {COMMIT}')
        return text

    blocks = [PREFIX] + [block(*r) for r in RANGES]
    blocks.append(EXPORTS)
    path = work / 'lair.ts'
    path.write_text('\n\n'.join(blocks), encoding='utf-8')
    return path


# ---- case generation
def be(word):
    return word.encode('latin1')


IMAGE_BRANDS = ['heic', 'heix', 'hevc', 'hevx', 'heim', 'heis', 'mif1', 'msf1', 'avif', 'avis']
AUDIO_BRANDS = ['M4A ', 'M4B ', 'M4P ', 'F4A ', 'F4B ']
OTHER_BRANDS = ['isom', 'mp42', 'qt  ', 'M4V ', 'heiC', 'HEIC', 'm4a ', 'dash', 'avc1', '3gp4']
ATOMS = ['moov', 'mdat', 'wide', 'free', 'skip', 'pnot', 'MOOV', 'junk', 'ftyq']
KBPS = [
    [0, 32, 64, 96, 128, 160, 192, 224, 256, 288, 320, 352, 384, 416, 448],
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320, 384],
    [0, 32, 40, 48, 56, 64, 80, 96, 112, 128, 160, 192, 224, 256, 320],
    [0, 32, 48, 56, 64, 80, 96, 112, 128, 144, 160, 176, 192, 224, 256],
    [0, 8, 16, 24, 32, 40, 48, 56, 64, 80, 96, 112, 128, 144, 160],
]
SPACES = ['\t', '\n', '\x0b', '\x0c', '\r', ' ', '\xa0', ' ', ' ', ' ', ' ', ' ', ' ',
          ' ', ' ', '　', '﻿']
NOT_SPACES = ['​', '᠎', '\x85', '‐', '‌', '‰', 'x']


def frame_length(b1, b2):
    version, layer, rate, sample = (b1 >> 3) & 3, (b1 >> 1) & 3, b2 >> 4, (b2 >> 2) & 3
    if version == 1 or layer == 0 or rate in (0, 15) or sample == 3:
        return 0
    bits = KBPS[3 - layer if version == 3 else 3 if layer == 3 else 4][rate] * 1000
    hz = [44100, 48000, 32000][sample] >> (0 if version == 3 else 1 if version == 2 else 2)
    padding = (b2 >> 1) & 1
    if layer == 3:
        return (12 * bits // hz + padding) * 4
    return (72 if layer == 1 and version != 3 else 144) * bits // hz + padding


def extname(path):
    """Node's posix path.extname."""
    start_dot, start_part, end, matched_slash, pre_dot = -1, 0, -1, True, 0
    for i in range(len(path) - 1, -1, -1):
        c = path[i]
        if c == '/':
            if not matched_slash:
                start_part = i + 1
                break
            continue
        if end == -1:
            matched_slash, end = False, i + 1
        if c == '.':
            if start_dot == -1:
                start_dot = i
            elif pre_dot != 1:
                pre_dot = 1
        elif start_dot != -1:
            pre_dot = -1
    if start_dot == -1 or end == -1 or pre_dot == 0 or (pre_dot == 1 and start_dot == end - 1 and start_dot == start_part + 1):
        return ''
    return path[start_dot:end]


def office_name(name):
    """OFFICE_EXTENSIONS.has(extname(name).toLowerCase()); no non-ASCII character lower-cases into these letters."""
    return extname(name).lower() in ('.docx', '.xlsx', '.pptx')


OFFICE_NAMES = ['a.docx', 'a.xlsx', 'a.pptx', 'a.DOCX', 'a.Docx', 'a.doc', 'a.zip', 'docx', '.docx', '..docx', 'a.docx.',
                'a.docx ', 'a.do cx', 'a.ｄｏｃｘ', 'a.docx\x00', 'a.\x1fdocx', 'x.docx', 'x.bin', 'x.PPTX', 'd/a.xlsx',
                'a.docx/', 'd.docx/a', 'a.b.pptx', '/.docx', 'a/..docx', '...docx', 'a.XLSX']


def generate(seed, count):
    rng = random.Random(seed)
    cases = []

    def pick(values):
        return rng.choice(values)

    def junk(n):
        return bytes(rng.randrange(256) for _ in range(n))

    def add(op, **fields):
        cases.append({'op': op, **fields})

    def mpeg_header():
        version = pick([0, 2, 3, 3, 1])
        layer = pick([1, 2, 3, 1, 0])
        b1 = 0xe0 | version << 3 | layer << 1 | rng.randrange(2)
        b2 = pick([rng.randrange(1, 15), 0, 15, rng.randrange(16)]) << 4 | pick([0, 1, 2, 3]) << 2 | rng.randrange(2) << 1 | rng.randrange(2)
        b3 = rng.randrange(256)
        return bytes([0xff, b1, b2, b3])

    def mpeg_pair():
        head = mpeg_header()
        length = frame_length(head[1], head[2])
        body = head + junk(max(0, length - 4) if length else rng.randrange(8))
        r = rng.random()
        if r < 0.5:
            body += mpeg_header() + junk(rng.randrange(8))
        elif r < 0.7:
            body += junk(rng.randrange(8))
        else:
            body = body[:rng.randrange(len(body) + 1)]
        return body

    def adts():
        b1 = pick([0xf1, 0xf9, 0xf0, 0xf8, 0xf3, 0xf5, 0xe1, 0xff, 0xfe])
        b2 = rng.randrange(256)
        length = pick([0, 6, 7, 8, 20, 100, rng.randrange(8192)])
        b3 = (rng.randrange(64) << 2) | (length >> 11)
        b4 = (length >> 3) & 0xff
        b5 = ((length & 7) << 5) | rng.randrange(32)
        body = bytes([0xff, b1, b2, b3, b4, b5]) + junk(rng.randrange(4))
        if length < 300 and rng.random() < 0.7:
            body = body + junk(max(0, length - len(body)))
            body += bytes([pick([0xff, 0xfe]), pick([0xf1, 0xf9, 0xf5, 0xe1])]) + junk(rng.randrange(4))
        return body[:pick([len(body), len(body), rng.randrange(len(body) + 1)])]

    def ogg():
        out = b''
        for _ in range(pick([1, 1, 2, 3])):
            packet = pick([b'\x01vorbis', b'OpusHead', b'\x7fFLAC', b'\x80theora', b'BBCD\x00', b'\x01video', b'Opus',
                           b'\x01vorbiz', b'OpusTags', b'xFLAC', b'\x80theorb'])
            packet += junk(pick([0, 2, 8, 20]))
            segments = []
            remain = len(packet) + rng.randrange(4)
            while remain > 0 and len(segments) < 255:
                seg = min(remain, pick([255, remain, rng.randrange(1, 256)]))
                segments.append(seg)
                remain -= seg
            page = b'OggS' + bytes([0, pick([2, 2, 2, 0, 3, 6, 4])]) + junk(20) + bytes([len(segments)]) + bytes(segments)
            body = packet + junk(max(0, sum(segments) - len(packet)))
            out += page + body
        if rng.random() < 0.2:
            out += b'OggS' + bytes([0, 0]) + junk(30)
        return out[:pick([len(out), len(out), len(out), rng.randrange(len(out) + 1)])]

    def ftyp():
        size = pick([0, 8, 15, 16, 20, 24, 28, 32, 40, 64, 0xffffffff, rng.randrange(2**32)])
        major = pick(IMAGE_BRANDS + AUDIO_BRANDS + OTHER_BRANDS)
        compat = [pick(IMAGE_BRANDS + AUDIO_BRANDS + OTHER_BRANDS + OTHER_BRANDS) for _ in range(rng.randrange(6))]
        body = size.to_bytes(4, 'big') + b'ftyp' + be(major) + junk(4) + b''.join(be(c) for c in compat)
        body += junk(rng.randrange(8))
        return body[:pick([len(body), len(body), rng.randrange(len(body) + 1)])]

    def quicktime():
        size = pick([0, 1, 2, 7, 8, 9, 100, 1000, 70000, rng.randrange(2**32)])
        return size.to_bytes(4, 'big') + be(pick(ATOMS)) + junk(rng.randrange(16))

    def svg():
        lead = ''.join(pick(SPACES) for _ in range(pick([0, 0, 1, 3])))
        if rng.random() < 0.2:
            lead += pick(NOT_SPACES)
        tag = pick(['<svg', '<SVG', '<sVg', '<svG', '<sv', '< svg', '<?xml?><svg', '<!-- x --><Svg', '<html><svg', '<sKg', 'svg'])
        text = lead + pick(['<', '<?xml version="1.0"?>', '', '<!doctype svg>']) + junk_text() + tag + junk_text()
        body = text.encode('utf-8')
        r = rng.random()
        if r < 0.15:
            body = bytes([pick([0xe2, 0xe3, 0xc2, 0xef, 0x80, 0xff])]) + body
        elif r < 0.25:
            body = body[:rng.randrange(len(body) + 1)]
        return body

    def junk_text():
        return ''.join(pick(['a', ' ', '\n', '"', '<', 'x', '한', '😀', '=', 'S', 'v', 'g']) for _ in range(rng.randrange(6)))

    def pdf():
        at = pick([0, 5, 1018, 1019, 1020, 1023, rng.randrange(1100)])
        body = bytearray(rng.randrange(32, 127) for _ in range(at)) + b'%PDF-' + junk(rng.randrange(8))
        if rng.random() < 0.2:
            body = body.replace(b'%PDF-', pick([b'%PDF', b'%pdf-', b'PDF-']))
        return bytes(body)

    def image():
        r = rng.randrange(13)
        if r == 0:
            body = bytes([137, 80, 78, 71, 13, 10, 26, 10]) + junk(rng.randrange(8))
        elif r == 1:
            body = bytes([0xff, 0xd8, pick([0xff, 0xfe])]) + junk(rng.randrange(4))
        elif r == 2:
            body = b'RIFF' + junk(4) + pick([b'WEBP', b'WAVE', b'AVI ', b'WEBp']) + junk(rng.randrange(8))
        elif r == 3:
            body = pick([b'GIF87a', b'GIF89a', b'GIF88a', b'GIF8', b'GIF87b']) + junk(rng.randrange(8))
        elif r == 4:
            # KD-1: high-bit tags that Node's 'ascii' decoder reads as RIFF / WEBP / GIF8.
            body = bytearray(pick([b'RIFF\x00\x00\x00\x00WEBP', b'GIF89a', b'GIF87a']) + junk(4))
            for k in rng.sample(range(4), rng.randrange(1, 3)):
                body[k] |= 0x80
            if len(body) >= 12 and rng.random() < 0.5:
                body[8 + rng.randrange(4)] |= 0x80
            body = bytes(body)
        elif r == 5:
            info = pick([11, 12, 40, 124, 125, 0, 2**31])
            body = b'BM' + junk(12) + info.to_bytes(4, 'little') + junk(rng.randrange(8))
        elif r == 6:
            body = pick([b'II*\x00', b'MM\x00*', b'\x00\x00\x01\x00', b'II+\x00', b'\x00\x00\x02\x00']) + junk(rng.randrange(8))
        elif r == 7:
            body = pick([b'\x1a\x45\xdf\xa3', b'\x1a\x45\xdf\xa2']) + junk(rng.randrange(8))
        elif r == 8:
            body = b'ID3' + bytes([pick([2, 3, 4, 1, 5])]) + junk(2) + bytes(pick([rng.randrange(128), 128, 255]) for _ in range(4)) + junk(rng.randrange(4))
        elif r == 9:
            body = pick([b'fLaC', b'fLaC\x00', b'flaC']) + junk(rng.randrange(8))
        elif r == 10:
            body = pick([b'\xff\xfe', b'\xff\xfeh\x00i\x00']) + junk(rng.randrange(6))
        elif r == 11:
            body = junk(rng.randrange(24))
        else:
            body = pick([b'', b'B', b'BM', b'%PDF-', b'<svg/>', b'RIFF', b'ftyp', b'\xff', b'\xff\xfb'])
        return body

    def head():
        r = rng.randrange(10)
        body = [image, image, mpeg_pair, adts, ogg, ftyp, quicktime, svg, pdf, image][r]()
        if body and rng.random() < 0.1:
            k = rng.randrange(len(body))
            body = body[:k] + bytes([body[k] ^ (1 << rng.randrange(8))]) + body[k + 1:]
        return body

    def add_head(body, total=None, audio=None, name='name'):
        if total is None:
            total = pick([len(body), len(body) + 1000, 0, 7, 8, 100, 1000, 70000, 2**32, 2**40])
        add('H', bytes=body.hex(), total=total, audio=rng.random() < 0.3 if audio is None else audio, name=name)

    # fixed heads
    for body in [b'', b'\x89PNG\r\n\x1a\n', b'\x89PNG\r\n\x1a', b'\xff\xd8\xff', b'RIFF\x00\x00\x00\x00WEBP', b'RIFF\x00\x00\x00\x00WAVE',
                 b'RIFF\x00\x00\x00\x00AVI ', b'\xd2IFF\x00\x00\x00\x00WEBP', b'G\xc9F89a', b'GIF89a', b'ID3\x03\x00\x00\x00\x00\x00\x00',
                 b'fLaC', b'\x00\x00\x00\x18ftypheic', b'\x00\x00\x00\x18ftypM4A \x00\x00\x00\x00isom', b'\x00\x00\x00\x0fftypisom\x00\x00\x00\x00',
                 b'\x00\x00\x00\x00moov', b'\x00\x00\x00\x01mdat', b'\x00\x00\x00\x08free', b'\x1a\x45\xdf\xa3', b'%PDF-1.7', b' <svg>',
                 b'\xef\xbb\xbf<svg>', '　 <SVG/>'.encode(), b'<html>', b'<', b'BM\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x00\x0c\x00\x00\x00',
                 b'II*\x00', b'MM\x00*', b'\x00\x00\x01\x00', b'\xff\xfe\x00\x00']:
        for audio in (False, True):
            add_head(body, len(body), audio)
            for name in ('x.docx', 'x.bin', 'x.PPTX'):
                add_head(body, len(body), audio, name)
            add('I', bytes=body.hex())
            add('A', bytes=body.hex())
    # ZIP heads against office-looking names.
    zips = [b'PK\x03\x04', b'PK\x03\x04junk\x00\xff', b'PK\x03\x04' + bytes(range(256)) * 16, b'PK\x03\x03', b'PK\x05\x06',
            b'PK\x03', b'pk\x03\x04', b'PK\x04\x04', b'PL\x03\x04', b'QK\x03\x04',
            # ZIP heads another rule claims first: a PDF mark in the window, ftyp / moov at byte 4.
            b'PK\x03\x04 %PDF-', b'PK\x03\x04ftypisom\x00\x00\x00\x00', b'PK\x03\x04moov\x00\x00\x00\x00']
    for body in zips:
        for name in OFFICE_NAMES:
            for audio in (False, True):
                add_head(body, len(body), audio, name)
                add_head(body, 2**31, audio, name)
    # LMAPWXWY-T1: control characters around the extension, the empty name, line / paragraph separators and a BOM.
    odd = [chr(c) for c in range(32)] + ['"', '\\', '\u2028', '\u2029', '\ufeff']
    for c in odd:
        for name in ('a.' + c + 'docx', 'a.docx' + c, 'a' + c + '.docx', c, c + '.xlsx'):
            add_head(zips[0], 4, False, name)
    add_head(zips[0], 4, False, '')
    add_head(zips[0], 4, True, '')
    for total in [0, 7, 8, 99, 100, 101]:
        add_head((100).to_bytes(4, 'big') + b'moov', total, False)
    for size in [16, 20, 24, 28]:
        for n in [16, 19, 20, 23, 24, 28]:
            body = (size.to_bytes(4, 'big') + b'ftypisom\x00\x00\x00\x00' + b'mp41heic')[:n].ljust(n, b'\x00')
            add_head(body, 100, False)
    # MPEG frames, every header field.
    for b1 in range(0xe0, 0x100):
        for b2 in range(0, 256, 3):
            body = bytes([0xff, b1, b2, rng.randrange(256)])
            add('F', bytes=body.hex(), at=0)
            length = frame_length(b1, b2)
            if length:
                add('A', bytes=(body + junk(length - 4) + body).hex())
                add('A', bytes=(body + junk(length - 4)).hex())
                add('A', bytes=(body + junk(length - 3)).hex())
    # sync: the top three bits of byte 1 must all be set (0xc0..0xdf otherwise decode as a valid frame).
    for b1 in range(0xc0, 0xe0):
        for b2 in range(0, 256, 17):
            add('F', bytes=bytes([0xff, b1, b2, 0x00]).hex(), at=0)
    for at in range(0, 10):
        body = junk(3) + bytes([0xff, 0xfb, 0x90, 0x00]) + junk(2)
        add('F', bytes=body.hex(), at=at)
    # names
    reserved = ['con', 'CON', 'Prn', 'aux', 'nul', 'NUL.txt', 'con.', 'con ', 'cons', 'com0', 'com1', 'COM9', 'com10', 'lpt1.log',
                'LPT9', 'lpt', 'co', 'com', 'com1.', 'nul..', 'aux.x.y', 'Aux', 'conx.txt']
    plain = ['', '.', '..', '...', ' ', '. .', 'a.', 'a ', 'a. . ', '.a', 'file.txt', 'a:b', 'a<b>c', 'a"b', 'a\\b', 'a|b?c*d',
             'tab\there', 'nl\n', 'x\x7f', '\x00', 'ok.md', '한글 파일.png', '😀.jpg', 'é', 'attachment']
    temp = ['.import-0123abcd-0000-1111-2222-333344445555.pending', '.IMPORT-0123ABCD-0000-1111-2222-333344445555.PENDING',
            '.import-0123abcg-0000-1111-2222-333344445555.pending', '.import-0123abcd-0000-1111-2222-33334444555.pending',
            '.import-0123abcd-0000-1111-2222-333344445555.pendin',
            '.import-0123abcd-0000-1111-2222-333344445555.pendinx', '.import-0123abcd-0000-1111-2222-33334444555g.pending', 'x.import-0123abcd-0000-1111-2222-333344445555.pending']
    longs = []
    for fill in ['a', '한', '😀', 'é', 'ab한']:
        for size in [170, 178, 179, 180, 181, 182, 183, 200]:
            text = ''
            while len(text.encode()) < size:
                text += fill
            longs += [text, 'con.' + text, text + '. ', text + ':']
    for name in reserved + plain + temp + longs:
        add('N', name=name)
        add('C', name=name)
    for name in ['a.md', 'a.MD', 'a.Md', '.md', '.a.md', 'a.mdx', 'a.m', 'md', 'a/b.md', 'a\\b.md', 'a\x1fb.md', '한.md', '😀' * 127 + '.md',
                 '😀' * 126 + 'a.md', 'a' * 252 + '.md', 'a' * 251 + '.md', '한' * 252 + '.md', '한' * 253 + '.md', 'a\x7f.md', 'a.md ']:
        add('M', name=name)
    # memory heads
    values = ['user', ' feedback ', '"quoted"', "'single'", '"mixed\'', '"', '""', "''", ' ', '　x　', 'a b', ' b',
              'a ', ' ', '  ', 'x\r', '😀' * 100, 'a' + '😀' * 100, '"' + 'a' * 199 + '"', 'a' * 250, '한' * 201,
              '"a b"', 'tab\tin', '﻿bom', 'x"', '\xa0', '᠎x']
    for v in values:
        for layout in range(4):
            if layout == 0:
                text = f'---\ntype: {v}\ndescription: {v}\n---\nbody'
            elif layout == 1:
                text = f'﻿---\r\n  type:{v}\r\ndescription:{v}\r\n---'
            elif layout == 2:
                text = f'---\n type :x\n\ttype: {v}\n description: no\ndescription: {v}\ntype: later\n---\n'
            else:
                text = f'---\ntype: \ndescription:\ntype: {v}\ndescription: {v}\n---'
            add('D', text=text)
    for text in ['', '---', '---\n---', '---\n\n---', '---\ntype: a\n', '---\ntype: a\n--', '---\ntype: a\n---', '---\r\ntype: a\r\n---',
                 '---\rtype: a\r---', '﻿﻿---\ntype: a\n---', ' ---\ntype: a\n---', '---\ntype: a\r\r\n---', '---\ntype: a\n----',
                 '---\nTYPE: a\nDescription: b\n---', '---\ntype:a\ndescription:b\r\n---', '---\n type: a\n---', '---\ntype:  a\n---',
                 '---\ndescription: a\n---\ndescription: b\n---', '---\ntype: "a"b"\n---', '---\ntype: \'\'\ntype: c\n---']:
        add('D', text=text)
    # completeUtf8End
    for body in [b'', b'a', b'ab\xc3', b'ab\xc3\xa9', b'\xe2\x82', b'\xe2\x82\xac', b'\xf0\x9f\x98', b'\xf0\x9f\x98\x80', b'\x80\x80\x80',
                 b'\x80\x80\x80\x80', b'a\xf0', b'\xff\xff', b'\xc3\xa9\xc3', b'\xe2a', b'\xf0a', b'\xf0ab', b'a\xf0\x9fa']:
        for to in range(len(body) + 1):
            add('U', bytes=body.hex(), to=to)
    # rule chunks
    def rule_file():
        r = rng.random()
        if r < 0.15:
            return b'\xef\xbb\xbf' + rtext_bytes()
        if r < 0.25:
            body = bytearray(rtext_bytes())
            if body:
                body[rng.randrange(len(body))] = pick([0x80, 0xff, 0xc0, 0xf8, 0xed])
            return bytes(body)
        return rtext_bytes()

    def rtext_bytes():
        return ''.join(pick(['a', ' ', '\n', '한', '😀', 'é', '﻿', 'xyz']) for _ in range(rng.randrange(40))).encode()

    numbers = [0, 1, 2, 3, 4, 5, 7, 10, -1, -0.5, 0.5, 1.5, 2.9, 1e20, -1e20, 'NaN', 'Infinity', '-Infinity', 2**53, 2**63, -(2**63)]

    def add_chunk(body, offset, maximum, size=None):
        add('R', bytes=body.hex(), size=len(body) if size is None else size, offset=offset, max=maximum)

    for body in [b'', b'a', b'\xef\xbb\xbf', b'\xef\xbb\xbfa', b'\xef\xbb', 'a한b'.encode(), '😀😀'.encode(), b'\x80\x80\x80\x80a',
                 b'\x80\x80\x80', '한'.encode() * 3, b'\xff', b'ab\xff']:
        for offset in [0, 1, 2, 3, 4, 'NaN', -1, 1.5, 1e20]:
            for maximum in [0, 1, 2, 3, 4, 6, 'Infinity', 'NaN', -3, 2.5, 1e20]:
                add_chunk(body, offset, maximum)
    add_chunk(b'', 0, 10, TEXT_LIMIT + 1)
    add_chunk(b'', 'NaN', 'NaN', 2**40)
    big = ('a' * 7 + '한').encode() * (TEXT_LIMIT // 10) + b'x' * (TEXT_LIMIT - 10 * (TEXT_LIMIT // 10))
    assert len(big) == TEXT_LIMIT
    add_chunk(big, TEXT_LIMIT - 5, 'Infinity')
    add_chunk(big, 0, 1e20)
    fixed = len(cases)
    for _ in range(count):
        op = pick('HHHHHIAAFNNCCMDDDUR')
        if op == 'H':
            body = head()
            if rng.random() < 0.125:
                body = b'PK\x03\x04' + body[:rng.randrange(len(body) + 1)]
            name = pick(OFFICE_NAMES)
            if rng.random() < 0.2:
                name = ''.join(pick(list('ab./ ') + ['docx', 'XlSx', 'pptx', '.', '한', '\x00']) for _ in range(rng.randrange(6)))
            add_head(body, name=name)
        elif op == 'I':
            add('I', bytes=image().hex())
        elif op == 'A':
            add('A', bytes=pick([mpeg_pair, adts, ogg, ogg, image])().hex())
        elif op == 'F':
            body = mpeg_pair()
            add('F', bytes=body.hex(), at=rng.randrange(len(body) + 2))
        elif op in 'NC':
            name = ''.join(pick(list('abcXYZ019 .-_') + list('<>:"\\|?*') + ['\x00', '\x1f', '\x7f', '한', '😀', 'é', '. ', '..'])
                           for _ in range(rng.randrange(12)))
            if rng.random() < 0.3:
                name = pick(reserved + temp) + name if rng.random() < 0.5 else name + pick(reserved)
            if rng.random() < 0.2:
                name = pick(longs)[:rng.randrange(60, 200)] + name
            if op == 'C' and rng.random() < 0.2:
                name += '/' + name
            add(op, name=name)
        elif op == 'M':
            add('M', name=''.join(pick(list('ab.') + ['/', '\\', '\x01', '한', '😀', 'md', 'MD', '.md']) for _ in range(rng.randrange(8))))
        elif op == 'D':
            lines = [pick(['type: ' + pick(values), 'description: ' + pick(values), ' type:' + pick(values), 'other: x', '',
                           'description:' + pick(values), '\ttype:\t' + pick(values), 'type: ' + pick(values) + '\r'])
                     for _ in range(rng.randrange(5))]
            sep = pick(['\n', '\r\n'])
            text = pick(['', '﻿']) + '---' + sep + sep.join(lines) + pick([sep + '---', '\n---', '\n--', '']) + pick(['', '\nbody'])
            add('D', text=text)
        elif op == 'U':
            body = rule_file()
            add('U', bytes=body.hex(), to=rng.randrange(len(body) + 1))
        else:
            body = rule_file()
            add_chunk(body, pick(numbers + [rng.randrange(len(body) + 2)] * 4), pick(numbers + [rng.randrange(1, 20)] * 4))
    return cases, fixed


def js_number(value):
    """The host's Option<i64>: None when not finite, else Math.floor saturated to i64."""
    if isinstance(value, str):
        value = float(value)
    if isinstance(value, float):
        if not math.isfinite(value):
            return '~'
        value = math.floor(value)
    return str(max(-(2**63), min(2**63 - 1, int(value))))


def harness_line(case):
    def raw(hexed):
        return hexed or '-'

    def text(value):
        return value.encode().hex() or '-'

    op = case['op']
    if op in ('I', 'A'):
        fields = [raw(case['bytes'])]
    elif op == 'F':
        fields = [raw(case['bytes']), case['at']]
    elif op == 'H':
        fields = [raw(case['bytes']), case['total'], int(case['audio']), int(office_name(case['name']))]
    elif op in ('N', 'C', 'M'):
        fields = [text(case['name'])]
    elif op == 'D':
        fields = [text(case['text'])]
    elif op == 'U':
        fields = [raw(case['bytes']), case['to']]
    elif op == 'R':
        fields = [raw(case['bytes']), case['size'], js_number(case['offset']), js_number(case['max'])]
    else:
        raise RuntimeError(op)
    return ' '.join(map(str, [op, *fields])) + '\n'


def judge(work, args):
    pinned = oracle(work, args.lair_copy)
    cases, fixed = generate(args.seed, args.random)
    data = work / 'cases.json'
    data.write_text(json.dumps(cases), encoding='utf-8')
    result = command(['node', HERE / 'judge.mjs', pinned, data, '--count'])
    expected = result.stdout.splitlines()
    if len(expected) != len(cases):
        raise RuntimeError(f'Node produced {len(expected)} answers for {len(cases)} cases')
    differ = re.search(r'kd-differ \d+', result.stderr)[0]
    print(f'Lair oracle: {fixed} fixed + {args.random} random cases, seed={args.seed}; {differ} '
          f'(cases where JS and the KD spec disagree)', flush=True)
    return cases, expected, [harness_line(case) for case in cases]


def load_module(name, path):
    spec = importlib.util.spec_from_file_location(name, path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


def build(work, name, g2, piece, backend=None, root_path=None):
    spec = PIECES[piece]
    dest = work / f'{name}_{piece}'
    dest.mkdir()
    root_path = root_path or HERE / spec['root']
    extra = ['--cfg', 'lane_hand']
    solution = HERE / spec['hand']
    if backend:
        result = g2.compile_pruv('rs', str(root_path), str(dest), backend, [
            '--manifest', str(root_path.with_name('pruv.json')),
            '--proof-cache', str(work / 'proof'), '--module-cache', str(work / 'modules'),
        ])
        if result['rc']:
            return None, result['errors'] or result['stderr']
        solution = Path(result['rs'])
        extra = []
        if backend == 'llvm':
            sys.path.insert(0, str(REPO / 'tests'))
            import llvm_lto
            extra = llvm_lto.bench_link_args(g2.CLANG, result['ll'], REPO / 'pruvc/runtime.c', 'gen', rustc=g2.RUSTC)
            extra += ['--cfg', 'lane_llvm']
    rustc = os.environ.get('RUSTC') or g2.RUSTC
    template = (HERE / spec['harness']).read_text(encoding='utf-8')
    harness = dest / 'main.rs'
    harness.write_text(template.replace('"@SOL@"', json.dumps(str(solution), ensure_ascii=False)), encoding='utf-8')
    runner = dest / 'runner'
    command([rustc, '-O', '--edition', '2021', '--check-cfg', 'cfg(lane_hand,lane_llvm)', harness, '-o', runner, *extra])
    return runner, None


def compare(exes, name, judged):
    cases, expected, wire = judged
    answers = [None] * len(cases)
    for piece, exe in exes.items():
        out = command([exe, 'cases'], input=''.join(wire)).stdout.splitlines()
        if len(out) != len(cases):
            raise RuntimeError(f'{name}/{piece}: {len(out)} output lines for {len(cases)} cases')
        answers = out
    errors = [(i, case, want, got) for i, (case, want, got) in enumerate(zip(cases, expected, answers)) if got != want]
    for i, case, want, got in errors[:3]:
        at = next((k for k, (x, y) in enumerate(zip(want, got)) if x != y), min(len(want), len(got)))
        print(f'{name} case {i} {repr(case)[:400]}: from {at}: expected ...{want[max(0, at - 20):at + 120]!r}, '
              f'got ...{got[max(0, at - 20):at + 120]!r}')
    print(f'{name}: {len(cases)} cases, {len(errors)} differences', flush=True)
    return bool(errors)



MUTANTS = [
    ('brand_list', 'root', '|| w == 1751476595 || w == 1835623985',
     '|| w == 1835623985'),
    ('audio_brand', 'root', 'w == 1295270176 || w == 1295270432',
     'w == 1295270432'),
    ('atom_list', 'root', '|| w == 1936419184 || w == 1886285684',
     '|| w == 1886285684'),
    ('kbps_row', 'root', 'let k: usize = usize(row) * 15 + usize(rate);',
     'let k: usize = usize(row) * 15 + usize(rate) + 1;'),
    ('hz_sample', 'root', 'if sample == 1 { return 48000; }',
     'if sample == 1 { return 44100; }'),
    ('png_len', 'root', 'if n >= 8 && be32(b, 0) == 2303741511',
     'if n >= 4 && be32(b, 0) == 2303741511'),
    ('gif_ver', 'root', '(b[4] == 55 || b[4] == 57)',
     '(b[4] == 55 || b[4] == 56)'),
    ('mpeg_sync', 'root', 'if b[at] != 255 || b1 < 224 { return 0; }',
     'if b[at] != 255 || b1 < 192 { return 0; }'),
    ('mpeg_emph', 'root', '|| b3 % 4 == 2 { return 0; }',
     '{ return 0; }'),
    ('mpeg_row', 'root', 'if version == 3 { row = 3 - layer; }',
     'if version == 3 { row = 4 - layer; }'),
    ('mpeg_hz', 'root', 'else if version == 2 { hz = base / 2; }',
     ''),
    ('mpeg_layer1', 'root', 'return (12 * bits / hz + padding) * 4;',
     'return 12 * bits / hz * 4 + padding;'),
    ('mpeg_72', 'root', 'if layer == 1 && version != 3 { per = 72; }',
     'if layer == 1 { per = 72; }'),
    ('ogg_bos', 'root', 'if flags % 4 < 2 { break; }',
     'if flags % 2 < 1 { break; }'),
    ('ogg_theora', 'root', '|| be32(b, body) == 1111638852 { return false; }',
     '{ return false; }'),
    ('ogg_flac', 'root', '|| be32(b, body + 1) == 1179402563 { audio = true; }',
     '{ audio = true; }'),
    ('ogg_next', 'root', 'if next > n { break; }\n    at = next;',
     'if next > n { break; }\n    at = body;'),
    ('id3_size', 'root', '&& b[6] < 128 && b[7] < 128',
     '&& b[7] < 128'),
    ('wave', 'root', 'be32(b, 8) == 1463899717',
     'be32(b, 8) == 1464156752'),
    ('utf16_ff_fe', 'root', '|| b[1] == 254 { return false; }',
     '{ return false; }'),
    ('pair_end', 'root', 'return frame > n - 4 || mpeg_frame(b, frame) > 0;',
     'return mpeg_frame(b, frame) > 0;'),
    ('adts_mask', 'root', 'c1 % 8 / 2 != 0',
     'c1 % 4 / 2 != 0'),
    ('adts_min', 'root', 'if adts < 7 { return false; }',
     'if adts < 6 { return false; }'),
    ('adts_tail', 'root', 'if adts > n - 2 { return true; }',
     'if adts > n - 2 { return false; }'),
    ('space_nbsp', 'root', 'a == 194 && b[i + 1] == 160 { return 2; }\n  if usize(len(b)) - i >= 3 {\n    let middle: u8 = b[i + 1];\n    let c: u8 = b[i + 2];\n    if (a == 225',
     'a == 194 && b[i + 1] == 161 { return 2; }\n  if usize(len(b)) - i >= 3 {\n    let middle: u8 = b[i + 1];\n    let c: u8 = b[i + 2];\n    if (a == 225'),
    ('pdf_window', 'root', 'if end > 1024 { end = 1024; }',
     'if end > 1023 { end = 1023; }'),
    ('svg_lead', 'root', 'if i >= n || b[i] != 60 { return false; }',
     'if i >= n { return false; }'),
    ('svg_fold', 'root', 'fold(z) == 103',
     'z == 103'),
    ('box_small', 'root', 'if head < 16 { return Media::Nothing; }',
     'if head < 8 { return Media::Nothing; }'),
    ('box_end', 'root', 'if head < i64(n) { end = usize(head); }',
     ''),
    ('box_audio', 'root', 'if audio_brand(major) { return Media::Audio; }',
     ''),
    ('bmp_info', 'root', 'le32(b, 14) <= 124',
     'le32(b, 14) <= 123'),
    ('ico', 'root', '|| head == 256 {',
     '{'),
    ('qt_total', 'root', '(head >= 8 && u64(head) <= total)',
     '(head >= 8)'),
    ('qt_one', 'root', '(head == 0 || head == 1 || (head >= 8',
     '(head == 0 || (head >= 8'),
    ('avi', 'root', 'be32(b, 8) == 1096173856',
     'be32(b, 8) == 1464156752'),
    ('audio_name', 'root', 'if media == Media::Video && audio_name { return Media::Audio; }',
     ''),
    ('zip_byte3', 'root', '&& b[2] == 3 && b[3] == 4;',
     '&& b[2] == 3;'),
    ('zip_any_name', 'root', 'zip_head(b) && office_name { return Media::Document; }',
     'zip_head(b) { return Media::Document; }'),
    ('zip_over_sniff', 'root', 'if media == Media::Nothing && zip_head(b)', 'if zip_head(b)'),
    ('name_flags_swap', 'root', 'zip_head(b) && office_name { return Media::Document; }\n  if media == Media::Video && audio_name {',
     'zip_head(b) && audio_name { return Media::Document; }\n  if media == Media::Video && office_name {'),
    ('forbidden_del', 'root', 'c < 32 || c == 127 ||',
     'c < 32 ||'),
    ('reserved_dot', 'root', 'if three && (end == 3 || b[3] == 46) { return true; }',
     'if three { return true; }'),
    ('reserved_digit', 'root', 'fn digit19(c: u8) -> bool { return c >= 49 && c <= 57; }',
     'fn digit19(c: u8) -> bool { return c >= 48 && c <= 57; }'),
    ('trailing_space', 'root', 'if c != 46 && c != 32 { break; }',
     'if c != 46 { break; }'),
    ('cut_180', 'root', 'if prefix + cut > 180 {\n    cut = 180 - prefix;',
     'if prefix + cut > 181 {\n    cut = 181 - prefix;'),
    ('safe_prefix', 'root', 'if prefix == 1 { out = string_push_char(move out, 95); }',
     ''),
    ('copy_len', 'root', 'if n == 0 || n > 180 ||',
     'if n == 0 ||'),
    ('temp_word', 'root', 'word_ci(b, 45, "pending")',
     'word_ci(b, 45, "pendin")'),
    ('temp_hex', 'root', '&& hex_run(b, 32, 44)',
     ''),
    ('mdname_units', 'root', 'if c >= 240 { units = units + 1; }',
     ''),
    ('mdname_dot', 'root', 'if n < 3 || b[0] == 46 || b[n - 3] != 46 { return false; }',
     'if n < 3 || b[n - 3] != 46 { return false; }'),
    ('mdname_255', 'root', 'return units <= 255;',
     'return units < 255;'),
    ('clean_seen', 'root', 'if seen { return None; }',
     ''),
    ('clean_empty', 'root', 'if end == from { return None; }',
     'if end < from { return None; }'),
    ('clean_quote', 'root', '&& b[to - 1] == b[from] &&',
     '&&'),
    ('clean_200', 'root', 'if units + u > 200 { end = j; break; }',
     'if units + u > 199 { end = j; break; }'),
    ('clean_pair', 'root', 'if c >= 240 { u = 2; }',
     ''),
    ('head_bom', 'root', 'if n >= 3 && b[0] == 239 && b[1] == 187 && b[2] == 191 { at = 3; }',
     ''),
    ('head_cr_open', 'root', 'if at < n && b[at] == 13 { at = at + 1; }',
     ''),
    ('head_close_cr', 'root', 'if b[k] == 13 && n - k >= 2 && b[k + 1] == 10 && dashes(b, k + 2) { end = k; break; }',
     ''),
    ('head_type_ws', 'root', 'starts_key(b, p, stop, "type:")',
     'starts_key(b, start, stop, "type:")'),
    ('head_first', 'root', 'if !has_kind && edge',
     'if edge'),
    ('head_cr_line', 'root', 'if i < end && i > start && b[i - 1] == 13 { stop = i - 1; }',
     ''),
    ('utf8_end_ascii', 'root', 'if c < 128 { return to; }',
     ''),
    ('utf8_end_w', 'root', 'if c >= 240 { w = 4; } else if c >= 224 { w = 3; }',
     'if c >= 224 { w = 3; }'),
    ('utf8_end_lo', 'root', 'if to >= 3 { lo = to - 3; }',
     'if to >= 2 { lo = to - 2; }'),
    ('win_size', 'root', 'if size > text_limit() { return None; }',
     'if size >= text_limit() { return None; }'),
    ('win_want', 'root', 'Some(m) => { if m > 1 {',
     'Some(m) => { if m > 2 {'),
    ('win_start', 'root', 'if u64(o) < size { start = u64(o); } else { start = size; }',
     'if u64(o) < size { start = u64(o); }'),
    ('plan_skip', 'root', 'while from < length && from < 3',
     'while from < length && from < 2'),
    ('plan_end', 'root', 'if start + u64(length) < size { to = complete_utf8_end(bytes, length); }',
     ''),
    ('plan_bom', 'root', 'if start == 0 && to >= 3 && bytes[0] == 239',
     'if to >= 3 && bytes[0] == 239'),
    ('plan_more', 'root', 'if to <= from && more { return None; }',
     'if to < from && more { return None; }'),
    ('plan_valid', 'root', 'if !all_valid(subview(bytes, i64(from), i64(to))) { return None; }',
     ''),
]

def mutants(work, g2, judged, selected):
    failed = False
    for name, piece, before, after in MUTANTS:
        if selected and name not in selected:
            continue
        original = (HERE / PIECES[piece]['root']).read_text(encoding='utf-8')
        if original.count(before) != 1:
            raise RuntimeError(f'{name}: expected a unique mutation site')
        dest = work / ('source_' + name)
        dest.mkdir()
        root = dest / 'root.pruv'
        root.write_text(original.replace(before, after), encoding='utf-8')
        shutil.copyfile(HERE / PIECES[piece]['manifest'], dest / 'pruv.json')
        exe, error = build(work, 'mutant_' + name, g2, piece, 'rust', root)
        if error:
            killed = isinstance(error, list) and all(
                e.get('stage') in ('proof', 'verify') and e.get('code') not in ('timeout', 'verify_unknown', 'verify_resource_limit', 'verify_timeout') for e in error)
            print(f'{name}: {"killed by verifier" if killed else "build failed"} {error}', flush=True)
        else:
            killed = compare({piece: exe}, name, judged)
            print(f'{name}: {"killed by cases" if killed else "SURVIVED"}', flush=True)
        failed |= not killed
    return failed


def smoke(executables, args):
    rows = {lane: {} for lane in executables}
    rss = {lane: [] for lane in executables}
    linux = sys.platform.startswith('linux')
    mac = sys.platform == 'darwin'
    # On macOS, use a fresh parent per measurement so RUSAGE_CHILDREN is local
    # to this lane. /usr/bin/time -l needs sysctl access on this platform.
    rss_child = ('import resource,subprocess,sys; '
                 'child=subprocess.run(sys.argv[1:]); '
                 'print(resource.getrusage(resource.RUSAGE_CHILDREN).ru_maxrss, file=sys.stderr); '
                 'sys.exit(child.returncode)')
    clock = ['/usr/bin/time', '-v'] if linux else [sys.executable, '-c', rss_child] if mac else []
    lanes = list(executables)
    for repetition in range(args.k):
        for lane in (lanes if repetition % 2 == 0 else lanes[::-1]):
            peak = 0
            for exe in executables[lane].values():
                result = command([*clock, exe, 'smoke', args.rounds])
                for line in result.stdout.splitlines():
                    row = json.loads(line)
                    rows[lane].setdefault(row['cell'], []).append(row)
                if clock:
                    pattern = r'Maximum resident set size \(kbytes\):\s+(\d+)' if linux else r'(?m)^(\d+)$'
                    match = re.search(pattern, result.stderr)
                    if not match:
                        raise RuntimeError(f'{lane}: max RSS was unavailable')
                    peak = max(peak, int(match[1]) * (1024 if linux else 1))
            rss[lane].append(peak)

    def metrics(lane, cell):
        reps = rows[lane][cell]
        if len(reps) != args.k or len({rep['check'] for rep in reps}) != 1:
            raise RuntimeError(f'{lane}: incomplete or inconsistent {cell} results')
        return (statistics.median(rep['ns'] for rep in reps), statistics.median(rep['allocs'] for rep in reps),
                statistics.median(rep['heap'] for rep in reps), reps[0]['check'])

    if any(set(cells) != set(rows['hand']) for cells in rows.values()) or not rows['hand']:
        raise RuntimeError('missing or inconsistent smoke cells')
    print(f'Smoke K={args.k}, {args.rounds} rounds per process. Time ns / allocs / peak live heap B per round.')
    failed = False
    for cell in rows['hand']:
        hand = metrics('hand', cell)
        columns = [f'{cell:<20} hand={hand[0]:.0f}/{hand[1]:.0f}/{hand[2]:.0f}']
        for lane in lanes[1:]:
            ns, allocations, heap, check = metrics(lane, cell)
            columns.append(f'{lane}={ns:.0f}/{allocations:.0f}/{heap:.0f} ({ns/max(hand[0], 1):.3f}x)'
                           + (' GAP' if ns / max(hand[0], 1) > 1.0 else ''))
            if check != hand[3]:
                columns.append('CHECK MISMATCH')
                failed = True
        print('  '.join(columns))
    if clock:
        base = max(rss['hand'])
        print(f'Max RSS B  hand={base}  ' + '  '.join(
            f'{lane}={max(rss[lane])} ({max(rss[lane])/max(base, 1):.3f}x)' for lane in lanes[1:]))
    else:
        print('Max RSS unavailable on this platform')
    return failed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument('--only', choices=('cases', 'mutants', 'perf'))
    mode.add_argument('--smoke', action='store_true', help='run only performance cells')
    parser.add_argument('--lair-copy', type=Path, help=f'Lair source folder at {COMMIT}')
    parser.add_argument('--seed', type=int, default=1)
    parser.add_argument('--random', type=int, default=10000)
    parser.add_argument('--k', type=int, default=3)
    parser.add_argument('--rounds', type=int, default=3)
    parser.add_argument('--mutant', action='append', choices=[row[0] for row in MUTANTS])
    args = parser.parse_args()
    if args.random < 0 or args.k < 1 or args.rounds < 1:
        parser.error('--random must be nonnegative and --k/--rounds positive')
    run_cases = args.only in (None, 'cases') and not args.smoke
    run_mutants = args.only in (None, 'mutants') and not args.smoke
    run_perf = args.smoke or args.only in (None, 'perf')
    with TemporaryDirectory(dir=HERE, prefix='.mediahead-') as directory:
        work = Path(directory)
        os.environ['TMPDIR'] = directory
        judged = judge(work, args) if run_cases or run_mutants else None
        executables = {}
        failed = False
        if run_cases or run_perf:
            g2 = load_module('g2', REPO / 'bench/g2/run.py')
            executables['hand'] = {piece: build(work, 'hand', g2, piece)[0] for piece in PIECES}
            if run_cases:
                failed |= compare(executables['hand'], 'hand', judged)
        common = load_module('common', HERE.parent / 'supervisor/common.py')
        g2, _ = common.configure(work)
        g2.RUSTC = os.environ.get('RUSTC') or g2.RUSTC
        for _, backend in common.PAIRS:
            if backend == 'llvm' and not (run_cases or run_perf):
                continue
            lane = 'rs/' + backend
            try:
                built = {}
                for piece in PIECES:
                    exe, error = build(work, backend, g2, piece, backend)
                    if error:
                        print(f'{lane}/{piece}: compile/verify failed {error}', flush=True)
                        failed = True
                        break
                    built[piece] = exe
                else:
                    executables[lane] = built
                    if run_cases or (run_mutants and backend == 'rust'):
                        failed |= compare(built, lane, judged)
            except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
                print(f'{lane}: {error}', file=sys.stderr, flush=True)
                failed = True
        if run_mutants and 'rs/rust' in executables and not failed:
            failed |= mutants(work, g2, judged, args.mutant)
        if run_perf and executables:
            failed |= smoke(executables, args)
        return int(failed)


if __name__ == '__main__':
    try:
        sys.exit(main())
    except (RuntimeError, OSError, subprocess.TimeoutExpired) as error:
        sys.exit(str(error))
