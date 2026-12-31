// Compares pkgs/vt with the terminal Lair runs today (@xterm/headless with the serialize and unicode11 addons, used
// the way Lair's model worker uses it). Test harness only.
//   node judge.js <harness binary> <node_modules> [random cases] [first seed]
'use strict';
const { spawnSync } = require('child_process');
const path = require('path');

const [bin, modules, randomText, seedText] = process.argv.slice(2);
if (!bin || !modules) throw new Error('usage: node judge.js <binary> <node_modules> [cases] [seed]');
const need = name => require(path.resolve(modules, name));
const { Terminal } = need('@xterm/headless');
const { SerializeAddon } = need('@xterm/addon-serialize');
const { Unicode11Addon } = need('@xterm/addon-unicode11');

const PALETTE = [
  0xd0d0d0, 0x101010, 0xf0c000, 0x000000, 0xcd0000, 0x00cd00, 0xcdcd00, 0x0000ee, 0xcd00cd, 0x00cdcd, 0xe5e5e5,
  0x7f7f7f, 0xff0000, 0x00ff00, 0xffff00, 0x5c5cff, 0xff00ff, 0x00ffff, 0xffffff,
];

// ------------------------------------------------------------------ the reference

const hex = v => v.toString(16).padStart(2, '0');
const rgbText = c => 'rgb:' + [(c >> 16) & 255, (c >> 8) & 255, c & 255].map(v => hex(v) + hex(v)).join('/');
function indexedColor(palette, index) {
  if (index < 16) return palette[3 + index];
  if (index < 232) {
    const steps = [0, 95, 135, 175, 215, 255], v = index - 16;
    return (steps[Math.floor(v / 36) % 6] << 16) | (steps[Math.floor(v / 6) % 6] << 8) | steps[v % 6];
  }
  const grey = 8 + (index - 232) * 10;
  return (grey << 16) | (grey << 8) | grey;
}

const C1_KIND = { '\x9b': '[', '\x9d': ']', '\x90': 'P', '\x9f': '_', '\x9e': '^', '\x98': 'X' };
function lastIntroducer(text) {
  for (let i = text.length - 1; i >= 0; i--) if (text[i] === '\x1b' || C1_KIND[text[i]]) return i;
  return -1;
}
function sequenceDone(text) {
  const c1 = C1_KIND[text[0]];
  if (!c1 && text.length < 2) return false;
  const kind = c1 || text[1], body = c1 ? 1 : 2;
  const found = test => { for (let i = body; i < text.length; i++) if (test(text.charCodeAt(i))) return true; return false; };
  if (kind === '[') return found(code => code >= 0x40 && code <= 0x7e);
  if (kind === ']') return found(code => code === 7 || code === 0x9c);
  if ('P_^X'.includes(kind)) return found(code => code === 0x9c);
  if ('()*+-./#% '.includes(kind)) return text.length >= 3;
  return true;
}
function nextTail(previous, data) {
  const at = lastIntroducer(data);
  const rest = at >= 0 ? data.slice(at) : previous ? previous + data : '';
  return !rest || sequenceDone(rest) || rest.length > 65536 ? '' : rest;
}

const MOUSE_ENCODING = { SGR: '?1006h', SGR_PIXELS: '?1016h', URXVT: '?1015h', UTF8: '?1005h' };
const CURSOR_SHAPE = { block: 1, underline: 3, bar: 5 };

