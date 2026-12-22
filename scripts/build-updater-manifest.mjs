import { existsSync, mkdirSync, readdirSync, readFileSync, statSync, copyFileSync, writeFileSync } from 'node:fs';
import { join, basename } from 'node:path';

const [sourceDir, outputDir, tag] = process.argv.slice(2);
if (!sourceDir || !outputDir) {
  console.error('Uso: node build-updater-manifest.mjs <artifacts> <output> [tag]');
  process.exit(1);
}

const pkg = JSON.parse(readFileSync('package.json', 'utf8'));
const version = pkg.version;
if (tag && tag !== `v${version}`) {
  console.error(`Il tag ${tag} non corrisponde alla versione di package.json (v${version}).`);
  process.exit(1);
}

function walk(dir) {
  const out = [];
  for (const entry of readdirSync(dir)) {
    const full = join(dir, entry);
    if (statSync(full).isDirectory()) out.push(...walk(full));
    else out.push(full);
  }
  return out;
}

const sanitize = (name) => name.replace(/[^A-Za-z0-9._-]+/g, '.');

mkdirSync(outputDir, { recursive: true });
const files = walk(sourceDir);
const published = new Map();
for (const file of files) {
  const name = sanitize(basename(file));
  copyFileSync(file, join(outputDir, name));
  published.set(name, file);
}

const repo = 'https://github.com/federico-fabiani/keep-nene-busy';
const releaseBase = `${repo}/releases/download/v${version}`;
const platforms = {};

for (const [name, file] of published) {
  if (!name.endsWith('.sig')) continue;
  const signature = readFileSync(file, 'utf8').trim();
  const asset = name.slice(0, -'.sig'.length);
  if (!published.has(asset)) {
    console.error(`Firma ${name} senza archivio corrispondente.`);
    process.exit(1);
  }
  const entry = { signature, url: `${releaseBase}/${asset}` };
  if (asset.endsWith('.exe')) {
    platforms['windows-x86_64'] = entry;
  } else if (asset.includes('.app.tar.gz')) {
    platforms['darwin-aarch64'] = entry;
    platforms['darwin-x86_64'] = entry;
  } else if (asset.endsWith('.AppImage.tar.gz') || asset.endsWith('.AppImage')) {
    platforms['linux-x86_64'] = entry;
  }
}

for (const required of ['windows-x86_64', 'darwin-aarch64', 'darwin-x86_64', 'linux-x86_64']) {
  if (!platforms[required]) {
    console.error(`Firma mancante per ${required}. File trovati: ${[...published.keys()].join(', ')}`);
    process.exit(1);
  }
}

const manifest = {
  version,
  notes: `Nene Busy ${version}`,
  pub_date: new Date().toISOString(),
  platforms,
};
writeFileSync(join(outputDir, 'latest.json'), `${JSON.stringify(manifest, null, 2)}\n`);
console.log(JSON.stringify(manifest, null, 2));
