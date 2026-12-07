import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';
import { runInNewContext } from 'node:vm';

const [pinPath, copy, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(join(copy, path), 'utf8').split(/\r?\n/);
  for (const [range, lines] of Object.entries(ranges)) {
    const [first, last] = range.split(':').map(Number);
    assert.equal(lines.length, last - first + 1);
    lines.forEach((line, offset) =>
      assert.equal(actual[first + offset - 1], line, `${path}:${first + offset}`));
  }
}

// The pinned TS lines are executed as they are; Electron and the other imports of the file are not loaded.
const source = Object.values(pin['src/desktop/browser/frames.ts']).map(lines => lines.join('\n'))
  .join('\n').replace(/^export /gm, '');
const oracle = runInNewContext(stripTypeScriptTypes(`
  (() => {
    ${source}
    return {frameKey, frameOrigin, axisRect, contains, HTTP_ORIGIN};
  })()
`), { URL });

function bits(value) {
  const buffer = Buffer.alloc(8);
  buffer.writeDoubleBE(value);
  return buffer.toString('hex');
}

// Host side: the three tests frameOrigin makes on a frame, plus the origin text a frame gives itself.
function hostFacts(frame, index) {
  const securityHttp = oracle.HTTP_ORIGIN.test(frame.so);
  const aboutBlank = /^about:(blank|srcdoc)/i.test(frame.url);
  let urlHttp = false, urlOrigin = '';
  try {
    const url = new URL(frame.url);
    urlHttp = url.protocol === 'http:' || url.protocol === 'https:';
    urlOrigin = url.origin;
  } catch {}
  return { securityHttp, securitySet: frame.so !== '', aboutBlank, urlHttp,
    text: securityHttp ? frame.so.toLowerCase() : urlHttp ? urlOrigin : '' };
}

const idOf = index => 'f' + index;

function judge({ op, args }) {
  switch (op) {
    case 'K': {
      const [targetGen, frameDoc] = args;
      return { out: oracle.frameKey({ frameId: 'x', frameDoc, targetGen }) };
    }
    case 'O': {
      const { frames, start } = args;
      const facts = frames.map((frame, index) => ({ frameId: idOf(index), frameDoc: 0, targetGen: 0,
        parentId: frame.parent === null ? null : idOf(frame.parent), url: frame.url,
        securityOrigin: frame.so, name: '', depth: 0 }));
      const byId = new Map(facts.map(fact => [fact.frameId, fact]));
      let result = null;
      if (start >= 0 && start < frames.length) {
        try { result = oracle.frameOrigin(facts[start], byId); }
        catch (error) {
          // Known difference: a parent cycle overflows the TS stack; the port returns None.
          assert.equal(error?.name, 'RangeError');
        }
      }
      return { out: result === null ? '-' : result, facts: frames.map(hostFacts) };
    }
    case 'C': {
      const { parents, root, target } = args;
      const nodes = parents.map((_, index) => ({ frame: { id: idOf(index) }, childFrames: [] }));
      parents.forEach((parent, index) => {
        if (parent !== null && parent >= 0 && parent < parents.length) nodes[parent].childFrames.push(nodes[index]);
      });
      const node = root >= 0 && root < nodes.length ? nodes[root] : { frame: { id: 'none' } };
      return { out: oracle.contains(node, idOf(target)) ? 1 : 0 };
    }
    case 'Y': {
      // Known difference: facts with a parent cycle are not a tree, so TS cannot be run.
      // Spec: walk parents from target for at most n steps, true if root is met.
      const { parents, root, target } = args;
      const n = parents.length;
      if (root >= n || target >= n) return { out: 0 };
      let at = target;
      for (let step = 0; step < n; step++) {
        if (at === root) return { out: 1 };
        const parent = parents[at];
        if (parent === null || parent >= n) return { out: 0 };
        at = parent;
      }
      return { out: 0 };
    }
    case 'Q': {
      const q = args.map(Number);
      const rect = oracle.axisRect(q);
      if (rect === null) return { out: 'E' };
      if (rect === 'tilted') return { out: 'T' };
      return { out: 'R:' + [rect.left, rect.top, rect.width, rect.height].map(bits).join(',') };
    }
    default: throw new Error(op);
  }
}

for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) console.log(JSON.stringify(judge(item)));
