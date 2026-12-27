// SPDX-License-Identifier: AGPL-3.0-only
// Deterministic conversion of the supplied artwork; no generative image model.
import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';
import { createRequire } from 'node:module';

const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '../..');
const require = createRequire(path.join(root, 'build/icon-tools/package.json'));
const { Resvg } = require('@resvg/resvg-js');
const sharp = require('sharp');
const source = await fs.readFile(path.join(root, 'app/design/icon/icon.svg'), 'utf8');
if (/<(?:script|foreignObject|image)\b|(?:href|onload)\s*=/i.test(source)) throw new Error('Icon source must be self-contained SVG artwork.');
let artwork = source.replace(/^[\s\S]*?<svg\b[^>]*>/, '').replace(/<\/svg>\s*$/, '');
const background = /<rect\s+width="2048"\s+height="2048"\s+fill="#FFFFFF"\s*\/>/;
if (!background.test(artwork)) throw new Error('Expected the original white background layer.');
artwork = artwork.replace(background, '');
const svg = (body, viewBox = '0 0 2048 2048') => `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${viewBox}">${body}</svg>`;
const render = (body, size, viewBox) => new Resvg(svg(body, viewBox), { fitTo: { mode: 'width', value: size } }).render().asPng();
const raw = await sharp(render(artwork, 2048)).ensureAlpha().raw().toBuffer();
let left = 2048, top = 2048, right = 0, bottom = 0;
for (let y = 0; y < 2048; y++) for (let x = 0; x < 2048; x++) {
    if (raw[(y * 2048 + x) * 4 + 3] > 1) {
        left = Math.min(left, x); top = Math.min(top, y); right = Math.max(right, x); bottom = Math.max(bottom, y);
    }
}
const cx = (left + right) / 2, cy = (top + bottom) / 2;
let radius = 0;
for (let y = top; y <= bottom; y++) for (let x = left; x <= right; x++) {
    if (raw[(y * 2048 + x) * 4 + 3] > 1) radius = Math.max(radius, Math.hypot(x - cx, y - cy));
}
// Keep the entire design inside a 64 dp circle, within the 66 dp safe zone.
const scale = 32 / (radius + 2);
const transform = `translate(54 54) scale(${scale}) translate(${-cx} ${-cy})`;
const foregroundBody = `<g transform="${transform}">${artwork}</g>`;
const monochromeArtwork = artwork.replace(/\b(fill|stroke)="([^"]+)"/g, (attribute, name, color) => {
    if (color === 'none') return attribute;
    const channels = /^#[0-9a-f]{6}$/i.test(color) ? [1, 3, 5].map(offset => Number.parseInt(color.slice(offset, offset + 2), 16)) : [];
    const isHighlight = channels.length && channels.every(channel => channel >= 240);
    return `${name}="${isHighlight ? '#FFFFFF' : '#000000'}"`;
});
const monochromeBody = `<g transform="${transform}">${monochromeArtwork}</g>`;
const densities = [['mdpi', 1], ['hdpi', 1.5], ['xhdpi', 2], ['xxhdpi', 3], ['xxxhdpi', 4]];
const sizes = [];
for (const [density, factor] of densities) {
    const layerSize = 108 * factor, legacySize = 48 * factor;
    const directory = path.join(root, 'app/res', `mipmap-${density}`);
    await fs.mkdir(directory, { recursive: true });
    const foreground = render(foregroundBody, layerSize, '0 0 108 108');
    await fs.writeFile(path.join(directory, 'ic_launcher_foreground.png'), foreground);
    const monoRaw = await sharp(render(monochromeBody, layerSize, '0 0 108 108')).ensureAlpha().raw().toBuffer();
    for (let i = 0; i < monoRaw.length; i += 4) {
        monoRaw[i + 3] = Math.round(monoRaw[i + 3] * (255 - monoRaw[i]) / 255);
        monoRaw[i] = monoRaw[i + 1] = monoRaw[i + 2] = 255;
    }
    await sharp(monoRaw, { raw: { width: layerSize, height: layerSize, channels: 4 } }).png().toFile(path.join(directory, 'ic_launcher_monochrome.png'));
    const legacy = await sharp(foreground).extract({ left: 18 * factor, top: 18 * factor, width: 72 * factor, height: 72 * factor }).resize(legacySize, legacySize).flatten({ background: '#FFFFFF' }).png().toBuffer();
    await fs.writeFile(path.join(directory, 'ic_launcher.png'), legacy);
    const circle = Buffer.from(`<svg width="${legacySize}" height="${legacySize}"><circle cx="${legacySize / 2}" cy="${legacySize / 2}" r="${legacySize / 2}" fill="white"/></svg>`);
    await sharp(legacy).ensureAlpha().composite([{ input: circle, blend: 'dest-in' }]).png().toFile(path.join(directory, 'ic_launcher_round.png'));
    const alpha = await sharp(foreground).ensureAlpha().raw().toBuffer();
    for (let y = 0; y < layerSize; y++) for (let x = 0; x < layerSize; x++) {
        if (alpha[(y * layerSize + x) * 4 + 3] > 8 && Math.hypot((x + 0.5) / factor - 54, (y + 0.5) / factor - 54) > 33) throw new Error(`Art exceeds safe zone: ${density}`);
    }
    sizes.push({ density, layer: layerSize, legacy: legacySize });
}
const previewDirectory = path.join(root, 'build/reports/icons');
await fs.mkdir(previewDirectory, { recursive: true });
await fs.writeFile(path.join(previewDirectory, 'original.png'), render(source.replace(/^[\s\S]*?<svg\b[^>]*>/, '').replace(/<\/svg>\s*$/, ''), 512));
const large = render(foregroundBody, 864, '0 0 108 108');
const visible = await sharp(large).extract({ left: 144, top: 144, width: 576, height: 576 }).resize(192, 192).flatten({ background: '#FFFFFF' }).png().toBuffer();
const masks = [
    '<circle cx="96" cy="96" r="96" fill="white"/>',
    '<rect width="192" height="192" rx="42" fill="white"/>',
    '<rect width="192" height="192" fill="white"/>',
];
const previews = [];
for (const mask of masks) previews.push(await sharp(visible).ensureAlpha().composite([{ input: Buffer.from(`<svg width="192" height="192">${mask}</svg>`), blend: 'dest-in' }]).png().toBuffer());
const mono = await fs.readFile(path.join(root, 'app/res/mipmap-xxxhdpi/ic_launcher_monochrome.png'));
const monoPreviewRaw = await sharp(mono).extract({ left: 72, top: 72, width: 288, height: 288 }).resize(192, 192).ensureAlpha().raw().toBuffer();
for (let i = 0; i < monoPreviewRaw.length; i += 4) { monoPreviewRaw[i] = 38; monoPreviewRaw[i + 1] = 58; monoPreviewRaw[i + 2] = 88; }
const monoVisible = await sharp(monoPreviewRaw, { raw: { width: 192, height: 192, channels: 4 } }).png().toBuffer();
previews.push(await sharp({ create: { width: 192, height: 192, channels: 4, background: '#D5E5FF' } }).composite([{ input: monoVisible }, { input: Buffer.from(`<svg width="192" height="192">${masks[0]}</svg>`), blend: 'dest-in' }]).png().toBuffer());
await sharp({ create: { width: 928, height: 240, channels: 4, background: '#ECECF2' } }).composite(previews.map((input, index) => ({ input, left: 24 + index * 232, top: 24 }))).png().toFile(path.join(previewDirectory, 'adaptive-previews.png'));
await sharp(large).extract({ left: 144, top: 144, width: 576, height: 576 }).resize(512, 512).flatten({ background: '#FFFFFF' }).png().toFile(path.join(root, 'app/design/icon/store-512.png'));
await fs.writeFile(path.join(previewDirectory, 'validation.json'), JSON.stringify({ sourceBounds: { left, top, right, bottom }, safeRadiusDp: 32, sizes }, null, 2) + '\n');
console.log('Generated five icon densities, legacy/round assets, adaptive foreground, monochrome, and 512px artwork.');
