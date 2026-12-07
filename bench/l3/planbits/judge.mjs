import { readFileSync } from 'node:fs';
import { pathToFileURL } from 'node:url';

const { evaluate } = await import(pathToFileURL(process.argv[2]).href);
for (const row of JSON.parse(readFileSync(process.argv[3], 'utf8'))) {
    console.log(evaluate(row));
}
