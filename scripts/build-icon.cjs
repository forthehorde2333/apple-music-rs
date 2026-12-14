'use strict';
// 从红底 Apple Music 图标生成多尺寸 ICO 与裸 RGBA。
// 不引第三方依赖：手写 PNG 解码（调色板类型 3）与编码（RGBA 类型 6）。
const fs = require('node:fs');
const path = require('node:path');
const zlib = require('node:zlib');

const ROOT = path.resolve(__dirname, '..');
// 源图默认从仓库内的 assets/icon-source/ 读；可用 ICON_SRC 环境变量覆盖。
const ICON_SRC = process.env.ICON_SRC
  ? path.resolve(process.env.ICON_SRC)
  : path.join(ROOT, 'assets', 'icon-source');
const SRC180 = path.join(ICON_SRC, 'favicon-180.png');
const SRC32 = path.join(ICON_SRC, 'favicon-32.png');
const OUT_ICO = path.join(ROOT, 'assets', 'app.ico');
const OUT_RGBA = path.join(ROOT, 'assets', 'app-32.rgba');
const SIZES = [16, 24, 32, 48, 256];

function readPng(file) {
  const buf = fs.readFileSync(file);
  if (buf.readUInt32BE(0) !== 0x89504e47) throw new Error('不是 PNG: ' + file);
  let off = 8;
  let w = 0, h = 0, depth = 0, colorType = 0;
  const idat = [];
  let palette = null;
  let trns = null;
  while (off < buf.length) {
    const len = buf.readUInt32BE(off);
    const type = buf.toString('ascii', off + 4, off + 8);
    const data = buf.subarray(off + 8, off + 8 + len);
    if (type === 'IHDR') {
      w = data.readUInt32BE(0); h = data.readUInt32BE(4);
      depth = data[8]; colorType = data[9];
    } else if (type === 'PLTE') {
      palette = data;
    } else if (type === 'tRNS') {
      trns = data;
    } else if (type === 'IDAT') {
      idat.push(data);
    } else if (type === 'IEND') {
      break;
    }
    off += 12 + len;
  }
  if (depth !== 8) throw new Error('只支持 8 位深度，实际 ' + depth);
  const raw = zlib.inflateSync(Buffer.concat(idat));
  const channels = colorType === 6 ? 4 : colorType === 2 ? 3 : colorType === 3 ? 1 : 0;
  if (!channels) throw new Error('不支持的颜色类型 ' + colorType);
  const stride = w * channels;
  const out = Buffer.alloc(w * h * 4);
  const prev = Buffer.alloc(stride);
  const cur = Buffer.alloc(stride);
  let pos = 0;
  for (let y = 0; y < h; y++) {
    const filter = raw[pos++];
    raw.copy(cur, 0, pos, pos + stride);
    pos += stride;
    unfilter(filter, cur, prev, channels);
    for (let x = 0; x < w; x++) {
      const si = x * channels;
      const di = (y * w + x) * 4;
      if (colorType === 3) {
        const idx = cur[si];
        out[di] = palette[idx * 3];
        out[di + 1] = palette[idx * 3 + 1];
        out[di + 2] = palette[idx * 3 + 2];
        out[di + 3] = trns && idx < trns.length ? trns[idx] : 255;
      } else if (colorType === 6) {
        out[di] = cur[si]; out[di+1] = cur[si+1]; out[di+2] = cur[si+2]; out[di+3] = cur[si+3];
      } else {
        out[di] = cur[si]; out[di+1] = cur[si+1]; out[di+2] = cur[si+2]; out[di+3] = 255;
      }
    }
    cur.copy(prev);
  }
  return { w, h, rgba: out };
}

function unfilter(filter, cur, prev, bpp) {
  const n = cur.length;
  if (filter === 0) return;
  if (filter === 1) { for (let i = bpp; i < n; i++) cur[i] = (cur[i] + cur[i - bpp]) & 255; return; }
  if (filter === 2) { for (let i = 0; i < n; i++) cur[i] = (cur[i] + prev[i]) & 255; return; }
  if (filter === 3) {
    for (let i = 0; i < n; i++) {
      const a = i >= bpp ? cur[i - bpp] : 0;
      cur[i] = (cur[i] + ((a + prev[i]) >> 1)) & 255;
    }
    return;
  }
  if (filter === 4) {
    for (let i = 0; i < n; i++) {
      const a = i >= bpp ? cur[i - bpp] : 0;
      const b = prev[i];
      const c = i >= bpp ? prev[i - bpp] : 0;
      const p = a + b - c;
      const pa = Math.abs(p - a), pb = Math.abs(p - b), pc = Math.abs(p - c);
      const pr = (pa <= pb && pa <= pc) ? a : (pb <= pc ? b : c);
      cur[i] = (cur[i] + pr) & 255;
    }
    return;
  }
  throw new Error('未知 filter ' + filter);
}

