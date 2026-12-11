import { readFileSync } from 'node:fs';
import { runInNewContext } from 'node:vm';

const { source, cases } = JSON.parse(readFileSync(0, 'utf8'));
const uploadRatio = runInNewContext(`${source}\nuploadRatio`, {}, { filename: 'attach-upload.ts:58' });
const bytes = Buffer.alloc(8);
const results = cases.map(([size, sent, done]) => {
    if (!Number.isSafeInteger(size) || size < 0 ||
        !Number.isSafeInteger(sent) || sent < 0 || typeof done !== 'boolean') {
        throw new Error('Expected safe nonnegative byte counts and a boolean');
    }
    bytes.writeDoubleBE(uploadRatio({ file: { size }, sent, done }));
    return bytes.toString('hex');
});
process.stdout.write(results.join('\n') + '\n');
