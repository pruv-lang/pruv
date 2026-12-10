// LMAP-H / LMAP-AAD output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case.
// answer-detail.ts and i18n/core.ts run as written (Node strips the types). target-ref.ts is written by run.py from the
// hash-checked lines of theme-values.ts (24-27), theme-catalog.ts (132) and targets.ts (28-29), and runs as written.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const load = path => import(pathToFileURL(join(lair, path)).href);
const { ANSWER_DETAILS } = await load('src/shared/requests/answer-detail.ts');
const { isUiLanguageSetting, resolveUiLanguage, uiLocale } = await load('src/shared/i18n/core.ts');
const { isTargetHost, isTargetRef, THEME_TARGET_KINDS, validRef } = await load('target-ref.ts');

const out = [];
for (const c of JSON.parse(readFileSync(casesPath, 'utf8'))) {
  if (c.p === 'A') out.push(ANSWER_DETAILS.includes(c.v) ? c.v : 'none');
  // AnswerDetailFields: a missing answerDetail is simple (answer-detail.ts:13 comment).
  else if (c.p === 'F') out.push(c.v ?? 'simple');
  else if (c.p === 'S') out.push(isUiLanguageSetting(c.v) ? c.v : 'none');
  else if (c.p === 'L') {
    const lang = resolveUiLanguage(c.setting ?? undefined, c.list ?? undefined);
    out.push(`${lang} ${uiLocale(lang)}`);
  } else if (c.p === 'T') {
    const bit = b => (b ? '1' : '0');
    out.push([isTargetHost(c.host), isTargetRef(c.id), THEME_TARGET_KINDS.includes(c.kind), validRef(c)].map(bit).join(''));
  } else throw new Error(`bad case ${c.p}`);
}
process.stdout.write(out.join('\n') + '\n');
