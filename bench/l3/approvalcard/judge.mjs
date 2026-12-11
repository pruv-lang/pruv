import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
const checked = {};
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  checked[path] = [];
  for (const [range, sha256] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    const lines = actual.slice(first - 1, last);
    assert.equal(lines.length, last - first + 1, `${path}:${range}`);
    const source = lines.join('\n');
    assert.equal(createHash('sha256').update(source).digest('hex'), sha256, `${path}:${range}`);
    checked[path].push(source);
  }
}

const source = [...checked['src/renderer/util.ts'], ...checked['src/renderer/browser-approval.ts']]
  .join('\n').replace(/^export /gm, '');
const oracle = runInNewContext(stripTypeScriptTypes(`
  (() => {
    const t = (key, args) => args === undefined ? key : JSON.stringify({key, args});
    const node = () => ({style: {}, children: [], setAttribute() {},
      append(child) { this.children.push(child); }});
    const loadActionImage = () => ({then() {}});
    ${source}
    return {handoffStatusText, actionScopeLabel, browserActionRemember, fileSize, actionShot, fillSummary};
  })()
`));

function capitalize(value) {
  return value[0].toUpperCase() + value.slice(1);
}

function bits(value) {
  const buffer = Buffer.alloc(8);
  buffer.writeDoubleBE(value);
  return buffer.toString('hex');
}

function judge({op, args}) {
  const [a, b] = args;
  switch (op) {
    case 'H': {
      const prefix = 'browser.approval.handoff.status.';
      const label = oracle.handoffStatusText({status: a, handoffNext: b ?? undefined});
      assert.ok(label.startsWith(prefix));
      return capitalize(label.slice(prefix.length));
    }
    case 'S': {
      const label = oracle.actionScopeLabel(a);
      const raw = {
        once: 'browser.approval.action.scope.once',
        project: 'browser.approval.action.scope.project',
        'project-all': '',
      };
      assert.ok(Object.hasOwn(raw, a));
      assert.equal(label, raw[a], `raw scope label for ${a}`);
      return { '': 'Empty', [raw.once]: 'Once', [raw.project]: 'Project' }[label];
    }
    case 'R':
      return Number(oracle.browserActionRemember(a));
    case 'B':
      return oracle.fileSize(a);
    case 'C': {
      const [x, y, width, height] = a.map(Number);
      const figure = oracle.actionShot({id: 'sample', width: 1, height: 1},
        {x, y, width, height}, {});
      const style = figure.children[1].style;
      const rendered = ['left', 'top', 'width', 'height'].map(name => {
        assert.ok(style[name].endsWith('%'));
        return bits(Number(style[name].slice(0, -1)));
      });
      // Check the unscaled Rect as well as the pinned CSS output.
      const unit = value => {
        if (!Number.isFinite(value) || value <= 0) return 0;
        return value > 1 ? 1 : value;
      };
      const left = unit(x), top = unit(y);
      const rect = [left, top, Math.min(unit(width), 1 - left), Math.min(unit(height), 1 - top)];
      assert.deepEqual(rect.map(value => bits(value * 100)), rendered);
      return rect.map(bits).join(',');
    }
    case 'F': {
      const label = oracle.fillSummary(a);
      const prefix = 'browser.approval.action.';
      const kindLabels = a.kinds.map(kind => 'browser.profile.kind.' + kind).join(' · ');
      if (!label.startsWith('{')) {
        if (label === prefix + 'fillCode') return 'CodeDefault';
        assert.equal(label, kindLabels);
        return 'CodeKinds';
      }
      const {key, args: {kinds, n, section}} = JSON.parse(label);
      assert.equal(n, a.count);
      if (section !== undefined) assert.equal(section, 'browser.fill.section.' + a.section);
      const variant = kinds === prefix + 'fillLogin' ? 'LoginDefault' : 'Kinds';
      if (variant === 'Kinds') assert.equal(kinds, kindLabels);
      if (key === prefix + 'fillSummarySection') return variant + 'SectionCount';
      assert.equal(key, prefix + 'fillSummary');
      return variant + 'Count';
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(judge(item));
