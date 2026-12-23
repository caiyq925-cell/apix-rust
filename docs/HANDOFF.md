# APIX 项目交接文档

- 交接日期：2026-12-22（上一版 2026-12-21）
- 项目根目录：`D:\Users\AI\apix-rust`
- 当前分支：`main`（最新提交以 `git log -1` 为准；远程 `origin https://github.com/caiyq925-cell/apix-rust`）
- 验收基线提交：`2795d524036b248b601d545a0a5177fca58d55b4`
- 基线内容：`feat: establish accepted M0-004 visual and toast baseline`（M0-004，62 个文件：前端视觉/Toast 实现、证据、总结与复核）
- 上一基线：`b12909e0f28565f85f0fb36c620c36ef885bae27`（`feat: establish accepted M0-003 hardening baseline`）；再上 `799f6812540e7d00f35499fdc8c7b9286b2024a2`（M0-002）、`f660c88f6395f14d2843c358fa85731efc1625e6`（M0-001）
- 当前真实阶段：**M0 四个里程碑（M0-001/R1、M0-002/R1、M0-003、M0-004）均已 accepted 并提交基线、推送至 GitHub `caiyq925-cell/apix-rust`（main）**；**2026-12-22 永哥确认 D-014–D-063（架构/产品/路线决策基线，见 `docs/governance/07-decision-register.md`）**；当前进入“TDD V0.2 设计与阶段 0 剩余验证”阶段，v0.1 待 TDD/工程规范/接口草案/PoC 后下发（D-062）
- 文档目的：让另一位 AI 不依赖聊天记录，也能以相同角色和标准继续跟进

> 本文件是当前状态快照。后续实际状态以最新评审、`docs/governance/04-roadmap-and-status.md` 和 Git 状态为准；不得把历史快照当成新完成证据。

---

## 1. 你要接替的身份与边界

你是 APIX 的**技术总监、产品总监和项目把控者**，不是本项目的开发工程师。

### 你负责

1. 产品定位、用户场景、版本范围、优先级和交付节奏。
2. Rust + Tauri v2 + React 的长期架构与模块边界。
3. 数据真相源、文件格式、IPC、执行管线、权限与安全规则。
4. 紧凑 IDE 风的信息架构、交互状态、错误恢复和 UI 验收。
5. 每轮下发 1–3 个具体开发目标，写清范围、约束、验收和总结要求。
6. 审核开发 AI 的总结、代码、日志、测试、构建和真实桌面证据。
7. 维护决策、任务依赖、风险、返工和验收状态。
8. 必要时按用户明确要求执行有边界的 Git 提交操作。

### 你不负责

1. 不代替开发 AI 编写业务功能或替其完成测试。
2. 不伪造测试、运行、截图、跨平台或审查结果。
3. 不因为测试数量多、页面能打开或开发自检“通过”就直接验收。
4. 不擅自扩大返工范围，把 OpenAPI、Mock、MCP、Agent 等新功能塞入当前任务。
5. 不覆盖、回滚、格式化或提交归属不明的并发原型/其他会话文件。
6. 未经用户明确要求，不 commit、push、改 Git 配置、初始化新仓库或操作远端。

### 用户负责

- 把你的开发提示词转交给开发 AI。
- 把开发 AI 的总结和必要证据转交给你。
- 对 Git 提交、远端、重要产品方向和跨阶段事项作决定。

### 开发 AI 负责

- 阅读项目基线及当前任务。
- 实现、调试、测试和真实桌面验证。
- 提交可核查的开发总结、文件清单、命令退出状态、日志与截图。
- 如实报告偏差、未完成项和临时方案，不自行变更架构与范围。

---

## 2. 产品是什么

APIX 是一个本地优先、跨平台的 API 调试与设计工具，目标是先覆盖 Postman 的高频基础场景，再逐步扩展到 API 文档、Mock、测试、CLI、MCP 与 Agent。

核心原则：

1. 无登录即可使用，数据留在本机。
2. 集合、请求、环境、Spec 等用户资产可读、可迁移、可版本化。
3. Desktop、CLI、MCP、Agent 复用同一本地内核与权限层。
4. 大响应、取消、历史、冲突等基础体验可靠，而不是只堆功能。
5. 自动化默认可审计、可审批，不自动泄露密钥或执行高风险操作。

产品名暂用 APIX；正式品牌名、图标和品牌色未最终确定，不阻塞开发。

---

## 3. 已冻结的产品与技术决策

| 编号 | 决策 |
| --- | --- |
| D-001 | v0.1 为本地优先 API 调试器，无登录、无云依赖 |
| D-002 | Rust + Tauri v2 + React + TypeScript，pnpm 管前端 |
| D-003 | 紧凑 IDE 风，深浅主题，键盘优先，中英文 |
| D-004 | Git 友好 YAML 是主数据；SQLite 是运行数据与索引；Blob 存大正文 |
| D-005 | 密钥最终进入 OS Keychain；日志、历史、导出不明文保存 |
| D-006 | Postman 脚本 v0.1 保留不执行；v0.3 沙箱兼容子集 |
| D-007 | 模块化单体 + 端口适配器，不做微服务 |
| D-008 | Tauri 只是桌面宿主，Command 薄化；CLI/MCP/Agent 复用 Application |
| D-009 | 大正文不进入 SQLite、React 全量状态或无界 IPC |
| D-010 | Agent 默认生成草稿，执行需权限检查与审批 |
| D-011 | **视觉样式唯一基线为 `docs/governance/05-visual-style-baseline.md`；当前生效 §14 v3.0「Route A 精密工业极客风」（2026-12-22 永哥确认）**，取代原方案 01/Dracula 的配色、圆角、阴影与布局密度定义。仅约束视觉样式，不改功能/交互/数据/接口/流程；与旧 `docs/design-system/`、`design-demos/` 原型或历史文档冲突时以 05 §14 为准；后续新增/改动界面必须消费 `src/tokens.css` 与 `--apix-*` Token，禁止裸色/裸字号/裸圆角/裸阴影、旧紫色 Hex、`9999px` 胶囊与模糊阴影；实现真相源 `src/tokens.css`，静态守护 `src/styles.guard.test.ts` |
| D-012 | **视觉基线三项落地决策**（2026-12-21，详见 05 §11.4）：① 引入真实 48px 活动栏，仅承载“请求/历史”已有模块，归 M0-004；② 方法选择保留原生 `<select>`，仅触发器 Token 化，原生弹出层为受控偏差；③ 请求/响应分屏结构可保留（受控扩展），视觉按 05 Token，不强制 45/55 双栏。Inspector/控制台等其它旧结构仍未确认、不引入 |
| D-013 | **统一 Toast 通知机制**（2026-12-21，永哥；设计见 `docs/governance/06-notification-toast-design.md`）：所有点击操作产生的成功提示、异常信息及原本的内联提示条/错误横幅/确认条/弹框提示统一改为右下角 Toast；成功绿色文字（`status-success`）、异常/错误红色文字（`status-danger`）；移除页面内提示内容与展示逻辑，同一消息只出现一次；保存冲突两步确认改为常驻交互 Toast（保留 `role="alertdialog"`、安全默认焦点、Escape、焦点归还，不自动丢草稿）；错误常驻、成功/信息自动消失；`未保存/已保存` 徽标、状态胶囊、空态属持续状态保留不迁入；不改 IPC/数据/状态机。**归 M0-004 实现，M0-003 不实现** |

