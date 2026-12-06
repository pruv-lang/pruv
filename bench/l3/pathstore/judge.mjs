import { readFileSync } from 'node:fs';
import { join, posix, win32 } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lairDir, casesFile] = process.argv.slice(2);
const source = await import(pathToFileURL(join(lairDir, 'lair.ts')).href);
const cases = JSON.parse(readFileSync(casesFile, 'utf8'));

function hex(value) {
  return value === undefined ? '-' : Buffer.from(value, 'utf8').toString('hex') || '~';
}

function specUsable(value, windows) {
  if (typeof value !== 'string') return false;
  const units = [...value].reduce((sum, ch) => sum + (ch.codePointAt(0) > 0xffff ? 2 : 1), 0);
  return units > 0 && units <= source.ENGINE_PATH_MAX &&
    (windows ? win32 : posix).isAbsolute(value);
}

async function judge(c) {
  source.setStyle(c.win);
  switch (c.op) {
    case 'U':
      return [Number(source.usable(c.value)), Number(specUsable(c.value, c.win))];
    case 'L': {
      source.loadFixture(c.parsed);
      source.initEnginePaths('/fixture');
      const values = source.ENGINE_IDS.map(id => hex(source.pathAt(id)));
      return [ [Number(source.loadAccepted()), ...values].join('|') ];
    }
    case 'S': {
      const failure = source.setFixture(c.before ?? undefined, c.fail);
      let outcome = c.value === null ? 1 : 0;
      try {
        await source.setEnginePath('codex', c.value);
      } catch (error) {
        if (error === failure) outcome += 3;
        else if (error.message === '엔진 실행 파일 경로 모양이 올바르지 않아.') outcome = 2;
        else throw error;
      }
      return [ [outcome, hex(source.pathAt('codex'))].join('|') ];
    }
    case 'C': {
      let error = c.error ? new Error(c.message) : c.value;
      if (c.error || c.object) {
        if (c.object) error = {};
        if ('code' in c) error.code = c.code;
      }
      return [hex(source.writeCause(error))];
    }
    default: throw new Error('unknown case: ' + c.op);
  }
}

for (const c of cases) {
  const [lair, spec = lair] = await judge(c);
  console.log(lair + '\t' + spec);
}
