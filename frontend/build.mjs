import { bundle } from '../cli/build.mjs';

await bundle({
  cwd: process.cwd(),
  entries: { react: 'frontend/react.jsx', vue: 'frontend/vue.js' },
  output: 'frontend/dist',
});
