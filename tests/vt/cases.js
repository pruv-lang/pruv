// The corpus of tests/vt/judge.js: hand-written cases and seeded random ones (text, controls, sequences the model
// handles, broken and cut-off input, resizes and snapshots).
'use strict';

const data = text => ({ op: 1, data: Buffer.from(text, 'utf8') });
const bytes = list => ({ op: 1, data: Buffer.from(list) });
const size = (cols, rows) => {
  const b = Buffer.alloc(4);
  b.writeUInt16LE(cols, 0);
  b.writeUInt16LE(rows, 2);
  return { op: 2, data: b };
};
// `cap` bounds the snapshot; without one it is larger than any case needs.
const snap = (live, cap) => ({ op: 4, data: Buffer.from([live ? 1 : 0]), cap });
const state = { op: 5 };

const fixed = [
  ['text', 20, 5, 'hello\r\nworld\x1b[1;31mred\x1b[0m\ttab\x1b[2;3Hx'],
  ['wrap', 8, 4, 'abcdefghijklmnopqrstuvwxyz0123456789'],
  ['wide', 7, 4, '한글은 두 칸이야 漢字 🙂🙂🙂 e\u0301'],
  ['wide-edge', 5, 3, 'abcd한efg한'],
  ['scrollback', 10, 3, Array.from({ length: 30 }, (_, i) => `line ${i}\r\n`).join('')],
  ['erase', 12, 5, 'aaaaaaaaaaaa bbbbbbbbbb\x1b[2;4H\x1b[K\x1b[1J\x1b[3;1H\x1b[44m\x1b[2K\x1b[49m'],
  ['region', 10, 6, 'a\r\nb\r\nc\r\nd\r\ne\r\nf\x1b[2;4r\x1b[4;1H\nX\x1b[2;1H\x1bMY\x1b[?6h\x1b[1;1HZ'],
  ['insert', 10, 4, 'abcdef\x1b[1;2H\x1b[2@\x1b[1P\x1b[4hXY\x1b[4l\x1b[2L\x1b[1M'],
  ['alt', 10, 4, 'normal\x1b[?1049h\x1b[2;2Halt\x1b[31m!'],
  ['alt-back', 10, 4, 'normal\x1b[?1049h alt\x1b[?1049l+'],
  // the style of the normal screen's last cell, or the current one, must not reach the alternate screen
  ['alt-after-colour', 10, 4, '\x1b[31mA\x1b[0m\x1b[?1049hB'],
  ['alt-after-blink', 10, 4, '\x1b[5;44mA\x1b[0m\x1b[?1049hB'],
  ['alt-with-pen', 10, 4, '\x1b[31mA\x1b[0m\x1b[?1049hB\x1b[5;33;41m'],
  ['alt-link', 10, 4, '\x1b]8;;u\x07\x1b[?1049h'],
  ['pen-at-end', 10, 4, '\x1b[31mA\x1b[0mB\x1b[4;32m'],
  ['charset', 10, 3, '\x1b(0lqqk\x1b(B ok \x1b)0\x0eqq\x0fq'],
  ['modes', 10, 4, '\x1b[?1h\x1b=\x1b[?2004h\x1b[4h\x1b[?45h\x1b[?1004h\x1b[?7l\x1b[?1002h\x1b[?1006h\x1b[?25l\x1b[5 q'],
  ['queries', 20, 5, '\x1b[c\x1b[>c\x1b[5n\x1b[3;4H\x1b[6n\x1b[?6n\x1b[?1049$p\x1b[?2004h\x1b[?2004$p\x1b[4$p\x1bP$qr\x1b\\\x1bP$qm\x1b\\\x1bP$q q\x1b\\\x1bP$q"p\x1b\\\x1bP$q"q\x1b\\\x1bP$qz\x1b\\'],
  ['colors', 20, 5, '\x1b]10;?\x07\x1b]11;?;?\x1b\\\x1b]12;?\x07\x1b]4;1;?;200;?;250;?\x07\x1b]4;999;?\x07\x1b]10;red\x07'],
  ['title', 20, 3, '\x1b]0;first\x07\x1b]2;둘째 🙂\x1b\\\x1b]2;' + '가'.repeat(199) + '🙂x\x07\x1b]1;icon\x07'],
  ['link', 20, 3, '\x1b]8;;https://example.invalid\x07link\x1b]8;;\x07 plain \x1b]8;id=1;u\x07a\x1b[24mb\x1b]8;;\x07c'],
  ['reset', 10, 4, 'abc\x1b[31;1m\x1b[?25l\x1b[2;3r\x1bcdef\x1b[!pg'],
  ['save', 10, 4, 'ab\x1b[32m\x1b7\x1b[3;3H\x1b[33mc\x1b8d\x1b[s\x1b[2;2He\x1b[uf'],
  ['rep', 10, 4, 'x\x1b[30b한\x1b[3b\r\n\x1b[5b'],
  ['align', 6, 3, '\x1b#8\x1b[2;2H\x1b[J'],
  // a wrap is pending after a lone mark, which takes the last column and cannot be written again
  ['wrap-after-lone-mark', 10, 4, '\x1b[?1049habcdefghi\x1b[m\u0301KLM\x1b[2;1H\x1b[2X'],
  // with origin mode DECALN starts at the region's top, and the lines past the end come round
  ['align-origin', 6, 5, '\x1b[2;3r\x1b[?6h\x1b#8'],
  ['align-origin-alt', 6, 5, '\x1b[?1049h\x1b[2;3r\x1b[?6h\x1b#8'],
  ['align-origin-history', 6, 3, 'x\r\n'.repeat(1100) + '\x1b[2;3r\x1b[?6h\x1b#8'],
  ['shift', 10, 3, 'abcdefgh\r\nabcdefgh\x1b[2 @\x1b[1 A\x1b[1;3H\x1b[2\'}\x1b[1\'~'],
  ['protect', 12, 3, 'ab\x1b[1"qcd\x1b[0"qef\x1b[1;1H\x1b[?2K'],
  ['tabs', 30, 3, 'a\tb\x1bHc\t\x1b[2Zd\x1b[3g\te\x1b[g'],
  ['sgr', 30, 3, '\x1b[38;5;200mA\x1b[48;2;1;2;3mB\x1b[38:2::4:5:6mC\x1b[4:3mD\x1b[24;9;53mE\x1b[1;2;3;5;7;8mF\x1b[22;23;25;27;28;29;55;39;49mG\x1b[91;104mH'],
  ['c1', 10, 3, 'a\x9b31mb\x9d0;t\x9cc\x84d\x85e'],
  ['sync', 10, 3, '\x1b[?2026hx\x1b[?2026l\x1b[?12h\x1bP$q q\x1b\\'],
  ['charset-unknown', 10, 3, '\x1b(0\x1b(1q\x1b(B\x1b)0\x1b)1\x0eq\x0f\x1b(0\x1b(Bq'],
  ['save-link', 10, 2, '\x1b]8;;u\x07\x1b7\x1b]8;;\x07\x1b8\x1b7\x1b]8;;u\x07\x1b8x'],
  ['save-underline', 10, 2, '\x1b[4m\x1b7\x1b[0m\x1b8\x1b7\x1b[4m\x1b8b\x1b[4mc'],
  ['skip-combine', 4, 2, '\x1b[?7lab한글\u0301c'],
  ['skip-rep', 4, 2, '\x1b[?7lab한글\x1b[b'],
  ['skip-del', 4, 2, '\x1b[?7lab한글\x7fc'],
  ['skip-wide', 4, 2, '\x1b[?7lab한글글c\u0301'],
];

