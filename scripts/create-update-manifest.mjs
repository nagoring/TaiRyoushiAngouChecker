// Assemble latest.json only when both signed platform descriptions match this source version.
import { readFileSync, readdirSync, writeFileSync, mkdirSync } from 'node:fs';
import { join } from 'node:path';
const version = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8')).version;
const base = process.argv[2] ?? 'artifacts';
const files = readdirSync(base, { recursive: true }).filter(name => /(^|\/)update-(darwin-aarch64|windows-x86_64)\.json$/.test(name.replaceAll('\\', '/')));
const platforms = {};
for (const name of files) {
  const item = JSON.parse(readFileSync(join(base, name), 'utf8'));
  if (item.version !== version || !['darwin-aarch64', 'windows-x86_64'].includes(item.platform) || platforms[item.platform] || !item.signature) throw new Error('Mismatched or duplicate updater metadata');
  const suffix = item.platform === 'darwin-aarch64' ? 'aarch64.app.tar.gz' : 'windows-x64-update.zip';
  const expected = `https://github.com/nagoring/TaiRyoushiAngouChecker/releases/download/v${version}/Quantum.Check_${version}_${suffix}`;
  if (item.url !== expected) throw new Error('Unexpected updater download URL');
  platforms[item.platform] = { url: item.url, signature: item.signature };
}
if (Object.keys(platforms).length !== 2) throw new Error('Both signed updater packages are required');
const notes = readFileSync(`docs/releases/v${version}.md`, 'utf8');
if (Buffer.byteLength(notes, 'utf8') > 8192) throw new Error('Update release notes exceed the application limit');
mkdirSync('dist-updates', { recursive: true });
writeFileSync('dist-updates/latest.json', JSON.stringify({ version, notes, pub_date: new Date().toISOString(), platforms }, null, 2));
console.log(`Created latest.json for ${version} with both signed platforms`);
