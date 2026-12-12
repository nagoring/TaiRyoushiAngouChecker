// Sign only the fixed updater package for this runner. Never print private material.
import { readFileSync, writeFileSync, mkdtempSync, rmSync, chmodSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { spawnSync } from 'node:child_process';
const config = JSON.parse(readFileSync('src-tauri/tauri.conf.json', 'utf8'));
const version = config.version;
const platform = process.platform === 'darwin' ? 'darwin-aarch64' : process.platform === 'win32' ? 'windows-x86_64' : null;
if (!platform) throw new Error('Unsupported signing runner');
const name = platform === 'darwin-aarch64' ? `Quantum.Check_${version}_aarch64.app.tar.gz` : `Quantum.Check_${version}_windows-x64-update.zip`;
const key = process.env.QUANTUM_CHECK_UPDATE_PRIVATE_KEY;
const password = process.env.QUANTUM_CHECK_UPDATE_PASSWORD;
if (!key || !password) throw new Error('Update signing Secrets are required; refusing unsigned update artifacts');
const dir = mkdtempSync(join(tmpdir(), 'qc-sign-'));
try {
  const path = join(dir, 'update.key');
  writeFileSync(path, key, { mode: 0o600 });
  if (process.platform !== 'win32') chmodSync(path, 0o600);
  const cli = resolve('node_modules', '@tauri-apps', 'cli', 'tauri.js');
  const result = spawnSync(process.execPath, [cli, 'signer', 'sign', '--private-key-path', path, '--app-version', version, resolve('dist-artifacts', name)], {
    env: { ...process.env, TAURI_SIGNING_PRIVATE_KEY_PASSWORD: password }, encoding: 'utf8',
  });
  if (result.status !== 0) throw new Error('Update signing failed (signer output suppressed)');
  const verified = spawnSync('cargo', ['run', '--manifest-path', 'src-tauri/Cargo.toml', '--no-default-features', '--example', 'verify_update', '--', resolve('dist-artifacts', name), resolve('dist-artifacts', `${name}.sig`), version], { encoding: 'utf8' });
  if (verified.status !== 0) throw new Error('Signed package does not match the embedded public key and version');
  const signature = readFileSync(join('dist-artifacts', `${name}.sig`), 'utf8').trim();
  if (!signature || signature.length > 4096) throw new Error('Invalid updater signature output');
  writeFileSync(join('dist-artifacts', `update-${platform}.json`), JSON.stringify({ version, platform, url: `https://github.com/nagoring/TaiRyoushiAngouChecker/releases/download/v${version}/${name}`, signature }, null, 2));
  console.log(`Signed ${name} for ${version}; private signing material was not printed`);
} finally { rmSync(dir, { recursive: true, force: true }); }
