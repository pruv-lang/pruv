// node judge.mjs <work-mcp.ts> <cases.json> -> <ts>\t<spec> per case.
import { readFileSync } from 'node:fs';
import { createHash } from 'node:crypto';
import { stripTypeScriptTypes } from 'node:module';

const [source, casesPath] = process.argv.slice(2);
const lines = readFileSync(source, 'utf8').split(/\r?\n/);
function piece(first, last, sha1) {
  const ts = lines.slice(first - 1, last).join('\n');
  const actual = createHash('sha1').update(ts).digest('hex');
  if (actual !== sha1) throw new Error('ebf521df lines ' + first + '-' + last + ': ' + actual);
  return ts;
}
const prelude = "const randomUUID = () => 'r'; class Date { toISOString() { return 't'; } }";
const ts = [
  prelude,
  piece(31, 36, 'e6fe4a00daf17e74110d6dfcc3bf5a62608aa415'),
  piece(38, 112, '25bea37552d4ba3ff15c2ee56aa30185da5c14a2'),
].join('\n');
const { createWorkMcp } = await import('data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(ts)).toString('base64'));

const bit = (flags, mask) => (flags & mask) !== 0;
const codes = [undefined, '', 'other-code', 'mcp-secret-failed'];
const unhex = key => key === '-' ? '' : Buffer.from(key, 'hex').toString('utf8');
const hex = value => Buffer.from(value, 'utf8').toString('hex') || '-';
const json = JSON.stringify;

async function judge({ flags, rows }) {
  const trace = [];
  const servers = [];
  const committed = rows.map(([result, id, options, code, , key], i) => {
    const serverId = id === 1 ? 's' + (i + 1) : id === 2 ? '' : undefined;
    if (bit(options, 1)) servers.push({
      id: 's' + (i + 1), revision: 7, label: 'L', slug: 'S', enabled: false,
      defaultPolicy: 'ask', scope: 'user', auth: bit(options, 2) ? 'a' : undefined,
      confirmWrites: bit(options, 4),
    });
    return {
      key: unhex(key), result: ['imported', 'already', 'skipped'][result], serverId,
      code: codes[code], secretKeys: bit(options, 8) ? ['k'] : undefined,
      label: bit(options, 16) ? '' : undefined, name: 'N',
    };
  });
  const results = committed.map((value, i) => ({ ...value, code: codes[rows[i][4]] }));
  const ledger = {
    insertRun(item) { trace.push('run:' + json(item)); },
    insertItem(run, item) {
      trace.push('item:' + run + ':' +
        json([item.seq, item.kind, hex(item.sourceRef), item.detail.folder, item.detail.title, hex(item.detail.sourceKind)]));
    },
    completeItem(run, seq, item) { trace.push('complete:' + run + ':' + seq + ':' + json(item)); },
    finishRun(...args) { trace.push('finish:' + json(args)); },
  };
  let holding = bit(flags, 2);
  let undoRunning = false;
  let hasLine = true;
  let release;
  const request = { id: 'scan', rowId: 'row', keys: committed.map(item => item.key) };
  const service = createWorkMcp({
    undoRunning: () => undoRunning,
    lineOf: () => hasLine ? { folder: '/m' } : undefined,
    ledger: () => ledger,
    projectIdOfPath: () => 'p',
    read: (...args) => { trace.push('read:' + json(args)); return 'view'; },
    mcp: {
      mcpScanFolder: async () => ({ candidates: [], problems: [] }),
      mcpServerList: () => servers,
      mcpImportFolder: async (_keys, _folder, _project, onCommitted) => {
        if (holding) return new Promise(resolve => { release = resolve; });
        if (bit(flags, 8)) onCommitted(committed);
        return results;
      },
    },
  });
  const pending = holding ? service.importInto(request) : null;
  holding = false;
  undoRunning = bit(flags, 1);
  hasLine = bit(flags, 4);
  const scan = await service.scan(request.id, request.rowId);
  trace.push('scan:' + (scan.gone ? 'gone' : 'present'));
  const answer = await service.importInto(request);
  if (pending) { release([]); await pending; }
  const status = answer.refused ?? answer.run;
  trace.push('return:' + status + ':' +
    (answer.results === undefined ? '-' : answer.results === results ? String(results.length) : 'unexpected'));
  return trace.join('|');
}

for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  const line = await judge(c);
  process.stdout.write(line + '\t' + line + '\n');
}

