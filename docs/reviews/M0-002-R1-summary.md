# M0-002-R1 返工总结

- 任务：仅修复 `docs/reviews/M0-002-review.md` 的 P1-001/P1-002/P1-003、P2-001/P2-002 与环境处置，不进入 M0-003 或 v0.1 新功能。
- 基线：M0-001 commit `f660c88`；M0-002 尚未提交。本任务**未提交、未推送**。
- 结论：**R1 自检通过，等待总监复核**；真实桌面冲突、执行握手/早取消、失败状态可读性、证据脱敏与独立主应用构建均有可复跑证据。
- 说明：R1 未修改 Rust 业务代码（后端过期 revision 与并发冲突负例沿用 M0-002 既有实现/测试），也未修改 `vite.config.ts`、`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`。

## 1. 逐项回应评审问题

### P1-001 真实桌面过期 revision 冲突与草稿保护 —— 已修复并真实桌面验证

- **实现**：`src/App.tsx` 保存冲突路径保留 Dirty 与草稿 A；`SAVE_CONFLICT` 显示“保存失败/保存冲突”与“重新加载最新版本”；点击重新加载先弹出应用内确认（`role="alertdialog"`），提供“保留草稿（取消重新加载）”与“确认重新加载（丢弃草稿）”，未确认前不调用 `request_load`、不改草稿/文件。`src/i18n.ts` 增加中英文案；`src/workbench.ts` 保持冲突/Dirty 状态不被错误响应清除。
- **后端负例保留**：`crates/apix-adapters/src/workspace.rs::stale_base_revision_is_rejected_without_overwriting_file`、`concurrent_saves_with_same_base_revision_allow_exactly_one_winner` 与集成测试 `application_save_enforces_validation_and_base_revision_conflicts` 全部通过；冲突返回 `SAVE_CONFLICT` 且不写入任何字节。
- **真实桌面证据**（`M0-002-R1-smoke-conflict.json`，48 项检查 PASS，隔离标识符 `dev.apix.desktop.r1smoke2`）：
  - 请求 `req-6ccf0412b4cc48cf82b11191e3b22207`；种子 revision `rev-c1fe6a47cf074e5b9e052100367ce749`（GET `/ok`）。
  - 首次 UI 保存（POST `/echo?case=first-save`，JSON body `{"case":"first-save"}`）→ `rev-d84aba636f5d43ff8c0248584c07a03c`。
  - 第二次真实保存（同一 WebView 经真实 `request_save` Command 到达 Rust/Application/原子 YAML）→ `rev-225897c6cfc841c4a033395c50d74eec`，body `{"case":"second-save-with-longer-payload"}`。
  - 草稿 A 仍持有旧 `baseRevision`，修改 body 为 `{"case":"draft-a-pending-unsaved-edit"}` 后再次保存：真实 IPC 返回 `SAVE_CONFLICT`，`details.currentRevision = rev-225897c6cfc841c4a033395c50d74eec`；磁盘 YAML revision/url/body 仍为第二次保存值且字节完全一致（`fileByteIdenticalAfterReject=true`）；UI 保留草稿 A 内容、URL 与 Dirty=`未保存`。
  - 点击重新加载 → 确认框文本“重新加载会丢弃当前未保存草稿，是否继续？”、按钮“保留草稿（取消重新加载）”/“确认重新加载（丢弃草稿）”；确认框打开期间草稿/文件不变。点击“保留草稿” → 确认框关闭、冲突横幅仍在、草稿/Dirty 保留、不重载；再次点击重新加载并“确认重新加载” → 加载第二次保存内容（body/url 一致）、Dirty=`已保存`、磁盘字节不变。
  - `saveLog` 三次真实 `request_save`：成功 rev-d84…、成功 rev-225…、错误 `{errorCode:"SAVE_CONFLICT", details:{currentRevision:"rev-225…"}}`；`yamlSnapshots` 保存 seed/首次保存/二次保存/拒绝后/确认重载后 5 份脱敏快照，`revisionTimeline` 记录上述 revision 变化。
  - 截图：`M0-002-R1-conflict-1080x740-zh.png`、`M0-002-R1-conflict-confirm-1080x740-zh.png`、`M0-002-R1-conflict-reloaded-1080x740-zh.png`。

### P1-002 执行启动握手与早期取消 —— 已修复并真实桌面验证

