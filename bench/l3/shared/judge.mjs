// LMAP-H output judge. Usage: node judge.mjs <lair copy dir> <cases.json> -> one expected line per case on stdout.
// answer-detail.ts and i18n/core.ts run as written (Node strips the types). targets.ts validRef pulls in fs and image
// code, so its rule is transcribed from targets.ts:30-31 (657ef63e); the two regexes and THEME_TARGET_KINDS are read
// from the copied theme-values.ts:24-25 and theme-catalog.ts:109 text, not retyped.
import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';
import { join } from 'node:path';

const [lair, casesPath] = process.argv.slice(2);
const { ANSWER_DETAILS } = await import(pathToFileURL(join(lair, 'src/shared/requests/answer-detail.ts')).href);
const { isUiLanguageSetting, resolveUiLanguage, uiLocale } = await import(pathToFileURL(join(lair, 'src/shared/i18n/core.ts')).href);

const values = readFileSync(join(lair, 'src/logic/theme-values.ts'), 'utf8');
const regexOf = name => {
  const m = values.match(new RegExp(`^const ${name} = /(.+)/;$`, 'm'));
  if (!m) throw new Error(`no ${name} in theme-values.ts`);
  return new RegExp(m[1]);
};
const HOST = regexOf('HOST');
const TARGET_ID = regexOf('TARGET_ID');
const catalog = readFileSync(join(lair, 'src/shared/theme-catalog.ts'), 'utf8');
const kindsLine = catalog.match(/^export const THEME_TARGET_KINDS = (\[.*\]) as const;$/m);
if (!kindsLine) throw new Error('no THEME_TARGET_KINDS in theme-catalog.ts');
const THEME_TARGET_KINDS = JSON.parse(kindsLine[1].replaceAll("'", '"'));
// theme-values.ts:26-27
const isTargetHost = value => typeof value === 'string' && HOST.test(value);
const isTargetRef = value => typeof value === 'string' && TARGET_ID.test(value);
// targets.ts:30-31
const validRef = req => isTargetHost(req.host) && isTargetRef(req.id) && THEME_TARGET_KINDS.includes(req.kind);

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
