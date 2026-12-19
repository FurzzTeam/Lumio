#!/usr/bin/env node
import { access, cp, mkdir, mkdtemp, readFile, rename, rm, writeFile } from 'node:fs/promises';
import { dirname, basename, join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { fileURLToPath } from 'node:url';
import { parseArgs } from 'node:util';
import { buildApp, readProject } from './build.mjs';
import { exeExtension, findRuntime, packageRuntime, platform, run } from './runtime.mjs';

const metadata = JSON.parse(await readFile(new URL('../package.json', import.meta.url), 'utf8'));
const version = metadata.version;
const defaultSource = `git+https://github.com/FurzzTeam/Lumio.git#v${version}`;

async function create(args) {
  const { positionals, values } = parseArgs({
    args, allowPositionals: true,
    options: { template: { type: 'string', default: 'react' }, source: { type: 'string', default: defaultSource } },
  });
  const [requested] = positionals;
  if (!requested || positionals.length !== 1) throw new Error('Usage: lumio create <directory> [--template react|vue]');
  const destination = resolve(requested);
  const name = basename(destination);
  if (!/^[a-z][a-z0-9-]{0,63}$/.test(name)) throw new Error('Use a lowercase project name such as my-app');
  const { template, source } = values;
  if (!['react', 'vue'].includes(template)) throw new Error('Available templates are react and vue');

  await mkdir(dirname(destination), { recursive: true });
  const staging = await mkdtemp(join(dirname(destination), '.lumio-create-'));
  try {
    const templateDir = fileURLToPath(new URL(`../templates/${template}/`, import.meta.url));
    await cp(templateDir, staging, { recursive: true });
    const app = {
      name, private: true, version: '0.1.0', type: 'module',
      scripts: { dev: 'lumio dev', build: 'lumio build', check: 'lumio check' },
      dependencies: { '@furzzteam/lumio': source, ...(template === 'react' ? { react: '19.2.3' } : {}) },
    };
    const config = { name, entry: template === 'react' ? 'src/main.jsx' : 'src/main.js', title: name, width: 800, height: 600 };
    await Promise.all([
      writeFile(join(staging, 'package.json'), JSON.stringify(app, null, 2) + '\n'),
      writeFile(join(staging, 'lumio.config.json'), JSON.stringify(config, null, 2) + '\n'),
      writeFile(join(staging, '.gitignore'), 'node_modules/\nrelease/\n'),
      writeFile(join(staging, 'pnpm-workspace.yaml'), 'allowBuilds:\n  esbuild: false\n'),
    ]);
    await mkdir(destination);
    try {
      await cp(staging, destination, { recursive: true });
    } catch (error) {
      await rm(destination, { recursive: true, force: true });
      throw error;
    }
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
  console.log(`Created ${template} app at ${destination}\nRun cd ${JSON.stringify(requested)}, then npm install and npm run dev.`);
}

async function appCommand(command, args) {
  parseArgs({ args });
  const cwd = process.cwd();
  const project = await readProject(cwd);
  const runtime = await findRuntime(version);
  if (command !== 'build') {
    const staging = await mkdtemp(join(tmpdir(), 'lumio-app-'));
    try {
      await buildApp(cwd, staging, project);
      await run(runtime, ['--app', staging, ...(command === 'check' ? ['--check'] : [])], { cwd });
    } finally {
      await rm(staging, { recursive: true, force: true });
    }
    return;
  }

  const release = resolve(cwd, 'release');
  await mkdir(release, { recursive: true });
  const destination = join(release, `${project.name}-${platform}`);
  const staging = await mkdtemp(join(release, '.lumio-build-'));
  let preserveStaging = false;
  const next = join(staging, 'next');
  try {
    await buildApp(cwd, join(next, 'app'), project);
    await packageRuntime(runtime, join(next, project.name + exeExtension));
    await writeFile(join(next, '.lumio-release'), '1\n');
    const backup = join(staging, 'previous');
    let hadPrevious = true;
    try {
      await access(destination);
      try {
        await access(join(destination, '.lumio-release'));
      } catch {
        throw new Error(`Release directory already exists and is not owned by Lumio: ${destination}`);
      }
      await rename(destination, backup);
    } catch (error) {
      if (error.code !== 'ENOENT') throw error;
      hadPrevious = false;
    }
    try {
      await rename(next, destination);
    } catch (error) {
      if (hadPrevious) {
        try {
          await rename(backup, destination);
        } catch {
          preserveStaging = true;
          throw new Error(`Could not restore the previous build. It is available at ${backup}`);
        }
      }
      throw error;
    }
  } finally {
    if (!preserveStaging) await rm(staging, { recursive: true, force: true });
  }
  console.log(`Built ${join(destination, project.name + exeExtension)}`);
}

const [command, ...args] = process.argv.slice(2);
try {
  if (command === 'create') await create(args);
  else if (['dev', 'check', 'build'].includes(command)) await appCommand(command, args);
  else if (['--version', '-v'].includes(command)) console.log(version);
  else if (!command || ['--help', '-h'].includes(command)) {
    console.log('Usage: lumio create <directory> [--template react|vue]\n       lumio dev | check | build');
  } else throw new Error(`Unknown command: ${command}`);
} catch (error) {
  console.error(`Lumio: ${error.message}`);
  process.exitCode = 1;
}