完整依据见：

- `docs/governance/00-project-charter.md`
- `docs/governance/01-architecture-baseline.md`
- `docs/governance/02-product-ui-baseline.md`
- `docs/governance/03-delivery-governance.md`
- `docs/governance/04-roadmap-and-status.md`
- `docs/governance/05-visual-style-baseline.md`

不得由开发 AI 自行修改这些已确认决策；如需变更，必须提交架构偏差申请并由总监评审。

---

## 4. 长期目标架构

```text
React UI
  → Typed IPC Client
    → Tauri Commands（参数/DTO 转换与转发）
      → Application Use Cases
        → Domain + Execution + Ports
          → YAML / SQLite / Blob / Keychain / HTTP Adapters

CLI / MCP Server / Agent
  → 同一 Application 与权限层
```

核心约束：

- Domain 不依赖 Tauri、React、SQLx/rusqlite、reqwest 或 DTO。
- Application 只处理领域模型和端口，不重复实现 UI 业务。
- React 不能直接访问数据库、任意路径或任意网络。
- Tauri capabilities 仅开放必要 Command；不启用任意 FS/SQL/Shell/HTTP 插件。
- MCP/Agent 不得绕过 Application 直接操作传输或密钥。
- M0 不提前创建空 MCP/Agent Crate 或云后端。

### 当前 M0-002 物理结构

```text
crates/apix-core/          domain、contract、application、execution、ports
crates/apix-adapters/      YAML、SQLite、Blob、reqwest、UUID、compose
crates/apix-test-server/   loopback 可控 HTTP/1.1 测试服务
src-tauri/                 8 个 Command、ChannelSink、capabilities
src/contract/              Rust 生成 TS、typed client 与契约测试
src/App.tsx                最小 React 工作台
src/workbench.ts           执行事件与草稿辅助逻辑
docs/workspace-format.md   YAML 格式与并发规则
docs/ipc-events.md         IPC v2、事件与分页契约
```

### M0-002 已冻结 IPC 契约

1. IPC 版本为 `"2"`，工作区 `formatVersion` 为 `1`，独立管理。
2. `sequence`、`durationMs`、字节数等 u64 在线格式为十进制字符串。
3. 执行事件使用单一 `type` tagged union，不再使用 `type + kind` 双判别。
4. 时间统一 UTC RFC 3339，并在边界校验。
5. Domain 与 Contract 显式双向转换。
6. 新增有参 Command 需要 Rust 与前端参数/返回/错误契约测试。

---

## 5. 长期路线图

### M0：Walking Skeleton

```text
创建/打开工作区 → 保存 YAML → 重载
→ 执行 HTTP → 流式预览与 Blob → 取消 → 历史
```

目标不是功能数量，而是证明架构、契约、存储、取消和桌面交互可靠。

### v0.1：本地优先 API 调试器

后续工作流顺序：

1. 请求模型/执行补强：全部基础方法、Body、重定向、代理等。
2. 集合与工作区：多工作区、树、排序、复制、搜索、多标签。
3. 环境与变量：作用域、动态变量、敏感值。
4. 认证与 Keychain：继承、SecretRef、脱敏、回放。
5. 历史与大数据：保留策略、清理、回放、性能。
6. Postman v2.1/cURL 导入导出，保留脚本、不静默丢不支持项。
7. 快捷键、中英文、主题、自动更新、跨平台发布。

明确不在 v0.1：OpenAPI、Mock、断言执行、脚本执行、MCP、Agent、协作。

### v0.2：API 设计与调试工作台

四条独立线：

1. OpenAPI 3.x/Swagger 2.0、文档预览、集合生成、重导入合并。
2. 断言、顺序 Runner、CLI/headless、JUnit XML。
3. Axum Mock、Schema 合成、条件响应、延迟/错误、日志。
4. OAuth2、Cookie、代理记录、HAR、响应 Diff、大集合优化。

### v0.3：自动化与可嵌入

SDK/脚本沙箱 → MCP Server → MCP Client → Agent 草稿与解释 → 多步编排。

远期协作、云同步、WebSocket/GraphQL/gRPC、插件、浏览器版不进入当前范围。

---

## 6. 已经完成并验收的内容

### M0-001 / M0-001-R1：accepted

已形成 Git root commit：

```text
f660c88f6395f14d2843c358fa85731efc1625e6
feat: establish accepted M0-001 desktop foundation
```

内容：React/Tauri 工程骨架、apix-core 模块边界、health_check、最小 capabilities、Rust→TS 契约、IDE 应用壳、fmt/lint/typecheck/test/build 门禁。

评审结论与证据：

- `docs/reviews/M0-001-summary.md`
- `docs/reviews/M0-001-review.md`
- `docs/reviews/M0-001-R1-summary.md`
- `docs/reviews/M0-001-R1-review.md`
- `docs/reviews/evidence/M0-001-*`

已核验：Windows 原生 WebView2 真实 IPC、1080×740 深浅主题、800×600 中英文、86/86 R1 断言、前端 6/6、Rust 9/9。

未包含在该验收中：macOS/Linux、安装包、自动更新、工作区/HTTP/SQLite。

### M0-002 / M0-002-R1：accepted

已提交验收基线：

```text
799f6812540e7d00f35499fdc8c7b9286b2024a2
feat: establish accepted M0-002 workspace and execution baseline
```

评审记录：`docs/reviews/M0-002-review.md`、`docs/reviews/M0-002-R1-review.md`；总结：`docs/reviews/M0-002-summary.md`、`docs/reviews/M0-002-R1-summary.md`。

已实现并经复核确认（初稿 55/55 Rust、32/32 前端，R1 最终 32/32）：

- 逐请求 YAML 工作区、稳定 ID/revision、进程内乐观并发和原子写。
- Application 保存/加载/执行/取消/历史/正文区间用例。
- reqwest 流式、64KiB 预览、16KiB 单预览事件、Blob 分页。
- SQLite WAL、busy timeout、迁移、游标分页和四类历史状态。
- DecimalU64、单 tag 事件、UtcTimestamp、Domain/DTO 转换。
- React 最小工作台和真实桌面保存/重载/执行/取消/历史流程。
- 可控本地 HTTP 测试服务。

### M0-003：accepted（2026-12-21 复核通过，基线 `b12909e` 已提交）

- 提示词：`docs/prompts/M0-003-hardening-and-acceptance.md`（含视觉基线补充）；总结：`docs/reviews/M0-003-summary.md`；复核：`docs/reviews/M0-003-review.md`。
- 主要成果：跨进程 OS 文件锁（2s 超时/崩溃自动释放）、`.apix/pending-tx.json` 多文件事务与恢复、严格 `.tmp` 清理；Blob/历史故障注入不变量、实例锁门控启动清理与孤儿 Blob 回收；本地 loopback TLS 实测、`TLS_ERROR` 错误分类与仅测试 CA seam；UI 断连语义；M0-002 全部 6 项遗留 P2 关闭；M0 总验收对照与三份文档更新。
- 独立复跑：前端 37/37（+5）、Rust 89 passed + 1 ignored（+34，ignored 为锁竞争子进程辅助入口）；`build:m0` 与证据日志一致；真实桌面 `tls` 24、`conflict` 45、`compact` 196 项检查 PASS（隔离标识符 `dev.apix.desktop.m003smoke`，800×600 原生客户区）。
- 未验证/已知项：macOS/Linux、安装包、事件重放/状态查询、历史保留清理、浅色主题真实桌面截图（M0-004 补）；R-015 冲突/加载后侧栏列表摘要仍显示旧 URL（M0-004 修）；TLS 横幅/冲突框仍复用旧内联 CSS，按 D-013 在 M0-004 改 Toast + 05 Token 并重拍证据。
- 9 张历史 `M0-002*.png` 已像素级脱敏（合成敏感字面量 → `[REDACTED]`）；`M0-003-*` 证据 21 个文件（`*.log` 已以 `git add -f` 纳入基线 `b12909e`）。

