// Output oracle for the numeric portion of Lair 85998d42.
import { readFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { pathToFileURL } from 'node:url';

const [copy, cases] = process.argv.slice(2);
const { layoutGraph, graphWidth, laneColor } =
  await import(pathToFileURL(resolve(copy, 'src/renderer/history-graph.ts')).href);

function packed(rows) {
  const result = [];
  for (const row of rows) {
    result.push(row.lane, row.color, row.lanes, Number(row.merge), Number(row.ends));
    for (const [lanes, colors] of [
      [row.join, row.joinColors], [row.through, row.throughColors], [row.out, row.outColors],
    ]) {
      result.push(lanes.length);
      lanes.forEach((lane, i) => result.push(lane, colors[i]));
    }
  }
  return result;
}

for (const test of JSON.parse(readFileSync(cases, 'utf8'))) {
  let output;
  switch (test.kind) {
    case 'layout':
      output = packed(layoutGraph(test.commits, test.head ?? undefined, test.more));
      break;
    case 'width':
      output = graphWidth(test.lanes.map(lanes => ({ lanes })), test.cap);
      break;
    case 'color': {
      const css = laneColor(Number(test.color));
      const match = /^var\(--git-lane-(\d+)\)$/.exec(css);
      if (!match) throw new Error(css);
      output = Number(match[1]);
      break;
    }
    default: throw new Error(`Unknown operation ${test.kind}`);
  }
  console.log(JSON.stringify(output));
}
