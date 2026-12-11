import { readFileSync } from 'node:fs';

const source = readFileSync(process.argv[2], 'utf8');
const variants = {
  original: source,
  priority: source.replace(
    'view.fast ? RELAY_FAST_MS : view.same === 0 ?',
    'view.same === 0 && !view.fast ?',
  ).replace(': Math.min(RELAY_MS,', ': view.same === 0 ? RELAY_FAST_MS : Math.min(RELAY_MS,'),
  boundary: source.replace('< RELAY_ACTIVE_MS', '<= RELAY_ACTIVE_MS'),
  doubled: source.replace('(view.same - 1)', 'view.same'),
  uncapped: source.replace('Math.min(RELAY_MS, RELAY_SAME_MS * 2 ** (view.same - 1))',
                           'RELAY_SAME_MS * 2 ** (view.same - 1)'),
};
const variant = process.argv[3] ?? 'original';
if (!Object.hasOwn(variants, variant) || (variant !== 'original' && variants[variant] === source)) {
  throw new Error('mutation did not change pinned expression: ' + variant);
}
const delay = new Function('view', 'Date', variants[variant] + '\nreturn delay;');
const rows = readFileSync(0, 'utf8').trimEnd().split('\n');
process.stdout.write(rows.map((line) => {
  const [fast, same, now, inputAt] = line.split(' ').map(Number);
  return delay({ fast: Boolean(fast), same, inputAt }, { now: () => now });
}).join('\n') + '\n');