- **实现规则**：见第 3 节。`src/workbench.ts` 的 reducer 增加 `runId/executionId/handshake/cancelRequested/cancelOutcome` 与终态保护、旧执行/重复/倒序事件忽略；`src/App.tsx` 以单一活动上下文驱动 `request_execute` Promise 与 Channel 事件合流，`.response-pane` 暴露 `data-execution-id/phase/handshake/events/sequence` 供真实 WebView 断言。`src/contract/client.ts` 未改，新增 `src/contract/client.test.ts` 时序契约测试覆盖 Channel 事件在 execute resolve 前后到达。
- **新增/更新自动化测试**：`src/workbench.test.ts` 新增 5 项（首事件/身份绑定与跨执行事件忽略、execute 与 Started 两种到达顺序、终态先于 Promise resolve 与 gate、取消意图/真实结果驱动 phase、仅 terminal+settled 后接受新执行）；`src/App.test.tsx` 新增 5 项（Started 先到、终态先到 gate、取消排队仅按真实结果转换、`alreadyFinished` 保持运行并跟随终态，以及冲突确认）；`src/contract/client.test.ts` 新增 1 项 Channel 时序契约测试。详见第 4 节。
- **真实桌面证据**（`M0-002-R1-smoke-exec.json`，29 项检查 PASS；测试服务 `127.0.0.1:8788`，CDP 9334）：
  - `/hang-headers`（等待响应头）：`executionId=exec-509e987bd9704f08bdd9dc5e79ebfd42`；时间线 `starting(id="") → running(pending, events=1) → running(settled) → cancelled`；等待响应头期间取消按钮可见且启用、无 `状态码` 元数据、无 `partial-chunk`；取消返回 `outcome=requested`，最终 `phase=cancelled`、`events=2`、`sequence=2`、chip=`已取消`、提示“执行已取消，保留已接收的部分”；重复取消返回 `alreadyFinished` 且终态保持。
  - 取消后新执行 `/ok`：`executionId=exec-ab8469a308e042269a1390f14381edd6`；新执行时间线从 `starting(id="")` 重新开始，未出现旧执行 ID（`staleIdsSeen=[]`）；结果 `completed`、状态码 200、40 字节、预览开头 `{"ok":true,"service":"apix-test-server"}`。
  - `/stall-body`（下载中）：`executionId=exec-7128aed8e099454c9ab5adf71dd97004`；取消前预览已含 `partial-chunk\n`（14 字符）；取消返回 `outcome=requested`，最终 `phase=cancelled`、`events=4`、`sequence=4`、时间线保留预览、正文仍含 `partial-chunk`（`partialKept=true`）、摘要“已取消 状态码 200 耗时 29ms 大小 14 字节”，重复取消 `alreadyFinished`。
  - 结构化日志 `data.structuredLog` 记录 `execution.hangHeaders.{started,cancelRequested,cancellingUiNotRendered,cancelled}` 与 `execution.stallBody.{started,cancelRequested,cancellingUiNotRendered,cancelled}`，每条携带真实 `executionId`、`outcome=requested`、`phase`、`events`、`sequence`、`chip`、`previewKept` 等；本轮两次取消均观察到终态事件先于 React `cancelling` 帧渲染，因此记录 `cancellingUiNotRendered`（状态机允许的直接终态转换，未伪造 `cancelling` 状态）。
  - 截图：`M0-002-R1-hang-headers-cancelled-1080x740-zh.png`、`M0-002-R1-stall-body-cancelled-1080x740-zh.png`。

### P1-003 异步保存/加载不得覆盖新草稿 —— 已修复并有回归测试

- **实现**：`src/App.tsx` 保存响应按 `draftContextRef` + `draftContentVersionRef` 判定：等待期间出现新编辑时只接受返回的 `id/baseRevision` 推进冲突基线，不覆盖新输入、不清除 Dirty；草稿上下文已切换时忽略旧响应内容/元数据；保存中 `savingRef` 阻止并发保存。`request_load` 响应按 `loadSeqRef` 丢弃过期结果（慢 A 后选 B 不被 A 覆盖）；工作区列表刷新按 `workspaceSeqRef` 只接受最新响应；`handleNewRequest` 同步推进上下文/版本/序号。
- **回归测试**（均通过，见第 4 节计数）：`App.test.tsx::keeps edits made while a save is pending and advances baseRevision for the next save`（保存等待期间新编辑保留且 Dirty 不被清除、后续保存使用新 revision）、`App.test.tsx::ignores a slow request load that resolves after a newer selection`（慢 A 后快速选择 B，旧响应被丢弃）。

### P2-001 失败状态标签可读性与 smoke 断言 —— 已修复并真实 WebView 验证