function reference(cols, rows, codex, ops) {
  const records = [];
  const reply = text => {
    const bytes = Buffer.from(text, 'utf8');
    const last = records[records.length - 1];
    if (last && last.kind === 1) last.data = Buffer.concat([last.data, bytes]);
    else records.push({ kind: 1, data: bytes });
  };
  const term = new Terminal({ cols, rows, scrollback: 1000, allowProposedApi: true, logLevel: 'off' });
  const serializer = new SerializeAddon();
  term.loadAddon(serializer);
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = '11';
  const core = term._core;
  const palette = PALETTE.slice();
  term.onData(reply);
  term.onTitleChange(title => records.push({ kind: 2, data: Buffer.from(title.slice(0, 200).replace(/[\uD800-\uDBFF]$/, ''), 'utf8') }));
  for (const ident of [10, 11, 12]) {
    term.parser.registerOscHandler(ident, data => {
      const parts = data.split(';');
      if (!parts.includes('?')) return false;
      parts.forEach((part, index) => {
        const slot = ident + index;
        if (part === '?' && slot <= 12) reply(`\x1b]${slot};${rgbText(palette[slot - 10])}\x1b\\`);
      });
      return true;
    });
  }
  term.parser.registerOscHandler(4, data => {
    const parts = data.split(';');
    if (!parts.some((part, index) => index % 2 === 1 && part === '?')) return false;
    for (let index = 0; index + 1 < parts.length; index += 2) {
      const slot = Number(parts[index]);
      if (parts[index + 1] === '?' && Number.isInteger(slot) && slot >= 0 && slot <= 255) reply(`\x1b]4;${slot};${rgbText(indexedColor(palette, slot))}\x1b\\`);
    }
    return true;
  });
  if (codex) {
    term.parser.registerOscHandler(9, data => {
      if (/^\d+;/.test(data)) return false;
      records.push({ kind: /approv|permission|승인/i.test(data) ? 4 : 3, data: Buffer.alloc(0) });
      return true;
    });
  }
  const handler = core._inputHandler;
  const print = handler.print.bind(handler);
  // Known difference (pkgs/vt/README.md): a lone zero width character (one with no character before it in the run to
  // join) moves xterm's cursor past the right margin. Each one is its own call, so that the clamp applies before the
  // next one can wrap. A joined one is left in its run: a call of its own would blank a wide character under the cursor.
  const piece = (data, start, end) => {
    if (start === end) return;
    print(data, start, end);
    if (core.buffer.x > term.cols) core.buffer.x = term.cols;
  };
  handler.print = (data, start, end) => {
    let from = start;
    // The width the parser remembers of the last printed character; 0 when there is none to join.
    let lone = ((handler._parser.precedingJoinState >> 1) & 3) === 0;
    for (let i = start; i < end; i++) {
      if (core.unicodeService.wcwidth(data[i]) !== 0) { lone = false; continue; }
      if (!lone) continue;
      piece(data, from, i);
      piece(data, i, i + 1);
      from = i + 1;
    }
    piece(data, from, end);
  };
  const decoder = new TextDecoder('utf-8', { ignoreBOM: true });
  let tail = '';
  for (const op of ops) {
    if (op.op === 1) {
      const text = decoder.decode(op.data, { stream: true });
      core.writeSync(text);
      tail = nextTail(tail, text);
    } else if (op.op === 2) {
      term.resize(op.data.readUInt16LE(0), op.data.readUInt16LE(2));
      trimAlternate(term, core);
    } else if (op.op === 3) {
      palette[op.data[0]] = (op.data[1] << 16) | (op.data[2] << 8) | op.data[3];
    } else if (op.op === 4) {
      const record = { kind: 5, ...snapshot(term, core, serializer), tail, live: op.data[0] !== 0, cols: term.cols, rows: term.rows };
      if (op.cap) {
        // What the addon writes with 0, 1, 2 ... lines of history, to find how many the cap leaves room for.
        record.cap = op.cap;
        const history = Math.max(term.buffer.normal.length - term.rows, 0);
        record.bodies = Array.from({ length: history + 1 }, (_, n) => snapshot(term, core, serializer, n).body);
      }
      records.push(record);
    } else if (op.op === 5) {
      records.push({ kind: 6, state: stateOf(term) });
    }
  }
  term.dispose();
  return records;
}

// Known differences (pkgs/vt/README.md): after a resize xterm keeps the alternate screen's cells right of the new
// width, and an empty alternate screen keeps the old height as hidden scrollback.
function trimAlternate(term, core) {
  const alt = core.buffers.alt;
  if (alt.lines.length === 0) alt.lines.maxLength = term.rows;
  for (let i = 0; i < alt.lines.length; i++) alt.lines.get(i).resize(term.cols, alt.getNullCell());
}

// What the addon writes, then what Lair adds to it, and the current style.
const HAS_EXTENDED = 0x10000000;

