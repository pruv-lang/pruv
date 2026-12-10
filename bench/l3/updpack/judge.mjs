import { readFileSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lairDir, casesPath, inputsPath] = process.argv.slice(2);
const source = await import(pathToFileURL(join(lairDir, 'lair.ts')).href);
const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '~';

async function judge(c) {
  switch (c.op) {
    case 'A': {
      let path = c.url;
      try { path = new URL(c.url).pathname; } catch { /* Host fallback. */ }
      const folded = path.replace(/[A-Z]/g, ch => String.fromCharCode(ch.charCodeAt(0) + 32));
      return [Number(source.archiveExtension(c.url) === '.tar.gz'),
        Number(folded.endsWith('.tar.gz')), [hex(path)]];
    }
    case 'R': {
      const header = c.header ?? '';
      const trimmed = header.replace(/^[\x09-\x0d ]+|[\x09-\x0d ]+(?![\s\S])/g, '');
      const match = /^bytes ([0-9]+)-[0-9]+\/([0-9]+)(?![\s\S])/.exec(trimmed);
      const spec = match !== null && BigInt(match[1]) === BigInt(c.offset) &&
        BigInt(match[2]) === BigInt(c.total);
      const response = { headers: { 'content-range': c.header } };
      return [Number(source.rangeMatches(response, c.offset, c.total)),
        Number(spec), [hex(header), c.offset, c.total]];
    }
    case 'P': {
      const { removedNames } = await source.prechecks([c.name], c.sha, null, 0, 0);
      const spec = c.name.endsWith('.part') && c.name !== c.sha + '.part';
      return [Number(removedNames.includes(c.name)), Number(spec), [hex(c.name), hex(c.sha)]];
    }
    case 'D': {
      const { reset } = await source.prechecks([], 'sha', c.part, c.size, 9007199254740991);
      return [Number(reset), Number(c.part > c.size), [c.part, c.size]];
    }
    case 'S': {
      const { mb } = await source.prechecks([], 'sha', c.offset, c.size, c.free);
      // mb 0 is the host stub's "no error thrown"; a thrown error always names at least 1 MiB.
      const free = BigInt(c.free);
      const size = BigInt(c.size);
      const offset = BigInt(c.offset);
      const spec = free < (size - offset) * 3n ? (size * 3n + 1048575n) / 1048576n : 0n;
      const token = value => (value == 0 ? '-' : String(value));
      return [token(mb), token(spec), [c.free, c.size, c.offset]];
    }
    case 'L':
      return [Number(source.linuxJob({ platform: c.platform })),
        Number(c.platform.slice(0, 6) === 'linux-'), [hex(c.platform)]];
    default:
      throw new Error('unknown case: ' + c.op);
  }
}

const inputs = [];
for (const c of cases) {
  const [lair, spec, fields] = await judge(c);
  console.log(lair + '\t' + spec);
  inputs.push([c.op, ...fields].join(' '));
}
writeFileSync(inputsPath, inputs.join('\n') + '\n');
