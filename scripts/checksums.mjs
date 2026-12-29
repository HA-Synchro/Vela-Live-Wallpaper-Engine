// Write SHA256SUMS.txt for release files.
// Usage: node scripts/checksums.mjs <output-dir> <file> [file...]
// Each line: <64 hex sha256>  <file name>

import { createHash } from 'node:crypto';
import { readFileSync, writeFileSync } from 'node:fs';
import { basename, join } from 'node:path';

const [outDir, ...files] = process.argv.slice(2);
if (!outDir || files.length === 0) {
  console.error('Usage: node scripts/checksums.mjs <output-dir> <file> [file...]');
  process.exit(1);
}

const lines = [];
for (const file of files) {
  const data = readFileSync(file);
  const hash = createHash('sha256').update(data).digest('hex');
  lines.push(`${hash}  ${basename(file)}`);
  console.log(`${hash}  ${basename(file)}`);
}
const target = join(outDir, 'SHA256SUMS.txt');
writeFileSync(target, `${lines.join('\n')}\n`, 'utf8');
console.log(`[checksums] wrote ${target}`);
