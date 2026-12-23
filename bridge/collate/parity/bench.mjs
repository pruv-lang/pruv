import { readFileSync, writeFileSync } from 'node:fs'
import { hrtime } from 'node:process'

const [lane, input, mode, output] = process.argv.slice(-4)
if (lane === 'electron' ? process.type !== 'browser' : lane !== 'node' || process.versions.electron) {
  throw new Error(`Expected ${lane}, got ${process.type ?? 'node'}`)
}
const values = readFileSync(input, 'utf8').split('\n')
const compare = new Intl.Collator('en', { numeric: Boolean(mode & 1), sensitivity: mode & 2 ? 'base' : 'variant' }).compare
const repeats = Math.floor(200000 / values.length)
let sortNs = 0, compareNs = 0, checksum = 0
for (let pass = 0; pass <= repeats; pass++) {
  const copy = values.slice()
  let start = hrtime.bigint()
  copy.sort(compare)
  const elapsed = Number(hrtime.bigint() - start)
  if (pass === 0) writeFileSync(output, copy.join('\n'))
  else sortNs += elapsed

  start = hrtime.bigint()
  let sum = 0
  for (let i = 1; i < values.length; i++) sum += Math.sign(compare(values[i - 1], values[i]))
  const duration = Number(hrtime.bigint() - start)
  if (pass !== 0) {
    compareNs += duration
    checksum += sum
  }
}
writeFileSync(output + '.time', [sortNs, compareNs, checksum].join(' '))
if (process.versions.electron) {
  const { app } = await import('electron')
  app.exit(0)
}
