// node judge.mjs <work/lair> <cases.json>
import assert from 'node:assert/strict';
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { pathToFileURL } from 'node:url';

const [lair, casesPath] = process.argv.slice(2);
const { createUiZoom } = await import(pathToFileURL(join(lair, 'desktop/ui-zoom.ts')).href);
const { cases } = JSON.parse(readFileSync(casesPath, 'utf8'));
const stepNames = { '-1': 'out', 0: 'reset', 1: 'in' };
const browserReturns = { true: true, false: false, undefined };

function readText(path) {
  try {
    return readFileSync(path, 'utf8');
  } catch (error) {
    if (error.code === 'ENOENT') return null;
    throw error;
  }
}

function judge([setup, op, argument, browserMode]) {
  const dataDirectory = mkdtempSync(join(dirname(lair), 'case-'));
  const file = join(dataDirectory, 'ui-zoom.json');
  const applies = [], fits = [], notifies = [], browser = [];
  try {
    if (setup !== null) writeFileSync(file, setup, { mode: 0o600 });
    const before = readText(file);
    const zoom = createUiZoom({
      dataDirectory,
      pages: () => [{
        window: { recordFit: factor => fits.push(factor) },
        contents: { setZoomFactor: factor => applies.push(factor) },
      }],
      toAll(channel, factor) {
        assert.equal(channel, 'lair:ui-zoom');
        notifies.push(factor);
      },
      log(line) { assert.fail(line); },
      ...(browserMode === 'absent' ? {} : {
        browserZoom(step) {
          browser.push(step);
          return browserReturns[browserMode];
        },
      }),
    });
    try {
      switch (op) {
        case 'get': zoom.get(); break;
        case 'apply': zoom.apply(); break;
        case 'step': zoom.step(argument); break;
        case 'set': zoom.set(argument); break;
        case 'action': zoom.actions['zoom-' + stepNames[argument]](); break;
        default: assert.fail('unknown operation ' + op);
      }
    } finally {
      zoom.flush();
    }
    const factor = zoom.get();
    const after = readText(file);
    const saved = before !== after;
    if (saved) assert.equal(after, JSON.stringify({ version: 1, zoomFactor: factor }));
    assert.deepEqual(fits, applies);
    for (const applied of [...applies, ...notifies]) assert.equal(applied, factor);
    return [factor, applies.length, notifies.length, Number(saved), browser.join(',')].join('|');
  } finally {
    rmSync(dataDirectory, { recursive: true, force: true });
  }
}

const lines = cases.map(judge);
if (lines.length) process.stdout.write(lines.join('\n') + '\n');
