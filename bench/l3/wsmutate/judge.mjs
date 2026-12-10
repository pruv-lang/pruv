import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { runInNewContext } from 'node:vm';

const [copy, casesPath] = process.argv.slice(2);
// line ranges of the pinned files; each is checked by the sha256 prefix of its lines (joined, with a final newline)
function pinned(path, first, last, digest) {
  const lines = readFileSync(copy + '/' + path, 'utf8').split(/\r?\n/).slice(first - 1, last);
  const text = lines.join('\n') + '\n';
  const got = createHash('sha256').update(text).digest('hex');
  if (!got.startsWith(digest)) throw new Error('Lair pin mismatch at ' + path + ':' + first + '-' + last + ' ' + got.slice(0, 8));
  return lines.join('\n');
}
const policy = pinned('src/shared/request-policy.ts', 24, 354, '421acfcf');
const waits = pinned('src/web/ws-client.ts', 56, 61, 'e13220fa');
const stall = pinned('src/web/ws-client.ts', 63, 63, '4180f8e6');
const decisions = pinned('src/web/ws-client.ts', 330, 360, 'd1762792');

const make = runInNewContext(stripTypeScriptTypes(
  '(function () {\n' +
  'let raised, classified;\n' +
  'const requestRaisedToChange = () => raised;\n' +
  'const requestIsMutation = () => classified;\n' +
  policy.replace(/^export /m, '') + '\n' +
  waits + '\n' +
  stall + '\n' +
  decisions.replace(/^export /m, '') + '\n' +
  'return function (item) {\n' +
  '  const {op, channel, kind, long} = item;\n' +
  '  const args = kind === null ? [] : [{kind}];\n' +
  '  raised = item.raised;\n' +
  '  classified = item.classified === "none" ? null : item.classified === "true";\n' +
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