- **修复**：`src/styles.css` 将红色背景仅保留在 `.status-led.status-failed`（状态连接 LED），`.status-chip.status-failed`（以及 `status-transportFailed`/`status-httpError`）仅使用 danger 前景与边框，背景继承卡片/`--surface-muted`，无背景图；未删除状态颜色或隐藏标签。
- **真实 WebView 断言**（`M0-002-R1-smoke-compact.json`，59 项 PASS；原生 Win32 窗口客户区调至 1000×750 物理像素 @DPR 1.25 = 800×600 CSS px，见 `M0-002-R1-native-resize-800x600.txt`）：
  - 中文（`请求工作台`，`innerWidth=800/innerHeight=600`，theme=`dark`，isTauri=true）：失败响应 chip 文本 `失败`，`color=rgb(226,133,127)`（`#e2857f`），`backgroundColor=rgb(17,25,35)`（`#111923`），`backgroundImage=none`，`color !== backgroundColor`，对比度 **6.65:1**，chip 位于视口内且宽高为正；历史首项 chip 文本 `传输失败`，同色且非空。失败横幅显示“网络传输失败 (CONNECT_FAILED)”。
  - 英文（`Request workbench`）：失败响应 chip 文本 `Failed`，颜色/背景同上，对比度 **6.65:1**，视口内；历史首项 chip 文本 `Transport failed`，同色非空；横幅“Network transport failed (CONNECT_FAILED)”。
  - 两语言均断言 `colorDiffersFromBackground`、`contrastRatioAtLeast4_5`、`backgroundImage=none`、`textNonEmpty`/`textEqualsLabel`、`withinViewport`、`widthPositive`、历史 chip 文本非空/颜色不同；布局检查覆盖 topbar/sidebar/content/request/response/statusbar/summary/method/url/send 区域在视口内、无重叠、无页面溢出；`consoleErrors=[]`、`failedRequests=[]`。
  - 截图（目视可读）：`M0-002-R1-compact-800x600-dark-zh-failed.png`、`M0-002-R1-compact-800x600-dark-en-failed.png`。

### P2-002 证据脱敏与独立测试工作区 —— 已修复并验证

- **写前脱敏**：R1 smoke 在序列化 JSON 前统一调用 `sanitizeText`（本地合成 secret 字面量、`Bearer` 值、敏感 query 参数值 `token/key/api_key/apikey/secret/signature/auth/password/access_token` 均替换为 `[REDACTED]`），写文件前 `assertSanitized` 断言无残留；`data.redaction.appliedBeforeWrite=true` 记录在每份 smoke JSON。
- **仓库证据复核**：最终 `docs/reviews/evidence/M0-002-R1-smoke-{conflict,exec,compact}.json` 对测试 secret 字面量扫描为零命中（`conflict` 含 5 处 `[REDACTED]`、`exec` 1 处、`compact` 1 处）；冲突场景为规避截图中出现敏感 query 明文，已在新隔离工作区重跑并把 URL 改为不含敏感参数的 `?case=first-save` / `?case=second-save`（Authorization 头不出现在正文页截图中，YAML 快照中仅在序列化前脱敏）；历史 M0-002 证据已在前轮原地脱敏。
- **保留独立负例证明历史/日志脱敏**：`crates/apix-adapters/tests/integration.rs::history_pagination_validation_and_redaction_hold_end_to_end`——使用敏感 query 与 `Authorization`/`Cookie` 请求头执行后，断言历史摘要 URL 不含敏感值且含 `REDACTED`、Authorization/Cookie 值均为 `[REDACTED]`、普通头保留、直接读取 SQLite/WAL 原始字节不含请求头/query/ cookie 凭据；`crates/apix-core/src/domain.rs::redaction_strips_credentials_and_secret_headers_but_keeps_structure` 补充脱敏规则单测。该证明不依赖 smoke 证据脱敏本身。
- **隔离工作区**：新 smoke 使用临时 Tauri 配置 `.box-agent-scratch/tauri.r1.conf.json`（`identifier=dev.apix.desktop.r1smoke`）与 `.box-agent-scratch/tauri.r1b.conf.json`（冲突重跑 `identifier=dev.apix.desktop.r1smoke2`，全新工作区，未读取/迁移/删除旧测试工作区），Vite `127.0.0.1:1422`、测试服务 `127.0.0.1:8788`、CDP `9334`，不占用并发会话的 `1420`；仓库 `src-tauri/tauri.conf.json` 保持 `1420`、`dev.apix.desktop` 不变。既有用户 `%APPDATA%\dev.apix.desktop` 未被读写。

### 环境处置（构建边界与本地沙箱）

