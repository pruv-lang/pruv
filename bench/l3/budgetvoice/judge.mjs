// Run the exact TypeScript and the ISO-only specification on the same cases.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [sourceDir, casesPath] = process.argv.slice(2);
const load = file => import(pathToFileURL(join(sourceDir, file)).href);
const source = await load('lair.ts');
const spec = await load('spec.ts');
const hex = text => Buffer.from(text, 'utf8').toString('hex') || '-';
const lang = value => value === 0 ? 'ko' : 'en';
const code = value => value === 'ko' ? 0 : 1;
const kinds = ['time', 'delegations', 'commands', 'reviews', 'checks', 'tools', 'failures', 'retries'];
const items = ['codeSkipped', 'tableSkipped', 'link', 'image', 'askNotice', 'failNotice', 'sample'];

function one(m, [op, ...args]) {
  switch (op) {
    case 'parts':
    case 'minutes': {
      const [full, unlimited, activeMs, now, present, since, delegations, commands, reviews,
        checks, tools, failures, retries, timeMinutes, ld, lc, lr, lk] = args;
      const budget = {
        unlimited: Boolean(unlimited),
        activeSince: present ? since : undefined,
        used: { activeMs, delegations, commands, reviews, checks, tools, failures, retries },
        limits: { timeMinutes, delegations: ld, commands: lc, reviews: lr, checks: lk },
      };
      if (op === 'minutes') return m.budgetShownMinutes(budget, now);
      const {parts, hints} = m.budgetDisplayParts(budget, Boolean(full), now);
      const row = ({kind, used, limit}, hint) =>
        [kinds.indexOf(kind), used, Number(limit !== undefined), limit ?? 0, hint];
      return [...parts.flatMap(p => row(p, 0)), ...hints.flatMap(p => row(p, 1))].join(',');
    }
    case 'default': return m.budgetDefaultSize(args[0] ? {defaultUnlimited: Boolean(args[1])} : undefined) === 'unlimited' ? 0 : 1;
    case 'text': return code(m.speechLangOfText(args[0]));
    case 'ui':
      m.setUi(lang(args[0]));
      return code(m.speechLangOfUi());
    case 'notice':
      m.setUi(lang(args[0]));
      return code(m.speechLangForNotice(args[1]));
    case 'setting':
      m.setUi(lang(args[0]));
      return code(m.speechLangOfSetting(args[1] ? args[2] : undefined));
    case 'speech': return hex(m.speechText(lang(args[0]))[items[args[1]]]);
    case 'hint': return hex(m.speechText(lang(args[0])).hint(args[1]));
    case 'probe': return hex(m.KO_VOICE_PROBE);
    default: throw new Error('Unknown operation ' + op);
  }
}

const cases = JSON.parse(readFileSync(casesPath, 'utf8'));
process.stdout.write(cases.map(c => one(source, c) + '\t' + one(spec, c) + '\n').join(''));
