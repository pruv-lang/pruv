// Usage: node judge.mjs <pinned source tree> <cases>
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { readFileSync } from 'node:fs';
import { stripTypeScriptTypes } from 'node:module';
import { join } from 'node:path';

const [lair, cases] = process.argv.slice(2);
const lines = readFileSync(join(lair, 'src/renderer/github-issues.ts'), 'utf8').split('\n');
assert.equal(lines.length, 516);
const ranges = [
  [20, 20, '02f115f73e3c6d50', 'const COMPOSER_MAX ='],
  [27, 29, 'c60709b7ae343b44', 'const oneLine ='],
  [35, 41, '1508fedcfe5b8aae', 'export function sameFolderPath('],
  [47, 51, 'a3fcb058f780c291', 'export function quoteBlock('],
  [57, 73, '1699e8042c412c55', 'function fitToComposer('],
  [406, 407, '8c9f65d947ae61ec', 'const REVIEW_STATES ='],
  [416, 432, '2de0f325b50ad261', 'function reviewText('],
];
const source = ranges.map(([lo, hi, hash, prefix]) => {
  assert(lines[lo - 1].startsWith(prefix), 'line ' + lo);
  const code = lines.slice(lo - 1, hi).join('\n') + '\n';
  assert.equal(createHash('sha256').update(code).digest('hex').slice(0, 16), hash, 'line ' + lo);
  return code;
}).map((code, i) => {
  if (ranges[i][0] !== 35) return code;
  assert.equal(lines[41], '}');
  return code + lines[41] + '\n';
}).join('').replace(/^export /gm, '');

function patch(code, anchor, replacement) {
  assert.equal(code.split(anchor).length, 2, anchor);
  return code.replace(anchor, () => replacement);
}
let spec = patch(source, 'flat.slice(0, max)', "flat.slice(0, max).replace(/[\\ud800-\\udbff]$/u, '')");
spec = patch(spec, 'let tail = rest.slice(rest.length - room);',
  "let tail = rest.slice(rest.length - room).replace(/^[\\udc00-\\udfff]/u, '');");
spec = patch(spec, '.toLowerCase();',
  '.replace(/[A-Z]/g, c => c.toLowerCase());');

const load = new Function('t', stripTypeScriptTypes(spec) +
  '\nreturn { COMPOSER_MAX, oneLine, clip, sameFolderPath, quoteBlock, fitToComposer, reviewState, reviewText, REVIEW_STATES };');
let translate;
const api = load((key, params) => translate(key.replace(/^workGit\.gh\./, ''), params));
const text = s => s === '-' ? '' : Buffer.from(s, 'hex').toString('utf8');
const hex = s => Buffer.from(s, 'utf8').toString('hex') || '-';
const rows = s => s === '-' ? [] : s.split(',').map(row => row.split(':'));
function quoteWords(words) {
  return (key, params) => {
    switch (key) {
      case 'quote.head': return words[0] + params.source + words[1] + params.author + words[2] + params.url + words[3];
      case 'quote.unknown': return words[4];
      case 'quote.noUrl': return words[5];
      case 'quote.notInstruction': return words[6];
      case 'quote.kind.review': return words[7];
      case 'review.outdatedParen': return words[8];
      case 'review.truncated': return words[9];
      case 'review.titleReview': return words[10] + params.state + words[11];
      case 'review.apply': return words[12];
      default: {
        const index = api.REVIEW_STATES.indexOf(key.slice('review.'.length));
        assert(index >= 0, key);
        return words[13 + index];
      }
    }
  };
}

function judge(line) {
  const [op, ...args] = line.split(' ');
  switch (op) {
    case 'M': return String(api.COMPOSER_MAX);
    case 'O': return hex(api.oneLine(text(args[0])));
    case 'C': return hex(api.clip(text(args[0]), Number(args[1])));
    case 'P': return api.sameFolderPath(...args.map(text)) ? 'T' : 'F';
    case 'Q': {
      const [h0, h1, h2, h3, source, author, unknown, url, noUrl, notice, title, kind, body] = args.map(text);
      translate = quoteWords([h0, h1, h2, h3, unknown, noUrl, notice, kind]);
      return hex(api.quoteBlock({ source, author, url, title, body, kind: 'review' }));
    }
    case 'F': {
      const [existing, body, pre, post] = args.map(text);
      translate = (key, { n }) => {
        assert.equal(key, 'quote.dropped');
        return pre + n + post;
      };
      const result = api.fitToComposer(existing, body);
      return result === null ? '!' : hex(result);
    }
    case 'S': {
      translate = key => {
        assert(key.startsWith('review.'));
        return api.REVIEW_STATES.indexOf(key.slice('review.'.length));
      };
      const code = api.reviewState(text(args[0]));
      return typeof code === 'number' ? String(code) : '-1';
    }
    case 'R': {
      const [wordList, prUrl, threadRows, commentRows, reviewRows] = args;
      translate = quoteWords(wordList.split(',').map(text));
      const picked = new Set();
      const comments = rows(commentRows).map(([author, body, url, truncated]) => ({
        author: text(author), body: text(body), url: text(url), truncated: truncated === '1',
      }));
      const nullable = s => Number(s) === -1 ? null : Number(s);
      let lo = 0;
      const threads = rows(threadRows).map(([path, line, original, outdated, end, selected], i) => {
        if (selected === '1') picked.add('t:' + i);
        const hi = Number(end);
        assert(lo <= hi && hi <= comments.length);
        const thread = {
          path: text(path), line: nullable(line), originalLine: nullable(original),
          outdated: outdated === '1', comments: comments.slice(lo, hi),
        };
        lo = hi;
        return thread;
      });
      const reviews = rows(reviewRows).map(([author, url, state, body, truncated, selected], i) => {
        if (selected === '1') picked.add('r:' + i);
        return { author: text(author), url: text(url), state: text(state),
          body: text(body), truncated: truncated === '1' };
      });
      return hex(api.reviewText({ threads, reviews }, picked, text(prUrl)));
    }
    default: throw new Error('unknown case ' + op);
  }
}

const input = readFileSync(cases, 'utf8').split('\n').filter(Boolean);
process.stdout.write(input.map(judge).join('\n') + '\n');
