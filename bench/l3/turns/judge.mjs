// LMAP-M output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one `<ts>|<spec>` line per case on stdout.
// The four Lair modules run as written (Node strips the types). run.py's lair copy stubs turn-outcome.ts's i18n import
// (only finishedState uses it), inlines delegation-time.ts's three constants from shared/contracts.ts, and lifts the
// private `limitFor` line of cli/lair.ts into cli/limit-for.ts over the real shared/cli-door.ts. No known differences:
// the spec column equals the TS column.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = f => import(pathToFileURL(join(lair, f)).href);
const { activityOutcome } = await load('src/shared/turn-outcome.ts');
const { sameSendCancelTarget } = await load('src/logic/send-cancel.ts');
const { delegationLongSeconds } = await load('src/logic/delegation-time.ts');
const { limitFor } = await load('src/cli/limit-for.ts');
const { freeBoardSpot } = await load('src/logic/board-spot.ts');

function one(c) {
  switch (c.p) {
    case 'A': {
      const a = { kind: c.kind, status: c.status };
      if (c.exit !== null) a.exitCode = c.exit;
      if (c.exempt !== null) a.searchExempt = c.exempt;
      return activityOutcome(a);
    }
    case 'S': {
      const side = (present, turn, has, steer) => {
        if (!present) return undefined;
        const v = { turnId: turn };
        if (has) v.steerId = steer;
        return v;
      };
      return sameSendCancelTarget(side(c.ap, c.at, c.ah, c.as), side(c.bp, c.bt, c.bh, c.bs)) ? '1' : '0';
    }
    case 'D': {
      const item = { mode: c.mode };
      if (c.t !== null) item.timeoutMinutes = c.t;
      return String(delegationLongSeconds(item));
    }
    case 'L': return String(limitFor(c.wait));
    case 'B': {
      const s = freeBoardSpot(c.cards.map(([x, y, w, h]) => ({ x, y, w, h })), c.w, c.h, c.limit);
      return `${s.x},${s.y}`;
    }
  }
  throw new Error('bad case');
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => { const v = one(c); return `${v}|${v}`; }).join('\n') + '\n');
