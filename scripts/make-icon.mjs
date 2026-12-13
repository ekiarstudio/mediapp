// Writes the placeholder app icons: a dark square with a white letter M.
// src-tauri/icons/icon.ico holds 16, 32 and 48 pixels, for Windows;
// src-tauri/icons/icon.png is 48 pixels, which Tauri reads on macOS and
// Linux. Tauri cannot build without them; the real icon waits for the
// product name (D-006) and brand decisions. Run: node scripts/make-icon.mjs

import { mkdirSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { crc32, deflateSync } from 'node:zlib';
import { isMain } from './is-main.mjs';

const BACKGROUND = [0x2b, 0x2b, 0x33, 0xff];
const LETTER = [0xff, 0xff, 0xff, 0xff];
// The letter M on a 5 by 5 grid.
const GLYPH = ['X...X', 'XX.XX', 'X.X.X', 'X...X', 'X...X'];
const SIZES = [16, 32, 48];

function pixels(size) {
  const cell = Math.floor((size * 0.6) / GLYPH.length);
  const offset = Math.floor((size - cell * GLYPH.length) / 2);
  const rows = [];
  for (let y = 0; y < size; y += 1) {
    const row = [0]; // PNG filter type: none
    for (let x = 0; x < size; x += 1) {
      const gx = Math.floor((x - offset) / cell);
      const gy = Math.floor((y - offset) / cell);
      const inside = x >= offset && y >= offset && gx < GLYPH.length && gy < GLYPH.length;
      row.push(...(inside && GLYPH[gy][gx] === 'X' ? LETTER : BACKGROUND));
    }
    rows.push(Buffer.from(row));
  }
  return Buffer.concat(rows);
}

function chunk(type, data) {
  const length = Buffer.alloc(4);
  length.writeUInt32BE(data.length);
  const body = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(body));
  return Buffer.concat([length, body, crc]);
}

function png(size) {
  const header = Buffer.alloc(13);
  header.writeUInt32BE(size, 0);
  header.writeUInt32BE(size, 4);
  header[8] = 8; // bits per channel
  header[9] = 6; // RGBA
  return Buffer.concat([
    Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]),
    chunk('IHDR', header),
    chunk('IDAT', deflateSync(pixels(size), { level: 9 })),
    chunk('IEND', Buffer.alloc(0)),
  ]);
}

export function makeIcon() {
  const images = SIZES.map(png);
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2); // icon
  header.writeUInt16LE(images.length, 4);
  let offset = 6 + 16 * images.length;
  const entries = images.map((image, index) => {
    const entry = Buffer.alloc(16);
    entry[0] = SIZES[index];
    entry[1] = SIZES[index];
    entry.writeUInt16LE(1, 4); // colour planes
    entry.writeUInt16LE(32, 6); // bits per pixel
    entry.writeUInt32LE(image.length, 8);
    entry.writeUInt32LE(offset, 12);
    offset += image.length;
    return entry;
  });
  return Buffer.concat([header, ...entries, ...images]);
}

// The PNG icon, at the largest size of the ICO file.
export function makeIconPng() {
  return png(SIZES.at(-1));
}

export const ICON_PATH = join(import.meta.dirname, '..', 'src-tauri', 'icons', 'icon.ico');
export const ICON_PNG_PATH = join(import.meta.dirname, '..', 'src-tauri', 'icons', 'icon.png');

// Writes the file only when run as a command, so a test can import makeIcon.
if (isMain(import.meta)) {
  mkdirSync(dirname(ICON_PATH), { recursive: true });
  for (const [path, icon] of [
    [ICON_PATH, makeIcon()],
    [ICON_PNG_PATH, makeIconPng()],
  ]) {
    writeFileSync(path, icon);
    console.log(`Wrote ${path} (${icon.length} bytes).`);
  }
}