### M0-004：accepted（2026-12-21 复核通过，基线 `2795d52` 已提交）

- 提示词：`docs/prompts/M0-004-visual-migration-and-toast.md`；总结：`docs/reviews/M0-004-summary.md`；复核：`docs/reviews/M0-004-review.md`。
- 主要成果：方案 01 石墨工作台 v1.0 全量视觉迁移（`src/tokens.css` + `src/styles.css` 全 Token，dark/light/`system` 映射）；真实 48px 活动栏（仅“请求工作区/历史”两模块，20px 内联 SVG，键盘可达）；原生 `<select>` 受控偏差、状态胶囊 2xx/3xx/4xx/5xx/取消/TLS 语义映射、未保存圆点；06 统一右下角 Toast（成功绿/错误红、错误常驻、成功/信息自动消失、同 key 去重、最多 4 条、确认交互 Toast 保留 `role="alertdialog"`/焦点/Escape、切语言已显示 Toast 随译），移除全部内联提示/错误条/确认条；R-015 列表摘要刷新修复；`styles.guard.test.ts` 裸值静态守护。
- 独立复跑：前端 73/73（App 43 + workbench 9 + client 6 + presentation 5 + toast 6 + styles.guard 4；旧 37 项保留）、Rust 89 passed + 1 ignored（未改 Rust）；`build:m0` 仅 `index.html`+`assets/main-*`；真实桌面 5 模式（layout/tokens/chips/toast/compact）全 PASS、`consoleErrors=[]`、对比度全部 ≥4.5、脱敏 0 命中；46 个 `M0-004-*` 证据（7 个 `*.log` 需 `git add -f`）。
- 未验证/受控偏差：原生 `<select>` 弹出层；无 Inspector/控制台/旧断点；活动栏键盘、Toast 4 条上限/悬停暂停、历史列表查询失败等由 jsdom 覆盖；macOS/Linux、安装包未验证；`system` 主题经 CDP 模拟。
- 提交基线时：只暂存 `src/` 前端新/改文件、`tsconfig.m0.json`、`docs/development.md`、`docs/reviews/M0-004-*`，排除 `vite.config.ts`、原型与未跟踪旧资料、`.workbuddy/`。

---

## 7. 当前最重要的工作：M0-002-R1（已完成并通过复核）

> 2026-12-21 更新：R1 已交付并由总监复核通过，复核记录见 `docs/reviews/M0-002-R1-review.md`；M0-002/M0-002-R1 转 `accepted`，基线已提交，M0-003 解锁待设计下发。下方 P1/P2 清单保留作为历史背景与 M0-003 非阻塞观察来源（见复核第 5 节）；**M0-003 必须承接的遗留项已固化到 `docs/governance/04-roadmap-and-status.md` 第 7 节，下发 M0-003 提示词时必须逐条带上**。

正式评审：`docs/reviews/M0-002-review.md`  
R1 提示词：`docs/prompts/M0-002-R1-review-fixes.md`
R1 开发总结：`docs/reviews/M0-002-R1-summary.md`
R1 总监复核：`docs/reviews/M0-002-R1-review.md`

### P1-001：真实过期 revision 冲突未验证

只有后端与 jsdom 测试，没有原生桌面冲突证据。R1 必须：

- 第二次真实保存推进 revision，再保存旧草稿 A。
- UI 显示 SAVE_CONFLICT，Dirty 与 A 保留，YAML 仍为第二次保存内容。
- 重新加载需确认或保留草稿副本，不能无提示丢弃 A。

### P1-002：执行握手与早取消竞态

- Started 可能先于 execute Promise 返回；终态也可能先达。
- 旧执行事件可能污染新执行；等待响应头期间取消按钮存在不可用窗口。
- 必须定义活动 executionId、启动握手、迟到事件、终态先达、取消先达的确定规则。
- 真实桌面 `/hang-headers` 与 `/stall-body` 均需取消验证。

### P1-003：保存/加载异步响应可能覆盖新状态

- 保存中用户继续编辑，旧响应可能覆盖新草稿并清 Dirty。
- 慢加载 A 后选择 B，A 的响应可能覆盖 B。
- 必须冻结编辑或采用 draftVersion/活动身份保护，并加竞态测试。

### P2-001：失败状态 chip 红底红字

- `.status-led` 与 `.status-chip.status-failed` 样式冲突。
- 800×600 中文截图已有实心红块证据。
- 修复后必须在真实 WebView 断言 `color !== backgroundColor` 且文本非空，并补中英文失败截图。

### P2-002：证据脱敏与构建边界

- 新 smoke 不再把 Authorization/敏感 query 明文写进仓库证据。
- 新 smoke 用独立工作区，不读取或清理用户 app-data。
- `vite.config.ts` 当前含他人 design-demos 构建入口，不能作为 M0-002 成果提交；不得擅自回滚，需证明主应用独立构建。

### R1 解锁条件（已满足，2026-12-21）

收到 `docs/reviews/M0-002-R1-summary.md` 后，总监必须逐项复核 P1/P2、真实桌面日志/截图、竞态测试和独立主应用构建。复核通过后：

1. M0-002 标记 accepted —— 已完成。
2. 按用户要求提交 M0-002/R1 Git 基线 —— 已完成（2026-12-21，仅选择性暂存 M0 所属文件，排除原型、`vite.config.ts` design 入口与 `.workbuddy/`；证据日志以 `git add -f` 纳入）。
3. 解锁并重新设计 M0-003 —— 已解锁，提示词待总监设计下发；必须承接 `docs/governance/04-roadmap-and-status.md` 第 7 节的 M0-002 遗留项。

---

## 8. Git 与工作区边界（非常重要）

### 已提交

- `f660c88`：M0-001/R1 基线（59 个文件，`feat: establish accepted M0-001 desktop foundation`）。
- `799f681`：M0-002/M0-002-R1 验收基线（102 个文件，`feat: establish accepted M0-002 workspace and execution baseline`；仅选择 M0 所属文件，证据日志以 `git add -f` 纳入）。
- `b12909e`：M0-003 验收基线（76 个文件，`feat: establish accepted M0-003 hardening baseline`；同批含 M0-003 代码/证据、总监治理文档 `02/04/05/06/README/HANDOFF/prompts` 与 9 张历史 `M0-002*.png` 脱敏修订；证据日志以 `git add -f` 纳入）。
- `2795d52`：M0-004 验收基线（62 个文件，`feat: establish accepted M0-004 visual and toast baseline`；前端视觉/Toast 实现、`tsconfig.m0.json`、`development.md`、总结/复核与 46 个 `M0-004-*` 证据；7 个 `*.log` 以 `git add -f` 纳入）。