function snapshot(term, core, serializer, scrollback) {
  const input = core._inputHandler;
  const real = input._curAttrData;
  const options = scrollback === undefined ? undefined : { scrollback };
  // Known difference (pkgs/vt/README.md): the addon moves over a row that holds nothing with `CSI 0 C` and `CSI 0 D`,
  // which move one column and leave the `-` that forced its wrap.
  const serialize = () => serializer.serialize(options).replace(/\x1b\[0[CD]/g, '');
  let text = serialize();
  // Set when pkgs/vt writes the alternate screen otherwise than the addon: the start of the text the two share and the
  // screen to restore.
  let head, screen, wrapped, pendingOnly;
  if (term.buffer.active.type === 'alternate') {
    // Known difference (pkgs/vt/README.md): the normal screen ends in the pen `?1049h` saved, not in the current one,
    // and the alternate screen is cleared to the default style first.
    // xterm saves the two words only, so the saved pen has no extended style (a link or an underline style).
    const saved = core.buffers.normal.savedCurAttrData.clone();
    saved.bg &= ~HAS_EXTENDED;
    input._curAttrData = saved;
    let normal;
    try { normal = serialize(); } finally { input._curAttrData = real; }
    const enter = '\x1b[?1049h\x1b[H';
    const clear = styleOf(saved) === styleAfter('') ? '' : `\x1b[0m${saved.getBgColorMode() ? '\x1b[2J' : ''}`;
    const start = `${normal.slice(0, normal.indexOf(enter))}\x1b[?1049h${clear}\x1b[H`;
    text = start + text.slice(text.indexOf(enter) + enter.length);
    const differs = trimsColour(term) || joinsEmpty(term);
    // A pending wrap is written otherwise only when the text does not end there.
    pendingOnly = !differs && term.buffer.alternate.cursorX === term.cols;
    if (differs || pendingOnly) [head, screen, wrapped] = [start, cellsOf(term, term.buffer.alternate, true), wraps(term, term.buffer.alternate)];
  }
  const extra = [];
  const top = core.buffer.scrollTop, bottom = core.buffer.scrollBottom;
  if (top !== 0 || bottom !== term.rows - 1) {
    const cursor = term.buffer.active;
    extra.push(`\x1b[${top + 1};${bottom + 1}r`, `\x1b[${cursor.cursorY - (term.modes.originMode ? top : 0) + 1};${cursor.cursorX + 1}H`);
  }
  const encoding = MOUSE_ENCODING[core.coreMouseService?.activeEncoding ?? ''];
  if (encoding) extra.push(`\x1b[${encoding}`);
  if (core.coreService.isCursorHidden) extra.push('\x1b[?25l');
  const shape = core.coreService.decPrivateModes.cursorStyle;
  if (shape && CURSOR_SHAPE[shape]) extra.push(`\x1b[${CURSOR_SHAPE[shape] + (core.coreService.decPrivateModes.cursorBlink === false ? 1 : 0)} q`);
  return { body: text + extra.join(''), pen: styleOf(real), head, screen, wrapped, pendingOnly, overhang: overhangs(term) };
}

// Whether the alternate screen ends in rows that hold nothing but a background: the addon does not write them.
function trimsColour(term) {
  for (let y = term.rows - 1; y >= 0; y--) {
    const line = term.buffer.alternate.getLine(y);
    let colour = false;
    for (let x = 0; line && x < line.length; x++) {
      const cell = line.getCell(x);
      if (cell.getChars()) return false;
      if (cell.getBgColorMode()) colour = true;
    }
    if (colour) return true;
  }
  return false;
}

// For an alternate screen the addon writes otherwise (last rows that hold only a background, which it leaves out, a
// joined row that starts empty, or a pending wrap): the text both write, then row by row what a reader shows: the
// screen's row, or the one a reader of the addon's text shows when the addon writes that row at all. The first
// difference, or null.
function filled(w, text) {
  if (!text.startsWith(w.head)) return `snapshot head: ${JSON.stringify(w.head)}\n   got: ${JSON.stringify(text)}`;
  // No text can write such a screen back: the reader wraps the character, and every row after it moves.
  if (w.overhang) return null;
  const shown = [text, w.body + '\x1b[0m'].map(input => {
    const term = reader(w.cols, w.rows, input);
    const rows = cellsOf(term, term.buffer.alternate).split('\n');
    const wrapped = wraps(term, term.buffer.alternate);
    term.dispose();
    return { rows, wrapped };
  });
  const want = w.screen.split('\n'), [got, addon] = shown.map(s => s.rows);
  // A row goes on from the one above as on the screen, or at least as the addon's text has it.
  if ([...shown[0].wrapped].some((mark, y) => mark !== w.wrapped[y] && mark !== shown[1].wrapped[y])) {
    return `restored wraps ${shown[0].wrapped}, not ${w.wrapped}: ${JSON.stringify(text)}`;
  }
  const cursor = rows => rows[rows.length - 1];
  for (let y = 0; y < Math.max(want.length, got.length) - 1; y++) {
    const row = rows => (y < rows.length - 1 ? rows[y] : blankRow(w.cols));
    // pkgs/vt writes a row's last character again for a pending wrap and before some forced wraps, which mends the
    // last cell of a row the addon's text already restores wrongly.
    const mended = () => row(got) !== row(addon) && row(got).split('\t').every((cell, x) =>
      cell === row(addon).split('\t')[x] || (x >= w.cols - 2 && cell === row(want).split('\t')[x]));
    // A row only the addon leaves out must be right, unless the text differs for a pending wrap alone.
    const written = w.pendingOnly || row(addon) !== blankRow(w.cols);
    if (row(got) !== row(want) && !(written && (row(got) === row(addon) || mended()))) {
      return `restored row ${y} of ${JSON.stringify(text)}:\n${row(want)}\n   got:\n${row(got)}`;
    }
  }
  // A cursor past the last column (a wrap is pending) cannot be restored by moving there.
  const reachable = cursor(want).replace(`cursor ${w.cols},`, `cursor ${w.cols - 1},`);
  if (cursor(got) !== cursor(want) && cursor(got) !== cursor(addon) && cursor(got) !== reachable) return `restored ${cursor(got)}, not ${cursor(want)}: ${JSON.stringify(text)}`;
  return null;
}

// What filled() does not look at: the unfinished sequence, the pen, and the modes a reader ends with.
function ended(w, text) {
  let before;
  if (w.live) {
    const match = /^([\s\S]*)\x1b\[0m(\x1b\[[0-9;]*m)?$/.exec(text.slice(0, text.length - w.tail.length));
    if (!text.endsWith(w.tail) || !match) return `live snapshot does not end in ${JSON.stringify('<pen>' + w.tail)}: ${JSON.stringify(text)}`;
    if (styleAfter(match[2] || '') !== w.pen) return `pen: ${w.pen}\n   got: ${styleAfter(match[2] || '')}`;
    before = match[1];
  } else {
    if (!text.endsWith('\x1b[0m')) return `snapshot does not end in a reset: ${JSON.stringify(text)}`;
    before = text.slice(0, -4);
  }
  const [got, addon] = [before, w.body].map(input => {
    const term = reader(w.cols, w.rows, input);
    const core = term._core, service = core.coreService, mouse = core.coreMouseService;
    const state = [JSON.stringify([service.decPrivateModes, service.modes, service.isCursorHidden, mouse.activeProtocol,
      mouse.activeEncoding, core.buffer.scrollTop, core.buffer.scrollBottom]), styleOf(core._inputHandler._curAttrData)];
    term.dispose();
    return state;
  });
  if (got[0] !== addon[0]) return `restored modes ${got[0]}, not ${addon[0]}: ${JSON.stringify(text)}`;
  if (got[1] !== addon[1] && got[1] !== w.pen) return `restored pen ${got[1]}, not ${w.pen}: ${JSON.stringify(text)}`;
  return null;
}

// A row with nothing written, as cellsOf shows it.
const blankRow = cols => Array(cols).fill('1 0,0').join('\t');

// Whether a row of the alternate screen goes on from the row above and starts with no character: nothing in the
// addon's text moves a reader to it.
function joinsEmpty(term) {
  for (let y = 1; y < term.rows; y++) {
    const line = term.buffer.alternate.getLine(y);
    if (line && line.isWrapped && !line.getCell(0).getChars()) return true;
  }
  return false;
}

// Whether a row of the alternate screen ends in the first half of a wide character, which a resize can leave.
function overhangs(term) {
  for (let y = 0; y < term.rows; y++) {
    if (term.buffer.alternate.getLine(y)?.getCell(term.cols - 1)?.getWidth() > 1) return true;
  }
  return false;
}

// What `buffer` shows, and the cursor when it is the active one. A cell with no character shows only its background.
// With `written`, so does a mark printed alone, which has no width and which no text writes back.
function cellsOf(term, buffer, written) {
  const lines = [];
  for (let y = 0; y < buffer.length; y++) {
    const line = buffer.getLine(y), cells = [];
    for (let x = 0; x < term.cols; x++) {
      const cell = line.getCell(x);
      const lone = written && !cell.getWidth() && cell.getChars();
      cells.push(cell.getChars() && !lone ? `${cell.getChars()} ${styleOf(cell)}` : `${lone ? 1 : cell.getWidth()} ${styleOf(cell).split(',').slice(2, 4)}`);
    }
    lines.push(cells.join('\t'));
  }
  // Rows never written and rows written blank show the same.
  while (lines.length && lines[lines.length - 1] === blankRow(term.cols)) lines.pop();
  if (buffer.type === term.buffer.active.type) lines.push(`cursor ${buffer.cursorX},${buffer.cursorY}`);
  return lines.join('\n');
}

// Which rows of `buffer`'s screen go on from the row above.
function wraps(term, buffer) {
  return Array.from({ length: term.rows }, (_, y) => (buffer.getLine(y)?.isWrapped ? 'W' : '.')).join('');
}

function reader(cols, rows, text) {
  const term = new Terminal({ cols, rows, scrollback: 1000, allowProposedApi: true, logLevel: 'off' });
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = '11';
  term._core.writeSync(text);
  return term;
}

// Reads the live snapshot `text` back and compares it with a terminal fed `fed`: both screens, the cursor and the pen,
// before and after leaving the alternate screen. The first difference, or null.
function restores(cols, rows, fed, text) {
  const terms = [reader(cols, rows, fed), reader(cols, rows, text)];
  const show = term => [cellsOf(term, term.buffer.normal), cellsOf(term, term.buffer.alternate), wraps(term, term.buffer.alternate),
    styleOf(term._core._inputHandler._curAttrData)].join('\n--\n');
  let difference = null;
  for (const more of ['', '\x1b[?1049lX']) {
    for (const term of terms) term._core.writeSync(more);
    const [want, got] = terms.map(show);
    if (want !== got) { difference = `restored ${JSON.stringify(text)} then ${JSON.stringify(more)}:\n${want}\n   got:\n${got}`; break; }
  }
  for (const term of terms) term.dispose();
  return difference;
}

function styleOf(a) {
  // The addon writes a palette colour below 16 with the 16 colour codes, whichever way it was set.
  const mode = (m, c) => (m === 0x2000000 && c < 16 ? 0x1000000 : m);
  return [
    mode(a.getFgColorMode(), a.getFgColor()), a.getFgColorMode() ? a.getFgColor() : 0,
    mode(a.getBgColorMode(), a.getBgColor()), a.getBgColorMode() ? a.getBgColor() : 0,
    !!a.isInverse(), !!a.isBold(), !!a.isUnderline(), !!a.isOverline(), !!a.isBlink(), !!a.isInvisible(), !!a.isItalic(),
    !!a.isDim(), !!a.isStrikethrough(),
  ].join();
}

// The style a fresh terminal has after `sgr`.
function styleAfter(sgr) {
  const term = new Terminal({ cols: 10, rows: 2, allowProposedApi: true, logLevel: 'off' });
  term._core.writeSync(sgr);
  const style = styleOf(term._core._inputHandler._curAttrData);
  term.dispose();
  return style;
}

function stateOf(term) {
  const b = term.buffer.active;
  const lines = [];
  for (let i = 0; i < b.length; i++) {
    const line = b.getLine(i);
    // The cells beyond the current width that xterm keeps hidden are not part of the line.
    lines.push({ wrapped: line.isWrapped, text: line.translateToString(true, 0, term.cols) });
  }
  return {
    cols: term.cols, rows: term.rows, alt: b.type === 'alternate' ? 1 : 0, x: Math.min(b.cursorX, term.cols),
    y: b.cursorY, base: b.baseY, lines,
  };
}

// ------------------------------------------------------------------ pkgs/vt

function encodeCase(cols, rows, codex, chunk, script) {
  const head = Buffer.alloc(17);
  head.writeInt32LE(cols, 0);
  head.writeInt32LE(rows, 4);
  head[8] = codex ? 1 : 0;
  head.writeInt32LE(chunk, 9);
  head.writeInt32LE(script.length, 13);
  return Buffer.concat([head, script]);
}

function encodeScript(ops) {
  const parts = [];
  // The palette the reference starts with.
  PALETTE.forEach((c, slot) => parts.push(Buffer.from([3, 4, 0, 0, 0, slot, c >> 16, (c >> 8) & 255, c & 255])));
  for (const op of ops) {
    let data = op.data || Buffer.alloc(0);
    if (op.op === 4) {
      data = Buffer.alloc(5);
      data[0] = op.data[0];
      data.writeUInt32LE(op.cap || 64 << 20, 1);
    }
    const head = Buffer.alloc(5);
    head[0] = op.op;
    head.writeUInt32LE(data.length, 1);
    parts.push(head, data);
  }
  return Buffer.concat(parts);
}

function runBinary(cases) {
  const run = spawnSync(bin, { input: Buffer.concat(cases), maxBuffer: 1 << 30 });
  if (run.status !== 0) throw new Error(`harness failed: ${run.status} ${run.signal}\n${run.stderr}`);
  const out = [];
  for (let at = 0; at < run.stdout.length;) {
    const size = run.stdout.readUInt32LE(at);
    out.push(run.stdout.subarray(at + 4, at + 4 + size));
    at += 4 + size;
  }
  return out;
}

function decodeRecords(bytes) {
  const records = [];
  for (let at = 0; at < bytes.length;) {
    const kind = bytes[at], size = bytes.readUInt32LE(at + 1);
    const data = bytes.subarray(at + 5, at + 5 + size);
    at += 5 + size;
    const last = records[records.length - 1];
    if (kind === 1 && last && last.kind === 1) last.data = Buffer.concat([last.data, data]);
    else if (kind === 6) records.push({ kind, state: decodeState(data) });
    // the history lines the snapshot before holds, plus 1
    else if (kind === 7) last.used = data.readUInt32LE(0) - 1;
    else records.push({ kind, data: Buffer.from(data) });
  }
  return records;
}

function decodeState(data) {
  const word = i => data.readUInt32LE(4 * i);
  const state = { cols: word(0), rows: word(1), alt: word(2), x: word(3), y: word(4), base: word(5), lines: [] };
  let at = 28;
  for (let i = 0; i < word(6); i++) {
    const wrapped = data[at] !== 0, size = data.readUInt32LE(at + 1);
    state.lines.push({ wrapped, text: data.toString('utf8', at + 5, at + 5 + size) });
    at += 5 + size;
  }
  return state;
}

// The first difference, or null.
function compare(want, got) {
  for (let i = 0; i < Math.max(want.length, got.length); i++) {
    const w = want[i], g = got[i];
    if (!w || !g || w.kind !== g.kind) return `record ${i}: kind ${w && w.kind} / ${g && g.kind}`;
    if (w.kind === 6) {
      const a = JSON.stringify(w.state), b = JSON.stringify(g.state);
      if (a !== b) return `state: ${a}\n   got: ${b}`;
    } else if (w.kind === 5) {
      const text = g.data.toString('utf8');
      let body = w.body;
      if (w.bodies) {
        // The most history that fits: `used` lines do and one more does not; -1 when not even the screen does.
        const used = g.used;
        const after = w.live ? g.data.length - Buffer.byteLength((w.bodies[used] ?? '') + '\x1b[0m') : 0;
        const fits = n => Buffer.byteLength(w.bodies[n]) + 4 + after <= w.cap;
        if (g.data.length > w.cap || used >= w.bodies.length || (used >= 0 && !fits(used)) || (used + 1 < w.bodies.length && fits(used + 1))) {
          return `capped snapshot: ${g.data.length} bytes, ${used} of ${w.bodies.length - 1} history lines, cap ${w.cap}`;
        }
        body = w.bodies[used] ?? '';
      }
      if (w.screen && !(w.pendingOnly && text.startsWith(body + '\x1b[0m'))) {
        const difference = filled(w, text) || ended(w, text);
        if (difference) return difference;
        continue;
      }
      const head = body + '\x1b[0m';
      if (!w.live) {
        if (text !== head) return `snapshot: ${JSON.stringify(head)}\n   got: ${JSON.stringify(text)}`;
        continue;
      }
      if (!text.startsWith(head) || !text.endsWith(w.tail)) return `live snapshot: ${JSON.stringify(head + '<pen>' + w.tail)}\n   got: ${JSON.stringify(text)}`;
      const pen = text.slice(head.length, text.length - w.tail.length);
      if (!/^(\x1b\[[0-9;]*m)?$/.test(pen) || styleAfter(pen) !== w.pen) return `pen: ${w.pen}\n   got: ${JSON.stringify(pen)} -> ${styleAfter(pen)}`;
    } else if (!w.data.equals(g.data)) {
      return `record ${i} (kind ${w.kind}): ${JSON.stringify(w.data.toString())}\n   got: ${JSON.stringify(g.data.toString())}`;
    }
  }
  return null;
}

module.exports = { reference, encodeCase, encodeScript, runBinary, decodeRecords, compare, Terminal, Unicode11Addon };

if (require.main === module) {
  const { fixedCases, randomCase } = require('./cases.js');
  const cases = fixedCases();
  const count = Number(randomText ?? 1500), first = Number(seedText ?? 1);
  for (let seed = first; seed < first + count; seed++) cases.push(randomCase(seed));

  // Each case whole and in pieces of 1, 3 and 7 bytes: the pieces must not change anything.
  const inputs = [];
  for (const c of cases) {
    const script = encodeScript(c.ops);
    for (const chunk of [1 << 30, 1, 3, 7]) inputs.push(encodeCase(c.cols, c.rows, c.codex, chunk, script));
  }
  inputs.push(encodeCase(-1, 0, false, 1, Buffer.alloc(0)));
  const outputs = runBinary(inputs);

  let failures = 0;
  const threw = [];
  const fail = text => { if (++failures <= 8) console.log(text.slice(0, 3000)); };
  cases.forEach((c, i) => {
    const whole = outputs[4 * i];
    for (let k = 1; k < 4; k++) if (!whole.equals(outputs[4 * i + k])) fail(`${c.name}: split input changed the result (${k})`);
    let want;
    // xterm 6.0.0 throws on some input (`CSI 1 J` with the cursor in the bottom right corner); nothing to compare then.
    try { want = reference(c.cols, c.rows, c.codex, c.ops); } catch (error) { threw.push(`${c.name}: ${error.message}`); return; }
    const got = decodeRecords(whole);
    let difference = compare(want, got);
    if (!difference && c.restore !== undefined) {
      const live = got.filter(r => r.kind === 5).pop();
      difference = restores(c.cols, c.rows, c.restore, live.data.toString('utf8'));
    }
    if (difference) fail(`${c.name} (${c.cols}x${c.rows}): ${difference}\n   ops: ${JSON.stringify(c.ops.map(o => [o.op, o.data && o.data.toString('latin1')]))}`);
  });

  // Every code point's width against the table of the unicode11 addon.
  const widths = outputs[outputs.length - 1];
  const term = new Terminal({ cols: 10, rows: 2, allowProposedApi: true, logLevel: 'off' });
  term.loadAddon(new Unicode11Addon());
  term.unicode.activeVersion = '11';
  const service = term._core.unicodeService;
  let wrong = 0;
  for (let cp = 0; cp < 0x110000; cp++) if (service.wcwidth(cp) !== widths[cp]) wrong++;
  if (wrong || widths.length !== 0x110000) fail(`widths: ${wrong} of ${widths.length} code points differ`);
  if (threw.length) console.log(`reference threw in ${threw.length} cases, first: ${threw[0]}`);
  console.log(`vt judge: ${cases.length} cases, 1114112 widths, ${failures} failures`);
  process.exit(failures ? 1 : 0);
}
