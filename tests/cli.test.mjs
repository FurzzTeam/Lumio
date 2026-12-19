import assert from 'node:assert/strict';
import { execFile } from 'node:child_process';
import { mkdtemp, mkdir, readFile, rm } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { promisify } from 'node:util';

const run = promisify(execFile);
const cli = fileURLToPath(new URL('../cli/lumio.mjs', import.meta.url));
const packageRoot = fileURLToPath(new URL('../', import.meta.url));

test('scaffolds both templates and protects existing projects', async () => {
  const working = await mkdtemp(join(tmpdir(), 'lumio-test-'));
  try {
    for (const framework of ['react', 'vue']) {
      const name = `${framework}-app`;
      await run(process.execPath, [cli, 'create', name, '--template', framework, '--source', `file:${packageRoot}`], { cwd: working });
      const project = join(working, name);
      const pkg = JSON.parse(await readFile(join(project, 'package.json'), 'utf8'));
      const config = JSON.parse(await readFile(join(project, 'lumio.config.json'), 'utf8'));
      assert.equal(pkg.scripts.dev, 'lumio dev');
      assert.equal(config.name, name);
      assert.equal(config.entry, framework === 'react' ? 'src/main.jsx' : 'src/main.js');
      await readFile(join(project, config.entry));
      assert.match(await readFile(join(project, 'pnpm-workspace.yaml'), 'utf8'), /esbuild: false/);
      await assert.rejects(run(process.execPath, [cli, 'create', name], { cwd: working }));
      assert.deepEqual(JSON.parse(await readFile(join(project, 'package.json'), 'utf8')), pkg);
    }
    await mkdir(join(working, 'existing'));
    await assert.rejects(run(process.execPath, [cli, 'create', 'existing'], { cwd: working }));
  } finally {
    await rm(working, { recursive: true, force: true });
  }
});