function resize(src, sw, sh, dw, dh) {
  const out = Buffer.alloc(dw * dh * 4);
  const xr = sw / dw, yr = sh / dh;
  for (let y = 0; y < dh; y++) {
    const sy = Math.min(sh - 1, Math.max(0, (y + 0.5) * yr - 0.5));
    const y0 = Math.floor(sy), y1 = Math.min(sh - 1, y0 + 1), wy = sy - y0;
    for (let x = 0; x < dw; x++) {
      const sx = Math.min(sw - 1, Math.max(0, (x + 0.5) * xr - 0.5));
      const x0 = Math.floor(sx), x1 = Math.min(sw - 1, x0 + 1), wx = sx - x0;
      const di = (y * dw + x) * 4;
      for (let c = 0; c < 4; c++) {
        const p00 = src[(y0 * sw + x0) * 4 + c];
        const p01 = src[(y0 * sw + x1) * 4 + c];
        const p10 = src[(y1 * sw + x0) * 4 + c];
        const p11 = src[(y1 * sw + x1) * 4 + c];
        const top = p00 + (p01 - p00) * wx;
        const bot = p10 + (p11 - p10) * wx;
        out[di + c] = Math.round(top + (bot - top) * wy);
      }
    }
  }
  return out;
}

function writePng(w, h, rgba) {
  const stride = w * 4;
  const raw = Buffer.alloc((stride + 1) * h);
  for (let y = 0; y < h; y++) {
    raw[y * (stride + 1)] = 0;
    rgba.copy(raw, y * (stride + 1) + 1, y * stride, (y + 1) * stride);
  }
  const idat = zlib.deflateSync(raw, { level: 9 });
  const chunks = [];
  const sig = Buffer.from([0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a]);
  chunks.push(sig);
  const ihdr = Buffer.alloc(13);
  ihdr.writeUInt32BE(w, 0); ihdr.writeUInt32BE(h, 4);
  ihdr[8] = 8; ihdr[9] = 6; ihdr[10] = 0; ihdr[11] = 0; ihdr[12] = 0;
  chunks.push(chunk('IHDR', ihdr));
  chunks.push(chunk('IDAT', idat));
  chunks.push(chunk('IEND', Buffer.alloc(0)));
  return Buffer.concat(chunks);
}

function chunk(type, data) {
  const len = Buffer.alloc(4);
  len.writeUInt32BE(data.length, 0);
  const td = Buffer.concat([Buffer.from(type, 'ascii'), data]);
  const crc = Buffer.alloc(4);
  crc.writeUInt32BE(crc32(td) >>> 0, 0);
  return Buffer.concat([len, td, crc]);
}

const CRC_TABLE = (() => {
  const t = new Uint32Array(256);
  for (let n = 0; n < 256; n++) {
    let c = n;
    for (let k = 0; k < 8; k++) c = c & 1 ? 0xedb88320 ^ (c >>> 1) : c >>> 1;
    t[n] = c >>> 0;
  }
  return t;
})();

function crc32(buf) {
  let c = 0xffffffff;
  for (let i = 0; i < buf.length; i++) c = CRC_TABLE[(c ^ buf[i]) & 255] ^ (c >>> 8);
  return (c ^ 0xffffffff) >>> 0;
}

function buildIco(entries) {
  const count = entries.length;
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(count, 4);
  const dir = Buffer.alloc(16 * count);
  let offset = 6 + 16 * count;
  entries.forEach((e, i) => {
    const b = i * 16;
    dir[b] = e.size >= 256 ? 0 : e.size;
    dir[b + 1] = e.size >= 256 ? 0 : e.size;
    dir[b + 2] = 0;
    dir[b + 3] = 0;
    dir.writeUInt16LE(1, b + 4);
    dir.writeUInt16LE(32, b + 6);
    dir.writeUInt32LE(e.png.length, b + 8);
    dir.writeUInt32LE(offset, b + 12);
    offset += e.png.length;
  });
  return Buffer.concat([header, dir, ...entries.map((e) => e.png)]);
}

function main() {
  console.log('读取 180x180:', SRC180);
  const big = readPng(SRC180);
  console.log('读取 32x32:', SRC32);
  const small = readPng(SRC32);

  // 源图尺寸必须与预期严格一致。
  // 若 favicon-32.png 被换成别的尺寸，app-32.rgba 的长度会错，
  // 而 Rust 侧 TRAY_ICON_SIZE / APP_ICON_SIZE 硬编码 32，
  // Icon::from_rgba 会返回 BadIcon 导致启动崩溃（window.rs:22 是致命错误）。
  if (small.w !== 32 || small.h !== 32) {
    throw new Error(
      'favicon-32.png 必须是 32x32，实际 ' + small.w + 'x' + small.h
    );
  }
  if (big.w !== 180 || big.h !== 180) {
    throw new Error(
      'favicon-180.png 必须是 180x180，实际 ' + big.w + 'x' + big.h
    );
  }

  const entries = [];
  for (const size of SIZES) {
    let rgba;
    if (size === 32) {
      rgba = small.rgba;
    } else {
      rgba = resize(big.rgba, big.w, big.h, size, size);
    }
    const png = writePng(size, size, rgba);
    entries.push({ size, png });
    console.log('  生成 ' + size + 'x' + size + ' (' + png.length + ' 字节)');
    if (size === 32) {
      fs.writeFileSync(OUT_RGBA, rgba);
      console.log('  写入 RGBA: ' + OUT_RGBA + ' (' + rgba.length + ' 字节)');
    }
  }
  const ico = buildIco(entries);
  fs.writeFileSync(OUT_ICO, ico);
  console.log('写入 ICO: ' + OUT_ICO + ' (' + ico.length + ' 字节)');
}

main();
