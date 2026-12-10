// Usage: node judge.mjs work/lair work/cases.json
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [dir, casesFile] = process.argv.slice(2);
const lair = await import(pathToFileURL(resolve(dir, 'lair.ts')));
const spec = await import(pathToFileURL(resolve(dir, 'spec.ts')));
const { cases } = JSON.parse(readFileSync(casesFile, 'utf8'));
const snake = (key) => key.replace(/[A-Z]/g, (letter) => '_' + letter.toLowerCase());
const hex = (text) => Buffer.from(text, 'utf8').toString('hex') || '-';
const decode = (word) => word === '-' ? '' : Buffer.from(word, 'hex').toString('utf8');
const nestedTables = {
  rules_name: ['rules', 'names'],
  rules_frequency: ['rules', 'frequency'],
  ability_mode_name: ['ability', 'modeNames'],
};

function entries(source) {
  const table = source.DELEGATION_TEXT;
  const handlers = new Map([
    ['report_marker', () => source.REPORT_MARKER],
    ['report_version', () => source.REPORT_VERSION],
    ['report_end', () => source.REPORT_END],
    ['group_digits', ([value]) => source.groupDigits(Number(value))],
  ]);
  for (const [group, texts] of Object.entries(table)) {
    handlers.set(group + '_text', ([key, lang]) => {
      const value = texts[lang][key];
      if (typeof value !== 'string') throw new Error(`no text ${group}.${key} (${lang})`);
      return value;
    });
    for (const [key, value] of Object.entries(texts.ko)) {
      if (typeof value !== 'function') continue;
      handlers.set(group + '_' + snake(key), (words) => {
        const language = key === 'roleTarget' ? 'ko' : words.pop();
        const args = words.map((word) => {
          if (word === 'none') return undefined;
          if (word.startsWith('s')) return decode(word.slice(1));
          if (word.startsWith('b')) return word === 'b1';
          return Number(word);
        });
        const result = texts[language][key](...args);
        if (key === 'roleTarget' && result !== texts.en[key](...args)) {
          throw new Error('roleTarget differs between languages');
        }
        return result;
      });
    }
  }
  for (const [name, [group, key]] of Object.entries(nestedTables)) {
    handlers.set(name, ([item, lang]) => {
      const value = table[group][lang][key][item];
      if (typeof value !== 'string') throw new Error(`no text ${name}.${item} (${lang})`);
      return value;
    });
  }
  return (name, words) => handlers.get(name)(words);
}

const original = entries(lair);
const oracle = entries(spec);
for (const line of cases) {
  const [name, ...words] = line.split(' ');
  const raw = original(name, [...words]);
  const expected = oracle(name, words);
  console.log([hex(raw), hex(expected), raw === expected ? '-' : 'KD-1'].join('\t'));
}