// The judge also reads these snapshots back, before and after leaving the alternate screen: the pen `?1049h` saved and
// the colours of the alternate screen must survive.
const restored = [
  ['restore-pen', 10, 4, '\x1b[31mA\x1b[?1049h'],
  ['restore-pen-changed', 10, 4, '\x1b[31mA\x1b[?1049h\x1b[0mhi'],
  ['restore-pen-after', 10, 4, '\x1b[31mA\x1b[0m\x1b[?1049hB\x1b[5;33;41m'],
  ['restore-filled', 10, 4, '\x1b[44m\x1b[?1049hB'],
  ['restore-filled-cleared', 10, 4, '\x1b[44m\x1b[?1049h\x1b[0m\x1b[2J\x1b[Hx'],
  ['restore-erased', 10, 4, '\x1b[?1049h\x1b[44m\x1b[2J\x1b[Hhi\x1b[0m'],
  ['restore-joined-blank', 5, 4, '\x1b[44m\x1b[?1049habcdef\x1b[2;1H\x1b[2X\x1b[H'],
  ['restore-erased-rows', 10, 4, 'a\x1b[?1049hb\x1b[3;3H\x1b[42m\x1b[K\x1b[49m\x1b[H'],
  // a wrapped row after one that holds nothing, and wrapped rows whose start was erased
  ['restore-wrap-after-empty', 10, 4, '\x1b[?1049habcdefghijKLM\x1b[1;1H\x1b[2K'],
  ['restore-wrap-erased-start', 20, 8, '\x1b[?1049h\x1b[5;1H' + 'y'.repeat(25) + ' \x1b[?1K hello'],
  ['restore-wrap-erased-start-colour', 10, 4, '\x1b[?1049h\x1b[41mabcdefghij\x1b[0mKLM\x1b[2;1H\x1b[2X\x1b[4;1H'],
  // the cursor past the last column, a wrap pending
  ['restore-pending-wrap', 6, 4, '\x1b[?47h\x1b[44m\x1b[2J\x1b[1;6Hz'],
  ['restore-pending-wrap-wide', 6, 4, '\x1b[?47h\x1b[2;5H\x1b[31m한\x1b[0m'],
  ['restore-align-origin', 6, 5, '\x1b[?1049h\x1b[2;3r\x1b[?6h\x1b#8\x1b[?6l\x1b[r'],
];

