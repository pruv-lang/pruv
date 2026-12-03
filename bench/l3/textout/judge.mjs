// LMAP-E output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// service-unit.ts and cli/lair.ts import Node modules and app code, so the judged functions are cut out of the
// 657ef63e text as written (rejectControl..serializeExecStart, VALUE_OPTIONS..parseArgs) and run as their own .ts
// modules (Node strips the types). Only `t` (i18n) is stubbed: it returns the message key and its parameters.
import { readFileSync, writeFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);

function cut(text, from, to) {
  const a = text.indexOf(from);
  const b = text.indexOf(to, a);
  if (a < 0 || b < 0) throw new Error(`cut marker missing: ${from} .. ${to}`);
  return text.slice(a, b);
}

const unitSrc = readFileSync(join(lair, 'src/server/service-unit.ts'), 'utf8');
const unitPath = join(lair, 'judged-service-unit.ts');
writeFileSync(unitPath, cut(unitSrc, 'function rejectControl', '/** Environment=') + '\n');
const cliSrc = readFileSync(join(lair, 'src/cli/lair.ts'), 'utf8');
const cliPath = join(lair, 'judged-lair-args.ts');
writeFileSync(cliPath, [
  `import { CLI_DATA_DIR_FLAG, CLI_OPS } from '${pathToFileURL(join(lair, 'src/shared/cli-door.ts')).href}';`,
  'type CliOp = (typeof CLI_OPS)[number];',
  'const t = (k: string, p?: Record<string, unknown>) => JSON.stringify([k, p ?? null]);',
  cut(cliSrc, 'const VALUE_OPTIONS', '/** 글 인자를 확인한다.'),
  'export { parseArgs };',
].join('\n'));
const { serializeExecStart } = await import(pathToFileURL(unitPath).href);
const { parseArgs } = await import(pathToFileURL(cliPath).href);

const hex = s => Buffer.from(s, 'utf8').toString('hex');
const val = v => (v === undefined ? '-' : hex(v));

// Canonical lines (the harness renders hand and Pruv results the same way):
//   exec start: O<hex text> | E (control error)
//   args: help | version | usage <key> [hex payload] | run <cmd> <json> <nowait> <data-dir> <engine> <model> <folder>
//         <limit> [<hex positional>...]   (- for an absent value)
function args(argv) {
  const r = parseArgs(argv);
  if (r.kind === 'help' || r.kind === 'version') return r.kind;
  if (r.kind === 'usage') {
    const [key, p] = JSON.parse(r.message);
    const k = key.replace('cli.usage.', '');
    return p === null ? `usage ${k}` : `usage ${k} ${hex(p.name ?? p.value)}`;
  }
  const { command, json, dataDir, options, positionals } = r.parsed;
  return ['run', command, json ? 1 : 0, options.has('--no-wait') ? 1 : 0, val(dataDir), val(options.get('--engine')),
    val(options.get('--model')), val(options.get('--folder')), val(options.get('--limit')), ...positionals.map(hex)].join(' ');
}

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'U') {
    try { out.push('O' + hex(serializeExecStart(c.words))); } catch { out.push('E'); }
  } else if (c.p === 'P') out.push(args(c.argv));
  else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