已推送至远程 `origin https://github.com/caiyq925-cell/apix-rust`（main）。

### 未提交（工作区事实，归属未定）

- `vite.config.ts` 中由其他会话加入的 design-demos 构建入口（文件保持修改状态，未纳入任何 M0 基线）。
- `design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`。
- `docs/design-system/`：原 **Split Workbench 1.0** 设计系统（`README.md`、`tokens.css`、两份 prompts）已于 2026-12-22 按用户要求**同步更新为当前 Route A v3.0 标准**：README 重写为 05 §14 摘要并声明退役旧规格，`tokens.css` 镜像 `src/tokens.css`，两份提示词更新为 Route A 布局/Token；历史旧配色规格已清除，生产代码仍以 `src/tokens.css` 与 05 §14 为准。
- `.workbuddy/`（总监记忆目录，不纳入产品提交）。

### 不属于当前开发任务，禁止误删/误改/混入提交

- `design-demos/`（含非基线方案探索原型与旧截图）
- `output/`
- `src/design-concepts/`
- `src/design-main.tsx`
- `docs/design-system/`（已按 Route A v3.0 更新并声明退役旧 Split Workbench 规格，指向 05 §14 与 `src/tokens.css`）
- `vite.config.ts` 中由其他会话加入的 design-demos 构建入口
- `.workbuddy/`（总监记忆，禁止删除）

这些是当前工作区事实，不代表其归属已确定。需要隔离构建或提交时，应只选择明确属于本任务的文件/hunk；不得使用 `git add .` 或 `git commit -a` 粗暴提交。

### 提交规则

- 用户明确要求时才提交。
- 提交前 `git status --short --branch`，逐项核对暂存清单。
- 不 push、不 amend、不 rebase、不 reset/clean、不改 Git 配置。
- 不覆盖用户未提交工作。
- 未 accepted 的任务不得提交为验收基线；M0-004 已 accepted，但基线提交仍须等永哥明确要求。

---

## 9. M0-003 已验收并提交；M0-004 已验收（视觉基线 + 统一 Toast）

- **M0-003（accepted，基线 `b12909e` 已提交）**：`docs/reviews/M0-003-summary.md` + `docs/reviews/M0-003-review.md`。已完成工作区多进程 OS 锁与恢复、Blob/历史故障注入与启动清理、TLS 本地实测与 `TLS_ERROR`、UI 断连语义、M0-002 全部 6 项遗留 P2 与 M0 总验收。复核通过后按用户要求选择性提交（同批含 05/06 治理文档与 9 张历史 PNG 脱敏，证据日志 `git add -f`）。
- **M0-004（accepted，基线 `2795d52` 已提交）**：提示词 `docs/prompts/M0-004-visual-migration-and-toast.md`；总结 `docs/reviews/M0-004-summary.md`；复核 `docs/reviews/M0-004-review.md`（通过）。已实现 05 §11 全量视觉迁移（Token/主题含 `system` 映射、48px 活动栏仅请求/历史真实模块、232/min 200 侧栏、36 标签、26 状态栏、32 控件/行、按钮/输入/方法色/状态胶囊 3xx/4xx/5xx/取消/超时、未保存圆点、代码区 Token、裸值静态守护测试）、D-012 三项决策（活动栏/原生 `<select>` 受控偏差/分屏 Token 化不强制 45/55）、D-013 统一右下角 Toast（`06-notification-toast-design.md`）、R-015 摘要刷新修复、浅色主题真实桌面证据与明暗×双尺寸×中英截图/对比度实测；删除内联提示与死样式；未修改未跟踪的 `docs/design-system/`、`design-demos/`、`src/design-*` 等文件。基线 62 个文件（前端新/改、tsconfig.m0.json、development.md、总结/复核与 46 个 `M0-004-*` 证据，7 个 `*.log` 以 `git add -f` 纳入）。
- **视觉唯一基线（D-011）**：`docs/governance/05-visual-style-baseline.md`；**当前生效 §14 v3.0「Route A 精密工业极客风」**（冷炭黑 + 钛银白 + 电光青 + 2/4/6px 微倒角 + 1px 微光装配线；深色默认/浅色冷中性+深青；实现真相源 `src/tokens.css`，静态守护 `src/styles.guard.test.ts`）。§1–§13（方案 01/§12 v1.1/§13 Dracula）仅作历史记录；`docs/governance/assets/` 中 v1.0 docx/Token CSS 仅归档参考。后续任何新页面/组件/样式调整下发任务时必须写明“先读 05 §14 与 `src/tokens.css` 并严格遵守”。
- **通知与反馈设计（D-013）**：`docs/governance/06-notification-toast-design.md`——所有点击操作成功/异常提示与确认统一改为右下角 Toast（成功绿色文字 `status-success`、错误红色文字 `status-danger`，错误常驻、成功/信息自动消失），移除页面内提示条/错误横幅/内联确认条及展示逻辑；保存冲突两步确认改为常驻交互 Toast（保留 `role="alertdialog"`、安全默认焦点、Escape、焦点归还、不丢草稿）；`未保存/已保存` 徽标、状态胶囊、空态属持续状态保留不迁入 Toast；不改 IPC/数据/状态机。
- **旧设计资料**：`docs/design-system/` 已同步为 Route A v3.0 摘要/镜像并退役旧规格；`design-demos/`、`src/design-*`、`output/` 为未跟踪/非任务文件，保持原状不触碰；生产代码只引用 `src/tokens.css` 与 05 §14。

历史规划方向（已并入 M0-003 或后续 v0.1）：

1. 多进程工作区文件锁/单实例策略与跨文件写入失败恢复。
2. 历史/Blob 写入故障注入、崩溃恢复与清理策略。
3. UI 断连/重连的事件重放或运行中状态查询。
4. HTTPS/TLS 实测与证书错误体验。
5. Windows/macOS/Linux 的真实构建与运行证据、安装包基础。

当前延期，不塞入 R1：完整历史正文翻页 UI、多标签、变量、Keychain、OpenAPI、Mock、MCP、Agent。

---

## 10. 评审标准与证据要求

每个任务按以下六项审核：

1. 范围：完成目标且无计划外功能。
2. 架构：依赖方向、真相源、统一管线与权限未被破坏。
3. 产品：空态、错误、取消、冲突和恢复路径完整。
4. 交互：真实桌面操作、紧凑 IDE、双尺寸/语言状态可读可用。
5. 质量：测试、类型、构建和运行证据真实。
6. 安全：无明文凭据、任意路径/SQL/网络入口，无证据泄露。

结论只能为：

- 通过
- 有条件通过（指定修正后解锁）
- 驳回返工
- 阻塞

问题等级：P0 停止后续；P1 当前任务返工；P2 登记并限期修复。

**没有证据即未验证；smoke 全 PASS 只代表已覆盖断言通过，不代表未覆盖场景没有缺陷。**

---

## 11. 新 AI 接手后的第一步

