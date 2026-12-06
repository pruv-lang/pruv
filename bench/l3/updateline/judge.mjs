import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [excerpt, input] = process.argv.slice(2);
const source = readFileSync(excerpt, 'utf8');
const pinned = readFileSync(new URL('./lair-lines.ts', import.meta.url), 'utf8');
const lines = source.split('\n');
const expected = pinned.split('\n');
assert.equal(lines.length, 112);
assert.equal(lines.length, expected.length);
for (const [i, line] of expected.entries()) {
  assert.equal(lines[i], line, 'Pinned update.ts line ' + (115 + i));
}

const prefix = 'settingsPanels.update.';
const spText = (key, params = {}) => JSON.stringify([key, params]);
const api = runInNewContext(stripTypeScriptTypes(source) +
  '\n({updateAgo, updateResultText, withRestarting, shellQuote, updateLine})', {
  spText,
  Date: class extends Date { static now() { return 0; } },
  Intl: { RelativeTimeFormat: class {
    format(n, unit) { return spText(unit, {count: -n}); }
  } },
  uiLocale: () => 'en',
  updateTime: at => at,
  updateReasonText: reason => reason,
  wireLocal: (_wire, fallback) => fallback,
});

const phases = 'off idle checking available downloading verifying ready applying error'.split(' ');
const texts = ('finishingWait otherWindowWait off off checking updatedChecked observingChecked idleChecked ' +
  'confirmed observing idleNever savedSandbox savedDeb availableSandbox availableLink availableVersion ' +
  'availableUnknown preparingPercent preparing readyApply readyManual finishing error restarting').split(' ');
const tones = 'ok busy action error neutral'.split(' ');
const buttons = [null, 'check', 'download', 'cancel', 'apply', 'folder'];
const labels = [undefined, ...'check cancelCheck get update restart retry'.split(' ').map(k => spText(prefix + 'btn.' + k))];
const bars = [undefined, 'percent', 'wait'];
const templates = ['updated', 'rolledBack', 'held', 'unconfirmed', 'notVerified'];
const idx = (table, value) => {
  const i = table.indexOf(value);
  assert(i >= 0, 'Unknown oracle value ' + JSON.stringify(value));
  return i;
};
const hex = text => 'x' + Buffer.from(text).toString('hex');
const fixedISO = new Date(-60000).toISOString();

function progressLine(received, total) {
  return api.updateLine({phase: 'downloading', progress: {received, total}});
}
function exactPercent(received, total) {
  return received >= total ? 100 : Number(BigInt(received) * 100n / BigInt(total));
}

function judge([op, ...a]) {
  let kd = false;
  let result;
  switch (op) {
    case 'A': {
      const iso = new Date(-a[0] * 60000).toISOString();
      const [key, params] = JSON.parse(api.updateAgo(iso));
      result = [idx([prefix + 'agoNow', 'minute', 'hour', 'day'], key), params.count ?? 0];
      break;
    }
    case 'R': {
      const [outcome, reason, logPath, previousPath] = a;
      const lastResult = outcome ? {
        outcome: ['','updated','rolled-back','held','unknown'][outcome],
        reason, logPath, previousPath, at: fixedISO, toBuild: 'v2',
      } : undefined;
      const rendered = api.updateResultText({lastResult});
      if (!rendered) {
        result = 0;
        break;
      }
      const [key, params] = JSON.parse(rendered);
      const template = 1 + idx(templates, key.slice(prefix.length));
      const detail = params.detail ?? '';
      const pieces = [
        spText(prefix + 'reasonPart', {reason}),
        spText(prefix + 'logPart', {path: logPath}),
        spText(prefix + 'previousPart', {path: previousPath}),
      ];
      const present = pieces.map(piece => detail.includes(piece));
      assert.equal(detail, pieces.filter((_, i) => present[i]).join(''));
      result = template * 8 + present.reduce((bits, yes, i) => bits + (yes ? 1 << i : 0), 0);
      break;
    }
    case 'L': {
      const [phase, waiting, disabledReason, startup, lastCheckedAt, savedPath, sandbox, downloadUrl,
        version, total, received, canApply, failedDownload, restarting] = a;
      const line = api.withRestarting(api.updateLine({
        phase: phases[phase], waiting: [undefined, 'install', 'other'][waiting], disabledReason,
        startupUpdate: [undefined, 'confirmed', 'observing'][startup], lastCheckedAt,
        available: {savedPath, linkReason: sandbox ? 'sandbox' : 'deb', downloadUrl, version},
        progress: total === null ? undefined : {total, received},
        canApply, failed: failedDownload ? 'download' : 'check',
      }), restarting);
      const [key, params] = JSON.parse(line.text);
      const text = idx(texts, key.slice((prefix + 'line.').length));
      let percent = 0;
      if (line.bar === 'percent') {
        assert.equal(params.percent, line.percent);
        percent = exactPercent(received, total);
        kd = percent !== line.percent;
      }
      result = [text === 2 && params.reason === spText(prefix + 'offDefault') ? 3 : text,
        idx(tones, line.tone), idx(buttons, line.button), idx(labels, line.label),
        idx(bars, line.bar), percent];
      break;
    }
    case 'P':
      result = exactPercent(...a);
      kd = result !== progressLine(...a).percent;
      break;
    case 'Q':
      result = hex(api.shellQuote(a[0]));
      break;
    case 'B': {
      const path = a[0];
      // Exercise the saved-file split embedded in the original line.
      const line = api.updateLine({
        phase: 'available', available: {savedPath: path || '/', linkReason: 'sandbox'},
      });
      const [, {file}] = JSON.parse(line.text);
      result = Buffer.byteLength(path) - Buffer.byteLength(file);
      break;
    }
    default:
      throw Error('Unknown operation ' + op);
  }
  return [Array.isArray(result) ? result.join(',') : String(result), kd];
}

assert.equal(api.updateAgo('invalid'), 'invalid');
assert.equal(progressLine(29, 100).percent, 28);
assert.equal(exactPercent(29, 100), 29);
console.log(JSON.stringify(JSON.parse(readFileSync(input, 'utf8')).map(judge)));