function fixedCases() {
  const make = restore => ([name, cols, rows, text]) =>
    ({ name, cols, rows, codex: false, restore: restore ? text : undefined, ops: [data(text), state, snap(false), snap(true)] });
  const out = [...fixed.map(make(false)), ...restored.map(make(true))];
  out.push({ name: 'notify', cols: 20, rows: 3, codex: true, ops: [data('\x1b]9;done now\x07\x1b]9;Approval needed\x07\x1b]9;4;1\x07\x1b]9;승인 필요\x07\x1b]9;PERMISSION\x07'), state] });
  for (const [name, tail] of [['csi', '\x1b[3'], ['osc', '\x1b]0;ti'], ['dcs', '\x1bP$q'], ['esc', '\x1b'], ['charset', '\x1b('], ['c1', '\x9b1;']]) {
    out.push({ name: `tail-${name}`, cols: 10, rows: 3, codex: false, ops: [data('ab' + tail), snap(true), data('m'), snap(true)] });
  }
  out.push({ name: 'bytes', cols: 10, rows: 3, codex: false, ops: [bytes([97, 0xc3, 40, 0xe2, 0x82, 98, 0xf0, 0x9f, 0x99, 0x82, 0xff, 0xed, 0xa0, 0x80, 0xc0, 0xaf, 99, 0xef, 0xbb, 0xbf, 100]), state, snap(false)] });
  for (const [name, cols, rows] of [['narrow', 4, 4], ['wider', 17, 4], ['shorter', 9, 2], ['taller', 9, 8]]) {
    out.push({ name: `resize-${name}`, cols: 9, rows: 4, codex: false, ops: [data('first line is long enough to wrap twice\r\nshort\r\n한글도 감긴다 감긴다\r\n\r\nlast'), size(cols, rows), state, snap(true), size(9, 4), state] });
  }
  // A column saved on the alternate screen survives narrowing while that screen is empty.
  for (const [name, text] of [['resize-after-skip', '\x1b[?7lab한글'], ['resize-after-skip-mark', '\x1b[?7lab한글\u0301']]) {
    out.push({ name, cols: 4, rows: 2, codex: false, ops: [data(text), size(6, 2), data('c'), state, snap(true)] });
  }
  out.push({ name: 'resize-empty-alt', cols: 30, rows: 4, codex: false, ops: [data('\x1b[?47h\x1b[1;20H\x1b7\x1b[?47l'), size(10, 4), size(30, 4), data('\x1b[?47h\x1b8X'), state, snap(true)] });
  out.push({ name: 'resize-empty-alt-narrow', cols: 30, rows: 4, codex: false, ops: [data('\x1b[?47h\x1b[1;20H\x1b7\x1b[?47l'), size(10, 4), data('\x1b[?47h\x1b8X'), state, size(15, 4), data('\x1b8Y'), state, snap(true)] });
  // More lines than the scrollback holds, wrapped and wide ones among them, then everything that moves lines.
  const long = Array.from({ length: 1100 }, (_, i) => (i % 7 === 0 ? `${i} 긴 줄은 화면 너비에서 감긴다\r\n` : `\x1b[3${i % 8}m${i}\r\n`)).join('');
  const step = [state, snap(true)];
  out.push({ name: 'full-scrollback', cols: 10, rows: 5, codex: false, ops: [data(long), ...step,
    data('\x1b[1;3r\x1b[3;1Ha\r\nb\r\nc\x1b[r\x1b[5;1Hd\r\n'), ...step, size(6, 5),
    // narrowing a full buffer leaves xterm a stale piece of text in the last row (the reflow difference in the README)
    data('\x1b[5;1H\x1b[2K'), ...step, size(15, 5), ...step, size(15, 3), ...step,
    data('\x1b[3J'), ...step, data('after\r\n'.repeat(5)), ...step] });
  // A cap that leaves room for part of the history, for none and not even for the screen.
  const history = Array.from({ length: 30 }, (_, i) => `\x1b[3${i % 8}mline ${i} 긴 줄\r\n`).join('') + '\x1b[4;1mtail\x1b[1';
  out.push({ name: 'capped', cols: 12, rows: 3, codex: false, ops: [data(history),
    ...[600, 250, 90, 40].flatMap(cap => [snap(false, cap), snap(true, cap)]), snap(false, 12), snap(false, 4)] });
  // Cells of several code points (decomposed Korean, long mark runs) through narrowing and widening, and a mark added
  // to a copy the reflow left behind.
  const marks = '각난닫 é̂ x'.normalize('NFD').repeat(6) + 'z' + '\u0301'.repeat(20) + '\r\n' + '한글 파일 이름.txt  '.normalize('NFD').repeat(3);
  out.push({ name: 'marks', cols: 17, rows: 5, codex: false, ops: [data(marks), state, snap(false), size(7, 5), state, snap(true),
    data('\x1b[1;4H\u0301\x1b[2;2H\u0302\x1b[5;3Ha\u0303'), state, snap(true), size(23, 5), state, snap(true)] });
  // Narrowing the alternate screen can leave a row that holds nothing before a soft-wrapped one.
  out.push({ name: 'resize-alt-empty-row', cols: 58, rows: 6, codex: false, ops: [data('\x1b[?1049h\x1b[2;56Habcd'), size(44, 6), state, snap(false), snap(true)] });
  out.push({ name: 'resize-alt', cols: 9, rows: 4, codex: false, ops: [data('one two three four five\x1b[?1049h\x1b[2J\x1b[Hfullscreen text here'), size(6, 6), state, data('\x1b[?1049l'), state, snap(false)] });
  return out;
}

