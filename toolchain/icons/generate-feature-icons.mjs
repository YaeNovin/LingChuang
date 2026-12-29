import { createRequire } from 'node:module';
import { readFileSync, mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createHash } from 'node:crypto';
const root = process.cwd();
const require = createRequire(resolve(root, 'build/icon-tools/package.json'));
const { Resvg } = require('@resvg/resvg-js');
const out = resolve(root, 'app/res/drawable-nodpi');
const sources = JSON.parse(readFileSync(resolve(root, 'app/design/icons/sources.json'), 'utf8')).fluent_emoji.icons;
const sourceNames = { note: 'memo', book: 'open-book', world: 'globe-showing-europe-africa', inspiration: 'sparkles' };
mkdirSync(out, { recursive: true });
for (const name of ['note','book','world','inspiration']) {
    const svg = readFileSync(resolve(root, `app/design/icons/source/${name}.svg`));
    if (createHash('sha256').update(svg).digest('hex') !== sources.find(i => i.name === sourceNames[name])?.sha256) throw Error(`Feature source mismatch: ${name}`);
    const png = new Resvg(svg, { fitTo: { mode: 'width', value: 96 } }).render().asPng();
    writeFileSync(resolve(out, `feature_${name}.png`), png);
}