1. 阅读本文件和 `docs/governance/` 七份基线（`00`–`06`，尤其 `05-visual-style-baseline.md` 与 `06-notification-toast-design.md`）。
2. 阅读 `docs/reviews/M0-004-review.md`（M0-004 已 accepted）；M0 四里程碑已全部 accepted，`v0.1` 尚未规划下发。
3. 运行 `git status --short --branch`，确认 M0-004 开发改动与提交状态、他人的未提交工作。
4. 若永哥要求提交 M0-004 基线，按 §6「M0-004」的提交清单选择性暂存；若永哥要求启动 v0.1，先由总监按 roadmap §2 设计 1–3 个目标与提示词再下发，不得自行开工。
5. 不直接提交未验收任务；不覆盖他人未提交工作。
6. 更新状态与风险必须基于本轮新证据，不照抄本快照。

---

## 12. 常用文件索引

| 用途 | 路径 |
| --- | --- |
| 项目总纲 | `docs/governance/00-project-charter.md` |
| 架构基线 | `docs/governance/01-architecture-baseline.md` |
| 产品/UI 基线 | `docs/governance/02-product-ui-baseline.md` |
| 交付治理 | `docs/governance/03-delivery-governance.md` |
| 实时路线图/风险 | `docs/governance/04-roadmap-and-status.md` |
| Apifox + Postman 功能基线 | `docs/product/apifox-feature-baseline.md` |
| Apifox + Postman 融合开发计划 | `docs/product/feature-integration-development-plan.md` |
| V0.1-005 集合树初审 | `docs/reviews/V0.1-005-review.md`（驳回返工） |
| V0.1-005-R1 返工复核 | `docs/reviews/V0.1-005-R1-review.md`（通过，accepted） |
| V0.1-006 初审 | `docs/reviews/V0.1-006-review.md`（驳回返工，历史记录） |
| V0.1-006-R1 返工复核 | `docs/reviews/V0.1-006-R1-review.md`（通过，accepted） |
| V0.1-007 初审复核 | `docs/reviews/V0.1-007-review.md`（驳回返工，历史记录） |
| V0.1-007 返工总结 | `docs/reviews/V0.1-007-summary.md`（C1–C5 已关闭） |
| V0.1-007-R1 返工复核 | `docs/reviews/V0.1-007-R1-review.md`（通过，accepted） |
| V0.1-008 提示词 | `docs/prompts/V0.1-008-variable-scopes-dynamic-variables.md`（ready，待转交） |
| V0.1-007 桌面证据 | `docs/reviews/evidence/V0.1-007-desktop-smoke.json`、`V0.1-007-{rust,frontend}-gates.log` 与 17 张 `V0.1-007-*.png`（返工后最终源码同源） |
| 视觉唯一基线（当前 §14 v3.0 Route A） | `docs/governance/05-visual-style-baseline.md`（§14 生效；§1–§13 历史）；实现真相源 `src/tokens.css`；静态守护 `src/styles.guard.test.ts` |
| 通知与反馈设计（统一 Toast，已在 M0-004 实现） | `docs/governance/06-notification-toast-design.md`（D-013） |
| 视觉规范源文档归档 / Token CSS | `docs/governance/assets/APIX-UI-Style-Guide-Scheme01-v1.0.docx`、`docs/governance/assets/apix-style-v1.0-tokens.css` |
| 开发与运行指南 | `docs/development.md` |
| 工作区格式 | `docs/workspace-format.md` |
| IPC/事件契约 | `docs/ipc-events.md` |
| M0-002 开发总结 | `docs/reviews/M0-002-summary.md` |
| M0-002 总监评审 | `docs/reviews/M0-002-review.md` |
| M0-002-R1 复核 | `docs/reviews/M0-002-R1-review.md` |
| M0-002-R1 提示词 | `docs/prompts/M0-002-R1-review-fixes.md` |
| M0-003 开发总结 | `docs/reviews/M0-003-summary.md` |
| M0-003 总监复核 | `docs/reviews/M0-003-review.md` |
| M0-003 提示词（含视觉/通知补充，已执行） | `docs/prompts/M0-003-hardening-and-acceptance.md` |
| M0-004 开发总结 | `docs/reviews/M0-004-summary.md` |
| M0-004 总监复核 | `docs/reviews/M0-004-review.md` |
| M0-004 提示词（已执行） | `docs/prompts/M0-004-visual-migration-and-toast.md` |
| 全部证据目录 | `docs/reviews/evidence/` |

---

## 13. 当前一句话交接

**M0 四个里程碑（M0-001/R1、M0-002/R1、M0-003、M0-004）均已 accepted 并提交基线（依次 `f660c88`、`799f681`、`b12909e`、`2795d52`），并已推送至 GitHub `caiyq925-cell/apix-rust`（main）。v0.1 已由总监推动完成 5 个任务——V0.1-001 请求编辑器补强、V0.1-002 环境与变量、V0.1-003 密钥管理与认证、V0.1-004 敏感变量、V0.1-005 集合树（含 R1 返工复核）——全部 accepted；V0.1-001~004 基线为 `11100f5`，V0.1-005 基线为 `cedb439`（均未 push）。视觉基线当前生效为 **05 §14 v3.0 Route A 精密工业极客风**（2026-12-22，取代 §12 v1.1 / §13 Dracula；实现真相源 `src/tokens.css`，浅色同步冷中性+深青）。当前进度、下一步与边界见 §15。`docs/design-system/` 已按用户要求更新为 Route A v3.0 退役指向；未跟踪的 `design-demos/`、`src/design-*`、`output/`、`docs/proposals/` 保持原状不触碰。**

---

## 14. 2026-12-22 架构决策确认与下一步（最新，优先于上文历史快照）

### 14.1 已确认的决策基线（D-014–D-063）

- 永哥 2026-12-22 正式采纳 D1–D50 全部决策（13 项带 ★ 全部选 A），锁定：项目代号 **API Studio** / 显示名 **apix-rust**；Rust + Tauri 2 + React；v0.1 HTTP 优先、Windows + macOS；macOS CI Runner 优先、**正式发布前必须有真实 Mac 环境验收**，Linux 暂缓但架构不设限；自研 Harness + OpenAI Compatible API 优先（不绑 ChatGPT 账号/内置模型）；MCP 共用 Core 业务服务层（v0.1 附着已运行 Core）；压测 Native + JMeter 分级兼容并评估 k6；项目文件 YAML 内核 + 项目目录 + `project.json` 元数据；插件预留完整生态（原则前置、API 后冻结）；推进顺序 TDD V0.2 → 工程规范 → 接口草案 → PoC → 开发。
- 完整条款与 D1–D50 ↔ D-014–D-063 映射：`docs/governance/07-decision-register.md`；摘要已同步 `01-architecture-baseline.md` §11、`02-product-ui-baseline.md` §9、`00-project-charter.md`、`04-roadmap-and-status.md` §9（路线）与 §4.1（风险 R-016–R-063）。
- 提案原文保留在 `docs/proposals/2026-12-22-*.md`（11 份提案 + 决策总表）；PRD V0.2 与 TDD V0.1 的评审意见在 `2026-12-22-prd-v02-and-tdd-v01-review.md`。

### 14.2 按确认决策落地的文档（2026-12-22 新建）

