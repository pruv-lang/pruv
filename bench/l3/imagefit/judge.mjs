// LMAP-GQ oracle. run.py assembles lair.ts from verified slices at 85998d42.
// engine-images.ts, lines 35–42:
// export const ENGINE_IMAGE_INPUT: Partial<Record<EngineId, EngineImageInput>> = {
//   claude: { types: PNG_JPEG_WEBP_GIF, maxBytes: 3_700_000, maxTotal: 15_000_000, sureVision: true },
//   codex: { types: PNG_JPEG_WEBP_GIF, maxBytes: 20 * 1024 * 1024, byPath: true, sureVision: true },
//   kiro: { types: PNG_JPEG_WEBP_GIF, maxBytes: 9_999_999, maxCount: 10 },
//   opencode: { types: PNG_JPEG_WEBP_GIF, maxBytes: 20 * 1024 * 1024, maxTotal: 20 * 1024 * 1024 },
//   qwen: { types: PNG_JPEG, maxBytes: 5_000_000, maxTotal: 20_000_000 },
//   grok: { types: PNG_JPEG, maxBytes: 5_000_000, maxTotal: 20_000_000 },
// };
//
// F engine has_shrinker n [name size copy]*
// T engine run_as activity_len n [name size copy]*
// N unsent activity_len
// Names use UTF-8 hex, or '-' for empty. T engine 0 represents no engine.
// Results are delivered|unsent|copies|calls, with a note code appended for T.
// A skipped turn yields 'none'. Each line gives the oracle result and the spec, separated by a tab.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const engines = ['agy', 'claude', 'codex', 'kiro', 'opencode', 'qwen', 'grok', 'cursor', 'gemini'];
const list = values => values.join(',') || '-';

function readFiles(words, start, n) {
  if (words.length !== start + n * 3) throw new Error('bad attachment count');
  return Array.from({ length: n }, (_, id) => {
    const [hex, size, copy] = words.slice(start + id * 3, start + id * 3 + 3);
    const name = hex === '-' ? '' : Buffer.from(hex, 'hex').toString('utf8');
    return { id: String(id), name, size: Number(size), path: `fake:${id}:${size}:${copy}` };
  });
}

function encode(fit, calls) {
  const copies = [...fit.copies].sort(([a], [b]) => Number(a) - Number(b));
  return [
    list([...fit.delivered]),
    list(fit.unsent.map(file => file.id)),
    list(copies.map(([id, copy]) => `${id}:${copy.length}`)),
    list(calls),
  ].join('|');
}

function makeTurn(activityLen) {
  return { id: 'test', activity: Array(activityLen).fill(null), activityDropped: 7 };
}

function noteCode(turn, initialLen) {
  if (turn.activity.length === initialLen + 1 && turn.activityDropped === 7) return 2;
  if (turn.activity.length === initialLen && turn.activityDropped === 8) return 1;
  if (turn.activity.length === initialLen && turn.activityDropped === 7) return 0;
  throw new Error('unexpected activity update');
}

async function one(line) {
  const words = line.split(' ');
  const kind = words[0];
  if (kind === 'N') {
    const n = Number(words[1]);
    const activity = Number(words[2]);
    const turn = makeTurn(activity);
    m.noteUnsentImages(turn, Array.from({ length: n }, (_, i) => ({ name: `${i}.jpg` })));
    return String(noteCode(turn, activity));
  }

  const engine = engines[Number(words[1])];
  const calls = [];
  async function shrink(path) {
    const [, id, , size] = path.split(':').map(Number);
    calls.push(id);
    if (size >= 0) return { length: size };
    if (id % 2 === 0) throw new Error('fake shrinker rejection');
    return undefined;
  }

  if (kind === 'F') {
    const files = readFiles(words, 4, Number(words[3]));
    const fit = await m.fitImages(engine, files, words[2] === '1' ? file => shrink(file.path) : undefined);
    return encode(fit, calls);
  }
  if (kind === 'T') {
    const activity = Number(words[3]);
    const turn = makeTurn(activity);
    turn.attachments = readFiles(words, 5, Number(words[4]));
    if (engine && Number(words[1]) !== 0) turn.execution = { engine };
    let fit;
    await m.fitTurnImages({
      shrinkImage: shrink,
      priorAttachments: async () => [],
      setFit: result => { fit = result; },
    }, { runAs: words[2] === '1' }, turn, new AbortController().signal);
    const note = noteCode(turn, activity);
    if (fit) return `${encode(fit, calls)}|${note}`;
    if (note || calls.length) throw new Error('side effect in skipped turn');
    return 'none';
  }
  throw new Error('bad case ' + line);
}

const cases = readFileSync(casesPath, 'utf8').trimEnd().split('\n');
const out = [];
for (const line of cases) {
  const result = await one(line);
  out.push(`${result}\t${result}`);
}
process.stdout.write(out.join('\n') + '\n');
