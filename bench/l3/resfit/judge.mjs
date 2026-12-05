import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';

const source = readFileSync(process.argv[2], 'utf8').split(/\r?\n/);
const pinned = [
  [12, [
    "const WARN_PERCENT = 70;",
    "const DANGER_PERCENT = 90;",
  ]],
  [16, [
    "export const levelOf = (percent: number | null): Level => {",
    "  if (percent === null) return 'ok';",
    "  if (percent >= DANGER_PERCENT) return 'danger';",
    "  return percent >= WARN_PERCENT ? 'warn' : 'ok';",
    "};",
  ]],
  [37, [
    "export const modelFit = (row: ResourceRow): ModelFit => {",
    "  if (row.gpuMemory === null || row.modelSize === undefined || row.modelSize <= 0) return null;",
    "  if (row.gpuMemory >= row.modelSize) return { kind: 'full' };",
    "  return { kind: 'partial', percent: Math.round((row.gpuMemory / row.modelSize) * 100) };",
    "};",
  ]],
  [44, [
    "export const rowKeys = (rows: readonly ResourceRow[]): string[] => {",
    "  const seen = new Map<string, number>();",
    "  return rows.map(row => {",
    "    const base = row.kind === 'session' ? `session:${row.sessionId ?? ''}`",
    "      : row.kind === 'delegation' ? `delegation:${row.sessionId ?? ''}:${row.delegationId ?? ''}`",
    "      : row.kind === 'local-model' ? `local-model:${row.provider ?? ''}:${row.baseUrl ?? ''}:${row.title}`",
    "      : row.kind === 'app' ? 'app'",
    "      : `external:${row.title}`;",
    "    const count = seen.get(base) ?? 0;",
    "    seen.set(base, count + 1);",
    "    return count ? `${base}#${count}` : base;",
    "  });",
    "};",
  ]],
];
for (const [first, copy] of pinned) {
  copy.forEach((line, i) => assert.equal(source[first - 1 + i], line, `Lair line ${first + i}`));
}

const js = pinned.flatMap(([, copy]) => copy).join('\n')
  .replaceAll('export const ', 'const ')
  .replace('(percent: number | null): Level', '(percent)')
  .replace('(row: ResourceRow): ModelFit', '(row)')
  .replace('(rows: readonly ResourceRow[]): string[]', '(rows)')
  .replace('new Map<string, number>()', 'new Map()');
const { levelOf, modelFit, rowKeys } = new Function(js + '\nreturn { levelOf, modelFit, rowKeys };')();

// A negative size is a TS-only boundary because the port requires nonnegative inputs.
assert.equal(modelFit({ gpuMemory: 1, modelSize: -1 }), null);

const kinds = ['session', 'delegation', 'local-model', 'app'];
const fields = ['sessionId', 'delegationId', 'provider', 'baseUrl', 'title'];
const unhex = token => token === '-' ? undefined : Buffer.from(token, 'hex').toString('utf8');
const hex = text => Buffer.from(text, 'utf8').toString('hex');

function expected(line) {
  const [op, ...words] = line.split(' ');
  if (op === 'L') {
    const value = words[0] === '1' ? Number(words[1]) : null;
    const code = ['ok', 'warn', 'danger'].indexOf(levelOf(value));
    return [code, code];
  }
  if (op === 'F') {
    const [hasGpu, gpu, hasSize, size] = words.map(Number);
    const result = modelFit({ gpuMemory: hasGpu ? gpu : null, modelSize: hasSize ? size : undefined });
    if (!result) return ['0 0', '0 0'];
    if (result.kind === 'full') return ['1 0', '1 0'];
    const scaled = 100n * BigInt(words[1]);
    const denominator = BigInt(words[3]);
    const remainder = scaled % denominator;
    const exact = Number(scaled / denominator + (2n * remainder >= denominator ? 1n : 0n));
    if (result.percent !== exact) {
      // Division and multiplication in binary64 can cross a half-integer rounding boundary.
      // Two operations on values in [0, 100] have absolute error below 2^-45 here.
      const distance = 2n * remainder - denominator;
      assert.equal(Math.abs(result.percent - exact), 1, line);
      assert((distance < 0n ? -distance : distance) * (1n << 44n) <= denominator, line);
    }
    return [`2 ${result.percent}`, `2 ${exact}`];
  }
  assert.equal(op, 'K');
  const n = Number(words[0]);
  assert.equal(words.length, 1 + n * 6);
  const rows = Array.from({ length: n }, (_, i) => {
    const start = 1 + i * 6;
    const row = { kind: kinds[Number(words[start])] ?? 'external' };
    fields.forEach((field, j) => { row[field] = unhex(words[start + j + 1]); });
    row.title ??= '';
    return row;
  });
  const keys = rowKeys(rows).map(hex).join(',');
  return [keys, keys];
}

const cases = readFileSync(process.argv[3], 'utf8').trimEnd().split('\n');
process.stdout.write(cases.map(line => expected(line).join('|')).join('\n') + '\n');
