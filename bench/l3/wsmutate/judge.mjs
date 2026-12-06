import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [copy, pinPath, casesPath] = process.argv.slice(2);
const pin = JSON.parse(readFileSync(pinPath, 'utf8'));
for (const [path, ranges] of Object.entries(pin)) {
  const actual = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/);
  for (const [range, expected] of Object.entries(ranges)) {
    const [start, end] = range.split(':').map(Number);
    if (expected.length !== end - start + 1) throw new Error('Invalid pin ' + range);
    expected.forEach((line, index) => {
      if (actual[start + index - 1] !== line) {
        throw new Error('Lair pin mismatch at ' + path + ':' + (start + index));
      }
    });
  }
}

const policy = pin['src/shared/request-policy.ts']['24:355'].join('\n');
const ws = pin['src/web/ws-client.ts'];
const make = runInNewContext(stripTypeScriptTypes(
  '(function () {\n' +
  'let raised, classified;\n' +
  'const requestRaisedToChange = () => raised;\n' +
  'const requestIsMutation = () => classified;\n' +
  policy.replace(/^export /m, '') + '\n' +
  ws['56:61'].join('\n') + '\n' +
  ws['63:63'].join('\n') + '\n' +
  ws['330:360'].join('\n').replace(/^export /m, '') + '\n' +
  'return function (item) {\n' +
  '  const {op, channel, kind, long} = item;\n' +
  '  const args = kind === null ? [] : [{kind}];\n' +
  '  raised = item.raised;\n' +
  '  classified = item.classified === "Unknown" ? null : item.classified === "Yes";\n' +
  '  if (op === "U") return UNKNOWN_MS;\n' +
  '  if (op === "P") return PART_STALL_MS;\n' +
  '  if (op === "W") return firstWaitMs(channel, args, long);\n' +
  '  const verdict = channelMutate(channel, args);\n' +
  '  return Number(verdict.mutate) + " " + Number(verdict.long);\n' +
  '};\n' +
  '})'
));
const judge = make();
for (const item of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const result = judge(item);
  if (item.op === 'W' && typeof result !== 'number') {
    console.log(JSON.stringify({ inherited: typeof result, value: String(result) }));
  } else {
    console.log(JSON.stringify(result));
  }
}
