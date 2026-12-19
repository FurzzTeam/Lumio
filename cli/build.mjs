import { build } from 'esbuild';
import { compileScript, compileStyle, compileTemplate, parse } from '@vue/compiler-sfc';
import { createHash } from 'node:crypto';
import { readFile, writeFile, mkdir } from 'node:fs/promises';
import { dirname, join, relative, resolve } from 'node:path';
import { fileURLToPath } from 'node:url';

const bootstrap = new URL('../sdk/bootstrap.js', import.meta.url);
const vueRuntime = fileURLToPath(import.meta.resolve('@vue/runtime-core'));

function vuePlugin() {
  return {
    name: 'lumio-vue',
    setup(build) {
      build.onResolve({ filter: /^(vue|@vue\/runtime-core)$/ }, () => ({ path: vueRuntime }));
      const styles = new Map();
      build.onResolve({ filter: /^lumio-vue-style:/ }, ({ path }) => ({
        path: path.slice('lumio-vue-style:'.length),
        namespace: 'lumio-vue-style',
      }));
      build.onLoad({ filter: /.*/, namespace: 'lumio-vue-style' }, ({ path }) => styles.get(path));
      build.onLoad({ filter: /\.vue$/ }, async ({ path }) => {
        const { descriptor, errors } = parse(await readFile(path, 'utf8'), { filename: path });
        if (errors.length) throw new Error(errors.join('\n'));
        if (descriptor.customBlocks.length || descriptor.styles.some(style =>
          (style.lang && style.lang !== 'css') || style.module || style.src
        )) throw new Error('Lumio supports plain and scoped CSS inside Vue components');

        const id = 'data-v-' + createHash('sha256')
          .update(relative(build.initialOptions.absWorkingDir, path).replaceAll('\\', '/'))
          .digest('hex').slice(0, 12);
        const scoped = descriptor.styles.some(style => style.scoped);
        const compilerOptions = { runtimeModuleName: '@vue/runtime-core', hoistStatic: false };
        let contents;
        if (descriptor.script || descriptor.scriptSetup) {
          contents = compileScript(descriptor, {
            id,
            inlineTemplate: true,
            genDefaultAs: '__component',
            templateOptions: { compilerOptions },
          }).content;
        } else {
          if (!descriptor.template) throw new Error('A Vue component needs a script or template');
          const template = compileTemplate({
            source: descriptor.template.content,
            filename: path, id, scoped, compilerOptions,
          });
          if (template.errors.length) throw new Error(template.errors.join('\n'));
          contents = template.code + '\nconst __component = { render };';
        }

        if (descriptor.styles.length) {
          const css = descriptor.styles.map(style => {
            const compiled = compileStyle({ source: style.content, filename: path, id, scoped: style.scoped });
            if (compiled.errors.length) throw new Error(compiled.errors.join('\n'));
            return compiled.code;
          });
          styles.set(path, { contents: css.join('\n'), loader: 'css', resolveDir: dirname(path), watchFiles: [path] });
          contents += '\nimport ' + JSON.stringify('lumio-vue-style:' + path) + ';';
        }
        if (scoped) contents += '\n__component.__scopeId = ' + JSON.stringify(id) + ';';
        return { contents: contents + '\nexport default __component;', loader: 'ts', resolveDir: dirname(path) };
      });
    },
  };
}

export async function bundle({ cwd, entries, output }) {
  await build({
    absWorkingDir: cwd,
    entryPoints: entries,
    outdir: output,
    bundle: true,
    format: 'iife',
    platform: 'neutral',
    mainFields: ['module', 'main'],
    jsx: 'automatic',
    minify: true,
    target: 'es2022',
    define: {
      'process.env.NODE_ENV': '"production"',
      __VUE_PROD_DEVTOOLS__: 'false',
      __VUE_OPTIONS_API__: 'true',
    },
    banner: { js: await readFile(bootstrap, 'utf8') },
    plugins: [vuePlugin()],
  });
}

export async function readProject(cwd) {
  const config = JSON.parse(await readFile(join(cwd, 'lumio.config.json'), 'utf8'));
  const { name, entry, title = name, width = 800, height = 600 } = config;
  if (!/^[a-z][a-z0-9-]{0,63}$/.test(name ?? '')) throw new Error('Invalid application name in lumio.config.json');
  if (typeof entry !== 'string' || !entry || typeof title !== 'string' || !title) {
    throw new Error('lumio.config.json requires an entry and a window title');
  }
  for (const size of [width, height]) {
    if (!Number.isInteger(size) || size < 1 || size > 4096) {
      throw new Error('Window dimensions must be integers between 1 and 4096');
    }
  }
  return { name, entry: resolve(cwd, entry), title, width, height };
}

export async function buildApp(cwd, output, project) {
  await mkdir(output, { recursive: true });
  await bundle({ cwd, entries: { main: project.entry }, output });
  const css = join(output, 'main.css');
  try {
    await writeFile(css, '', { flag: 'wx' });
  } catch (error) {
    if (error.code !== 'EEXIST') throw error;
  }
  const { title, width, height } = project;
  await writeFile(join(output, 'manifest.json'), JSON.stringify({ format: 1, title, width, height }) + '\n');
}