function randomCase(seed) {
  let s = seed * 2654435761 % 4294967296 || 1;
  const rand = n => {
    s ^= (s << 13) >>> 0; s >>>= 0;
    s ^= s >>> 17;
    s ^= (s << 5) >>> 0; s >>>= 0;
    return s % n;
  };
  const pick = list => list[rand(list.length)];
  // Huge counts only where xterm does not loop over them.
  const small = () => pick(['', '0', '1', '2', '3', '5', '9', '40']);
  const number = () => (rand(12) === 0 ? pick(['1000', '99999999999']) : small());
  const params = (n = number) => { let t = n(); while (rand(4) === 0) t += ';' + n(); return t; };
  const sgr = () => pick(['0', '1', '2', '3', '4', '5', '7', '8', '9', '22', '23', '24', '27', '31', '42', '91', '103', '39', '49', '53', '55',
    '38;5;17', '48;5;3', '38;2;10;20;30', '48;2;1;1;1', '38:5:99', '4:0', '4:3', '']);
  const text = () => pick(['a', 'b', ' ', 'hello world ', 'x'.repeat(1 + rand(30)), '한', '글자', '漢', '🙂', 'e\u0301', '\u0301', '\u200d', '☕', 'é', '│─', 'qjklmx']);
  const token = () => {
    switch (rand(20)) {
      case 0: return pick(['\r', '\n', '\r\n', '\r\n', '\b', '\t', '\x0b', '\x0c', '\x0e', '\x0f', '\x07', '\x00', '\x7f']);
      case 1: case 2: return `\x1b[${sgr()}${rand(3) ? '' : ';' + sgr()}m`;
      case 3: return `\x1b[${params()}${pick(['A', 'B', 'C', 'D', 'E', 'F', 'G', 'H', 'd', 'e', 'f', 'a', '`'])}`;
      case 4: return `\x1b[${params(small)}${pick(['J', 'K', 'X', '@', 'P', 'L', 'M', 'S', 'T', 'b', 'I', 'Z', 'g'])}`;
      case 5: return `\x1b[${pick(['', '?'])}${pick(['0', '1', '2', ''])}${pick(['J', 'K'])}`;
      case 6: return `\x1b[?${pick(['1', '3', '6', '7', '9', '25', '45', '47', '66', '1000', '1002', '1003', '1004', '1006', '1016', '1047', '1048', '1049', '2004', '2026', '12', '2'])}${pick(['h', 'l'])}`;
      case 7: return `\x1b[${pick(['4', '20'])}${pick(['h', 'l'])}`;
      case 8: return `\x1b[${number()};${number()}r`;
      case 9: return '\x1b' + pick(['7', '8', 'D', 'E', 'H', 'M', '=', '>', 'n', 'o', '|', '}', '~', '#8', '%G', '(0', '(B', ')0', '(A', '*K', '+R', '-0', 'Z', '\\']);
      case 10: return pick(['\x1b[s', '\x1b[u', '\x1b[!p', '\x1b[1 q', '\x1b[4 q', '\x1b[6 q', '\x1b[0 q', '\x1b[1"q', '\x1b[0"q', '\x1b[2 @', '\x1b[2 A', "\x1b[2'}", "\x1b['~"]);
      case 11: return pick(['\x1b[c', '\x1b[>c', '\x1b[5n', '\x1b[6n', '\x1b[?6n', '\x1b[?' + pick(['1', '6', '7', '25', '1049', '2004', '1006', '12']) + '$p', '\x1b[20$p', '\x1bP$qr\x1b\\', '\x1b]11;?\x07']);
      case 12: return pick([`\x1b]0;t${rand(100)}\x07`, '\x1b]8;;u\x07', '\x1b]8;;\x07', '\x1b]9;msg\x07', '\x1b]4;3;?\x07', '\x1b]52;c;eA==\x07', '\x1b_apc\x1b\\', '\x1b^pm\x1b\\', '\x1bXsos\x1b\\', '\x1bP1;2|x\x1b\\']);
      case 13: return pick(['\x1b', '\x1b[', '\x1b[1;', '\x1b]0;cut', '\x1bP$', '\x18', '\x1a', '\x1b[?', '\x9b', '\x9c', '\x90', '\x1b[1;2;3;4;5;6;7;8;9;10;11;12;13;14;15;16;17;18;19;20;21;22;23;24;25;26;27;28;29;30;31;32;33;34m', '\x1b[<1;2M', '\x1b[1$}']);
      case 14: return rand(6) === 0 ? '\x1bc' : text();
      default: return text();
    }
  };
  const cols = 2 + rand(rand(3) === 0 ? 40 : 12), rows = 1 + rand(8);
  const ops = [];
  const turns = 1 + rand(4);
  for (let turn = 0; turn < turns; turn++) {
    let chunk = '';
    const length = rand(rand(10) === 0 ? 600 : 80);
    for (let i = 0; i < length; i++) chunk += token();
    const b = Buffer.from(chunk, 'utf8');
    if (rand(8) === 0) for (let i = 0; i < 6 && b.length; i++) b[rand(b.length)] = rand(256);
    ops.push({ op: 1, data: b }, state);
    if (rand(3) === 0) ops.push(snap(rand(2) === 0));
    if (rand(3) === 0) ops.push(size(2 + rand(20), 1 + rand(9)), state);
  }
  ops.push(snap(true));
  return { name: `seed ${seed}`, cols, rows, codex: rand(2) === 0, ops };
}

module.exports = { fixedCases, randomCase };
