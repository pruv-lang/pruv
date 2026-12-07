import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { createContext, runInContext } from 'node:vm';
import { createInterface } from 'node:readline';

function load(dir, file) {
  const context = createContext({ window: { lair: {} } });
  const source = stripTypeScriptTypes(readFileSync(join(dir, file), 'utf8'), { mode: 'strip' });
  return runInContext(source.replace(/^export /gm, '') + '\n' +
    '({ platform: window.lair, drafts, lives, pathWithin, moveDrafts, unsavedEditFiles, unsavedEditPaths, liveEditorOn })', context);
}

const dir = process.argv[2];
const raw = load(dir, 'lair.ts');
const spec = load(dir, 'spec.ts');

function evaluate(api, [op, ...args]) {
  api.drafts.clear();
  api.lives.clear();
  switch (op) {
    case 'path_within':
      return api.pathWithin(...args.slice(0, 3));
    case 'move_drafts': {
      const [drafts, from, to, directory] = args;
      for (const { key, ...draft } of drafts) api.drafts.set(key, draft);
      api.moveDrafts(from, to, directory);
      return [...api.drafts].map(([key, draft]) => ({ key, ...draft }));
    }
    case 'unsaved_paths':
    case 'unsaved_files': {
      const [drafts, lives] = args;
      for (const draft of drafts) {
        if (typeof draft === 'string') api.drafts.set(draft, {});
        else api.drafts.set(draft.key, draft);
      }
      for (const { abs, name, dirty } of lives) api.lives.add({ abs, name, dirty: () => dirty });
      return op === 'unsaved_paths' ? api.unsavedEditPaths() : api.unsavedEditFiles();
    }
    case 'live_editor_on':
      for (const abs of args[0]) api.lives.add({ abs });
      return api.liveEditorOn(args[1]);
    default:
      throw new Error('Unknown entry: ' + op);
  }
}

const text = value => 'x' + Buffer.from(value).toString('hex');
const bit = value => value ? '1' : '0';
const vec = (items, encode) => [items.length, ...items.flatMap(encode)].join(' ');
const draft = row => [row.key, row.name, row.text, row.version].map(text);
const live = row => [text(row.abs), text(row.name), bit(row.dirty)];

function input([op, a, b, c, d, e]) {
  switch (op) {
    case 'path_within': return [op, text(a), text(b), bit(c), bit(d)];
    case 'move_drafts': return [op, vec(a, draft), text(b), text(c), bit(d), bit(e)];
    case 'unsaved_paths': return [op, vec(a, text), vec(b, live)];
    case 'unsaved_files': return [op, vec(a, draft), vec(b, live)];
    case 'live_editor_on': return [op, vec(a, text), text(b), bit(c)];
  }
}

function result(op, value) {
  if (typeof value === 'boolean') return bit(value);
  return vec(value, op === 'move_drafts' ? draft : text);
}

for await (const line of createInterface({ input: process.stdin, crlfDelay: Infinity })) {
  const row = JSON.parse(line);
  const op = row[0];
  const linux = ['path_within', 'move_drafts', 'live_editor_on'].includes(op) && row.at(-1);
  for (const api of [raw, spec]) api.platform.hostPlatform = linux ? 'linux' : 'win32';
  console.log([input(row).join(' '), result(op, evaluate(raw, row)), result(op, evaluate(spec, row))].join('\t'));
}
