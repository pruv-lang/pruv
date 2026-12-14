// Run the archived factories with a deterministic clock and no live engine.
import { contractEvents } from './contract_cases.mjs';
import { registerHooks } from 'node:module';
import { realpathSync, readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { resolve, posix, win32 } from 'node:path';
const [archive, engine, lane] = process.argv.slice(2);
const base = pathToFileURL(realpathSync(resolve(archive, 'src'))).href + '/';
registerHooks({
  resolve(specifier, context, next) {
    if (specifier.startsWith('.') && context.parentURL?.startsWith(base))
      return next(specifier.replace(/\.js$/, '') + '.ts', context);
    return next(specifier, context);
  },
  load(url, context, next) {
    if (url === base + 'backend/claude-activity.ts') {
      const source = readFileSync(new URL(url),'utf8').replace(
        "import { resolve, sep } from 'node:path';",
        "const resolve = p => globalThis.testPath.resolve(globalThis.testCwd, p);");
      return {format:'module-typescript', source, shortCircuit:true};
    }
    if (url === base + 'backend/provider-accounts.ts') {
      const source = readFileSync(new URL(url), 'utf8').replace(/^import .* from '\.\/(local-context|accounts)';$/gm, '');
      return { format:'module-typescript', source, shortCircuit:true };
    }
    if (url === base + 'backend/engine-contract.ts') {
      const source = readFileSync(new URL(url), 'utf8').match(/^export const ACTIVITY_LIMIT = .*;$/m)[0];
      return {format:'module', source, shortCircuit:true};
    }
    return next(url, context);
  }
});
const contract = readFileSync(new URL(base + 'backend/engine-contract.ts'),'utf8');
const kinds = [...contract.slice(contract.indexOf('export type EngineEvent ='),contract.indexOf('export const TURN_ONLY_ENGINE_EVENTS')).matchAll(/\| \{ kind: '([^']+)'/g)].map(m=>m[1]);
if (JSON.stringify([...kinds,'web']) !== JSON.stringify(contractEvents().map(e=>e.kind))) throw Error('EngineEvent inventory changed');
const mod = await import(base + 'backend/' + engine + '-activity.ts');
const { cases, encode } = await import(pathToFileURL(resolve(lane + '_cases.mjs')));
const RealDate = Date;
let time;
globalThis.Date = class extends RealDate {
  static now() { return time; }
  constructor(...args) { super(...(args.length ? args : [time])); }
};
const timers = new Map();
globalThis.setTimeout = (fn, delay) => { timers.set(fn, time + delay); return fn; };
globalThis.clearTimeout = fn => timers.delete(fn);
// Load the bilingual data, without calling any title or display helper.
const labels = [];
if (lane === 'tools') {
  const {APP_ACTION_NAMES_KO: ko, APP_ACTION_NAMES_EN: en} = await import(base + 'shared/i18n/app-action-names/index.ts');
  const source = readFileSync(new URL(base + 'shared/i18n/app-actions.ts'),'utf8');
  const {t} = await import(base + 'shared/i18n/app-actions.ts');
  const keys = new Set([...Object.keys(ko), ...Array.from(source.matchAll(/'(appActions\.name\.[^']+)':/g), m=>m[1])]);
  for (const key of keys) labels.push([key.slice('appActions.name.'.length), ko[key] ?? t.in('ko',key), en[key] ?? t.in('en',key)]);
  console.error('action dictionary:', labels.length);
}
for (const events of cases(labels)) {
  time = 1700000000000;
  timers.clear();
  globalThis.testPath = events.windows ? win32 : posix;
  globalThis.testCwd = events.windows ? 'C:\\work' : '/work';
  globalThis.sep = globalThis.testPath.sep;
  const emitted = [];
  const emit = e => emitted.push(e);
  const activity = engine === 'codex'
    ? mod.createCodexActivity(emit, () => 'root', (id, phase) => emit({kind:'observe',id,phase}))
    : mod.createClaudeActivity(emit, path => emit({kind:'file',path}), events.planFolder);
  for (const [method, ...args] of events) {
    if (method === 'tick') {
      time += args[0];
      for (const [fn, due] of [...timers].sort((a,b) => a[1]-b[1])) {
        if (due <= time && timers.delete(fn)) fn();
      }
    } else if (method === 'changes') emit({kind:'changes',...activity.changes()});
    else activity[method](...args);
  }
  const rows = emitted.filter(e => ['native-agent','observe'].includes(e.kind) === (lane === 'native'));
  const output = JSON.stringify(rows, (k,v) =>
    ['startedAt','completedAt'].includes(k) && typeof v === 'string' ? RealDate.parse(v) : v);
  const input = encode(events,labels);
  if (/[\n\r]/.test(input)) throw Error('invalid input framing');
  process.stdout.write(JSON.stringify([input,JSON.parse(output)]) + '\n');
}
