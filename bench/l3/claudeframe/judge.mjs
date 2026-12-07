import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [dir, casesFile] = process.argv.slice(2);
const source = readFileSync(join(dir, 'claude-connection.ts'), 'utf8').split(/\r?\n/);
const ranges = [
  [18, 18, '9a72f367ac12364f2ad6f3a8b57bd147968b0de8fa7f69d414fade4be468a9c2'],
  [29, 33, '86586bcd525ef80fba8d953e6a00ad8fccc5064d11920ca7240469c235d2ffd4'],
  [146, 148, '724706d97ed5b6bd7684d38c1307849d353904da06c611494d69aa755f2e3d32'],
  [281, 369, '9626f37fa4d80da391cbbeef47b5885bfce71408971b2151437dad094a86c70c'],
];
const pinned = ranges.map(([first, last, sha]) => {
  const segment = source.slice(first - 1, last).join('\n');
  if (createHash('sha256').update(segment).digest('hex') !== sha) {
    throw new Error('Lair 5f14b25b source mismatch at lines ' + first + '–' + last);
  }
  return segment;
});
const bridge = [
  "const APP_MCP_SERVER = 'lair_app';",
  "const ENGINE_TEXT = { claudeDenials: {} };",
  "const engineText = () => ({ stopped: 'stopped', unsupportedMethod: m => m });",
  "const wire = k => k;",
  "class WireError extends Error {}",
].join('\n');
const moduleText = [
  bridge, pinned[0], pinned[1], 'export class Connection {', pinned[2], pinned[3], '}',
  'export { object, text, APP_MCP_SERVER, WireError };',
].join('\n');
const { Connection, object, text, MAX_LINE, APP_MCP_SERVER, WireError } = await import(
  'data:text/javascript;base64,' + Buffer.from(stripTypeScriptTypes(moduleText) +
    '\n//# sourceURL=claude-connection-5f14b25b.mjs').toString('base64')
);

const string = value => text(value) ?? '';
function judge(c) {
  const events = [];
  const emit = value => events.push(value);
  const host = Object.assign(new Connection(), {
    buffer: '', closing: !!c.closing, didClose: !!c.closed, broken: !!c.broken,
    lostError: c.lost ? new Error('lost') : undefined,
    child: { exitCode: c.exited ? 0 : null, signalCode: c.signalled ? 'SIGTERM' : null },
    sink: c.sink ? { line: () => emit('Forward') } : undefined,
    sdkTools: c.sdk ? [] : undefined,
    controls: { take: id => c.pending && id === 'pending' ? {
      resolve: () => emit('Resolve'), reject: () => emit('Reject'),
    } : undefined },
    fatal(error) {
      if (!(error instanceof WireError)) throw error;
      emit('Limit');
      this.closing = true;
    },
    write(message) {
      const response = message.response;
      if (response.subtype === 'error') return emit('Unsupported');
      if (response.response.behavior === 'deny') return emit('Deny');
      const rpc = response.response.mcp_response;
      if (rpc.error?.code === -32601) return emit('Unsupported');
      if (rpc.result.isError) return emit('Deny');
      if (rpc.result.serverInfo) return emit('Initialize');
      if (rpc.result.tools) return emit('ToolsList');
      if (rpc.id === 0 && Object.keys(rpc.result).length === 0) return emit('Empty');
      throw new Error('Unexpected reply ' + JSON.stringify(rpc));
    },
  });
  switch (c.op) {
    case 'frame': {
      let seen = 0;
      host.readLine = function (line) {
        events.push('Line', line);
        Connection.prototype.readLine.call(this, line);
        seen += 1;
        if (seen === c.stop) this.closing = true;
      };
      // Protocol side effects belong to the separate classification cases.
      host.controlRequest = () => {};
      for (const chunk of c.chunks) host.onData(chunk);
      if (c.flush) { host.flush(); host.flush(); }
      return [[c.op, !!c.closing, c.stop, c.flush, c.chunks.length, ...c.chunks], [...events, 'Tail', host.buffer]];
    }
    case 'line': {
      const facts = [c.op, 'Ignore'];
      if (c.raw.trim()) {
        if (Buffer.byteLength(c.raw) > MAX_LINE) facts[1] = 'Limit';
        else {
          let message;
          try { message = object(JSON.parse(c.raw)); } catch {}
          if (message) {
            const response = object(message.response);
            facts.splice(1, 1, 'Classify', string(message.type),
              string(message.type === 'control_response' ? response?.subtype : message.subtype),
              !!c.pending && response?.request_id === 'pending', !!c.sink);
          }
        }
      }
      host.controlRequest = () => emit('Request');
      try { host.readLine(c.raw); } catch (error) {
        if (!(error instanceof WireError)) throw error;
        emit('Limit');
      }
      if (host.initMessage) events.unshift('Init');
      return [facts, [events.join('And') || 'Ignore']];
    }
    case 'request': {
      const request = object(c.message.request);
      host.mcp = () => emit('Mcp');
      host.controlRequest(c.message);
      return [[c.op, string(c.message.request_id).length, !!request, string(request?.subtype),
        !!c.sdk, request?.server_name === APP_MCP_SERVER, !!c.sink], [events[0] ?? 'Ignore']];
    }
    case 'mcp': {
      const message = object(c.message);
      host.mcp('request', message, {});
      return [[c.op, string(message?.method), message?.id != null, !!c.sink, !!c.closing, !!c.closed],
        [events[0] ?? 'Ignore']];
    }
    case 'reuse':
      return [[c.op, ...['closed', 'closing', 'broken', 'lost', 'sink', 'exited', 'signalled'].map(k => !!c[k])],
        [String(host.reusable())]];
    default: throw new Error('Unknown case ' + c.op);
  }
}
const cases = JSON.parse(readFileSync(casesFile, 'utf8'));
process.stdout.write(JSON.stringify(cases.map(judge)));
