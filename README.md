# Lumio

用 React 或 Vue 和 CSS 做原生桌面应用。Lumio 使用 Rust、Winit、Blitz 和 Vello CPU 创建与绘制窗口，JavaScript 在内嵌 QuickJS 中运行。应用发布目录含原生可执行文件和应用资源，终端用户无需安装 Node.js 或 Rust。

## 从脚手架开始

需要 Node.js 20.19+。从 GitHub Releases 复制对应版本的 npm 安装包地址，以 `furzzteam-lumio-0.1.0.tgz` 为例。

```powershell
$package = "https://github.com/FurzzTeam/Lumio/releases/download/v0.1.0/furzzteam-lumio-0.1.0.tgz"
npm exec --yes --package="$package" -- lumio create my-app --template react --source "$package"
cd my-app
npm install
npm run dev
```

pnpm 可通过同一个包启动脚手架。

```powershell
$package = "https://github.com/FurzzTeam/Lumio/releases/download/v0.1.0/furzzteam-lumio-0.1.0.tgz"
pnpm --package="$package" dlx --allow-build=esbuild lumio create my-app --template vue --source "$package"
cd my-app
pnpm install
pnpm dev
```

`--source` 也接受本机 `.tgz` 的绝对 `file:` 地址。GitHub 源码安装可用 `git+https://github.com/FurzzTeam/Lumio.git#v0.1.0`，首次运行时从同版本 Release 下载并缓存对应平台的运行时。npm 公共 registry 的包名预留为 `@furzzteam/lumio`，以上命令使用 GitHub 的版本化制品。

## 开发和打包

- `npm run dev` 编译当前源码并打开桌面窗口。修改源码后重新执行。
- `npm run check` 在无窗口模式验证打包、QuickJS 执行和原生界面挂载。
- `npm run build` 输出当前平台的可移植目录 `release/<应用名>-<平台>-<架构>/`。分发时保留可执行文件旁的 `app/`。
- `lumio.config.json` 控制入口、应用名、标题和初始窗口尺寸。
- React 使用 `@furzzteam/lumio/react` 的 `mount`，Vue 使用 `@furzzteam/lumio/vue` 的 `mount`。入口可导入普通 CSS，Vue 单文件组件也支持普通和 scoped CSS。
- `@furzzteam/lumio/window` 提供 `setTitle` 和 `copyText`。UI 适配器支持原型验证过的节点变更、文本、样式、点击、输入和按键事件。浏览器 DOM、依赖 DOM 的组件库、实时热更新、安装器和代码签名超出当前版本的接口范围。

## 框架源码与发布

```sh
npm ci
npm test
cargo build --locked --release
```

Rust 本机编译需要稳定工具链、Python 3 和目标平台的编译工具。在 Windows 上使用 MSVC C++ 工具集及 Windows SDK。Python 未加入 PATH 时可设置 `PYTHON3`。在源码目录运行 CLI 时会优先使用本地生成的 `target/release/lumio-runtime`，也可用 `LUMIO_RUNTIME` 显式指定路径。

版本标签触发 GitHub Actions 构建 Windows x64、Linux x64 和 macOS x64/arm64 运行时，并生成含这些运行时的 npm 安装包。开发机当前验证平台为 Windows x64。

### 原型功能和内存

```powershell
npm run build:demo
cargo build --locked --release --features demo
.\target\release\lumio-runtime.exe vue --demo-check
.\target\release\lumio-runtime.exe react --demo-check
.\scripts\measure-windows.ps1
```

初版 Windows 原型使用 800 × 600 逻辑像素窗口，运行中文文本提交、1,000 行生成与滚动。峰值工作集为 Vue 63.1 MB，React 62.3 MB。阈值为 180,000,000 字节。中文输入法候选窗另需真机验证。
