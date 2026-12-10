// Line protocol shared with run.py and harness.rs. Text is UTF-8 hex, "-" is
// empty, "_" is absent. Lists are comma-separated texts, "." is an empty list.
// R: regex. M: lookup, engine lookup, stored-row source and all output rows.
// F: sessions with nested ID lists, followed by an array of items or a scalar.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const m = await import(pathToFileURL(join(lair, 'lair.ts')).href);
const hex = text => Buffer.from(text).toString('hex') || '-';
const text = word => word === '-' ? '' : Buffer.from(word, 'hex').toString('utf8');
const optionalText = word => word === '_' ? undefined : text(word);
const texts = word => word === '.' ? [] : word.split(',').map(text);
const rows = word => word === '_' ? undefined : texts(word).map(id => ({ id }));
const optionalHex = value => value === undefined ? '_' : hex(value);

function model(id, index) {
  return {
    id, label: 'label' + index, labelI18n: { key: 'label.key' },
    note: 'note' + index, noteI18n: { key: 'note.key' },
    efforts: [{ value: 'effort' + index }],
  };
}

function encodeRow(row) {
  return [
    row.id, row.label, row.labelI18n?.key, row.note, row.noteI18n?.key,
    row.efforts[0].value,
  ].map(optionalHex).join(',');
}

function one(line) {
  const words = line.split(' ');
  let i = 0;
  const next = () => words[i++];
  switch (next()) {
    case 'R':
      return String(m.identifier.test(text(next())));
    case 'M': {
      const models = rows(next())?.map(({ id }, index) => model(id, index));
      const id = text(next());
      const current = optionalText(next());
      const engine = next();
      const found = m.listedModel(models, id);
      const byEngine = m.engineListedModel(engine, models, id);
      const base = models ?? [];
      const output = m.withStored(base, current);
      const added = output[base.length];
      // The shallow copy preserves the identity of its source's efforts array.
      const source = base.findIndex(row => row.efforts === added?.efforts);
      return [base.indexOf(found), base.indexOf(byEngine), source, ...output.map(encodeRow)].join('|');
    }
    case 'F': {
      const sessions = new Map();
      const sessionCount = Number(next());
      for (let j = 0; j < sessionCount; j++) {
        const sessionId = text(next());
        const temporary = next() === '1';
        const turns = Array.from({ length: Number(next()) }, () => ({
          id: text(next()), merged: rows(next()), steers: rows(next()),
        }));
        sessions.set(sessionId, { temporary, turns, queue: rows(next()), compactions: rows(next()) });
      }
      const count = Number(next());
      const items = count < 0 ? { length: 0 } : Array.from({ length: count }, () => {
        const kind = next();
        if (kind === 'N') return null;
        if (kind === 'P') return 'primitive';
        const field = word => word === '!' ? 123 : optionalText(word);
        return { sessionId: field(next()), requestId: field(next()) };
      });
      if (i !== words.length) throw new Error('extra request tokens');
      try {
        return 'ok|' + m.findRequestIds(items, sessions).map(hex).join(',');
      } catch (error) {
        if (!(error instanceof m.WireError)) throw error;
        return 'error|' + hex(error.message) + '|' + hex(error.detail);
      }
    }
    default:
      throw new Error('unknown case: ' + line);
  }
}

for (const line of readFileSync(casesPath, 'utf8').trimEnd().split('\n')) {
  console.log(one(line));
}