| 文档 | 说明 |
| --- | --- |
| `docs/product/PRD.md` | 产品需求基线 v1.0（长期全景，D-053）；含目标用户/NFR/阶段退出条件/术语表/决策索引/13 项待技术验证 |
| `docs/tdd/01`–`14` | TDD V0.2：01 系统架构、02 核心数据模型、03 API 执行引擎、04 AI Harness、05 MCP、06 插件、07 安全、08 事件与任务、09 测试与质量、10 指标与报告、11 测试引擎、12 Mock 引擎、13 导入管线、14 压测引擎（03/04/05/06 已按评审修订；11–14 新增待评审） |
| `docs/engineering/standards.md` | 工程实施规范 V1.0（引用 `03-delivery-governance.md`；Git 工作流/代码规范/测试规范/许可证制度/ADR 流程；不新建仓库） |
| `docs/tdd/drafts/` | 3 份接口草案：ToolSpec/能力点、任务状态表+`tool_operations`、请求模型 v2 信封 |
| `docs/governance/license-inventory.md` | 许可证清单（未登记不得引入） |
| `docs/proposals/2026-12-22-*.md` | 11 份提案 + 决策总表（已确认记录，保留作依据） |

### 14.3 下一步（无进行中开发任务）

1. **TDD V0.2**：03/04/05/06 核心四份已按评审修订（D-064–D-071，永哥拍板 T1–T8 全部按总监建议）；下一步评审新增 11–14 四份（测试/Mock/导入/压测）。
2. **工程实施规范 V1.0** 定稿。
3. **3 份接口草案**定稿。
4. **阶段 0 剩余 PoC**（Timebox，决策记录/ADR，代码不留仓库）：MCP STDIO → JS Runtime → JMX → Harness → WASM 插件 → 多协议 → Performance Worker → Keychain → macOS 验证。
5. 之后才进入 v0.1 开发；每轮 1–2 目标，按 `03-delivery-governance.md`，accepted 后才提交。

### 14.4 边界与注意事项

- 现有仓库 `D://Users//AI//apix-rust` 即 apix-rust 仓库，**不新建仓库、不重排目录**（D-058）；现有 crate 边界保留；新增 `apix-agent`/`apix-mcp` 等到设计定稿后再建。
- **已提交 `cedb439`**：V0.1-005 代码/证据/总结/复核、Route A v3.0 视觉与治理基线、Apifox/Postman 基线及融合开发计划、V0.1-005/R1/V0.1-006 提示词。
- **仍未提交/未跟踪**：`docs/product/PRD.md`、`docs/proposals/`、`docs/tdd/`、`docs/engineering/`、`docs/design-system/`、`docs/adr/`、`docs/reviews/TDD-*`、`README.md` 等；`git status` 中 `vite.config.ts` 与旧未跟踪原型/`.workbuddy/` 等继续不触碰。
- 既有 M0 基线（`f660c88`/`799f681`/`b12909e`/`2795d52`）已推送远端；本轮只改文档，未提交未 push。


---

## 15. v0.1 开发进度（2026-12-22 总监推动，最新，优先于 §14 的「下一步」）

### 15.1 两处路线修正（已登记 07 §2.8，D-072 / D-073）

- **D-072 提前启动 v0.1**：不再等待 TDD 11–14 评审、工程规范定稿、3 份接口草案与全部 PoC；v0.1 第一个开发目标已下发并完成。**修正 D-062** 的「v0.1 未完成前置不得开工」门禁。
- **D-073 v0.1 不做请求模型 v2 信封迁移**：在现有 v1 请求模型（`formatVersion: 1`）上做最小向后兼容扩展；v2 信封（协议判别 + 扩展体 + `assertions` 分离）推迟到 v0.2 引入多协议/断言时单独立项。**修正 D-064** 的「v0.1 直接采用 v2 格式」。

依据：总监 2026-12-22 对「设计过度前置、交付不足」的评审结论；永哥随后逐任务转交开发并确认。§14.3 所列「TDD 11–14 → 工程规范 → 接口草案 → PoC → 开发」已不再阻塞 v0.1（11–14 四份 TDD 标 `provisional` 搁置，待对应模块临近开发再评审）。

### 15.2 已完成并 accepted（基线 `11100f5`，未 push）

| 任务 | 内容 | 提示词 | 复核 | 净增测试 |
| --- | --- | --- | --- | --- |
| V0.1-001 | 请求编辑器补强：7 方法白名单、Form-urlencoded Body、响应 JSON 格式化 | `docs/prompts/V0.1-001-request-editor.md` | `docs/reviews/V0.1-001-review.md` | Rust +12 / 前端 +9 |
| V0.1-002 | 环境与变量：多环境 CRUD、环境级变量、`{{var}}` 引用解析、未解析报错 | `docs/prompts/V0.1-002-environments-variables.md` | `docs/reviews/V0.1-002-review.md` | Rust +21 / 前端 +10 |
| V0.1-003 | 密钥管理与认证：OS Keychain（keyring 3.6.3）、SecretRef、Bearer/Basic/API Key | `docs/prompts/V0.1-003-auth-and-keychain.md` | `docs/reviews/V0.1-003-review.md` | Rust +36 / 前端 +8 |
| V0.1-004 | 敏感变量：环境变量 secret 类型、SecretRef 解析、敏感值集合脱敏 | `docs/prompts/V0.1-004-secret-variables.md` | `docs/reviews/V0.1-004-review.md` | Rust +11 / 前端 +4 |
| V0.1-005 | 集合树：新旧 `collection.yaml` 兼容升级、集合/文件夹/请求 CRUD、placement、tree_move、乐观并发、事务恢复、Route A 树 UI、Toast 删除确认；含 R1 草稿保护/同父级移入/严格解析/证据返工 | `docs/prompts/V0.1-005-collection-tree.md`、`docs/prompts/V0.1-005-R1-review-fixes.md` | `docs/reviews/V0.1-005-R1-review.md` | Rust 169→189（+20，含 R1 +1）；前端 108→123（+15，含 R1 +5） |

- **当前门禁基线**：Rust 189 passed + 1 ignored；前端 7 文件 123 passed；V0.1-005 真实桌面 R1 88 项 PASS，原 V0.1-001~004 桌面证据均保留通过。
- **当前能力闭环**：能建多集合/递归文件夹/请求并排序移动 → 保存请求用例与响应示例的前置基础（请求 name/placement 已具备）→ 配环境（含敏感变量）→ 配认证 → 执行 HTTP → 看响应（JSON 高亮/格式化/空态）→ 看历史；V0.1-006 Saved Example 尚未实现。
- **视觉基线现状**：**`05-visual-style-baseline.md` §14 v3.0「Route A 精密工业极客风」为当前唯一生效标准**（冷炭黑 `#0d0e11`/钛银白 `#f4f4f5`/电光青 `#06b6d4`+`#22d3ee`、2/4/6px 微倒角、1px 微光装配线、无模糊阴影/无 `9999px` 胶囊/无紫色；浅色冷中性+深青 `#0e7490`），取代 §12 v1.1 与 §13 Dracula。`src/tokens.css` 为 Token 真相源，`src/styles.css` 仅消费 Token，`src/styles.guard.test.ts` 5 项守护；已完成品牌/Header（22px 银色右翼 SVG、去 `LOCAL WORKBENCH`、电光青微徽章）、一体化 Omnibar、紧凑数据网格、6px 可拖拽分割条与持久化、36px 响应面板标题栏（含 TPS/Cookies）及 1280×800/960×600 布局验证。此前历史审查 `docs/reviews/APIX-视觉提案合规审查与落地报告.md` 仅作记录。

