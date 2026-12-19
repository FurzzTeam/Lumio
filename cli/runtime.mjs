import { spawn } from 'node:child_process';
import { access, chmod, copyFile, mkdir, mkdtemp, rename, rm, writeFile } from 'node:fs/promises';
import { homedir } from 'node:os';
import { join, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

export const platform = `${process.platform}-${process.arch}`;
export const exeExtension = process.platform === 'win32' ? '.exe' : '';
export const executable = `lumio-runtime${exeExtension}`;
const root = fileURLToPath(new URL('../', import.meta.url));
const repository = 'https://github.com/FurzzTeam/Lumio';

export function run(command, args, options = {}) {
  return new Promise((resolve, reject) => {
    const child = spawn(command, args, { stdio: 'inherit', ...options });
    child.once('error', reject);
    child.once('exit', (code, signal) => {
      if (code === 0) resolve();
      else reject(new Error(`${command} exited with ${signal ?? code}`));
    });
  });
}

async function exists(file) {
  return access(file).then(() => true, error => {
    if (error.code === 'ENOENT') return false;
    throw error;
  });
}

export async function findRuntime(version) {
  if (process.env.LUMIO_RUNTIME) {
    const override = resolve(process.env.LUMIO_RUNTIME);
    await access(override);
    return override;
  }

  for (const file of [
    join(root, 'runtime', platform, executable),
    join(root, 'target', 'release', executable),
  ]) {
    if (await exists(file)) return file;
  }

  const cache = join(process.env.LUMIO_CACHE_DIR || homedir(), '.lumio', version, platform);
  const cached = join(cache, executable);
  if (await exists(cached)) return cached;

  const asset = `lumio-runtime-${platform}${exeExtension}`;
  const url = `${repository}/releases/download/v${version}/${asset}`;
  await mkdir(cache, { recursive: true });
  const staging = await mkdtemp(join(cache, 'download-'));
  try {
    const response = await fetch(url, { signal: AbortSignal.timeout(60000) });
    if (!response.ok) throw new Error(`HTTP ${response.status}`);
    const download = join(staging, executable);
    await writeFile(download, new Uint8Array(await response.arrayBuffer()), { mode: 0o755 });
    await installRuntime(download, cached);
    return cached;
  } catch (error) {
    if (await exists(cached)) return cached;
    throw new Error(
      `No published Lumio runtime for ${platform} (${error.message}). Build it with ` +
      'cargo build --locked --release in the Lumio source checkout, then set LUMIO_RUNTIME to that executable.',
    );
  } finally {
    await rm(staging, { recursive: true, force: true });
  }
}

async function installRuntime(source, destination) {
  try {
    await rename(source, destination);
  } catch (error) {
    if (process.platform !== 'win32' || !await exists(destination)) throw error;
  }
}

export async function packageRuntime(source, destination) {
  await copyFile(source, destination);
  if (process.platform !== 'win32') await chmod(destination, 0o755);
}