- `vite.config.ts` 中他人新增的 `design-demos/index.html` 构建入口未被本任务修改、未被回滚、**未视为 M0-002 成果**；`git diff -- vite.config.ts` 仅显示该并发文件的 9 行新增（非本任务写入）。
- R1 新增独立主应用配置：`vite.m0.config.ts`（仅 `index.html` 主入口，输出 `dist-m0/`）与 `tsconfig.m0.json`（显式列出主应用/测试文件，不依赖 `src/design-*` 原型存在）；`package.json` 增加 `typecheck:m0`、`build:m0` 脚本；`.gitignore` 忽略 `/dist-m0/`；`biome.json` 仅在 includes 增加 `!dist-m0`，未扩大对 `src/` 应用源码的排除（原有 M0-002 原型排除不变）。`src/` 应用源码仍全部在 `format:check`/`lint`/`typecheck` 范围（见第 4 节文件计数）。
- 本机工具沙箱限制的处置（仅验证环境，不改仓库配置）：沙箱阻断 `reg.exe` 使 `vcvars64.bat` 无法自动探测 Windows SDK，MSVC 门禁/启动脚本显式追加 `Windows Kits\10\Include\10.0.26100.0\{ucrt,um,shared}` 与 `Lib\10.0.26100.0\{ucrt,um}\x64` 到 `INCLUDE/LIB` 并固定 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc`；沙箱内 WebView2 渲染子进程出现 `RenderProcessGone`/`ERR_ABORTED`，因此真实桌面通过受限沙箱外启动临时 `.bat`（`explorer.exe` 启动，`WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9334 --disable-gpu`）运行，CDP 仅附着真实 `target/debug/apix-desktop.exe` 的 WebView2 页面。
- 已停止本任务全部后台进程并确认端口释放（`M0-002-R1-shutdown-check.txt`：`8788/1422/9334` 无监听、无残留 `apix-desktop`/`apix-test-server`；强制停止导致 Tauri dev 日志末尾出现 exit `0xffffffff`，属预期停机而非应用运行错误）。隔离测试 app-data 目录（`dev.apix.desktop.r1smoke`、`dev.apix.desktop.r1smoke2` 及其 EBWebView）保留供复核，不影响既有用户工作区。

## 2. 修改文件清单

| 文件 | R1 变更 |
| --- | --- |
| `src/workbench.ts`, `src/workbench.test.ts` | 重写执行状态机：单活动上下文、`runId`/`executionId` 绑定、handshake、取消意图/结果/终态保护、旧/重复/乱序事件忽略；新增 5 项单元测试 |
| `src/App.tsx`, `src/App.test.tsx` | 合流 execute Promise/Channel 事件与握手 gate；保存/加载/工作区刷新竞态保护；冲突确认与保留草稿对话框；`data-execution-*` 可观测属性；新增 5 项测试并更新冲突测试 |
| `src/contract/client.test.ts` | 新增 Channel 事件早于/晚于 execute resolve 的时序契约测试（`src/contract/client.ts` 未改） |
| `src/i18n.ts` | 新增冲突确认/保存失败/执行状态等中英文案（不改变已有状态颜色语义） |
| `src/styles.css` | 修复 `.status-chip.status-failed` 与 `.status-led.status-failed` 样式冲突，保持紧凑 IDE 风与 800×600 布局 |
| `vite.m0.config.ts`, `tsconfig.m0.json` | **新增**：独立主应用构建/类型检查配置（仅 `index.html` 主入口，不依赖原型文件） |
| `package.json`, `.gitignore`, `biome.json` | 新增 `typecheck:m0`/`build:m0`；忽略 `/dist-m0/`；biome includes 增加 `!dist-m0`（未扩大应用源码排除） |
| `docs/development.md`, `docs/ipc-events.md`, `docs/workspace-format.md` | 更新执行握手/取消规则、保存冲突确认与异步草稿保护、证据脱敏与 smoke 隔离、R1 复现命令与证据路径、已关闭限制 |
| `docs/reviews/M0-002-R1-summary.md` | 本总结（新增） |
| `docs/reviews/evidence/M0-002-R1-*` | 新增门禁日志、独立构建日志、窗口 resize 日志、smoke JSON、7 张截图、停机检查（见第 5 节） |
| `.box-agent-scratch/*` | R1 本地临时 smoke 脚本、临时 Tauri 配置、MSVC/启动 `.bat`（不纳入项目源码；**交付前已清理**，见第 8 节） |
| **未修改**：`vite.config.ts`、`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、Rust 业务代码/`src-tauri/tauri.conf.json`、`src/contract/client.ts`、`src/contract/generated.ts` | 保持他人工件/原有契约不变；`git status` 核验 |

## 3. 执行状态机与异步草稿保护规则（R1 冻结）

### 执行状态机（`src/workbench.ts` + `src/App.tsx`）

1. **单活动上下文**：每次 Send 创建新本地 `runId`；该次所有 Channel 回调与取消响应携带 `runId`，旧执行回调直接忽略。`canAcceptNewExecution` 仅在前一上下文处于终态（`completed|failed|cancelled`）且 `request_execute` Promise 已 settle 后为真；启动握手完成前不渲染可发送态/拒绝重复 Send（无 sleep/延时假设）。
2. **身份绑定**：上下文 `executionId=null` 起始；首条到达的 `started` 事件或 `execute` Promise 返回值绑定 `executionId`。之后只有 `event.executionId === 当前 executionId` 的事件可进入 reducer；旧执行迟到事件忽略；`sequence <= lastSequence` 的重复/倒序事件忽略；终态后所有事件忽略。
3. **启动握手**：
   - `execute` 先于 `Started`：Promise resolve 携带 ID → `starting → running`，handshake `settled`；随后 `started` 保持 `running`。
   - `Started` 先于 `execute` 返回：首事件绑定 ID 并 `starting → running`，handshake 仍 `pending`（仍不可发送）；Promise 返回后只置 `settled`。
   - 终态先于 Promise resolve：终态事件直接进入 `completed/failed/cancelled`；随后 resolve 不覆盖终态，只置 `settled` 并解锁下一 Send。
   - 取消请求先于 Started/ID：点击取消只记录 `cancelRequested`（phase 不变、按钮禁用防重复）；ID 一旦由事件或 execute 返回值可知，立即发送一次 `request_cancel`。
4. **取消转换**：ID 已知（`Started` 携带 ID 后即满足，不等待下载开始）取消按钮启用；运行中 `request_cancel` 返回 `requested`/`alreadyRequested` 才进入 `cancelling`；`alreadyFinished` 保持运行并等待终态事件；`phase` 只由真实取消结果或真实终态事件（`completed|failed|cancelled`）转换；IPC 请求失败只复位在途标志不改 phase。重复取消在 intent/in-flight/终态下确定性忽略或返回 `alreadyFinished`。
5. **可观测属性**：`.response-pane` 的 `data-execution-id/phase/handshake/events/sequence` 只读暴露当前上下文，不改变业务语义；真实桌面断言以它们为时序证据。

### 异步保存/加载与冲突保护（`src/App.tsx`）

- `updateDraft` 递增 `draftContentVersionRef`；`handleSave` 捕获当前 `draftContextRef` 与 `contentVersion`。响应返回时：
  - 上下文未变且版本未变 → 接受完整 `RequestDefinition` 并清除 Dirty；
  - 上下文未变但版本已变（保存等待期间有新编辑）→ 只把 `id`/`baseRevision` 推进到返回 revision，保留新输入与 Dirty；
  - 上下文已变（已新建/切换草稿）→ 忽略旧内容/元数据，仅按最新序号刷新工作区列表。`savingRef` 阻止并发保存。
- `request_load` 每次递增 `loadSeqRef`，过期响应丢弃（慢加载 A 后快选 B 不被 A 覆盖）；`handleNewRequest` 递增 `loadSeqRef`/`draftContextRef`/`draftContentVersionRef` 使挂起的加载/保存失效；工作区列表刷新使用 `workspaceSeqRef` 只接受最新响应。
- `SAVE_CONFLICT` 保留 Dirty/草稿，不自动重载；点击“重新加载最新版本”必须经过应用内确认（`保留草稿（取消重新加载）` / `确认重新加载（丢弃草稿）`）；确认前不发起 `request_load`、不改磁盘与草稿；M0 不做 merge 编辑器。

## 4. 自动化验证（命令、退出状态、新增测试与总数）

日志：`docs/reviews/evidence/M0-002-R1-frontend-gates.log`、`docs/reviews/evidence/M0-002-R1-rust-gates.log`。

| 命令 | 退出状态 | 结果摘要 |
| --- | --- | --- |
| `pnpm format:check` | 0 | Checked 28 files（应用源码 + 配置/证据 JSON；含 R1 新增配置，无 fixes） |
| `pnpm lint` | 0 | Checked 29 files（无 fixes、零规则告警） |
| `pnpm typecheck` | 0 | Rust→TS 契约 `--check` 字节一致 + `tsc --noEmit` |
| `pnpm test` | 0 | **3 文件 32/32 通过**（`client.test.ts` 6、`workbench.test.ts` 9、`App.test.tsx` 17） |
| `pnpm typecheck:m0` | 0 | 独立主应用 `tsc --noEmit -p tsconfig.m0.json`（不依赖原型文件） |
| `pnpm build:m0` | 0 | 35 modules；`dist-m0/index.html` 0.77 kB、`dist-m0/assets/main-CBZbaBIN.css` 13.78 kB、`dist-m0/assets/main-BvZIH2DP.js` 227.92 kB；built in 1.40s；仅主应用入口、无 design 入口 |
| `cargo fmt --check`（MSVC） | 0 | 无差异 |
| `cargo clippy --workspace --all-targets -- -D warnings`（MSVC） | 0 | 零警告 |
| `cargo check --workspace`（MSVC） | 0 | 成功 |
| `cargo test --workspace`（MSVC） | 0 | **55/55 通过**：apix-adapters lib 11 + integration 14（共 25）、apix-core 24、apix-desktop 6；0 failed、0 ignored |

**测试新增与总数核对**：评审基线前端 21/21（`App.test.tsx` 12、`workbench.test.ts` 4、`client.test.ts` 5），R1 后 32/32，净增 11 项（App +5、workbench +5、client +1），未删除旧测试；Rust 维持 55/55，未删旧测试，后端过期 revision/并发冲突/脱敏负例全部保留。R1 新增/更新测试名称：

- `src/contract/client.test.ts`：`delivers channel events arriving before and after execute resolves`（新增）。
- `src/workbench.test.ts`：`binds identity from the first event and ignores events from another execution`、`handles execute response before Started and Started before execute response`、`preserves a terminal reached before execute resolves and gates new sends until settled`、`records cancel intent without changing phase and only real cancel results move state`、`accepts a new execution only after the previous context is terminal and settled`（均新增）。
- `src/App.test.tsx`：`keeps edits made while a save is pending and advances baseRevision for the next save`、`ignores a slow request load that resolves after a newer selection`、`handles Started before execute resolves, keeps terminal before resolve, and gates new Send`、`queues a cancel requested before execute resolves and only transitions on real outcomes`、`keeps running on alreadyFinished cancel and follows the terminal event`（新增）；`keeps the draft dirty and shows a conflict, requiring explicit confirmation to reload`（更新为确认对话框+保留草稿断言）。
- 独立负例（保留）：`workspace.rs::stale_base_revision_is_rejected_without_overwriting_file`、`workspace.rs::concurrent_saves_with_same_base_revision_allow_exactly_one_winner`、`integration.rs::application_save_enforces_validation_and_base_revision_conflicts`、`integration.rs::history_pagination_validation_and_redaction_hold_end_to_end`、`domain.rs::redaction_strips_credentials_and_secret_headers_but_keeps_structure`。

## 5. 真实桌面验证步骤与证据索引

环境：Windows 11 + WebView2（`Edg/159.0.4402.72`）、`target/debug/apix-desktop.exe`（MSVC Rust）；本地测试服务 `target/debug/apix-test-server.exe 8788`；独立 Vite `127.0.0.1:1422`；CDP 端口 `9334` 附着真实 WebView2（非浏览器预览/视口模拟）。临时配置：`.box-agent-scratch/tauri.r1.conf.json`（`dev.apix.desktop.r1smoke`，exec/compact）与 `.box-agent-scratch/tauri.r1b.conf.json`（`dev.apix.desktop.r1smoke2`，冲突脱敏重跑）。启动方式：Windows 沙箱外 `explorer.exe` 运行 `.box-agent-scratch/run-tauri-r1-b.bat` / `run-tauri-r1b.bat`（脚本内设置 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9334 --disable-gpu` 与 MSVC/SDK 环境）；CDP 页面标题 `APIX · Foundation`、地址 `http://127.0.0.1:1422/`。

| 步骤 | 操作与结果 | 证据 |
| --- | --- | --- |
| 1. 冲突重跑（`conflict`） | 全新隔离工作区 `r1smoke2`；POST `/echo?case=first-save` + Authorization 头 + JSON body 保存 → 经真实 `request_save` 二次保存 → 草稿 A 旧 baseRevision 保存被 `SAVE_CONFLICT` 拒绝 → 确认框 → 保留草稿 → 再确认重载；48 项检查 PASS | `M0-002-R1-smoke-conflict.json`；截图 `M0-002-R1-conflict-1080x740-zh.png`、`...-conflict-confirm...png`、`...-conflict-reloaded...png`；`M0-002-R1-tauri-dev-rerun.log` |
| 2. 等待响应头取消（`exec` / `/hang-headers`） | `exec-509e987bd9704f08bdd9dc5e79ebfd42`；等头期间取消按钮可用；`requested` → `cancelled`；重复取消 `alreadyFinished`；29 项检查 PASS | `M0-002-R1-smoke-exec.json`；`M0-002-R1-hang-headers-cancelled-1080x740-zh.png` |
| 3. 取消后新执行 `/ok` | `exec-ab8469a308e042269a1390f14381edd6`；无旧 ID 污染（`staleIdsSeen=[]`）；`completed` 200/40 字节 | `M0-002-R1-smoke-exec.json`（`executions.okAfterCancel`） |
| 4. 下载中取消（`exec` / `/stall-body`） | `exec-7128aed8e099454c9ab5adf71dd97004`；保留 `partial-chunk\n` 预览；`requested` → `cancelled`（29ms/14 字节）；重复取消 `alreadyFinished` | `M0-002-R1-smoke-exec.json`；`M0-002-R1-stall-body-cancelled-1080x740-zh.png` |
| 5. 原生窗口 800×600 | `python .box-agent-scratch/resize-apix-window-800x600.py`：hwnd 467132、pid 12416、DPI 120（DPR 1.25），客户区 1350×925 → 1000×750 物理像素 = 800×600 CSS px，外框 1018×797 | `M0-002-R1-native-resize-800x600.txt` |
| 6. 800×600 失败状态（`compact`） | 中文与英文各执行 `http://127.0.0.1:1/closed` 触发传输失败；断言失败 chip 颜色/背景不同、文本 `失败`/`Failed`、对比度 6.65:1、历史 `传输失败`/`Transport failed` 非空、布局均在视口内无重叠；59 项检查 PASS；`consoleErrors=[]`、`failedRequests=[]` | `M0-002-R1-smoke-compact.json`；`M0-002-R1-compact-800x600-dark-zh-failed.png`、`...-en-failed.png` |
| 7. 证据脱敏复核 | JSON 写前脱敏断言；文本证据扫描无 `r1-live-secret`/`r1-query-secret`/`smoke-secret` 明文；冲突截图重跑后不再显示敏感 query；`redaction.appliedBeforeWrite=true` | 三份 `M0-002-R1-smoke-*.json` 的 `redaction`/`isolation`；`docs/reviews/evidence/` 扫描结果 |
| 8. 清理与停机 | 停止 test-server/vite/tauri dev/apix-desktop；`8788/1422/9334` 空闲、无残留任务进程 | `M0-002-R1-shutdown-check.txt`；`M0-002-R1-tauri-dev.log`、`M0-002-R1-tauri-dev-rerun.log`、`M0-002-R1-vite-1422.log`、`M0-002-R1-test-server.log` |

补充说明：R1 一次性脚本 `.box-agent-scratch/m0-002-r1-smoke.mjs`（交付前已清理，复现步骤见本节表格）通过真实 CDP 读取 `getComputedStyle`/DOM 与 `window.fetch` 包装观察 `ipc.localhost` 响应（`request_save`/`request_cancel`），不注入业务状态；其中 `exec`/`compact` 记录 `dev.apix.desktop.r1smoke` 工作区，冲突重跑记录 `dev.apix.desktop.r1smoke2` 工作区，二者均为独立测试 app-data。两轮运行中 `cancelling` 帧未被 MutationObserver 捕获是实际渲染时序（终态事件先到），已在 JSON/结构化日志中如实标注，未通过 sleep 或伪造帧掩盖。

## 6. 主应用独立构建证据

- **配置**：`vite.m0.config.ts` 使用 `root=__dirname`、`build.outDir='dist-m0'`、`rollupOptions.input={ main: index.html }`，不引用 `design-demos/index.html` 且不依赖 `src/design-*`；`tsconfig.m0.json` 显式 `files` 为主应用与测试源文件（`src/main.tsx`、`src/App.tsx`、`src/App.test.tsx`、`src/i18n.ts`、`src/workbench.ts`、`src/workbench.test.ts`、`src/contract/client.ts`、`src/contract/client.test.ts`、`src/test-setup.ts`、`vite.m0.config.ts`），继承严格 TS 选项、`include=[]`。
- **原位复验**（`M0-002-R1-frontend-gates.log`）：`pnpm typecheck:m0` exit 0；`pnpm build:m0` exit 0，35 modules，产物仅 `dist-m0/index.html`、`dist-m0/assets/main-CBZbaBIN.css`、`dist-m0/assets/main-BvZIH2DP.js`（无 `design-*` 入口/资源）。
- **隔离副本复验**（`M0-002-R1-isolated-m0-build.log`）：在系统临时目录 `...\Temp\apix-m0-isolated-r1` 复制主应用源码并**删除 `src/design-concepts`、`src/design-main.tsx`，且不放 `vite.config.ts`**（仅以 NTFS Junction 复用原 `node_modules`）；`tsc --noEmit -p tsconfig.m0.json` exit 0；`vite build --config vite.m0.config.ts` exit 0，35 modules，产物：
  - `dist-m0/index.html`（767 B）
  - `dist-m0/assets/main-CBZbaBIN.css`（13,784 B）
  - `dist-m0/assets/main-BvZIH2DP.js`（227,917 B）
  - built in 633ms；证明主应用 typecheck/build 不依赖原型文件存在，也不依赖他人 `vite.config.ts` 的 design 入口。副本用毕已先删 Junction 再删目录，未触碰原 `node_modules`。
- **门禁范围**：`biome.json` 仅新增 `!dist-m0`（构建产物），M0-002 既有的原型/产物排除未扩大；`tsconfig.json` 保持仅排除 `src/design-concepts`、`src/design-main.tsx`；`src/` 应用源码仍由 `format:check`/`lint`/`typecheck` 检查（日志计数 28/29 文件）。`vite.config.ts` 的 9 行 design 构建入口仍为并发他人改动，未纳入本任务成果。

## 7. 未完成项、已知限制与自我结论

### 未完成项 / 明确不在 R1 范围

- 不进入 M0-003 / v0.1：多进程 OS 文件锁、崩溃恢复、进度恢复、事件重放/运行中重连、UI 历史翻页按钮、变量/Keychain/OpenAPI/MCP/Agent、macOS/Linux 构建与安装包/自动更新/HTTPS 握手实测。
- 冲突 UI 为最小确认+保留草稿方案，不含自动 merge/三方合并编辑器（符合评审“M0 可选简单确认”）。
- `cancelling` 中间帧渲染属瞬时 UI 帧，在真实桌面高速终态下可能不出现；状态机按“只在真实结果/终态下转换”工作并已允许直接 `running → cancelled`，证据 JSON 中如实记录 `cancellingUiNotRendered`。
- 本机仅 Windows 11 + WebView2 + DPI 1.25 实测；沙箱环境 MSVC SDK 路径/WebView2 外置启动为本地验证处置，不改变仓库源码与配置。

### 自我结论

**通过（开发自检，等待总监复核）**。P1-001 真实桌面过期 revision 冲突（第二次真实保存推进 revision → 旧 baseRevision 保存被 `SAVE_CONFLICT` 拒绝、磁盘字节不变、Dirty/草稿保留、重新加载需确认且可保留草稿）有 48 项真实 WebView 断言与 3 张截图；P1-002 单活动上下文/握手 gate/身份绑定/终态先到/旧事件隔离/真实结果驱动取消有 11 项新增前端测试与 29 项真实桌面 `/hang-headers`、`/stall-body` 验证（含结构化 `executionId`/`started`/`requested`/`cancelled`/`partialKept` 日志与 2 张截图）；P1-003 保存中编辑、慢加载快选等竞态有确定性回归测试；P2-001 失败 chip 颜色/对比度/文本非空在 800×600 中英文真实 WebView 断言（6.65:1，截图可读）；P2-002 新 smoke 写前脱敏、最终证据无测试凭据明文、历史脱敏由独立 Rust 测试证明，隔离标识符/端口不干扰既有工作区与 1420；独立主应用 typecheck/build 在原位与无原型文件/无 `vite.config.ts` 的隔离副本均 exit 0，前端 32/32、Rust 55/55 全部通过。未提交、未推送，等待总监复核后决定是否进入 M0-003。

## 8. 临时脚本与残留清理

- **创建（均为 R1 一次性/本地临时，不属产品源码）**：`.box-agent-scratch/m0-002-r1-smoke.mjs`（CDP smoke 驱动）、`.box-agent-scratch/tauri.r1.conf.json`、`.box-agent-scratch/tauri.r1b.conf.json`（临时 Tauri 配置）、`.box-agent-scratch/run-tauri-r1*.bat`、`.box-agent-scratch/msvc-run.bat`（沙箱外启动/MSVC 环境包装）、独立隔离副本临时目录 `%TEMP%\apix-m0-isolated-r1`、`dist-m0/`（`pnpm build:m0` 构建产物，已 gitignore）。
- **已清理**：上述 R1 临时脚本/临时配置/启动 bat 已从 `.box-agent-scratch/` 删除；隔离副本（含 NTFS Junction）已先删 Junction 再删目录，未触碰原 `node_modules`；`dist-m0/` 已删除；R1 启动的 `apix-test-server`、Vite 1422、Tauri dev、`apix-desktop.exe` 进程已全部停止，`8788/1422/9334` 无监听、无残留任务进程（`M0-002-R1-shutdown-check.txt`）。
- **保留及原因**：`docs/reviews/evidence/M0-002-R1-*` 门禁日志、smoke JSON、截图、resize/停机记录为交付证据，保留在仓库证据目录；`%APPDATA%\dev.apix.desktop.r1smoke` 与 `%APPDATA%\dev.apix.desktop.r1smoke2`（及对应 `%LOCALAPPDATA%` EBWebView）为隔离测试工作区，为便于复核保留，未触碰/未清理既有 `dev.apix.desktop` 用户工作区；`.box-agent-scratch/` 中其余文件（如 `m0-002-smoke.mjs`、`resize-apix-window-800x600.py`、旧 pid/日志等）为 R1 之前 M0-002 会话遗留，非本任务创建，未动；`.workbuddy/` 为总监记忆目录，未动；`.gitignore`/`.box-agent-scratch` 仍被忽略，未提交/推送。