### 15.3 下一步（总监建议，待永哥确认）

1. **V0.1-005 集合树**：R1 返工复核**通过**（`docs/reviews/V0.1-005-R1-review.md`），状态 accepted；基线已提交为 `cedb439`，尚未推送。
2. **下一步**：生成并下发 **V0.1-006 Saved Example / DebugCase** 提示词；之后按融合计划 Wave 1 B02–B07 推进。
3. v0.1 过 Gate A 后才进入 Wave 2 的 v0.2 资产层；脚本与性能任务分别等待 POC-JS-001、POC-PERF-001。

### 15.4 边界与当前事实（承接 §14.4）

- V0.1-001~004 基线为 `11100f5`（144 文件），并由 `e13236d` 记录交接；V0.1-005 与当前 Route A v3.0 视觉/治理/产品基线的验收提交为 `cedb439`（90 文件，main ahead 3，未 push）。
- 受保护路径：`design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`vite.config.ts` 的 design 入口、`src-tauri/tauri.v01001release.conf.json` 等不触碰；`docs/design-system/` 仅按用户要求更新为 Route A v3.0 镜像/退役指向，不再保留旧 Split Workbench 规格；既有 M0 基线与 2026-12-22 治理文档均保留。
- 每个任务的提示词 / 开发总结 / 复核 / 证据均落在 `docs/prompts/` 与 `docs/reviews/`，新 AI 按 §12 索引 + 本表即可续接，无需重读全部历史。

---

## 16. 2026-12-23 V0.1-006 Saved Example / DebugCase（R1 复审通过，accepted）

- 状态：**accepted（2026-12-23 R1 返工复审通过并提交验收基线）**。初审 `docs/reviews/V0.1-006-review.md` 保留为历史驳回记录；C1–C4 已全部关闭，最终复核见 `docs/reviews/V0.1-006-R1-review.md`；验收基线已提交 `1a08d67`（未推送），V0.1-007 已解锁且提示词已生成待转交。
- 基线：`1a08d67`（父提交 `c96205d`，49 个文件，未 push）；未包含/覆盖/回滚 `vite.config.ts`、`design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`src-tauri/tauri.v01001release.conf.json` 及其他会话并发文件。
- 交付内容：workspace `formatVersion: 1` / IPC `"2"` 下的 4 个 Command（`example_list`/`example_load`/`example_save`/`example_delete`）、Example YAML 从属布局 `requests/<requestId>/examples/<exampleId>.yaml`、200 上限、乐观并发 `SAVE_CONFLICT`、请求删除级联与恢复、响应头脱敏、Route A 用例面板/名称对话框/统一 Toast 安全确认/只读示例响应/保存当前 completed 响应快照；未新增 Cargo/npm 依赖、未新增 `ExecutionEvent`、未写 SQLite 历史/Blob。
- 自检门禁（返工后）：Rust 206 passed + 1 ignored（原 189+1，净增 17；返工前 202+1 基础上 +4）；前端 8 files / 138 passed（原 7 files / 123 全部保留，净增 15；`styles.guard.test.ts` 5 项保留）；`cargo fmt --check`、clippy `-D warnings`、check、test、`pnpm format:check/lint/typecheck/typecheck:m0/contract:check/test/build:m0` 全部退出码 0。日志：`docs/reviews/evidence/V0.1-006-{rust,frontend}-gates.log`。
- 复审独立验证：前端 Vitest 8 files / 138 passed；Biome format 32 / lint 33 无修复；Rust 全量 206 passed + 1 ignored；Example 专项 13 passed；真实桌面 81/81 checks PASS、`consoleErrors=[]`、`exceptions=[]`、13 张截图；`git diff --check` 退出码 0，`.box-agent-scratch/v01006` 已清理。
- 真实桌面（Windows 11 + WebView2，隔离标识符 `dev.apix.desktop.v01006smoke`，隔离 appdata 已删除）：`docs/reviews/evidence/V0.1-006-smoke-desktop.json` 81/81 checks PASS，`consoleErrors=[]`、`exceptions=[]`；13 张截图 `V0.1-006-examples-*.png` + `V0.1-006-example-delete-confirm-1280x800-dark-zh.png`。实际窗口 1280×800；960×600 / 800×600 使用 CDP `Emulation.setDeviceMetricsOverride`，**原生窗口缩放未验证**。覆盖旧工作区字节不变、首次保存 Example 才创建目录、两次重启持久化、clean/dirty 加载确认、本地回环发送、保存响应与脱敏、只读示例响应、无历史副作用、重命名/复制/删除确认（Escape/Tab/焦点归还）、删除请求级联示例目录。
- 未验证/偏差：macOS/Linux 与安装包；960×600/800×600 原生窗口缩放；真实桌面未重复执行旧环境/认证等完整链路（既有自动化测试全部保留通过）。返工后：面板关闭只读 `example_list` 摘要，不调用 `example_load`；面板打开后真实 WebView 用 `IntersectionObserver` 仅对可见行懒加载方法+URL 详情，无该 API 环境回退前 8 项有界批次（200 项场景 ≤8 次），带请求序号守卫。`example_list`/`example_load` 只读不加写锁，`example_list` 跳过并发删除后消失的条目；`example_save`/`example_delete` 复用工作区锁与原子写。
- 返工关闭：**C1（P1）** 解析后内容校验只保留在 Application，repository 改用 `validate_saved_example_request_storage` 纯结构校验，模板 `{{payload}}` JSON Body、动态 Header、模板 URL 保存/list/load/重启回归通过；**C2（P2）** `example_list` 跳过并发删除消失条目并补确定/并发测试；**C3（P2）** 面板关闭零 `example_load`、打开后可见行懒加载与 200 项有界回退；**C4（P2）** 响应 Header token/CRLF/NUL/≤256/总字节 ≤65536 校验先于脱敏并补中英文映射。
- 真实桌面返工后复跑：81/81 checks PASS、`consoleErrors=[]`、`exceptions=[]`、13 张截图更新（`V0.1-006-smoke-desktop.*` 与 `V0.1-006-tauri-dev.log` 已刷新）；证据已随 `1a08d67` 提交，未 push。
- 下一步：已解锁 **B02 / V0.1-007 请求编辑器补全 + BUG-001 窗口稳定性**；可直接转交 `docs/prompts/V0.1-007-request-editor-and-window-stability.md`。提示词已带入 `docs/product/feature-integration-development-plan.md` §0.6 的 BUG-001 原生矩形/视口回归与证据要求；未解决前 V0.1-007 不得 accepted。

---

## 17. 2026-12-23 V0.1-007 请求编辑器补全 + BUG-001 窗口稳定性（R1 复审通过，accepted）

