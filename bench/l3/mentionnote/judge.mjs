import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

const [dir, casesPath] = process.argv.slice(2);
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const bit = value => Number(Boolean(value));
const wire = (...values) => values.join(' ');

async function load(file) {
  const source = readFileSync(file, 'utf8');
  const javascript = stripTypeScriptTypes(source, { mode: 'strip' });
  return (await import('data:text/javascript;base64,' + Buffer.from(javascript).toString('base64'))).judge;
}

const lair = await load(dir + '/lair.ts');
const spec = await load(dir + '/spec.ts');

async function evaluate(api, [op, ...args]) {
  switch (op) {
    case 'C': {
      const [text, byte] = args;
      const prefix = Buffer.from(text).subarray(0, byte).toString('utf8');
      if (Buffer.byteLength(prefix) !== byte || !text.startsWith(prefix))
        throw new Error('caret must be a UTF-8 boundary');
      const ctx = api.contextAt(text, prefix.length);
      return ctx ? wire('some', Buffer.byteLength(text.slice(0, ctx.at)), bit(ctx.quoted), hex(ctx.filter)) : 'none';
    }
    case 'P': return hex(api.mentionText(...args));
    case 'M': return hex(api.mcpMentionText(...args));
    case 'A': return String(bit(api.login(args[0] === null ? {} : { auth: { state: args[0] } })));
    case 'T': return hex(api.titleOf(...args));
    case 'E': {
      const found = api.marker(args[0], args[1]);
      return found.kind === 'conflict' ? wire(found.kind, hex(found.tail)) : found.kind;
    }
    case 'D': {
      const doc = api.docFrom(args[0]);
      return wire(bit(api.dirty(doc)), bit(api.unsaved(doc)));
    }
    case 'R': {
      const rows = api.rows(...args);
      return wire(rows.length, ...rows.flatMap(row =>
        [hex(row.key), hex(row.title), bit(row.active), bit(row.unsaved), bit(row.saving)]));
    }
    case 'K': {
      const { picked, gone } = await api.pick(...args);
      return wire(gone, picked.length, ...picked.map(doc => hex(doc.key)));
    }
    default: throw new Error('unknown op ' + op);
  }
}

for (const { input } of JSON.parse(readFileSync(casesPath, 'utf8')))
  console.log((await evaluate(lair, input)) + '\t' + (await evaluate(spec, input)));
