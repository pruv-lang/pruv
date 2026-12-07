import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

const ranges = Object.values(pin)[0];
const oracle = runInNewContext(stripTypeScriptTypes(`(function (facts) {
  const {info, on, toolsOpen: tools, busy, backendUnavailable, onlyEngineOn: only,
         auto, updateOpen: updates, batch, tableCommand, manualCommand} = facts;
  const app = {backendUnavailable, snapshot: {engineUpdates: {auto}}};
  const id = 'engine';
  const infoOf = () => info;
  const engineOn = () => on;
  const onlyEngineOn = () => only;
  const toolsOpen = () => tools;
  const updateOpen = () => updates;
  const openBatch = () => batch;
  const ENGINE_COMMANDS = {[id]: {update: tableCommand}};
  const manualInstallCommand = () => manualCommand;
  const hubText = (key, {n}) => key + ':' + n;
  ${Object.values(ranges).map(lines => lines.join('\n').replace(/^export /, '')).join('\n')}
  return {compareOf, pathNeeded, engineSwitchState, engineAutoState, batchSummary, engineMenuState, id};
})`));

const states = ['updated', 'latest', 'failed', 'cancelled', 'unverified'];
const bits = (...values) => values.map(Number).join(',');
const compare = {newer: 'Newer', same: 'Same', older: 'Older', unknown: 'Unknown'};

function judge({op, args}) {
  const [a, b, c, d] = args;
  switch (op) {
    case 'compare_of': {
      const info = a ? {latest: {compare: b, newer: c}} : {};
      return compare[oracle({}).compareOf(info)];
    }
    case 'path_needed': {
      const info = {
        state: a ? 'missing' : 'connected',
        binaryPath: b ? {from: 'setting'} : undefined,
        locate: c ? {explicitUnusable: true} : undefined,
      };
      return bits(oracle({}).pathNeeded(info));
    }
    case 'switch_state': {
      const o = oracle({on: a, toolsOpen: b, busy: c, backendUnavailable: d, onlyEngineOn: args[4]});
      const {on, canToggle} = o.engineSwitchState(o.id);
      return bits(on, canToggle);
    }
    case 'auto_state': {
      const auto = b === null ? undefined : {on: b, engines: d === null ? {} : {engine: d}};
      const info = a ? {source: {update: {by: 'app'}}} : undefined;
      const o = oracle({auto, updateOpen: c, info});
      const {show, included} = o.engineAutoState(o.id);
      return bits(show, included);
    }
    case 'batch_summary': {
      const text = oracle({}).batchSummary({items: args.map(state => ({state}))});
      const counts = states.map(state => args.filter(value => value === state).length);
      const ordered = states.flatMap((state, i) => counts[i] ? [`engines.head.res.${state}:${counts[i]}`] : []);
      assert.equal(text, ordered.join(' · '));
      return counts.join(',');
    }
    case 'menu_state': {
      const [by, install, toolsOpen, open, updateOpen, table, fallback, missing, manual] = args;
      const tableCommand = table && table.replace('x', 'guide-table');
      const updateCommand = fallback && fallback.replace('x', 'update-command');
      const manualCommand = manual && manual.replace('x', 'manual-command');
      const info = {
        install: install ? {} : undefined,
        source: by === 'other' ? undefined : {update: {by, command: updateCommand}},
        state: missing ? 'missing' : 'connected',
      };
      const o = oracle({info, toolsOpen, batch: open ? {} : undefined, updateOpen, tableCommand, manualCommand});
      const {canRecheck, canUpdate, copyCommand} = o.engineMenuState(o.id);
      const kinds = {'guide-table': 'Guide', 'update-command': by === 'guide' ? 'Guide' : 'App',
                     'manual-command': 'Manual'};
      if (copyCommand !== undefined) assert.ok(Object.hasOwn(kinds, copyCommand));
      return bits(canRecheck, canUpdate) + ',' + (kinds[copyCommand] ?? 'NoCommand');
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(judge(item));