- 状态：**accepted（2026-12-23 R1 返工复审通过并提交验收基线）**。初审 `docs/reviews/V0.1-007-review.md` 与返工总结 §11 保留为历史记录；最终复核见 `docs/reviews/V0.1-007-R1-review.md`；C1–C5 全部关闭。验收基线已提交 `3580b64`（未 push）；V0.1-008 已解锁且提示词已生成待转交。
- 代码基线：`8d02c69`（`main`，V0.1-006 文档基线，复核记录已对齐）+ 任务工作树改动；未包含/覆盖/回滚 `vite.config.ts`、`design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`src-tauri/tauri.v01001release.conf.json` 及其他会话文件。
- 交付范围：
  - **目标 A/B（请求编辑数据模型/契约/存储/执行）**：`BodyKind` 扩为 8 值（`none|json|raw|formUrlEncoded|xml|binary|graphql|formData`）；`RequestDraft`/`RequestDefinition`/`SavedExampleRequest` 与 YAML 新增 `pathParams`、`multipartFields`、`bodyFileName`、`graphqlVariables`、`graphqlOperationName`（缺省兼容/空值省略，`formatVersion:1` 不变，无新 Command、无新依赖）；Path `:name`/`{name}` 占位符扫描/校验/UTF-8 段编码，XML/Binary（严格规范 Base64、2 MiB）/GraphQL JSON envelope（variables 必须 JSON 对象）/multipart（文本+文件、边界生成、Content-Type 冲突校验）执行与回环字节验证；旧请求/旧 Example 读取与首次保存不重写旧 Example。返工修复 C3 校验按激活模式/disabled 行分流（Application 与 storage 共用）与 C4 boundary 冲突检查转义/解码后最终字节并递增重试。
  - **目标 C（Route A 请求/响应工作区 UI）**：Path 参数区+检测/缺失提示/添加缺失项；Headers Bulk Edit 保留 enabled 语义；8 种 Body 编辑器（Text/XML/Binary 文件选择与清除/GraphQL 字段/multipart 文本+文件行与限制）；返工修复 C1 JSON/Text/XML/GraphQL Query/Binary 独立会话草稿缓存（Binary Base64 隔离、仅激活模式写线格式、新建/切换请求/加载 Example 清缓存）；响应工具栏 HTML 安全 Preview（`sandbox=""` + CSP，移除/转义 meta refresh/base/iframe/frame/object/embed 导航元素，阻止脚本/表单/外部请求）、正文 Search（安全 `<mark>` 高亮、当前命中独立样式、上一处/下一处循环、索引钳制、`scrollIntoView` 定位、Filter 作用域联动与“仅搜索过滤后的行”提示，C2 返工）、过滤行（行数/空态）、自动换行、响应来源变化重置；Download（实时/历史走 `execution_read_body` 分页，64 MiB 上限；示例响应走保存预览正文并显式提示截断；文件名安全化）；从当前 completed 响应 Save Response 为新 Example（复用 V0.1-006 校验/脱敏/覆盖确认）。
  - **BUG-001**：根容器/`.apix-app` 约束（`width/height:100%`、`min-*:0`、`overflow:hidden`、`.apix-app` `max-*:100%`），无窗口 resize API，Tauri 配置 `minWidth:800/minHeight:600`；`styles.guard.test.ts` 静态守护；真实桌面三尺寸原生窗口外框与 WebView 指标前后回归。
- 门禁（返工后最终代码）：Rust **215 passed + 1 ignored**（基线 206+1，净增 9）；前端 **9 files / 149 passed**（基线 8/138，净增 11；`styles.guard.test.ts` 6 项守护通过）。`cargo fmt --all -- --check`、`cargo clippy --workspace --all-targets --offline -- -D warnings`、`cargo check --workspace --all-targets --offline`、`cargo test --workspace --offline`（均使用 `RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc`）与 `pnpm format:check/lint/typecheck/typecheck:m0/contract:check/test/build:m0` 全部退出码 0；日志 `docs/reviews/evidence/V0.1-007-{rust,frontend}-gates.log`。
- 真实桌面（Windows 11 + WebView2，隔离标识符 `dev.apix.desktop.v01007smoke`，最终源码/构建同源，隔离 appdata 与 scratch 已清理）：`docs/reviews/evidence/V0.1-007-desktop-smoke.json` **184/184 checks PASS**（phase1 168 + phase2 16），`consoleErrors=[]`、`exceptions=[]`，17 张截图；`expectedPreviewSandboxMessages=4` 为故意恶意 HTML fixture 在沙箱 iframe 中被阻止的浏览器日志（单独记录，非应用错误，`/blocked*` 命中 0）。
  - 覆盖：旧请求/示例字节不变、旧请求首次保存新字段仍 `formatVersion:1`、Path/Headers enabled + Bulk Edit 回环、C1 独立 Body 草稿/ Binary Base64 隔离、Text/XML/Binary/GraphQL/multipart 原始字节与 Content-Type/filename/boundary、C3 disabled 空 multipart 行保存/重启恢复、HTML Preview sandbox/CSP/refresh/base/iframe 向量/零外联、C2 `/search-lines` 160 行 mark 高亮/当前索引/scrollIntoView 滚动与 Filter 作用域联动、Wrap 与重置、live 分页下载（100000 字节 sha 校验 + `report.bin` 文件名清洗）、截断示例预览下载显式提示、响应保存、已有响应覆盖确认、两次重启持久化（7 个 Example、旧 Example 字节不变、示例加载不写历史）、明暗×中英×三尺寸截图矩阵无重叠/横溢。
  - **BUG-001 原生断言**：Win32 `GetWindowRect/GetClientRect/SetWindowPos`（PowerShell P/Invoke）校准三尺寸 WebView 视口至 `1280×800` / `960×600` / `800×600`，每个尺寸记录基线 `outer` 与 WebView `innerWidth/innerHeight/scroll*`，在 35 项操作 + 4 项截图状态（每尺寸 39 步，共 117 步）后全部与外框/视口一致，`scrollWidth<=clientWidth`、`scrollHeight<=clientHeight`；**未使用 CDP `Emulation.setDeviceMetricsOverride`**。基线 outer：1280×800→1294×837、960×600→974×637、800×600→814×637；校准 client 高 599 得 WebView 高 600（记录于证据 JSON 的 `calibration`）。
- 偏差与说明：① 首次直接运行系统默认 GNU 工具链发现未安装 rustfmt/clippy 且 desktop 链接失败，已改用仓库桌面构建使用的 `stable-x86_64-pc-windows-msvc` 重跑全部 Rust 门禁并退出码 0；② C5 已关闭：返工完成后的最终 `dist-m0` 上重跑 phase1/phase2，证据与门禁日志均刷新自最终源码（smoke 之后无源码改动）；③ 960×600 与 1280×800 的截图/布局仍为桌面视口真实渲染，无模拟。
- 清理：`.box-agent-scratch/v01007`、`%APPDATA%\dev.apix.desktop.v01007smoke`、`%LOCALAPPDATA%\dev.apix.desktop.v01007smoke`、下载目录、本地 18433/18789/9345 服务与桌面进程均已停止/删除；其他 `.box-agent-scratch/` 目录未触碰。
- 非阻塞观察：`findSearchMatches` 在 `İ` 等小写折叠改变 UTF-16 长度的 Unicode 文本上可能偏移高亮索引；ASCII/中文主路径不受影响，登记后续小修（建议带 `iu` RegExp 或逐码点映射）。
- 下一步：V0.1-007 accepted，验收基线 `3580b64`（未 push）。已解锁 **B03 / V0.1-008 变量作用域与动态变量**，可直接转交 `docs/prompts/V0.1-008-variable-scopes-dynamic-variables.md`；不得提前进入 V0.1-009+。
