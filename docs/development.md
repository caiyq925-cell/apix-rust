# APIX M0-001 开发指南

> 范围：工程骨架、契约与健康检查。应用壳不是 API 调试器：当前不发送 HTTP、不保存工作区、不访问数据库或 Keychain。
>
> 项目根目录：`D:\Users\AI\apix-rust`。在根目录运行以下命令；尚未初始化 Git 的工作副本也可运行。

## 环境要求

- Node.js ≥ 22.12、pnpm **10.34.7**（`package.json` 的 `packageManager` 固定）。本次验证：Node 24.15.0、pnpm 10.34.7。
- Rust stable；项目依赖和 `Cargo.lock` 已锁定。Tauri 2.13.0 要求 Rust ≥ 1.92；本次 Windows 实测 MSVC Rust 1.96.1。
- Windows：安装 Microsoft C++ Build Tools 的 **Desktop development with C++** 工作负载、Windows SDK、WebView2 Runtime；使用 Rust `stable-x86_64-pc-windows-msvc` 而非 GNU 工具链。本次机器已有 VS 2022 Build Tools 与 WebView2。
- macOS：按 Tauri v2 先安装 Xcode Command Line Tools；Linux：先安装 Tauri 所需的 WebKitGTK、GTK、AppIndicator 开发包等发行版依赖。**这两个平台未在 M0-001 验证**，以 [Tauri v2 官方 prerequisites](https://v2.tauri.app/start/prerequisites/) 为准。

## 安装与启动

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

Windows PowerShell 在未提前载入 VS C++ 编译环境时，可运行（路径依实际安装修改）：

```powershell
cmd /d /c 'call "D:\VS2022BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul && pnpm tauri dev'
```

若当前默认 Rust 是 GNU，则在同一个终端把 `RUSTUP_TOOLCHAIN` 设为 `stable-x86_64-pc-windows-msvc`；PowerShell 示例：

```powershell
$env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-msvc'
cmd /d /c 'call "D:\VS2022BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul && pnpm tauri dev'
```

启动时 Tauri 自动运行 `pnpm dev`，Vite 固定监听 `127.0.0.1:1420`，接着编译并打开 APIX 原生桌面窗口。**单独运行 `pnpm dev` 仅用于前端布局预览，不证明原生 IPC 可用**；浏览器预览应显示“未连接桌面宿主”。桌面窗口中状态栏显示“内核连接：已连接 / 契约版本 1”，是健康检查成功的直观证据。退出开发模式使用 Ctrl+C 或关闭进程。

## 质量门禁与构建

在根目录执行：

```sh
pnpm install --frozen-lockfile
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
pnpm build
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace
pnpm tauri dev
```

Windows GNU 为默认 toolchain 时，Rust 命令可以显式用 `cargo +stable-x86_64-pc-windows-msvc ...` 替换上述 `cargo ...`；Rust 格式化同样要求 MSVC 工具链中装有 rustfmt。本次先通过 VS `vcvars64.bat` 加载编译环境再执行 Clippy、测试、检查和 Tauri dev。`pnpm build` 只构建生产前端到 `dist/`，**不是**桌面安装包；本轮还执行了 `pnpm tauri build --no-bundle`，在 Windows MSVC 上生成 `target/release/apix-desktop.exe`（未打包的生产可执行文件）；仍**未生成 MSI/NSIS 安装包**。`src-tauri/tauri.conf.json` 暂设 `bundle.active=false`，后续发布任务需单独配置打包、签名和多平台验证。

前端 `pnpm test` 用 Vitest + Testing Library 在 jsdom 中验证 UI 状态机；这类测试里模拟的 IPC 只属于单元测试，不能代替桌面 smoke test。保留的真实桌面运行证据见 `docs/reviews/evidence/M0-001-tauri-dev.log`、`M0-001-desktop-smoke-final.log`、`M0-001-desktop-dark.png`、`M0-001-desktop-light.png`。

## 目录与依赖方向

```text
Cargo.toml / Cargo.lock               Rust workspace、锁定解析后的依赖
crates/apix-core/                     纯 Rust 内核，不依赖 Tauri
  src/domain.rs                       草稿/定义/有序键值/执行身份与阶段
  src/contract.rs                     Serde+ts-rs IPC DTO，独立契约版本
  src/application.rs                  可注入 Clock 的健康用例
  src/execution.rs                    管线阶段顺序（仅形状，不执行）
  src/ports.rs                        Clock 端口
  src/adapters.rs                     SystemClock 适配器
  src/bin/generate_contract.rs        生成与防漂移检查
src-tauri/                             Tauri v2 desktop 宿主与受限能力
  src/lib.rs                          唯一 health_check Command
  build.rs                            命令白名单与权限编译
  permissions/health.toml             明确授权 health_check
  capabilities/main.json              仅 main 窗口，单条权限
src/                                 React + TypeScript web 壳
  contract/generated.ts               Rust 生成的 DTO/命令常量（不要手改）
  contract/client.ts                  唯一类型化 IPC 客户端入口
  App.tsx / styles.css / i18n.ts      布局、语义 token、文案入口
  App.test.tsx                        前端状态单测
package.json / pnpm-lock.yaml         固定 npm 版本与 pnpm 锁文件
```

逻辑 `domain`/`contract`/`application`/`execution`/`ports`/`adapters` 均映射到 `apix-core` 模块；`desktop` 映射到 `src-tauri`；`web` 映射到 `src`。依赖方向 `web → typed IPC → desktop → application → domain/ports → adapters`；核心不引入 Tauri、React、SQLx 或 reqwest。本轮只有 Clock 端口/适配器，文件存储/HTTP/SQLite/Blob/Secret 的适配器尚未实现，不建立空 crate 或空 MCP/Agent 模块。

## 契约生成与一致性检查

- Rust 的 `crates/apix-core/src/contract.rs` 是唯一 DTO 来源；使用 `serde(rename_all = "camelCase")` 与 `ts-rs`。`src/contract/generated.ts` 包含 12 个生成类型及 `HEALTH_CHECK_COMMAND`、`IPC_CONTRACT_VERSION` 常量。`ExecutionId` 线格式为字符串，时间字段约定 UTC RFC 3339，字节总量用十进制字符串以避免 JS `u64` 精度问题。
- 编辑 DTO 或命令名后运行 `pnpm contract:generate`；将生成文件与 Rust 修改一并评审。`pnpm typecheck` 首先执行 `cargo run -p apix-core --bin generate-contract -- --check`，对 **整份生成文件作字节级比对**，不一致则非零退出；随后执行 `tsc --noEmit`。`pnpm build` 会重复此门禁。生成器的测试入口 `--check <path>` 可做负例：在会话 scratch 中复制 `generated.ts` 并将 `requestCount` 改为 `requestTotal`，对该副本检查会因字段漂移返回非零，且不改动仓库生成文件；本次记录见 `docs/reviews/evidence/M0-001-contract-drift.log`。
- `health_check` 在 Rust 桌面宿主中注册，命令名与 Rust 常量有测试对齐；React 不手抄 DTO，仅从 `generated.ts` 导入并经 `client.ts` 的 `invoke<HealthResponse>` 调用。这里没有运行时 JSON schema 验证；新增命令时必须更新 Rust 白名单、权限和生成客户端，并补前后端测试。
- `WORKSPACE_FORMAT_VERSION=1` 与 IPC `IPC_CONTRACT_VERSION='1'` 独立管理。工作区文件尚未写出，版本只作为后续格式预备；请求保存、baseRevision 冲突检测、执行事件序列/取消尚未接入。

### M0-002 契约注意事项（P2-002，待评审冻结）

当前 `ExecutionEvent`/`ExecutionPayload` 是未运行的结构草案；以下规则必须在 M0-002 实现真实用例前评审并冻结，本轮不改 DTO，也不声称已解决：

1. 长期 `sequence: u32`、`durationMs: u32` 的整数范围和线格式需重新冻结：评估 `u64`、十进制字符串及 JS 安全整数上限，明确溢出/解析策略，避免隐式损失精度。
2. `ExecutionEventType` 与 `ExecutionPayload.kind` 必须收敛为单一判别（如 tagged union），或在序列化、反序列化和输入边界保证二者一致并覆盖不一致负例，不能允许矛盾事件进入执行流。
3. `ExecutionEvent.timestamp` 与健康响应等时间字段需统一时间类型、UTC/RFC 3339 线格式与有效性校验；不能仅依赖未校验的 `String` 约定。
4. `domain` 与 `contract` 的重复模型需在 M0-002 确立显式双向转换边界及校验职责；用例内不直接混用，DTO 不泄漏到纯领域模型。

## Tauri 安全与平台问题

- 使用 Tauri **v2** 的 `build.devUrl/frontendDist`、`app.security.capabilities` 和应用权限。`build.rs` 用 `AppManifest::commands(&["health_check"])` 收紧自定义命令默认访问范围；`main.json` 只授予 `main` 窗口的 `allow-health-check`，不启用 `core:default`、fs、shell、http 或 SQL 插件。`src-tauri/permissions/autogenerated/` 是 tauri-build 的生成产物，已被忽略；`health.toml` 是本任务显式权限。
- Command 无 URL、路径、SQL、密钥参数；前端也没有任意网络/文件访问。生产/开发 CSP 保留本地资源和 IPC/本地 Vite 连接，未配置远程 origin。Tauri capabilities 不代替对未来命令参数逐一做输入验证。
- Windows 提示 `link.exe`/SDK 找不到：先确认 VS C++ 工作负载并在 `vcvars64.bat` 环境运行。默认 `stable-x86_64-pc-windows-gnu` 没有 rustfmt/Clippy 时，不要把它误认为项目错误；改用已安装 MSVC 工具链。
- Windows 提示 WebView2 找不到：安装/修复 Microsoft WebView2 Evergreen Runtime。窗口未出现但 Vite 成功不算桌面验收。
- `pnpm install` 可能提示 `Ignored build scripts: esbuild`；本轮在该提示下实际完成 Vite build/桌面 dev。如新机器无法执行 esbuild，先核对 pnpm 的 build-script 审批策略，不要绕开安全审批。
- `127.0.0.1:1420` 被占用会使 Vite（strictPort）失败；关闭占用服务再启动，不静默漂移到另一端口。
- 深浅主题与中英文可在顶栏切换；当前默认为深色，设置只在本次页面内有效，尚未持久化；不声称完整本地化、快捷键与跨平台发布已完成。
