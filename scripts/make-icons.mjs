// Generate Vela's app icons with no third-party tools.
// Writes src-tauri/icons/{32x32.png,128x128.png,128x128@2x.png,icon.png,icon.ico}.
import { deflateSync } from 'node:zlib';
import { mkdirSync, writeFileSync } from 'node:fs';
import { join, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';

const repoRoot = join(dirname(fileURLToPath(import.meta.url)), '..');
const outDir = join(repoRoot, 'src-tauri', 'icons');
mkdirSync(outDir, { recursive: true });

const CRC_TABLE = (() => {
  const table = new Uint32Array(256);
  for (let n = 0; n < 256; n += 1) {
    let c = n;
    for (let k = 0; k < 8; k += 1) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    table[n] = c >>> 0;
  }
  return table;
})();

function crc32(buffer) {
  let crc = 0xffffffff;
  for (let i = 0; i < buffer.length; i += 1) crc = CRC_TABLE[(crc ^ buffer[i]) & 0xff] ^ (crc >>> 8);
  return (crc ^ 0xffffffff) >>> 0;
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length, 0);
  const typeBuf = Buffer.from(type, 'ascii');
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(Buffer.concat([typeBuf, data])), 0);
  return Buffer.concat([length, typeBuf, data, crc]);
}

function encodePng(size, pixels) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y += 1) {
    raw[y * (size * 4 + 1)] = 0;
    pixels.copy(raw, y * (size * 4 + 1) + 1, y * size * 4, (y + 1) * size * 4);
  }
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(size, 0);
  ihdr.writeUInt32BE(size, 4);
  ihdr[8] = 8; // bit depth
  ihdr[9] = 6; // RGBA
  const signature = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  return Buffer.concat([
    signature,
    chunk('IHDR', ihdr),
    chunk('IDAT', deflateSync(raw, { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

function mix(a, b, t) {
  return [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t, a[2] + (b[2] - a[2]) * t];
}

function distToSegment(px, py, ax, ay, bx, by) {
  const dx = bx - ax;
  const dy = by - ay;
  const lengthSq = dx * dx + dy * dy || 1;
  let t = ((px - ax) * dx + (py - ay) * dy) / lengthSq;
  t = Math.max(0, Math.min(1, t));
  const cx = ax + t * dx;
  const cy = ay + t * dy;
  return Math.hypot(px - cx, py - cy);
}

const VIOLET = [0x7c, 0x6c, 0xff];
const CYAN = [0x55, 0xd6, 0xc2];
const PAPER = [0xf6, 0xf2, 0xea];

function renderIcon(size) {
  const pixels = Buffer.alloc(size * size * 4);
  const radius = size * 0.22;
  const strokeWidth = size * 0.062;

  // V shape in normalized coordinates.
  const vTopLeft = [0.30, 0.28];
  const vTopRight = [0.70, 0.28];
  const vBottom = [0.5, 0.76];

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const u = (x + 0.5) / size;
      const v = (y + 0.5) / size;

      // Rounded-rectangle coverage with 1px soft edge.
      const dx = Math.abs(u - 0.5) * size;
      const dy = Math.abs(v - 0.5) * size;
      const half = size / 2;
      const qx = Math.max(dx - (half - radius), 0);
      const qy = Math.max(dy - (half - radius), 0);
      const cornerDist = Math.hypot(qx, qy) - radius;
      const coverage = Math.max(0, Math.min(1, 0.5 - cornerDist));
      if (coverage <= 0) continue;

      let color = mix(VIOLET, [0x4d, 0x8d, 0xff], Math.min(1, (u + v) * 0.7));
      color = mix(color, CYAN, Math.max(0, Math.min(1, (u * 0.6 + v * 0.9) - 0.55)));

      const dLeft = distToSegment(u, v, vTopLeft[0], vTopLeft[1], vBottom[0], vBottom[1] - strokeWidth / size * 0.4);
      const dRight = distToSegment(u, v, vTopRight[0], vTopRight[1], vBottom[0], vBottom[1] - strokeWidth / size * 0.4);
      const d = Math.min(dLeft, dRight) * size;
      const vCoverage = Math.max(0, Math.min(1, strokeWidth - d + 0.5));
      color = mix(color, PAPER, vCoverage);

      const offset = (y * size + x) * 4;
      pixels[offset] = Math.round(color[0]);
      pixels[offset + 1] = Math.round(color[1]);
      pixels[offset + 2] = Math.round(color[2]);
      pixels[offset + 3] = Math.round(255 * coverage);
    }
  }
  return encodePng(size, pixels);
}

const outputs = [
  ['32x32.png', [32]],
  ['128x128.png', [128]],
  ['128x128@2x.png', [256]],
  ['icon.png', [512]],
];

for (const [name, [size]] of outputs) {
  writeFileSync(join(outDir, name), renderIcon(size));
  console.log('wrote', name, size);
}

// ICO container with PNG entries.
const icoSizes = [16, 24, 32, 48, 64, 128, 256];
const pngs = icoSizes.map((size) => renderIcon(size));
const header = Buffer.alloc(6);
header.writeUInt16LE(0, 0);
header.writeUInt16LE(1, 2);
header.writeUInt16LE(icoSizes.length, 4);
const entries = [];
let offset = 6 + 16 * icoSizes.length;
for (let i = 0; i < icoSizes.length; i += 1) {
  const size = icoSizes[i];
  const entry = Buffer.alloc(16);
  entry[0] = size >= 256 ? 0 : size;
  entry[1] = size >= 256 ? 0 : size;
  entry[2] = 0;
  entry[3] = 0;
  entry.writeUInt16LE(1, 4);
  entry.writeUInt16LE(32, 6);
  entry.writeUInt32LE(pngs[i].length, 8);
  entry.writeUInt32LE(offset, 12);
  offset += pngs[i].length;
  entries.push(entry);
}
writeFileSync(join(outDir, 'icon.ico'), Buffer.concat([header, ...entries, ...pngs]));
console.log('wrote icon.ico', icoSizes.join(','));
