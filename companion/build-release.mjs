// Run with the official PluginSystem checkout (npm ci in sdk/v5 first).
import { execFileSync } from 'node:child_process';
import { copyFileSync, mkdirSync, readFileSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

if (!process.argv[2]) throw new Error('用法：node build-release.mjs <AstroBox-NG-Module-PluginSystem 目录>');
const system = resolve(process.argv[2]);
const sdk = join(system, 'sdk/v5');
process.chdir(dirname(fileURLToPath(import.meta.url)));
const manifest = JSON.parse(readFileSync('manifest.json', 'utf8'));
const target = 'wasm32-wasip2';
const output = resolve('target');
const stage = join(output, 'abp');
execFileSync('cargo', ['build', '--locked', '--release', '--target', target, '--target-dir', output], { stdio: 'inherit' });
mkdirSync(join(stage, 'web'), { recursive: true });
for (const file of ['manifest.json', manifest.icon, ...manifest.additional_files, 'web/index.html', 'web/main.js', 'web/style.css']) {
  const source = file === 'AstroBox-SDK-LICENSE.txt' ? join(system, 'LICENSE') : file;
  copyFileSync(source, join(stage, file));
}
copyFileSync(join(output, target, 'release', manifest.entry), join(stage, manifest.entry));
copyFileSync(join(sdk, 'src/web.js'), join(stage, 'web/astrobox-web.js'));
const abp = join(output, 'BandAuth-' + manifest.version + '.abp');
execFileSync(process.execPath, [join(sdk, 'bin/astrobox-pack.js'), 'pack', stage, '--web', 'web/index.html', '--out', abp], { stdio: 'inherit' });
