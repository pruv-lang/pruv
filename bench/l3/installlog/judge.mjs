import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';

// Verbatim lines from Lair 8bd72631. The first range defines the phase choices.
const pieces = [
  [16, [
    "const INSTALL_STEP: Partial<Record<EngineInstallPhase, () => string>> = {",
    "  receiving: () => t('engines.install.step.install.receiving'),",
    "  installing: () => t('engines.install.step.install.installing'),",
    "  checking: () => t('engines.install.step.install.checking'),",
    "};",
    "const UPDATE_STEP: Partial<Record<EngineInstallPhase, () => string>> = {",
    "  receiving: () => t('engines.install.step.update.receiving'),",
    "  installing: () => t('engines.install.step.update.installing'),",
    "  checking: () => t('engines.install.step.update.checking'),",
    "};"
  ]],
  [28, [
    "function installPhaseLabel(install: EngineInstallView): string {",
    "  const phase = install.phase as string;",
    "  const update = install.action === 'update';",
    "  if (phase === 'waiting') {",
    "    if (update && install.waitingTerminals) return t('engines.install.waitTerminals', { n: install.waitingTerminals });",
    "    if (update) return t('engines.install.waitRequests', { n: install.waitingFor ?? 0 });",
    "    return t('engines.install.step.install.waiting');",
    "  }",
    "  const steps = update ? UPDATE_STEP : INSTALL_STEP;",
    "  const label = Object.prototype.hasOwnProperty.call(steps, phase) ? steps[install.phase] : undefined;",
    "  if (label) return label();",
    "  return update ? t('engines.install.step.update.running') : t('engines.install.step.install.running');",
    "}"
  ]],
  [43, [
    "function unescapeClixml(text: string): string {",
    "  return text",
    "    .replace(/_x000D__x000A_/g, '\\n').replace(/_x000A_/g, '\\n').replace(/_x000D_/g, '')",
    "    .replace(/_x([0-9A-Fa-f]{4})_/g, (_all, hex: string) => String.fromCharCode(parseInt(hex, 16)))",
    "    .replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '\"').replace(/&apos;/g, \"'\").replace(/&amp;/g, '&');",
    "}"
  ]],
  [50, [
    "const CLIXML_S = /<S(?:\\s[^>]*?)?(?<!\\/)>([\\s\\S]*?)<\\/S>/g;"
  ]],
  [53, [
    "function clixmlBlock(block: string): string {",
    "  const open = /^<Objs[^>]*>/.exec(block)?.[0] ?? '';",
    "  if (!/\\bVersion=/.test(open) || !/\\bxmlns=\"http:\\/\\/schemas\\.microsoft\\.com\\/powershell\\/2004\\/04\"/.test(open)) return block;",
    "  const inner = block.slice(open.length, block.length - '</Objs>'.length)",
    "    .replace(/<Obj\\s[^>]*\\bS=\"progress\"[^>]*>[\\s\\S]*?<\\/Obj>/g, '');",
    "  const rest = inner.replace(CLIXML_S, '').replace(/<[^>]*>/g, '');",
    "  if (/\\S/.test(rest)) return unescapeClixml(block);",
    "  return Array.from(inner.matchAll(CLIXML_S), m => unescapeClixml(m[1])).join('\\n');",
    "}"
  ]],
  [64, [
    "function readableTail(raw: string): string {",
    "  const text = raw",
    "    .replace(/<Objs(?=[\\s>])[^>]*>[\\s\\S]*?<\\/Objs>/g, clixmlBlock)",
    "    .replace(/^[ \\t]*#< CLIXML[ \\t]*\\r?\\n?/gm, '');",
    "  return text.replace(/\\r\\n/g, '\\n').replace(/\\n{3,}/g, '\\n\\n').trim();",
    "}"
  ]],
  [72, [
    "function installTail(install: EngineInstallView): string {",
    "  if (install.tailNoteI18n && install.tailBody !== undefined) return `${install.tailBody}\\n${wireLocal(install.tailNoteI18n, '…')}`;",
    "  return wireLocal(install.tailI18n, install.tail ?? '');",
    "}"
  ]],
  [78, [
    "function searchedText(locate: EngineLocateView): string {",
    "  const parts = locate.searchedI18n?.map(part => wireLocal(part, ''));",
    "  return parts && parts.length && parts.every(Boolean) ? parts.join(', ') : locate.searched;",
    "}"
  ]],
];
const source = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const pinned = pieces.map(([start, lines]) => {
  const actual = source.slice(start - 1, start - 1 + lines.length);
  assert.deepEqual(actual, lines, `source drift at line ${start}`);
  const occurrences = source.filter((_, i) => lines.every((line, j) => source[i + j] === line));
  assert.equal(occurrences.length, 1, `expected one occurrence at line ${start}`);
  return actual.join('\n');
});

const labelKeys = [
  'waitTerminals', 'waitRequests', 'step.install.waiting',
  'step.update.receiving', 'step.update.installing', 'step.update.checking',
  'step.install.receiving', 'step.install.installing', 'step.install.checking',
  'step.update.running', 'step.install.running',
];
const choices = new Map(labelKeys.map((key, i) => ['engines.install.' + key, i]));
function t(key) {
  assert(choices.has(key), key);
  return String(choices.get(key));
}
function wireLocal(value, fallback) {
  return value?.value ?? fallback;
}
const oracle = new Function('t', 'wireLocal', stripTypeScriptTypes(pinned.join('\n')) +
  '\nreturn { installPhaseLabel, unescapeClixml, readableTail, installTail, searchedText };'
)(t, wireLocal);

function fromHex(value) {
  return value === '-' ? '' : Buffer.from(value, 'hex').toString('utf8');
}

function evaluate(op, args) {
  switch (op) {
    case 'phase': {
      const [phase, update, waiting] = args.map(BigInt);
      const name = phase >= 0n && phase <= 3n
        ? ['waiting', 'receiving', 'installing', 'checking'][Number(phase)]
        : phase === -1n ? 'toString' : phase === -2n ? '__proto__' : 'unknown';
      return oracle.installPhaseLabel({
        phase: name, action: update ? 'update' : 'install', waitingTerminals: Number(waiting),
      });
    }
    case 'unescape':
      return oracle.unescapeClixml(fromHex(args[0]));
    case 'readable':
      return oracle.readableTail(fromHex(args[0]));
    case 'install': {
      const [hasNote, hasBody, body, note, main] = args;
      // wireLocal has an opaque message as input; an empty rendered string can still have a note.
      const tailNoteI18n = hasNote === '1' ? { value: fromHex(note) } : undefined;
      return oracle.installTail({
        tailNoteI18n, tailBody: hasBody === '1' ? fromHex(body) : undefined,
        tailI18n: { value: fromHex(main) },
      });
    }
    case 'searched': {
      const [fallback, count, ...parts] = args;
      assert.equal(Number(count), parts.length);
      return oracle.searchedText({
        searched: fromHex(fallback),
        searchedI18n: parts.length ? parts.map(value => ({ value: fromHex(value) })) : undefined,
      });
    }
    default:
      throw new Error(op);
  }
}

for (const row of readFileSync(0, 'utf8').trimEnd().split('\n')) {
  const [op, ...args] = row.split(' ');
  const result = evaluate(op, args);
  // Node encodes isolated UTF-16 surrogates as U+FFFD (KD-1).
  const lone = /[\uD800-\uDFFF]/u.test(result);
  process.stdout.write((Buffer.from(result, 'utf8').toString('hex') || '-') + '\t' + Number(lone) + '\n');
}
