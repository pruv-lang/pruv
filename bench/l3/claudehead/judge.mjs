// Usage: node judge.mjs <generated Lair dir> <cases.txt> -> TS|spec per line.
// Text fields are UTF-8 hex, "-" is empty, "~" is absent, and "?" is a non-string.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const text = h => h === '-' ? '' : Buffer.from(h, 'hex').toString('utf8');
const str = h => h === '~' ? undefined : h === '?' ? 7 : text(h);
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const optional = s => s === undefined ? '~' : hex(s);
const tf = b => b ? 'T' : 'F';
const titleKinds = ['other', 'custom-title', 'ai-title', 'summary'];
const titleKeys = ['', 'customTitle', 'aiTitle', 'summary'];
const origin = task => task ? { kind: 'task-notification' } : { kind: 'other' };

function kd1(s) {
  const last = s?.charCodeAt(s.length - 1);
  return last >= 0xd800 && last <= 0xdbff ? s.slice(0, -1) : s;
}

function user(read) {
  const flags = Number(read());
  const mode = read();
  let content;
  if (mode === 's') content = text(read());
  if (mode === 'b') {
    content = Array.from({ length: Number(read()) }, () => {
      const kind = read();
      if (kind === '1') return { type: 'text', text: text(read()) };
      if (kind === '2') return { type: 'tool_result' };
      if (kind === '3') return { type: 'text', text: false };
      if (kind === '4') return ['text'];
      return null;
    });
  }
  if (mode === 'n') content = { type: 'text', text: 'not an array' };
  return {
    type: flags & 1 ? 'user' : 'assistant',
    isMeta: flags & 2 ? true : flags & 16 ? 'true' : false,
    isSidechain: flags & 4 ? true : flags & 32 ? 1 : false,
    origin: origin(flags & 8),
    message: { content },
  };
}

function title(read) {
  const kind = Number(read());
  const first = str(read());
  const second = str(read());
  return { type: titleKinds[kind] ?? 'other', [titleKeys[kind] ?? '']: first, title: second };
}

function sequence(read, entry) {
  return Array.from({ length: Number(read()) }, () => {
    const mode = read();
    if (mode === '!') return '{';
    if (mode === '?') return 'null';
    if (mode !== '+') throw new Error('bad sequence token ' + mode);
    return JSON.stringify(entry());
  });
}

function one(line) {
  const [op, ...words] = line.split(' ');
  let i = 0;
  const read = () => {
    if (i >= words.length) throw new Error('short case ' + line);
    return words[i++];
  };
  const result = value => [String(value), String(value)];
  let pair;
  switch (op) {
    case 'O': {
      const max = Number(read());
      const value = m.oneLine(text(read()), max);
      pair = [hex(value), hex(kd1(value))];
      break;
    }
    case 'D': pair = result(tf(m.droppedUser(text(read())))); break;
    case 'P': {
      const folder = text(read());
      const fixed = str(read());
      pair = result(hex(m.claudeProjectName(folder, { CLAUDE_CODE_PROJECT_DIR_NAME: fixed })));
      break;
    }
    case 'N': pair = result(tf(m.plainName(text(read())))); break;
    case 'E': pair = result(tf(m.engineLine({ origin: origin(read() === '1') }, text(read())))); break;
    case 'U': pair = result(optional(m.humanText(user(read)))); break;
    case 'H': {
      const lines = sequence(read, () => {
        const cwd = str(read()), entrypoint = str(read());
        return { cwd, entrypoint, ...user(read) };
      });
      const head = m.readHead(lines);
      const encode = t => [optional(t), optional(head.cwd), optional(head.entrypoint)].join(',');
      pair = [encode(head.title), encode(kd1(head.title))];
      break;
    }
    case 'T': {
      const lines = sequence(read, () => ({ ...title(read), timestamp: Number(read()) }));
      const { title: value } = m.tailInfo(lines);
      pair = [optional(value), optional(kd1(value))];
      break;
    }
    case 'I': {
      const entry = title(read);
      const found = m.titleOf(entry);
      const field = found ? (entry[titleKeys[4 - found.rank]] === found.text ? 1 : 2) : 0;
      pair = result([found?.rank ?? 0, field].join(','));
      break;
    }
    case 'V': {
      const current = Number(read());
      pair = result(tf(m.titleTakeCase(title(read), current)));
      break;
    }
    case 'A': {
      const flags = Number(read());
      const model = str(read());
      pair = result(m.assistantCase(flags, model));
      break;
    }
    case 'R': {
      const ranks = words.map(BigInt);
      i = words.length;
      let best = 0n;
      let pick = -1;
      for (const [j, rank] of ranks.entries()) {
        if (rank > 0n && rank >= best) {
          best = rank;
          pick = j;
        }
      }
      pair = result(pick);
      break;
    }
    case 'S': {
      const flags = Number(read());
      const takeTitle = !(flags & 1) && !!(flags & 32);
      const takeCwd = !(flags & 2) && !!(flags & 8);
      const takeEntry = !(flags & 4) && !!(flags & 16);
      const stop = !!(flags & 33) && !!(flags & 10) && !!(flags & 20);
      pair = result(+takeTitle + 2 * +takeCwd + 4 * +takeEntry + 8 * +stop);
      break;
    }
    default: throw new Error('bad case ' + line);
  }
  if (i !== words.length) throw new Error('extra case tokens ' + line);
  return pair.join('|');
}

const cases = readFileSync(casesPath, 'utf8').split('\n').filter(Boolean);
process.stdout.write(cases.map(one).join('\n') + '\n');
