import { spawn, spawnSync } from 'node:child_process';
import path from 'node:path';

const all = ['controls', 'counter', 'disabled', 'form', 'list', 'motion', 'overlays'];
const names = process.argv.slice(2);
const unknown = names.filter((name) => !all.includes(name));
if (unknown.length) {
  console.error(`unknown check ${unknown.join(', ')}; there is ${all.join(', ')}`);
  process.exit(2);
}
const chosen = names.length ? names : all;
for (const name of chosen) {
  const { status } = spawnSync('cargo', ['web', name, '--build-only'], { stdio: 'inherit', cwd: path.resolve(import.meta.dirname, '../..') });
  if (status !== 0) process.exit(1);
}
const start = (name) => new Promise((done) => {
  spawn(process.execPath, [path.join(import.meta.dirname, `${name}.mjs`)], { stdio: 'inherit' }).on('exit', done);
});
const alone = chosen.filter((name) => name === 'list' || process.platform !== 'darwin');
const together = chosen.filter((name) => !alone.includes(name));
const codes = [];
for (const name of alone) codes.push(await start(name));
codes.push(...await Promise.all(together.map(start)));
const failed = codes.filter((code) => code !== 0).length;
console.log(failed ? `${failed} of ${codes.length} examples failed` : `all ${codes.length} examples passed`);
process.exit(failed ? 1 : 0);
