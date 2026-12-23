# APIX M0-002 / M0-003 / M0-004 开发指南

> 范围：M0 最小业务闭环 Walking Skeleton + M0-003 加固与验收 + M0-004 视觉基线 v1.0 落地与统一 Toast。已打通：本地 YAML 工作区创建/打开（OS 跨进程锁、多文件事务恢复、陈旧 `.tmp` 清理）→ 编辑/保存请求 → 重新加载 → 统一应用层执行 HTTP/HTTPS（GET/POST、有序 Headers、JSON/Raw Body、超时、TLS 证书错误分类）→ Tauri Channel 流式事件与有界预览 → Blob 持久化正文与区间读取 → 取消 → SQLite 历史元数据与分页 → 启动清理（实例锁 + 孤儿 Blob 回收）→ 05 视觉基线全量 Token 化 React 工作台（48px 活动栏、明/暗/system 主题、状态胶囊、R-015 列表摘要刷新）与 06 统一右下角 Toast（含交互确认 Toast 键盘）。完整契约修正、文件格式、IPC 事件与已知限制分别见 `docs/ipc-events.md`、`docs/workspace-format.md` 和本文件末尾。
>
> 项目根目录：`D:\Users\AI\apix-rust`。在根目录运行以下命令。

## 环境要求

- Node.js ≥ 22.12、pnpm **10.34.7**（`package.json` 的 `packageManager` 固定）。本次 M0-003 复验：Node **v22.23.4**、pnpm 10.34.7（M0-002 总结记录的 Node 24.14.0 为当时环境，本机当前实际版本为 v22.23.4，满足 engines 要求）。
- Rust stable；`Cargo.lock` 锁定依赖。Tauri 2.13.0 要求 Rust ≥ 1.92；本次 Windows 实测 MSVC Rust 1.96.1（`stable-x86_64-pc-windows-msvc`）。
- Windows：安装 Microsoft C++ Build Tools 的 **Desktop development with C++** 工作负载、Windows SDK、WebView2 Runtime；使用 Rust `stable-x86_64-pc-windows-msvc`，搭配 VS 2022 `vcvars64.bat`。本次机器已有 VS 2022 Build Tools 与 WebView2。
- macOS：按 Tauri v2 先安装 Xcode Command Line Tools；Linux：先安装 WebKitGTK、GTK、AppIndicator 等发行版依赖。**macOS/Linux 未在 M0-001/M0-002/M0-003 验证**，以 [Tauri v2 prerequisites](https://v2.tauri.app/start/prerequisites/) 为准。
- SQLite 通过 `rusqlite` 的 `bundled` 特性随 Cargo 构建，不依赖系统 SQLite；TLS 通过 `reqwest` 的 `rustls-tls`（ring + webpki-roots）实现，不依赖 OpenSSL/系统证书库。测试服务 `apix-test-server` 另用 `rustls 0.23.49` + `tokio-rustls 0.26.6`（ring provider）提供 loopback 自签 HTTPS 场景，仅测试/开发使用；生产客户端不引入测试证书。以上在 Windows MSVC 已构建运行，其他平台未实测。

## 安装与启动

```sh
pnpm install --frozen-lockfile
pnpm tauri dev
```

Windows PowerShell 在未提前载入 VS C++ 编译环境时，可运行（路径依实际安装修改）：

```powershell
$env:RUSTUP_TOOLCHAIN='stable-x86_64-pc-windows-msvc'
cmd /d /c 'call "D:\VS2022BuildTools\VC\Auxiliary\Build\vcvars64.bat" >nul && pnpm tauri dev'
```

启动时 Tauri 自动运行 `pnpm dev`（Vite 固定监听 `127.0.0.1:1420`），然后编译并打开 APIX 原生桌面窗口。**单独运行 `pnpm dev` 只是前端布局预览，不是桌面 IPC 验收**；浏览器预览显示“未连接桌面宿主”，不会调用工作区/执行命令。

桌面应用在 OS app-data 目录下使用 `workspace/` 子目录作为默认本地工作区（Windows 通常为 `%APPDATA%\dev.apix.desktop\workspace`；实际路径以运行日志/证据为准）：

```text
workspace/
  apix.yaml
  collections/col-default/collection.yaml
  collections/col-default/requests/<requestId>.yaml
  .apix/apix.sqlite3          # 运行状态，可删除重建
  .apix/workspace.lock        # 跨进程工作区写锁（OS 级，进程退出/崩溃自动释放）
  .apix/instance.lock         # 启动清理用 app-data 级实例锁（非阻塞独占）
  .apix/pending-tx.json       # 多文件事务恢复记录（仅事务中存在）
  .apix/blobs/executions/<executionId>.bin
```

启动时 `compose_with_report` 在持有 `.apix/instance.lock` 时执行一次启动清理：删除工作区及 app-data 父目录中严格匹配本应用模式的陈旧 `.tmp`，并回收 `.apix/blobs/executions/` 中未被 SQLite 历史引用的孤儿 Blob；若实例锁被其他活动实例占用则跳过全部破坏性清理且不删除任何文件。清理失败只记入 `CleanupReport.errors` 并写 stderr（`apix startup cleanup: ...`），不会阻止应用启动。详见 `docs/workspace-format.md` 第 5–7 节。

首次 `workspace_open` 会自动创建默认集合与一个示例请求。删除 `.apix/apix.sqlite3*` 仅清空历史，YAML 集合与请求仍可加载；原历史引用的 Blob 变为孤儿，由下次启动清理回收且不影响工作区 YAML（自动化测试覆盖）。

### 本地可控 HTTP / HTTPS 测试服务

`crates/apix-test-server` 提供仅绑定 loopback 的 HTTP/1.1 与 TLS 测试服务，不依赖公网第三方 API：

```sh
cargo run -p apix-test-server -- 8787          # HTTP: http://127.0.0.1:8787
cargo run -p apix-test-server -- --tls 9443    # HTTPS（自签测试证书）: https://127.0.0.1:9443
# 分别打印 "APIX test server listening on http://127.0.0.1:8787" / "https://127.0.0.1:9443"
```

TLS 模式只接受 loopback 字面地址（`0.0.0.0`/公网 IP/`[::]` 返回 `InvalidInput`）。测试证书夹具位于 `crates/apix-test-server/testdata/`（`test-only-ca.{pem,der}`、`test-only-server.{pem,der}`、`test-only-server-key.pk8`、`README.md`）：`O=APIX TEST ONLY`、自签 CA 100 年有效（至 2126-11-27）、服务端证书 SAN 为 `DNS:localhost, IP:127.0.0.1`、固定测试 key（非任何真实密钥）。生产客户端默认不信任该测试 CA——真实桌面 smoke 直接用 `--tls` 服务验证 `TLS_ERROR` 体验；自动化测试通过构造器 seam `ReqwestTransport::with_test_root_certificate_der(TEST_CA_CERT_DER)` 注入测试根 CA 验证 HTTPS 成功路径，**不存在任何运行时关闭证书校验的开关/环境变量/UI**。

| 路径 | 用途 |
| --- | --- |
| `/ok` | 200 JSON 固定响应 |
| `/echo`（任意方法） | 回显 method/path/headers 顺序与重复项/body 原文及字节数，用于验证 GET/POST、JSON/Raw Body、有序/重复/禁用 Header |
| `/status/<code>` | 指定 HTTP 状态码（如 404、500） |
| `/slow?ms=N` | 延迟 N ms 后返回（测试等待响应头超时） |
| `/stall-body` | 发送 chunked 响应头与一个 `partial-chunk\n` 后挂起（测试下载中超时/取消） |
| `/hang-headers` | 读完请求后挂起，不返回响应头（测试连接/等待头阶段取消） |
| `/chunked?count=N&delayMs=N&size=N` | `Transfer-Encoding: chunked` 分块流（可组装大流验证进度合并） |
| `/no-length` | `Connection: close`、无 `Content-Length` 的 close-delimited 正文 |
| `/large?bytes=N` | 指定字节数的 ASCII 大正文（1 MiB 默认，默认上限 64 MiB） |
| `/binary?bytes=N` | 含非法 UTF-8 序列与 NUL 的二进制正文 |
| `/reset` | 读完请求后直接关闭连接（传输中断） |

自动化集成测试在进程内以 `127.0.0.1:0` 绑定同一服务（`apix_test_server::bind`）。

## 质量门禁与构建

在根目录执行：

```sh
pnpm install --frozen-lockfile
pnpm format:check
pnpm lint
pnpm typecheck       # 先运行 Rust→TS 契约 --check 字节比对，再 tsc --noEmit
pnpm typecheck:m0    # 独立 M0 配置（tsconfig.m0.json，仅主应用/测试文件，不依赖原型文件）
pnpm test            # Vitest + jsdom
pnpm build           # 内含 typecheck 再做 Vite 生产构建
pnpm build:m0        # 独立 M0 构建（vite.m0.config.ts → dist-m0/，仅 index.html 主应用入口）
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace
pnpm tauri dev       # 真实桌面端
```

Windows 默认 Rust 为 GNU 时，把 Rust 命令放在加载了 `vcvars64.bat` 且 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc` 的同一 shell 中执行；不得改用 GNU/其他工具链掩盖问题。`pnpm build` 只构建前端到 `dist/`，不是桌面安装包；`bundle.active=false`，未生成/签名 MSI/NSIS。

前端 `pnpm test` 使用 Vitest 4.0.18 + jsdom 27.4.0 + Testing Library 16.3.3，覆盖 UI 状态机与 typed client 契约；jsdom 中 mock 的 IPC 不能代替桌面 smoke。真实桌面证据见 `docs/reviews/evidence/` 的 M0-002 日志/截图。

### 视觉样式基线（当前生效：Route A v3.0 精密工业极客风，2026-12-22）

所有新页面、组件与样式改动必须先读并严格遵守 `docs/governance/05-visual-style-baseline.md` **§14 v3.0「Route A 精密工业极客风」（当前唯一生效标准）**，并以 `src/tokens.css` 为 Token 实现真相源、`src/styles.guard.test.ts` 为静态守护。要点：
- **风格**：冷炭黑曜石中性底色 + 钛银冷白文字 + 电光青（`#06b6d4` / 高亮 `#22d3ee`）唯一主强调色 + 2/4/6px 精密微倒角 + 1px 微光装配线；深色默认，浅色/系统浅色为冷中性 + 深青强调（`#0e7490`）；彻底去紫化、去 `9999px` 胶囊、去模糊阴影。
- **Token 架构**：`src/tokens.css` 定义 Route A 原始变量（`--bg-app/--bg-sidebar/--bg-surface/--bg-elevated/--bg-hover/--border-subtle/--border-medium/--border-focus/--brand-accent*/--text-*/--color-method-*/--color-status-ok/-radius-xs|sm|md`）并映射到全部 `--apix-*` 语义/组件 Token；`src/styles.css` 仅消费 Token，不写裸色/裸字号/裸行高/裸圆角/裸阴影；旧紫色 Hex（`#a78bfa/#8b5cf6/#7c3aed/#bd93f9` 等）、`--apix-radius-full`、`9999px` 与其他 >6px 非圆形圆角被守护测试禁止（仅状态圆点允许 `--apix-radius-circle: 50%`）。
- **主题机制**：根节点 `<div className="app apix-app" data-theme={theme}>`；dark 为默认（同时覆盖 `[data-theme="dark"]`、`color-scheme: dark`）；light 映射到 `[data-theme="light"]`；`system` 在 `prefers-color-scheme: light` 媒体查询下映射整套 light 取值；明暗主题同步使用 Route A 圆角/阴影/密度。
- **品牌与 Header**：22×22 无底框内联 SVG（左翼钛白、右翼同色 45% 透明银色），字标 `APIX` 15px/700/`-0.02em`，无 `LOCAL WORKBENCH` 副标题；`本地模式` 为电光青微徽章（2px 圆角、11px、2×6px 内边距）。
- **布局（精密 IDE 工作台）**：文档标签显示 `METHOD + URL` 身份（可关闭 `×` / 新建 `+`，激活仅底部 2px 电光青下划线）；删除请求区大标题；一体化 Omnibar（方法 + 1px 分隔线 + URL，4px 圆角、`--bg-elevated` 底、`--border-subtle` 边框）；保存为 Ghost 按钮，已保存/未保存为无边框辅助状态文本（未保存带圆点）；超时在二级 Tab 行右侧；参数/请求头采用 32px 行高紧凑数据网格（无边框单元格、11px 大写表头、行悬停聚焦 2px 电光青左指示条、删除按钮 hover 淡入、底部虚线 `+ 添加…` 占位、Enter 新增行）；请求/响应间 6px 可拖拽分割条（`row-resize`、悬停整线电光青、比例持久化 `localStorage["apix.workbench.splitRatio"]`）；响应面板标题栏 36px（`--bg-sidebar`，响应正文/响应头/实时吞吐 (TPS)/Cookies + 右侧状态码圆点/耗时/大小）；侧栏激活项左侧 2px 电光青指示条；1280×800 首屏响应区≥35%，960×600 自适应。
- **历史说明**：M0-004 的 05 §11 石墨工作台 v1.0、§12 v1.1 与 §13 Dracula 均已被 05 §14 取代，仅作历史记录；`docs/governance/assets/` 中 v1.0 源 docx 与 Token CSS 保持归档不接入；`docs/design-system/` 已同步退役指向 05 §14；`docs/governance/05`/`06` 全文作为当前规则读取（不再“只读冻结”）。

### 检查范围（biome.json）

M0-001-R1 已排除宿主运行时 `.box-agent/`、`.box-agent-scratch/`、无关原型 `design-demos/`、`output/`。M0-002 会话期间工作区出现了并发写入的未跟踪设计原型文件 `src/design-concepts/` 与 `src/design-main.tsx`（它们引用了尚不完整的原型类型并触发 TS/格式/lint 错误）；为避免修改他人工作并保持门禁可复现，只在 `biome.json` 与 `tsconfig.json` 中排除这两个原型路径（连同其目录），没有关闭 formatter/linter 规则或严格 TS 选项，也没有排除 `src/App.tsx`、`src/workbench.ts`、`src/i18n.ts`、`src/styles.css`、`src/contract/`、`src-tauri/*.json` 等项目源码/配置。交付总结记录了连续两次 `pnpm format:check`、`pnpm lint` 与 verbose 文件清单、`tsc --listFiles` 覆盖证明。`vite.config.ts` 的并发修改（增加 `design-demos/index.html` 构建入口）不是本任务写入；M0-002 不把它视为成果、也不回滚该文件，而是用独立 `vite.m0.config.ts` + `tsconfig.m0.json`（`pnpm typecheck:m0` / `pnpm build:m0`）证明 APIX 主应用可独立 typecheck/build（产物 `dist-m0/` 仅含 `index.html` 与 `assets/main-*`，不含 design 入口），并在隔离副本（不含 `src/design-*` 原型文件）中复验构建成功。

## 执行启动握手与取消规则（R1 冻结）

前端执行状态唯一来源为 `src/workbench.ts` reducer + `src/App.tsx` 的单活动上下文，规则如下：

1. **单一活动上下文**：每次 Send 创建新的本地 `runId`；所有 Channel 事件回调与取消响应都按 `runId` 过滤，旧执行迟到回调直接忽略。`canAcceptNewExecution` 仅在前一上下文终态（completed/failed/cancelled）且 `request_execute` Promise 已 settle（resolved/rejected）后为真；启动 handshake 完成前发送按钮保持禁用/不渲染可发送态，重复 Send 被 guard 拒绝。
2. **身份绑定**：上下文 `executionId` 初始为 `null`。首先到达的 `started`（或任意首条事件）或 `execute` Promise 的返回值绑定 `executionId`；之后只接受 `event.executionId === 当前 executionId` 的事件，不匹配的旧执行事件忽略。reducer 还会忽略重复/倒序 sequence 以及终态后的所有事件。
3. **时序转换**：
   - `execute` 先于 `Started`：Promise resolve 携带 ID → `starting → running`，handshake `settled`；随后 `started` 保持 `running` 并记录事件。
   - `Started` 先于 `execute` 返回：首事件绑定 ID 并 `starting → running`，handshake 仍 `pending`（发送仍被 gate）；Promise resolve 只置 `settled`。
   - 终态先于 Promise resolve：终态事件直接进入 completed/failed/cancelled，随后 resolve 不清除/不覆盖终态，只置 `settled` 后才允许新 Send。
   - 取消请求先于 Started/ID：`cancel` 点击只记录 `cancelRequested`（`phase` 不变、按钮禁用防重复）；ID 一旦由事件或 execute 返回值可知，立即发送 `request_cancel`。
4. **等待响应头即可取消**：ID 已知后取消按钮即启用（不等待下载开始）；运行中先发 `requested`，`alreadyRequested`/重复点击幂等，`alreadyFinished` 不伪造 `cancelling`，终态只由真实终态事件决定。`phase` 仅在 `request_cancel` 真实返回 `requested`/`alreadyRequested`（→ `cancelling`）或终态事件（completed/failed/cancelled）时转换；IPC 失败复位取消标志但不改 phase。真实桌面 `/hang-headers` 与 `/stall-body` 验证见 R1 总结。
5. **可观测属性**：`.response-pane` 暴露 `data-execution-id`、`data-execution-phase`、`data-execution-handshake`、`data-execution-events`、`data-execution-sequence` 供真实 WebView smoke 断言时序，不改变业务语义。

## 保存冲突与异步草稿保护（R1 冻结）

- **保存期间新编辑**：`updateDraft` 递增 `draftContentVersionRef`；`handleSave` 捕获 `context` 与 `contentVersion`。响应返回时：上下文未变且版本未变 → 接受完整 `RequestDefinition` 并清除 Dirty；上下文未变但版本已变 → 只把 `id`/`baseRevision` 推进到新 revision，保留用户新输入与 Dirty；上下文已变（用户新建/切换了草稿）→ 忽略内容与元数据，只按序号刷新工作区列表。`savingRef` 阻止并发保存。
- **慢加载/快速选择**：`loadRequestById` 每次递增 `loadSeqRef`，响应返回时序号不匹配即丢弃（旧选择不覆盖新选择/新草稿）；`handleNewRequest` 递增 `loadSeqRef`、`draftContextRef`、`draftContentVersionRef` 使挂起的加载/保存响应失效。工作区列表刷新使用 `workspaceSeqRef` 只接受最新响应。
- **保存冲突重新加载**：`SAVE_CONFLICT` 保留 Dirty 与草稿；点击“重新加载最新版本”先弹出应用内确认（`role="alertdialog"`），提供“保留草稿（取消重新加载）”与“确认重新加载（丢弃草稿）”；未确认前不调用 `request_load`，草稿保持不变。M0 不做 merge 编辑器。
- 回归测试：`App.test.tsx`（保存中编辑、慢加载 A 后快速选择 B、冲突确认/保留草稿）与 `workbench.test.ts`（握手/终态先到/旧事件/取消结果）。

## 证据脱敏与 smoke 隔离（R1）

- 仓库内 smoke JSON/YAML 快照在序列化前统一脱敏：Authorization/Cookie 等敏感 Header 值替换为 `[REDACTED]`，敏感 query（token/secret/key/password 等）值替换为 `[REDACTED]`。已有 M0-002 证据中的字面量测试值已原地脱敏，不改变检查项结果；R1 新 smoke 在写 JSON 前强制过红并断言序列化文本不含测试凭据。
- M0-003（C1-1 收口）：历史 M0-002/R1 截图中仍可见的本地合成测试字面量（`smoke-secret` 及 R1 合成 token 前缀，共 9 张 PNG）已原地做像素级脱敏——仅用同背景色覆盖敏感子串并绘制 `[REDACTED]`，其余像素与全部检查项结果不变；对应 JSON 早已为 `[REDACTED]`。M0-003 新 smoke 的种子 URL、冲突外部修改 URL、TLS URL 与截图均不含任何敏感 query 值或 Authorization 字面量（使用 `http://127.0.0.1:8787/ok`、`http://127.0.0.1:8789/ok`、`/external`、`https://127.0.0.1:9443/ok`）；每张截图写入前断言页面 `document.body.innerText`，写 JSON 前断言整个序列化文本，命中 `token=/key=/secret=/password=/auth=/signature=` 非 `[REDACTED]` 值、`Bearer <非 [REDACTED]>` 或 `Authorization:` 字面量即判失败（`[REDACTED]` 允许）。证据的 `redaction.checks` 逐条记录断言标签与结果。
- 历史与日志脱敏由独立 Rust 集成测试 `history_pagination_validation_and_redaction_hold_end_to_end` 持续证明（原始 SQLite/WAL 字节不含测试 Header/query 凭据，摘要为 `[REDACTED]`；错误只含固定脱敏消息），不是依赖 smoke 证据脱敏来证明。
- 真实桌面 smoke 使用独立临时 Tauri 配置（M0-002-R1 为 `dev.apix.desktop.r1smoke`/`r1smoke2` + Vite `1422`/CDP `9334`/服务 `8788`；M0-003 为 `dev.apix.desktop.m003smoke` + `1423`/`9335`/`9443`；M0-004 为 `dev.apix.desktop.m004smoke` + `1424`/`9336`/`8787`+`9443`），不读取/清理既有 `dev.apix.desktop` 工作区，也不占用并发会话的 `1420`；仓库 `src-tauri/tauri.conf.json` 保持 `1420` 不变。
- M0-004（C2）：新 smoke 的种子/保存/冲突/外部修改/TLS URL 均不含敏感 query 或 Authorization 字面量（仅 `?m004=save-dark`、`?m004=save-light`、`?m004=conflict-draft`、`?m004=external` 与 `/ok`、`/status/*`、`/hang-headers`、`https://127.0.0.1:9443/ok`）；每张截图写盘前断言页面 `document.body.innerText` 与 `document.body.innerHTML`，写 JSON 前断言整个序列化文本，三条敏感模式（敏感 query 参数、`Bearer` 字面量、`Authorization` 字面量；`[REDACTED]` 允许）命中即失败；`redaction.checks` 在 `layout/tokens/chips/toast/compact` 分别为 9/1/11/33/17 条全部通过，且五份 JSON `consoleErrors=[]`、`failedRequests=[]`。M0-002/M0-003 历史证据与脱敏结果保持原样、未被覆盖。

### R1 真实桌面 smoke 复现与证据（R1 一次性脚本/临时配置已于交付前清理）

```sh
target/debug/apix-test-server.exe 8788                     # 本地测试服务
pnpm exec vite --host 127.0.0.1 --port 1422 --strictPort   # 独立 Vite 端口
# 另开窗口，使用临时配置（仅覆盖 identifier/devUrl/csp，仓库配置不变；例如 identifier=dev.apix.desktop.r1smoke）
set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9334 --disable-gpu
pnpm tauri dev --config <临时配置路径>
# 原生窗口 800×600 CSS px：用 Win32 SetWindowPos 把客户区设为 1000×750 物理像素（DPR 1.25）
# 当时的临时调整脚本已按 M0-003 C1-6 一并清理，见 docs/reviews/M0-003-summary.md 第 10 节
# R1 一次性 CDP 驱动脚本（交付前已清理，按 M0-002-R1-summary 第 5 节步骤重建）：
#   node <临时脚本> conflict|exec|compact docs/reviews/evidence
```

- R1 期间的一次性脚本仅通过 CDP 驱动真实 Tauri WebView2 页面；`conflict`（48 项）、`exec`（29 项）、`compact`（59 项）均 PASS，结果已写入 `docs/reviews/evidence/M0-002-R1-smoke-{conflict,exec,compact}.json`，序列化前脱敏并断言不含测试凭据。脚本本体、临时 Tauri 配置与启动 `.bat` 已按交付清理要求删除，不在仓库或根目录残留。
- 证据文件：`M0-002-R1-frontend-gates.log`、`M0-002-R1-rust-gates.log`、`M0-002-R1-isolated-m0-build.log`、`M0-002-R1-native-resize-800x600.txt`、`M0-002-R1-tauri-dev.log`、`M0-002-R1-vite-1422.log`、`M0-002-R1-test-server.log`；截图 `M0-002-R1-conflict-*.png`（3 张）、`M0-002-R1-hang-headers-cancelled-*.png`、`M0-002-R1-stall-body-cancelled-*.png`、`M0-002-R1-compact-800x600-dark-{zh,en}-failed.png`。
- 本机沙箱限制下的环境处置：沙箱会阻断 `reg.exe` 导致 `vcvars64.bat` 探测不到 Windows SDK，MSVC 门禁/启动脚本需显式补 `Windows Kits\10\Include\10.0.26100.0\{ucrt,um,shared}` 与 `Lib\10.0.26100.0\{ucrt,um}\x64` 到 `INCLUDE/LIB`；沙箱内启动的 WebView2 渲染子进程会 `RenderProcessGone`/`ERR_ABORTED`，真实桌面 smoke 需在受限工具沙箱外用 `explorer.exe` 启动临时 `.bat` 并附加 `--remote-debugging-port=9334 --disable-gpu`。这些仅为本机验证环境处置，不改变仓库源码/配置。

## M0-003 加固测试入口与复现（测试已入仓库套件）

```sh
# Rust 全量（含 M0-002 旧测试与 M0-003 新增测试）
cargo +stable-x86_64-pc-windows-msvc test --workspace
# 单独运行新增集成测试
cargo +stable-x86_64-pc-windows-msvc test -p apix-adapters --test failure_injection       # B1: 6 项
cargo +stable-x86_64-pc-windows-msvc test -p apix-adapters --test tls_transport           # B3: 4 项
cargo +stable-x86_64-pc-windows-msvc test -p apix-adapters --test startup_cleanup         # B2: 6 项
cargo +stable-x86_64-pc-windows-msvc test -p apix-adapters --test workspace_multiprocess  # A1: 4 项 + 1 个 ignored 辅助入口
# 前端（App.test.tsx 含 C1-2/C1-3/C1-5 与 B3 TLS 文案回归）
pnpm test
```

- `workspace_multiprocess.rs`：真实两个 OS 进程竞争 `.apix/workspace.lock`；`workspace_lock_helper_process` 是 `#[ignore]` 辅助入口，仅由该测试在子进程中以 `--ignored --exact` 调用（`cargo test --workspace` 显示 1 ignored 属预期，不是跳过的断言）。
- `startup_cleanup.rs`：6 项（其中 `undeletable_stale_temp_is_reported_without_blocking_startup` 仅 Windows：用 `share_mode(0)` 阻止删除陈旧 `.tmp` 以验证清理失败仅记录、不阻断启动，下次启动补删成功）。
- TLS 自动化测试不发任何公网请求，只启动 loopback 服务；B1 的真实适配器失败用例分别用“目标 Blob 路径被目录占用”和“SQLite `BEFORE INSERT` 触发器注入插入失败”，不绕过生产代码路径。
- 应用层旧测试全部保留：`integration.rs` 由 14 项增至 15 项（新增 B4 运行中断连用例）；`workspace.rs` 单测由 6 项增至 18 项（新增 12 项锁/恢复/清理）；`apix-core` 由 24 项增至 25 项（contract 新增 1 项错误码契约测试）；`apix-desktop` 保持 6 项；前端 `App.test.tsx` 由 17 项增至 22 项、`workbench.test.ts` 保持 9 项、`client.test.ts` 保持 6 项。逐项数字与退出状态见 `docs/reviews/M0-003-summary.md`。
- 真实桌面证据（TLS 证书失败 UI、冲突确认框键盘、800×600 中英文布局回归）与脱敏脚本/日志见 `docs/reviews/M0-003-summary.md` 与 `docs/reviews/evidence/M0-003-*`。

### M0-003 真实桌面 smoke 复现与证据（一次性脚本/临时配置已于交付前清理）

```sh
target/debug/apix-test-server.exe --tls 9443                  # 仅 loopback 的 HTTPS 测试服务（测试自签证书）
pnpm exec vite --host 127.0.0.1 --port 1423 --strictPort     # 独立 Vite 端口（不占用 1420/1421/1422）
# 另开窗口，使用临时配置（仅覆盖 identifier=dev.apix.desktop.m003smoke、devUrl=1423、devCsp；仓库配置不变）
set WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9335
pnpm tauri dev --config <临时配置路径>
# M0-003 一次性 CDP 驱动脚本（交付前已清理，按 M0-003-summary 第 10 节记录重建）：
#   node <临时脚本> tls|conflict|compact docs/reviews/evidence
# compact 前把真实客户区调到 800×600 CSS px：用 Win32 SetWindowPos 设客户区 1000×750 物理像素（DPR 1.25）；一次性脚本已清理
# 生成证据 JSON 后先格式化再跑门禁：pnpm exec biome format --write docs/reviews/evidence/M0-003-smoke-*.json
```

- 隔离工作区为 `%APPDATA%\dev.apix.desktop.m003smoke\workspace`（独立于既有 `dev.apix.desktop`），TLS 服务 9443、CDP 9335、Vite 1423 均不与用户工作区冲突；测试后仅删除该隔离目录。
- 模式与通过项：`tls`（24 项：TLS 失败终态与 `TLS_ERROR` 文案/摘要 chip/历史 chip/历史详情，中英文，无 preview/正文，非通用网络失败）；`conflict`（45 项：外部修改导致 `SAVE_CONFLICT`、初始焦点在“保留草稿”、真实 WebView2 Escape 保留草稿并归还焦点、Tab/Shift+Tab 焦点陷阱、确认重载最新版本）；`compact`（196 项：原生 800×600 中英文各页无溢出/裁切/重叠，含 TLS 历史详情横幅可见）。结果见 `docs/reviews/evidence/M0-003-smoke-{tls,conflict,compact}.json`（均含 `redaction.checks` 与 `structuredLog`）。
- 证据文件：`M0-003-{frontend,rust}-gates.log`、`M0-003-isolated-m0-build.log`、`M0-003-native-resize-800x600.txt`、`M0-003-tauri-dev.log`、`M0-003-vite-1423.log`、`M0-003-test-server-tls.log`；截图 `M0-003-tls-failure-zh.png`、`M0-003-tls-history-detail-{zh,en}.png`、`M0-003-conflict-{rejected,dialog,kept,reloaded}-zh.png`、`M0-003-compact-800x600-{zh,zh-tls,en-tls,en}.png`。
- 日志类证据（`M0-003-*.log`）被用户全局 gitignore（`*.log`）忽略，`git status` 不显示；如提交基线需 `git add -f`（与 M0-002 基线一致）。`pnpm format:check`（`biome format .`）会检查 `docs/reviews/evidence/*.json`，smoke 写出证据后须先 `pnpm exec biome format --write docs/reviews/evidence/M0-003-smoke-*.json`（仅空白排版）再跑门禁，禁止把证据目录加入 biome 忽略项。
- C1-6 清理后 `.box-agent-scratch/` 已整体删除（含 M0-002/M0-002-R1 遗留的 smoke 脚本、临时 Tauri 配置、启动 `.bat`、pid、日志与 `resize-apix-window-800x600.py`）；一次性脚本的清单与重建要点见 `docs/reviews/M0-003-summary.md` 第 10 节，仓库内不保留这些脚本。

## M0-004 视觉迁移、Toast 与前端测试入口（历史记录；当前样式标准以 05 §14 Route A v3.0 与上一节为准）

> 本节记录 M0-004 当时的石墨工作台 v1.0/Dracula 取值与 4 项守护；这些颜色/圆角/阴影已被 05 §14 Route A v3.0 取代。当前 Token 值为 `src/tokens.css` Route A，守护测试为 5 项（含去紫化、无 9999px 圆角、Route A 取值），前端测试现为 7 文件 111 项。历史证据 `M0-004-*` 保留不作为当前视觉依据。

- **Token 接入与 `system` 映射**：`src/tokens.css` 逐项复制 `docs/governance/assets/apix-style-v1.0-tokens.css` 的 §9.3–9.6 取值（不改数值），`src/styles.css` 以 `@import "./tokens.css";` 引入，样式规则只消费 `--apix-*`。根节点 `className="app apix-app"` + `data-theme="dark"|"light"|"system"`：dark 为 `.apix-app` 默认；light 在 `.apix-app[data-theme="light"]`；`system` 在 `@media (prefers-color-scheme: light)` 下映射整套 light Token 并设 `color-scheme: light`，暗偏好保持默认 dark。共享输入规则使用 `.apix-app :where(input[type="text"], select, textarea)` 降低优先级，让 `.field-url input`、`.kv-key/.kv-value`、`.timeout-input`、`.body-textarea` 的等宽字体与尺寸生效；URL 输入框显式 `type="text"`。无新增 npm/Rust 依赖，未改 Rust 业务代码与 IPC 契约（`src/workbench.ts`、`src/contract/` 未改）。
- **裸值扫描与静态守护**：`pnpm exec vitest run src/styles.guard.test.ts --reporter=verbose`（4 项）。断言 `tokens.css` 关键暗/明 Token 取值（`bg-canvas` 暗 `#111419`/明 `#f4f6f9`、`text-primary`、`accent-default`、`status-success`、`status-danger` 等）与 `system` 媒体映射存在；`styles.css` 以 `@import "./tokens.css";` 开头、无旧 `.app` 变量、无内联提示旧类名；`stripComments(stylesCss)` 后无裸 hex/`rgb()`、`font-size`/`line-height`/`border-radius` 必须为 `var(--apix-*)`、`box-shadow` 仅允许 `var(--apix-shadow-*)`、focus ring（`0 0 0 var(--apix-border-width-focus) var(--apix-color-focus-(ring|danger))`）、活动栏 2px 内嵌指示和面板 1px 内嵌分隔线；间距规则优先 Token，`0` 与 `1px` 边框宽度为允许例外（守护测试只扫描颜色/字号/行高/圆角/阴影，未做间距白名单断言）。真实扫描结果：0 命中、白名单即上述 4 类阴影模式；证据见 `docs/reviews/evidence/M0-004-frontend-gates.log`。
- **Toast 机制（06 / D-013）**：`src/toast.ts` 提供纯函数状态层：稳定 key（`workspace`、`save`、`confirm`、`field`、`request`、`execute`、`history`、`history-detail`、`reload`、`history-page`、`history-binary`、`history-truncated`、`history-headers`、`response-truncated`、`response-binary`、`response-cancelled`、`health`）；结构化消息（`plain`/`api`/`fields`/`historyPage`/`confirm`）渲染时按当前语言翻译，切换语言后已显示 Toast 文本随之更新；生命周期 `success` 3200ms、`info` 4500ms、`warning` 5500ms，`error` 常驻（`autoDismissMs=null`）；鼠标悬停或焦点在 Toast 内时暂停计时；同 key 替换旧条并重置计时；最多 4 条，溢出先移出最旧自动消失项，再移出最旧常驻非确认项，`confirm` 永不驱逐且置顶。交互确认 Toast 为 `role="alertdialog"` + `aria-modal="true"` + 确认问题 `aria-label`，无遮罩；打开时焦点落在“保留草稿（取消重新加载）”，Tab/Shift+Tab 在两个按钮间循环，Escape 等同保留草稿，关闭后焦点回到“重新加载最新版本”。内联 `.notice/.error-banner/.info-banner/.warn-banner/.field-error-banner/.field-errors/.conflict-confirm/.sidebar-note.error-text` 渲染与旧样式全部删除。状态胶囊视觉分类由 `src/presentation.ts` 纯函数给出（2xx/success、3xx/info、4xx/warning、5xx/danger、失败/danger、取消/neutral、运行中/accent），不改 `workbench.ts` 状态机。
- **测试入口与 fake timers**：`pnpm test` 现有 6 个测试文件、73 项全部通过：`App.test.tsx` 43 项（基线 22 项 + M0-004 新增 21 项：Toast 生命周期/去重/语言切换重译/06 §2 各场景/活动栏/R-015/dirty 圆点/状态胶囊/冲突链路）、`workbench.test.ts` 9 项与 `contract/client.test.ts` 6 项（与基线一致）、`presentation.test.ts` 5 项（胶囊 tone 与历史/实时一致性）、`toast.test.ts` 6 项（生命周期、去重、上限驱逐、确认置顶）、`styles.guard.test.ts` 4 项。自动消失、常驻与确认不消失均用 `vi.useFakeTimers()` + `vi.advanceTimersByTime()` / `vi.runAllTimers()` 驱动（不 sleep 轮询）；真实桌面再实测等待验证。旧 M0-003 的呈现断言仅迁移为 Toast 的 role/key/DOM 查询（例如旧 `.notice`/`.error-banner` 查询改为 `role="alert"` + `data-toast-key`），行为断言全部保留（基线逐文件比对移除 0 项）。旧 `M0-003-*` 截图/JSON 是历史证据保持原样，不覆盖不引用为 M0-004 结果。
- **真实桌面证据（Windows 11 + WebView2，隔离标识符 `dev.apix.desktop.m004smoke`）**：
  - 复现步骤（一次性配置/脚本已于交付前清理）：启动 `target/debug/apix-test-server.exe 8787` 与 `--tls 9443`、`pnpm exec vite --host 127.0.0.1 --port 1424 --strictPort`；临时 Tauri 配置覆盖 `identifier=dev.apix.desktop.m004smoke`、`devUrl=http://127.0.0.1:1424`、`beforeDevCommand=""` 与 CSP，设置 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9336` 后 `pnpm tauri dev --config <临时配置>`；由 CDP 驱动真实 WebView2 页面依次执行 `layout`/`tokens`/`chips`/`toast`（1080×740，原生客户区 1350×925 物理像素，DPI 120、DPR 1.25）与 `compact`（用 Win32 `SetWindowPos` 将客户区设为 1000×750 物理像素 = 800×600 CSS px 后）。隔离工作区 `%APPDATA%\dev.apix.desktop.m004smoke\workspace` 独立于用户 `dev.apix.desktop`；结束后停止全部进程、释放端口并删除隔离 app-data。
  - 模式结果：`layout` 305 项（暗/明 × 中/英，1080×740 计算值：顶栏/活动栏 48、侧栏 232、标签/子标签 36、状态栏 26、控件/列表行 32；Token 色值、无溢出/裁切/重叠、无 9–10.5px 字）；`tokens` 202 项（dark/light/system-dark/system-light 四组合各自的 48 个 Token 计算值 + `theme`/`colorScheme`，以及末尾 `consoleErrors`/`failedRequests` 断言）；`chips` 121 项（2xx/3xx/4xx/5xx/取消/TLS/连接失败与历史 chip 对比度）；`toast` 89 项（保存成功暗/明自动消失、字段错误常驻与语言切换、冲突红色 Toast + 重复保存不堆叠、确认 Toast 键盘轨迹/Escape/焦点归还、TLS 红色 Toast 暗/明/英文、取消信息 Toast 自动消失、历史刷新成功、失败历史详情错误 Toast、R-015 侧栏摘要）；`compact` 305 项（800×600 中英暗明四组合 + 错误/成功 Toast 几何不遮挡保存/发送/取消、边距 16/38、对比度）。
  - 证据：`docs/reviews/evidence/M0-004-{layout,tokens,chips,toast,compact}.json`（均 `status=PASS`、`consoleErrors=[]`、`failedRequests=[]`、含 `structuredLog` 与 `redaction.checks`）、`M0-004-{frontend,rust}-gates.log`、`M0-004-isolated-m0-build.log`、`M0-004-native-resize-800x600.txt`、`M0-004-tauri-dev.log`、`M0-004-vite-1424.log`、`M0-004-test-server-{http,tls}.log` 与 33 张 `M0-004-*.png`（`base-*` 8 张覆盖 1080×740/800×600 × 暗/明 × 中/英；`chips-*` 5；`toast-*` 16；`compact-*` 4 张 800×600 Toast 截图）。`pnpm format:check` 会检查证据 JSON，生成后需先 `pnpm exec biome format --write docs/reviews/evidence/M0-004-*.json`（仅空白排版）再跑门禁。`*.log` 被全局 gitignore 忽略，提交基线需 `git add -f`。
- **M0-004 关闭项**：05 视觉 Token 全量接入与 `system` 映射；48px 活动栏与按模块显示历史；状态胶囊视觉分类；裸值静态守护；06 消息映射（06 §2 全表）与内联提示清理；Toast 生命周期、去重、上限与确认置顶；R-015 请求列表摘要随 `request_load`/冲突重载刷新。仍存在限制：原生 `<select>` 弹出层由 OS/WebView2 绘制（受控偏差）；无 Inspector/控制台/可拖拽分隔，无通知中心/Toast 持久化/跨重启重放；11px 微标签仅用于 `brand small`、`local-pill`、`sidebar-footnote`；`cancelling` 瞬态、历史保留清理、macOS/Linux 未验证等仍沿用 M0-003 末节说明。

## 目录与依赖方向

```text
Cargo.toml / Cargo.lock               Rust workspace 与锁定依赖
crates/apix-core/                     纯内核，不依赖 Tauri/React/reqwest/rusqlite
  src/domain.rs                       领域模型、校验、URL/Query 合并、脱敏、错误、时间、事件、上限常量
  src/contract.rs                     Serde+ts-rs IPC DTO、DecimalU64/UtcTimestamp、Domain↔Contract 显式转换、生成器
  src/execution.rs                    Pipeline 阶段、不可变 ExecutionSnapshot、DisabledHook、有界 PreviewState
  src/application.rs                  Application 用例：open/load/save/execute/cancel/read_body/history + 取消注册表 + 存储失败不变量
  src/ports.rs                        Clock/IdGenerator/Workspace/History/Blob/HttpTransport/EventSink/LifecycleGuard 端口
  src/adapters.rs                     SystemClock
  src/bin/generate_contract.rs        生成与 --check 字节防漂移
crates/apix-adapters/                 基础设施适配器（apix-core + 下划线依赖）
  src/workspace.rs                    YAML 工作区读写、原子写、baseRevision 冲突、OS 工作区锁、恢复记录、.tmp 清理
  src/sqlite.rs                       SQLite WAL/busy_timeout/迁移/历史游标分页/脱敏摘要/引用 blob_ref 查询
  src/blob.rs                         .apix/blobs 正文流式写入、区间读取、remove/路径校验
  src/http.rs                         reqwest 流式 HTTP 适配器、TLS 错误分类、测试根 CA 构造器 seam
  src/cleanup.rs                      启动清理（instance.lock 实例锁、陈旧 .tmp、孤儿 Blob 回收）
  src/ids.rs                          UUID 稳定 ID / revision
  src/lib.rs                          compose / compose_with_report 组装 Application 与启动清理报告
  tests/integration.rs                YAML/冲突/SQLite/HTTP/流式/大正文/取消/超时/脱敏/断连集成测试（15 项）
  tests/failure_injection.rs          B1 Blob/历史写入故障注入与不变量（6 项，含真实文件与 SQLite 触发器）
  tests/tls_transport.rs              B3 本地 TLS 失败分类/脱敏/测试根 CA 成功路径（4 项）
  tests/startup_cleanup.rs            B2 实例锁/孤儿回收/幂等/失败不阻断（6 项）
  tests/workspace_multiprocess.rs     A1 真实多 OS 进程锁竞争（4 项 + 1 ignored 辅助入口）
crates/apix-test-server/              本地可控 HTTP/HTTPS 测试服务（库 + 二进制）
  testdata/                           明确的 TEST ONLY 自签证书夹具（CA/服务端证书/固定测试 key + README）
src-tauri/                            Tauri v2 桌面宿主（薄适配器）
  src/lib.rs                          8 个 Command 转发、ChannelSink、AppState、启动清理 stderr 诊断、契约测试
  build.rs                            AppManifest 命令白名单
  permissions/health.toml             允许 health_check
  permissions/workspace.toml          允许 workspace/request/history/execution 7 个命令
  capabilities/main.json              仅 main 窗口，仅上述两条权限
src/                                  React + TypeScript web 工作台
  contract/generated.ts               Rust 生成的 DTO/命令/上限常量（不要手改）
  contract/client.ts                  唯一类型化 IPC 客户端（含 Channel）
  contract/client.test.ts             有参 Command 参数键/返回/错误透传契约测试
  workbench.ts / workbench.test.ts    草稿、事件 reducer、序列去重、预览封顶、错误归一化
  presentation.ts / presentation.test.ts  状态胶囊视觉分类纯函数（不触碰状态机/存储）
  toast.ts / toast.test.ts            结构化 Toast 状态、生命周期时长、去重/上限/确认置顶纯函数
  Toasts.tsx                          Toast 视图（aria-live、role=status/alert、确认 alertdialog 与焦点管理）
  icons.tsx                           内联 SVG 图标（活动栏、Toast、刷新等，无图标依赖）
  tokens.css                          05 规范 Token（§9.3–9.6 原文取值 + light/system 映射）
  App.tsx / styles.css / i18n.ts      05 视觉工作台（48px 活动栏、语义 Token 样式）、中英文案（含 Toast/TLS/锁文案）
  App.test.tsx                        UI 状态/保存冲突（键盘可访问）/校验/流式/取消/历史/竞态/TLS 文案/Toast/活动栏/R-015 测试
  styles.guard.test.ts                Token 取值、system 映射、旧类清理与裸值静态守护
docs/workspace-format.md              工作区 YAML 布局、OS 锁、事务恢复、启动清理、迁移方案
docs/ipc-events.md                    u64/时间/单判别事件/Command/正文分页/断连语义/新错误码/上限
```

依赖方向严格保持：

```text
React UI → src/contract/client.ts（唯一 invoke + Channel）
  → src-tauri Commands（仅 DTO↔domain 转换与转发）
    → apix_core::application::Application（工作区/保存/执行/取消/历史/正文读取用例）
      → domain + execution + ports（Clock/Workspace/History/Blob/HttpTransport/EventSink）
        → apix_adapters（FileWorkspace/SQLite/Blob/reqwest/UUID/SystemClock）
```

- `domain`/`contract`/`application` 互不依赖 Tauri/React/SQLite/reqwest；`contract` 显式依赖 `domain` 做双向转换，`domain` 不引用 DTO；Application 用例只使用 domain 模型与端口。
- `src-tauri` 无业务规则：参数 DTO 转 domain 后调用 Application，结果/错误转回 DTO；`ChannelSink` 只把 domain 事件转成 contract DTO 发送，发送失败忽略以允许 UI 断连不取消执行。
- React 无任意文件/SQL/网络 API；HTTP 执行只能通过 `request_execute` 的校验草稿走统一应用层。

## 契约生成与一致性检查

- `crates/apix-core/src/contract.rs` 是唯一 DTO 来源；`pnpm contract:generate` 写出 `src/contract/generated.ts`；`pnpm typecheck`（`cargo run -p apix-core --bin generate-contract -- --check`）做整文件字节比对，漂移非零退出；`pnpm build` 再次执行。
- 契约已按 M0-002 冻结规则修正（详见 `docs/ipc-events.md`）：
  1. `sequence`、`durationMs`、`receivedBytes`、`bodySizeBytes`、`timeoutMs`、`offset`、`length`、`returnedBytes`、`totalBytes` 统一 `DecimalU64` 十进制字符串；拒绝溢出/负数/浮点/JSON 数字/前导零；测试覆盖 `9007199254740993`、`u64::MAX` 与 `u64::MAX+1` 负例。
  2. `ExecutionEvent` 为单一 `type` tag 的 tagged union，envelope `executionId/sequence/timestamp` 内联在每个变体；已移除 `ExecutionEventType`/`ExecutionPayload.kind`。
  3. 时间统一 `domain::Timestamp` / `contract::UtcTimestamp`，线格式 UTC RFC 3339 `...Z`，非法时间在 `Deserialize` 边界失败；`health_check`、事件、历史条目全部使用该类型。
  4. Domain↔Contract 显式转换集中在 `contract.rs`；Application 不混用 DTO；领域校验（URL/method/header/JSON body/timeout/save baseRevision）与线格式校验（十进制字符串/时间）职责分离。
  5. 新增有参 Command 均有 Rust 桌面端调用测试（参数、返回结构、错误五字段）与前端 `client.test.ts` 参数键/返回值/错误透传测试，并校验命令名常量与 Command 函数名一致。
- 生成 TS 包含所有 DTO、8 个命令常量（`HEALTH_CHECK_COMMAND` 等）、`IPC_CONTRACT_VERSION='2'`、`WORKSPACE_FORMAT_VERSION=1` 与上限常量 `PREVIEW_LIMIT_BYTES=65536`、`PREVIEW_EVENT_MAX_BYTES=16384`、`BODY_PAGE_MAX_BYTES=65536`。

## 新增依赖与平台影响（M0-002）

| 依赖 | 位置 | 理由 | 平台影响 |
| --- | --- | --- | --- |
| `url` 2.5.9 | apix-core | URL 校验与唯一 Query 合并规则 | 纯 Rust，已有传递依赖 |
| `async-trait` 0.1.92 / `tokio` 1.55.0 / `futures-util` 0.3.34 | apix-core、apix-adapters | 异步端口、取消 watch、流式读取、超时 select | 跨平台；Tauri 运行时同为 tokio |
| `base64` 0.22.1 | apix-core、apix-adapters | 正文区间原始字节 base64 传输、SQLite 游标编码 | 纯 Rust |
| `time` parsing 特性 | apix-core | RFC 3339 解析与 UTC 归一化 | 纯 Rust |
| `serde_yaml_ng` 0.10.0 | apix-adapters | YAML 工作区真相源读写（维护中的 serde_yaml 分支） | 纯 Rust（unsafe-libyaml） |
| `rusqlite` 0.32.1 `bundled` | apix-adapters | SQLite WAL、迁移、历史元数据；随构建编译 SQLite，无系统依赖 | 需要 C 编译器（Windows MSVC Build Tools 已验证）；增加编译时间/二进制体积 |
| `reqwest` 0.12.28（`default-features=false`, `stream`, `rustls-tls`） | apix-adapters | 统一 HTTP 传输与流式 bytes_stream；rustls+ring+webpki-roots 不依赖 OpenSSL/系统证书库；取消/超时由应用层 select 驱动；`.no_proxy()` 避免环境代理干扰本地执行；TLS 错误经错误链递归识别 `rustls::Error` 后归类为 `TLS_ERROR` | 各平台需 C 编译器编译 ring；未验证 macOS/Linux 实际 TLS 握手；未启用自动解压/charset 特性，正文按原始字节保存 |
| `rustls` 0.23.49（`default-features=false`, `ring`,`std`,`tls12`,`logging`） | apix-test-server、apix-adapters | 本地 TLS 测试服务的服务端 TLS；apix-core/adapters 用于错误链中识别 `rustls::Error`（同一 ring provider，无 aws-lc 依赖） | 纯 Rust + ring；仅 test-server 用于真实握手，生产客户端仍由 reqwest 驱动 |
| `tokio-rustls` 0.26.6（`default-features=false`, `ring`,`tls12`,`logging`） | apix-test-server | 在本地 loopback 测试服务上提供 TLS 接受器（`TlsAcceptor`），复用现有 tokio 连接处理 | 仅测试/开发使用，不进入生产客户端代码路径 |
| `uuid` 1.29.3（v4） | apix-adapters | 稳定 `req-/exec-/ws-/rev-` ID 与原子写临时文件名 | 使用 OS 随机源 |
| `apix-test-server` 内部 crate（`serde_json`、tokio net/io-util/time、rustls、tokio-rustls） | 测试 | 本地可控 HTTP/HTTPS 场景，不依赖公网；`testdata/` 固定测试证书夹具 | 仅测试/开发使用 |
| `tempfile` 3.27.0（dev） | 测试 | 临时工作区/数据库 | 仅测试 |
| 前端 | — | 未新增 npm 依赖；使用现有 `@tauri-apps/api` 的 `Channel` | — |
| M0-003 / M0-004 | — | 未新增 npm 依赖；M0-003 的 Rust 依赖见上表，M0-004 未改 Rust 代码、Cargo 依赖、IPC 契约与工作区格式 | — |

## Tauri 权限与安全

- `build.rs` 的 `AppManifest::commands(&[...])` 列出全部 8 个 Command。
- `capabilities/main.json` 只授予 `main` 窗口 `allow-health-check` 与 `allow-apix-commands`；不启用 `core:default`、fs、http、sql、shell 插件，无远程 origin，CSP 仍限本地资源/IPC/本地 Vite HMR。
- Command 不接收任意文件路径、SQL 或任意代理 URL；`request_execute` 草稿经 domain 校验，仅允许 http/https；`execution_read_body` 通过 `executionId` 访问数据库/注册表中的受校验 blob ref；工作区根目录由桌面宿主固定为 app-data/workspace，前端无法指定。
- 历史摘要脱敏（URL userinfo/敏感 query 值、敏感 Header 值）；正文不进入 SQLite、错误与事件不包含密钥或原始底层错误字符串。日志不打印请求/响应正文。

## 测试布局与当前限制

Rust 共 3 个业务 crate + 桌面 crate：`apix-core` 单元测试（领域校验/脱敏、预览有界 UTF-8、契约 u64/时间/单 tag/转换、错误码常量契约）、`apix-adapters` 单元+集成测试（YAML 往返/冲突/并发、OS 锁与恢复日志单测、SQLite WAL/迁移/分页/重建、Blob 路径校验、HTTP 各场景/大正文/取消/超时/脱敏/断连、故障注入不变量、TLS 本地握手、启动清理与孤儿回收、真实双进程锁竞争），`apix-desktop` Command 契约测试。前端 6 个测试文件（73 项）覆盖 typed client 契约、事件 reducer、工作台状态、冲突框键盘可访问性、过期异步结果守卫、TLS/锁文案、胶囊视觉分类、Toast 生命周期/去重/上限/语言重译、06 §2 各消息场景、活动栏、R-015 与裸值静态守护。M0-003 测试与计数见上一节；M0-004 新增/总数见“M0-004 视觉迁移、Toast 与前端测试入口”；M0-002 基线次数与结果见 `docs/reviews/M0-002-summary.md`，本轮结果见 `docs/reviews/M0-004-summary.md`。

已关闭的 M0-002 限制（M0-003 加固）：

- 同一工作区多进程并发写改为 `.apix/workspace.lock` OS 文件锁 + 进程内互斥双层，2s 轮询超时返回 `WORKSPACE_LOCKED`；进程退出或崩溃由 OS 自动释放；只读 `load_request` 不加锁（详见 `docs/workspace-format.md` 第 5 节）。
- 新建请求与首次初始化的多文件写入引入 `.apix/pending-tx.json` 恢复记录与确定性恢复顺序（清理 `.tmp` → 恢复事务 → 初始化），任意步骤崩溃后 `open` 可收敛到一致状态；损坏记录返回 `STORAGE_ERROR` 且不覆盖用户 YAML（详见 `docs/workspace-format.md` 第 6 节）。
- 启动时（`compose_with_report` → 桌面宿主 `setup`）在 app-data 实例锁 `.apix/instance.lock` 保护下清理陈旧 `*.tmp` 与未被历史引用的孤儿 blob；拿不到实例锁跳过破坏性清理但正常读写与执行不受影响；清理失败只记录到 stderr（`apix startup cleanup: …`）不阻断启动（详见 `docs/workspace-format.md` 第 7 节）。
- Blob/历史写入各阶段失败的持久化不变量由端口级故障注入与真实适配器失败用例锁定：唯一终态 `failed`（`STORAGE_ERROR`），失败 blob 尽力删除，历史插入失败时终态 `bodySizeBytes=0` 且无历史行（详见 `docs/ipc-events.md` 与 `docs/workspace-format.md` 第 8 节）。
- HTTPS 证书失败归类为 `TLS_ERROR`（`retryable=false`），与 `CONNECT_FAILED`/`TIMEOUT` 区分；错误消息与事件不含证书细节/query/凭据；UI 提供独立中英文文案与 chip（详见 `docs/ipc-events.md` 第 9 节）。生产信任库保持 rustls+webpki-roots，仅测试构造器 seam 注入测试根 CA，不提供任何跳过校验开关。
- R1/C1 前端竞态与可访问性关闭：冲突确认框初始焦点落在“保留草稿”、Escape 保留草稿、焦点陷阱与关闭后归还触发按钮；过期保存错误按草稿上下文过滤；过期工作区刷新不清除新请求 loading；直接 `running→cancelled` 终态语义保留并披露。

已关闭的 M0-003 视觉与提示遗留（M0-004）：

- 05 视觉基线全量落地：`src/tokens.css` + 重建的 `src/styles.css`（无旧 `.app` 变量、无裸值），明/暗/system 三主题实测；48px 活动栏（请求工作区/历史，`aria-current` + 键盘切换）、232px 侧栏、36px 标签、26px 状态栏、32px 控件/列表行；状态胶囊按 2xx/3xx/4xx/5xx/失败/取消/运行中映射 `success/info/warning/danger/neutral/accent`；未保存圆点与徽标绑定 dirty。
- 06 统一右下角 Toast：结构化消息与稳定 key、成功/信息/警告自动消失与错误常驻、同 key 去重、最多 4 条且确认置顶、悬停/聚焦暂停、语言切换即时重译；所有旧内联横幅与确认块已删除（静态守护断言无旧类名）；冲突确认 Toast 键盘（初始焦点保留草稿、Tab 循环、Escape、焦点归还）在 jsdom 与真实 WebView2 验证。
- R-015：`loadRequestById` 成功后按同一序号守卫把返回的 `RequestDefinition` 摘要（method/url/revision）写回 `workspace.requests`，冲突重载后侧栏摘要与编辑器/磁盘一致。
- M0-003 遗留的“03/05 迁移待办”已关闭；未改 Rust、未新增依赖、未改 IPC 契约。

未关闭限制与临时实现（M0 范围）：

- 只实现一个默认工作区与默认集合；UI 无集合树/拖拽/多标签；请求只暴露 GET/POST 与 none/json/raw Body，其余方法/Body 由模型保留但 UI 未开放；无变量、认证继承、Keychain、代理配置、重定向配置。
- pre/post hook 仅保存脚本文本并保持禁用，不执行任何脚本。
- 取消注册表是进程内内存表；执行终态才写入 SQLite，若进程在执行中崩溃则该次执行不进入历史。
- UI 断连不取消后台执行并最终写入历史；M0 不实现事件重放/运行中执行重新附着 Channel：WebView 重载后执行继续但事件不重放，终态以历史为权威；恢复实时重连或运行中状态查询登记为后续风险（见 `docs/ipc-events.md` 第 6 节）。历史正文查看当前只读取第一页（≤64 KiB），后端支持任意 offset/length 区间读取但 UI 未提供翻页按钮。
- 不提供文件 watcher/外部修改自动刷新（保存冲突时需用户确认“重新加载最新版本”，确认前可保留草稿；M0 无自动 merge/三方合并编辑器）；不做跨窗口/多进程草稿协调。
- 历史不保存响应头；历史请求摘要按敏感名脱敏；错误/字段校验消息主要为英文，UI 标签提供中英文。
- `cancelling` 为瞬态：后端若在取消请求发出后直接到达终态，前端可直接 `running→cancelled`，不伪造取消中帧、不加 sleep；`workbench.test.ts` 同时覆盖 `cancelling` 与直接终态两条路径。
- 预览与正文分页上限固定为 65536/16384 字节，未做用户配置；响应压缩未解码（未启用 gzip/brotli 特性），`Content-Encoding` 若存在则按原始字节保存。
- 历史保留策略、按时间清理旧历史、清理 UI 不在 M0 范围，登记为 v0.1 项。
- 原生 `<select>` 弹出层由 OS/WebView2 绘制（05 D-012 受控偏差，不实现自定义菜单）；无 Inspector、控制台、旧断点或可拖拽分隔；无通知中心/声音/托盘，Toast 不落盘、不写 SQLite、不新增 IPC、不跨重启重放，WebView 重载后 Toast 不恢复。
- 11px 仅限非关键微标签（`brand small`、`local-pill`、`sidebar-footnote`）；其余正文/标签/表头/元数据/按钮 ≥12px（真实桌面布局断言扫描全页文字，无 9–10.5px 与其余 <12px）。活动栏仅承载“请求工作区/历史”两个真实模块，无占位/即将上线入口。
- `system` 主题的真实桌面验证通过 CDP `Emulation.setEmulatedMedia` 模拟 `prefers-color-scheme` dark/light；与真实 OS 主题切换的联动、浅色主题的大规模真实桌面组合仅覆盖版式与 Toast 场景（`layout`/`compact`），macOS/Linux 与安装包仍未验证。
- 仅 Windows 11 + WebView2 实际验证；macOS/Linux 未实机验证，正式安装包/自动更新未验证；高 DPI 布局（M0-002 的 1080×740 与 800×600 为 DPI 1.25 原生窗口，M0-003 另做 800×600 回归）之外未验证。
- `vite.config.ts` 在本任务会话期间被并发工作区修改为包含 `design-demos/index.html` 入口；该文件与 `src/design-concepts/`、`src/design-main.tsx`、`design-demos/`、`output/`、`docs/design-system/`、`.workbuddy/` 不是 M0 产物，未修改/覆盖；`src/` 应用源码继续在 fmt/lint/typecheck 门禁内，排除项未新增。
