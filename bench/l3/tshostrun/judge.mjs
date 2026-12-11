import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [copy, cases] = process.argv.slice(2);
const pinned = readFileSync(join(copy, 'src/desktop/remote-routes/tailscale-host.ts'));
assert.equal(createHash('sha256').update(pinned).digest('hex'),
  '610b5617e7e381ce143ca75d56f14133a41f203307009b1bb87670af2dbe52f6',
  'tailscale-host.ts differs from Lair fc7754176 (including line contents)');
const lines = pinned.toString().split('\n');
const cut = (first, last) => lines.slice(first - 1, last).join('\n');
const bindingCode = 'const patch: any = {};\n' + cut(138, 140) + '\nreturn patch.web.bindings;';
const shared = readFileSync(join(copy, 'src/remote/shared.ts'));
assert.equal(createHash('sha256').update(shared).digest('hex'),
  '38828edb789f30db3c43d8a27c29c9b478de7e6542a461f3f3010d55cb814447');
const canvasPort = shared.toString().split('\n')[1225];
assert.equal(canvasPort, 'export const TAILSCALE_CANVAS_SERVE_PORT = 8448;');
const source = canvasPort.replace(/^export /, '') + '\n' + cut(40, 58).replace(/^export /m, '') + '\n' + cut(60, 145)
  + '\nfunction rebind(now: any, oldOrigin: string, origin: string) {\n' + bindingCode + '\n}'
  + '\nreturn { runTailscaleServe, replaceOrigin, rebind };';
const phases = ['missing', 'error', 'needs-login', 'needs-machine-auth', 'stopped',
  'conflict', 'on', 'ready', 'needs-approval', 'denied'];
const t = (key, params) => key + (params ? ':' + params.port : '');
const channelOrigin = address => 'https://' + address;
const address = id => 'h' + id + '.example';
const origin = id => channelOrigin(address(id));
const port = n => n < 0 ? undefined : n;
const ints = field => field === '-' ? [] : field.split(',').map(Number);
const state = ([phase, id, owned]) => ({
  phase: phases[phase], detail: 'scripted', address: id ? address(id) : undefined, owned: Boolean(owned),
});
const binding = (flag, id, index) => ({
  channelOrigin: origin(id), id: index, tunnel: flag ? 'tailscale' : 'other', upstreamHost: 'original',
});
const view = token => {
  const [header, ids, flags, origins] = token.split(':').map(ints);
  return {
    servePort: port(header[0]), tailscaleEnabled: Boolean(header[1]), addresses: ids.map(origin),
    bindings: header[2] ? flags.map((flag, i) => binding(flag, origins[i], i)) : undefined,
  };
};
const sorted = value => Array.isArray(value) ? value.map(sorted)
  : value && typeof value === 'object' ? Object.fromEntries(Object.keys(value).sort().map(k => [k, sorted(value[k])]))
  : value;
const dependencies = 't, channelOrigin, isValidServePort, readOwnedMark, readState, serveOff, serveOn';
const make = new Function('return ' + stripTypeScriptTypes(`(function(${dependencies}) {\n${source}\n})`))();
const packed = promise => promise.then(
  s => [s.phase, s.detail, s.address ?? null], e => [e.message]);

async function run(line) {
  const [kind, ...fields] = line.split('\t');
  const trace = [];
  if (kind === 'L') {
    const [pair, list, flags, origins] = fields.map(ints);
    const [old, next] = pair.map(origin);
    const core = make(t, channelOrigin);
    const bindings = flags.map((flag, i) => binding(flag, origins[i], i));
    const kept = core.rebind({ bindings }, old, next);
    return [
      core.replaceOrigin(list.map(origin), old, next),
      bindings.map((item, i) => {
        const found = kept.find(row => row.id === i);
        return !found ? 0 : found === item ? 1 : 2;
      }),
    ];
  }
  const [on, requested, force, max, secondOn, secondPort, mark, retryAfterPair] = ints(fields[0]);
  const [old, peek, closed, served, back] = fields.slice(1, 6).map(field => state(ints(field)));
  const views = fields.slice(6);
  let cursor = 0;
  const log = (name, receive, opts) =>
    trace.push([name, opts.viewPort ?? null, opts.settingsServePort ?? null, opts.force ?? null, receive, opts.markerPath]);
  let release;
  const paused = new Promise(resolve => { release = resolve; });
  const core = make(t, channelOrigin, n => Number.isInteger(n) && n >= 1 && n <= 65535,
    async markerPath => {
      trace.push(['mark', markerPath]);
      return mark < 0 ? null : { servePort: mark };
    },
    async (receive, opts) => {
      log('read', receive, opts);
      if (kind === 'G') await paused;
      return mark !== requested && opts.viewPort === mark ? old : peek;
    },
    async (receive, opts) => {
      log('off', receive, opts);
      if (kind === 'G') await paused;
      return closed;
    },
    async (receive, opts) => {
      log('on', receive, opts);
      return mark !== requested && opts.viewPort === mark ? back : served;
    });
  const input = {
    request: { on: Boolean(on), servePort: port(requested), force: Boolean(force) },
    receivePort: 8765, markerPath: 'marker', maxAddresses: max,
    current: () => {
      trace.push(['current', cursor]);
      assert(cursor < views.length, 'missing current() script');
      return view(views[cursor++]);
    },
    save: async patch => { trace.push(['save', sorted(patch)]); },
  };
  const first = core.runTailscaleServe(input);
  if (kind === 'G') {
    const other = core.runTailscaleServe({
      ...input, request: { on: Boolean(secondOn), servePort: port(secondPort) },
    });
    const outcomes = Promise.all([packed(first), packed(other)]);
    release();
    const [result, second] = await outcomes;
    const pair = [trace.slice(), first === other, result, second];
    if (!retryAfterPair) return pair;
    cursor = 0;
    trace.length = 0;
    const retry = core.runTailscaleServe({ ...input, request: { on: false } });
    return [...pair, [trace, await packed(retry)]];
  }
  return [trace, await packed(first)];
}

for (const line of readFileSync(cases, 'utf8').trimEnd().split('\n')) {
  console.log(JSON.stringify(await run(line)));
}
