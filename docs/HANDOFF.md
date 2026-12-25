# APIX 项目交接文档

- 交接日期：2026-12-24（上一版 2026-12-22）
- 项目根目录：`D:\Users\AI\apix-rust`
- 当前分支：`main`（最新提交以 `git log -1` 为准；远程 `origin https://github.com/caiyq925-cell/apix-rust`）
- 验收基线提交：`2795d524036b248b601d545a0a5177fca58d55b4`
- 基线内容：`feat: establish accepted M0-004 visual and toast baseline`（M0-004，62 个文件：前端视觉/Toast 实现、证据、总结与复核）
- 上一基线：`b12909e0f28565f85f0fb36c620c36ef885bae27`（`feat: establish accepted M0-003 hardening baseline`）；再上 `799f6812540e7d00f35499fdc8c7b9286b2024a2`（M0-002）、`f660c88f6395f14d2843c358fa85731efc1625e6`（M0-001）
- 最近验收基线提交：`575ec81`（`feat: establish accepted V0.2-002 S4 response map editor baseline`，含 ResponseMap 前端创建/编辑/删除、冲突 Toast、测试、总结、复核与桌面证据；未 push）；上一基线 `488a387`（V0.2-002 S3）、`ab849cb`（V0.2-002 S2）、`9c4c167`（V0.2-002 S1）、`70e7d21`（V0.2-001 S4）
- 当前真实阶段：Wave 1 完成并推送；**V0.2-001 B08 全部 accepted（未 push）**。**V0.2-002 S1/S2/S3/S4 已 accepted**（基线 `9c4c167` / `ab849cb` / `488a387` / `575ec81`，未 push）。**S5 预检已确认、开发中**（响应 payload 对照 Schema 校验，预检 `docs/reviews/V0.2-002-S5-preflight.md`）。Rust 412+2/前端 39 files/349 passed。
- 文档目的：让另一位 AI 不依赖聊天记录，也能以相同角色和标准继续跟进

> 本文件是当前状态快照。后续实际状态以最新评审、`docs/governance/04-roadmap-and-status.md` 和 Git 状态为准；不得把历史快照当成新完成证据。

---

## 0. 新 AI 当前接手入口（2026-12-24 执行协议生效）

新 AI 先只读本节、执行协议和当前任务，不要从头通读数百行历史章节：

1. **必读协议**：`docs/governance/08-task-execution-playbook.md`、`docs/governance/03-delivery-governance.md` §10、`docs/engineering/standards.md` §2.4–§2.7、§3.5。
2. **任务模板**：后续新任务统一由 `docs/prompts/_TEMPLATE.md` 生成；交接给新 AI 的协议采用提示词为 `docs/prompts/AI-HANDOFF-EXECUTION-PROTOCOL.md`。
3. **当前工作**：V0.1-001~012 全部 accepted，Wave 1 完成。**V0.2-001 B08 全部 accepted**（S1a–S4）。**V0.2-002 S1/S2/S3/S4 accepted**（基线 `9c4c167` / `ab849cb` / `488a387` / `575ec81`）。**S5 预检已确认、开发中**（新增只读 `response_map_validate`，手工 JSON payload，只读占位校验面板，IPC `"2"` 不变）。父任务 B09 仍 `in_development`。
4. **当前验证节奏**：V0.1-012 起按执行协议拆 `S1/S2/...`，首次子批次先提交一页预检并等待确认；后续按 V1/V2/V3/Rx 分级验证。
5. **当前下一步**：等待开发 AI 完成 V0.2-002 S5 自检并回报 `changes_required`，按预检绑定口径复审。不主动 commit/push。不进入父任务 V3。

---

## 总监工作流约定（2026-12-24 生效）

1. **子批次复 review 通过后自动提交验收基线 + 文档**，不再等待额外授权。
2. **用户说“下一步”或“给下一步提示词”时，直接生成下个已解锁子批次的提示词并落盘到 `docs/prompts/`，同时更新 HANDOFF §0、路线图与功能计划的当前阶段。**
3. **每次回复末尾给出整体进度表**，格式与 §0 的数据一致：全项目任务数 / 已验收 / 开发中 / 完成率；当前 Wave 的逐批次状态与基线。
4. 推送仍需要用户明确要求（“push”/“推送”），不自动推送。

历史章节（§1～§24）保留用于追溯，除非当前任务引用，否则不是新 AI 首次接手的必读材料。当前事实仍以最新复核记录、本节、`docs/governance/04-roadmap-and-status.md` 和 Git 状态为准。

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
| V0.1-008 提示词 | `docs/prompts/V0.1-008-variable-scopes-dynamic-variables.md`（初版）；`docs/prompts/V0.1-008-R2-review-fixes.md`（R2 返工） |
| V0.1-008 开发总结 | `docs/reviews/V0.1-008-summary.md`（R1/R2 关闭对照；历史初审/R1/R2 复核见复核记录） |
| V0.1-008 初审复核 | `docs/reviews/V0.1-008-review.md`（驳回返工，changes_required） |
| V0.1-008 R1 复核 | `docs/reviews/V0.1-008-R1-review.md`（C2/§2.4–§2.6 通过；C1 守卫覆盖未闭合，历史 changes_required） |
| V0.1-008-R2 返工复核 | `docs/reviews/V0.1-008-R2-review.md`（通过，accepted；R1-C1-A/B/C 全部关闭） |
| V0.1-008 桌面证据 | `docs/reviews/evidence/V0.1-008-desktop-smoke.{json,log}`、`V0.1-008-{rust,frontend}-gates.log`、`V0.1-008-phase{1,2,3}-result.json`、`V0.1-008-r1-result.json`、`V0.1-008-r2-result.json`、`V0.1-008-test-server.log` 与 25 张 `V0.1-008-*.png`（R2 最终源码同源） |
| V0.1-009 提示词 | `docs/prompts/V0.1-009-network-settings-cookie-jar.md`（已交付，V0.1-009 accepted） |
| V0.1-009 开发总结 | `docs/reviews/V0.1-009-summary.md`（开发自检；复核见 `docs/reviews/V0.1-009-review.md`） |
| V0.1-009 总监复核 | `docs/reviews/V0.1-009-review.md`（通过，accepted；P2 观察登记后续小修） |
| V0.1-010 提示词 | `docs/prompts/V0.1-010-auth-extensions-inheritance.md`（初版）；`docs/prompts/V0.1-010-R1-review-fixes.md`（R1 返工）；`docs/prompts/V0.1-010-R2-review-fixes.md`（R2 可见性返工） |
| V0.1-010 开发总结 | `docs/reviews/V0.1-010-summary.md`（初版自检 + §12 R1 关闭对照 + §13 R2 可见性关闭对照） |
| V0.1-010 初审复核 | `docs/reviews/V0.1-010-review.md`（驳回返工，changes_required；C1：未保存文件夹内新请求丢失认证继承上下文） |
| V0.1-010 R1 复核 | `docs/reviews/V0.1-010-R1-review.md`（驳回继续返工，changes_required；执行/契约/继承逻辑已关闭，有效来源与警告真实界面不可见） |
| V0.1-010-R2 返工复核 | `docs/reviews/V0.1-010-R2-review.md`（通过，accepted；C1 可见性、几何/截图与最终源码同源全部关闭） |
| V0.1-010 桌面证据 | `docs/reviews/evidence/V0.1-010-desktop-smoke.{json,log}`、`V0.1-010-{rust,frontend}-gates.log`、`V0.1-010-phase{1,2,3}-result.json` 与 24 张 `V0.1-010-*.png`（R2 最终源码同源，含几何 rect/遮挡断言） |
| V0.1-011 提示词（B06，已转交/自检提交） | `docs/prompts/V0.1-011-import-export-mvp.md`（导入导出 MVP 与诊断：cURL 双向、HAR、Postman v2.1/v3 Local View、OpenAPI 3.0/3.1 本地基础导入、ImportPlan/MappingReport、Query 规范化） |
| V0.1-011 初审复核 | `docs/reviews/V0.1-011-review.md`（驳回返工，changes_required；C1 P1 脱敏边界：常见 API Key Header、OpenAPI server/query literal、GraphQL variables、非法 JSON/无 mime fallback、cURL 导出未脱敏） |
| V0.1-011-R1 返工提示词 | `docs/prompts/V0.1-011-R1-review-fixes.md`（统一脱敏 helper、C1-A～C1-F sentinel 回归与同源证据） |
| V0.1-011 R1 复核 | `docs/reviews/V0.1-011-R1-review.md`（驳回继续返工，changes_required；C1-A/B/C/D/F 关闭，唯一剩余 C1-E XML CDATA/注释/处理指令脱敏绕过） |
| V0.1-011-R2 返工提示词 | `docs/prompts/V0.1-011-R2-review-fixes.md`（XML CDATA/不透明段脱敏、公开入口 sentinel 回归与最终同源证据） |
| V0.1-011 R2 复核 | `docs/reviews/V0.1-011-R2-review.md`（通过，accepted；C1-E XML 不透明段关闭，V0.1-012 解锁） |
| V0.1-012 S1 提示词/复核 | `docs/prompts/V0.1-012-S1-collection-search-filter.md`（集合侧栏文本搜索 + HTTP 方法过滤；已 accepted，基线 `371f95a`）；`docs/reviews/V0.1-012-S1-review.md`（通过） |
| V0.1-012 S2 拆批与 S2a 提示词/复核 | `docs/prompts/V0.1-012-S2-multitab-drafts-execution.md`（S2 初始）；`docs/prompts/V0.1-012-S2a-R1-review-fixes.md`（C1-C5 返工）；`docs/reviews/V0.1-012-S2a-review.md`（初审驳回）、`docs/reviews/V0.1-012-S2a-R1-review.md`（R1 通过，accepted，基线 `2726c92`）、`docs/reviews/V0.1-012-S2a-summary.md` |
| V0.1-012 S2b 提示词/总结（自检提交，changes_required 待复审） | `docs/prompts/V0.1-012-S2b-workspace-refresh-keyboard-v3.md`；`docs/reviews/V0.1-012-S2b-summary.md`（同 workspace 刷新确认/取消/重建、完整标签键盘/6+ 长标题横向滚动、12 矩阵与父任务最终 V3；证据 `docs/reviews/evidence/V0.1-012-S2b-*`） |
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

---

## 18. 2026-12-23 V0.1-008 变量作用域与动态变量（R2 复核通过，accepted）

- **状态**：**accepted（2026-12-23 R2 返工复核通过）**。初审与 R1 复核的历史 `changes_required` 记录保留在 `docs/reviews/V0.1-008-review.md`、`docs/reviews/V0.1-008-R1-review.md`；最终复核见 `docs/reviews/V0.1-008-R2-review.md`。C1/C2 与 §2.4–§2.6 全部关闭：C2 变量写入统一 `prepare_workspace()`；C1 守卫全覆盖——无活动请求时集合/文件夹标签点击与 Enter、新建集合/文件夹/移入统一走 `variables-confirm`；删除活动空集合先守卫；删除活动请求跨集合回落先确认再 `requestDelete`（同集合/无回落不追加确认）；取消保留原集合/请求/草稿且零写调用。验收基线尚未 commit、未 push。
- **代码基线**：`6506c16`（main，V0.1-007 基线提交记录 `3580b64` 的后续文档提交）+ 当前工作树改动；未覆盖/回滚其他会话文件（包括工作树中并发修改的 `docs/governance/03-delivery-governance.md`、`docs/prompts/V0.1-008-variable-scopes-dynamic-variables.md` 及未跟踪设计/TDD 文档与原型），未触碰 `design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`vite.config.ts` design 入口、`src-tauri/tauri.v01001release.conf.json`、`docs/adr|tdd|design-system|proposals/`。
- **交付范围**：
  - **后端变量作用域**：`formatVersion: 1` / IPC `"2"` 不变；新增 Globals（`globals.yaml`）与 Collection（`collections/<id>/variables.yaml`）独立乐观并发文件及 4 个 Command（`globals_load`/`globals_update`/`collection_variables_load`/`collection_variables_update`）；Request 变量进入请求 YAML 与 Example 请求快照；Temporary 仅会话内存并通过 `RequestSaveParams/RequestExecuteParams/ExampleSaveParams` 可选 `temporaryVariables` 传入；统一五层优先级 `Temporary > Environment > Request > Collection > Global`、同层首 enabled、disabled 保留、重复 key、单次非递归插值；5 个动态 token（`$guid`/`$timestamp`/`$isoTimestamp`/`$randomInt`/`$randomAlphaNumeric`）同解析缓存、保存确定性/执行真实值；Environment plain/secret 与 Keychain/脱敏保持，临时值进入脱敏集合；未解析字段路径与变量名错误、无值/URL/secret 泄露。
  - **前端统一变量面板**：顶栏“变量”按钮与 Route A `#variables-panel`（Routes A Token 样式、与 Environment/Auth/Example 互斥）；Environment 摘要与“管理环境”入口；Globals/Collection 独立草稿 Save/Revert/冲突保留+Reload；Request 编辑 `draft.variables` 随主保存并置 dirty；Temporary 编辑/清空不置 dirty、跨请求保留、工作区重载/重启清空；只读生效顺序摘要（secret 仅显示已设置/未设置）；动态变量可复制引用；关闭/切换作用域未保存草稿统一交互 Toast 安全确认（默认保留、Tab 循环、Escape、焦点归还）；收到 `VARIABLE_UNRESOLVED` 自动切到对应 Params/Headers/Body 页签、聚焦第一项并临时可访问高亮，Toast 列出变量名与本地化字段描述。
- **门禁（R2 最终代码）**：Rust **232 passed + 1 ignored**（`fmt --check`、`clippy -D warnings`、`check`、`test --workspace --offline` 全 0）；前端 **15 files / 184 passed**（R1 176 + R2 `variablesCollectionGuards.test.tsx` 8，旧测试全保留；Biome format 68 files / lint 69 files 无修复，`tsc --noEmit`、`typecheck:m0`、`contract:check`、`test`、`build:m0` 426.20 kB JS / 96.67 kB CSS、`git diff --check` 全 0）。日志：`docs/reviews/evidence/V0.1-008-{rust,frontend}-gates.log`。
- **真实桌面（Windows 11 + WebView2）**：隔离标识符 `dev.apix.desktop.v01008smoke`；`docs/reviews/evidence/V0.1-008-desktop-smoke.json` **190/190 checks PASS**（R2 final source：phase1 105 + R1 16 + restart1 phase2 25 + restart2 phase3 25 + R2 19），`consoleErrors=[]`、`exceptions=[]`，25 张截图。R2 真实桌面新增请求删除跨集合回落先确认（确认时 `req-a` 文件仍在，取消保留文件/编辑器/A 草稿，确认后删除并加载 B）、无活动请求 A dirty 点击集合标签与 Enter 先确认/取消保留/确认加载、删除活动空集合先确认/取消保留/确认回落。R1 真实桌面新增：A 集合变量 dirty 时点击 B 集合请求触发统一 `variables-confirm` 安全确认，取消保留 A 草稿/URL，确认后加载 B（空行+B 标题）；在真实工作区 OS 锁阻塞下保存 B（确认在途）→ 切 A → 释放锁 → 旧 B 响应不修改 A 视图/数据/修订，B 文件独立落盘，随后 A 用自身修订保存成功。覆盖：旧工作区字节不变与延迟创建 v1 文件、Globals/Collection/Request/Temporary 五层优先级逐层回落、Environment secret Keychain 引用/遮蔽/历史脱敏与 DOM 不泄露、5 个动态 token 跨 URL/Header/Body 一致且跨执行变化、未知 `{{$foo}}` 拦截且服务端零请求/零历史、url/query/header/body/multipart/GraphQL 未解析 Toast/切页/聚焦/高亮、Globals/Collection 并发冲突保留草稿并重载、两次重启后值/enabled/重复/disabled 行保持与临时变量清空、1280×800/960×600/800×600 × dark/light × zh/en 变量面板无页面横溢/重叠。BUG-001 使用 Win32 `GetWindowRect/GetClientRect/SetWindowPos` 原生窗口测量（无 CDP 视口模拟），三尺寸 WebView 视口校准为 1280×800 / 960×600 / 800×600，外框/视口在各状态保持稳定。
- **偏差/说明**：① 隔离 Tauri config 的 Vite dev server 因 Windows 排除端口 1414–1513/1528 EACCES 改用隔离端口 `5173`（未占用 `1420`）；② Tauri Windows known-folder 忽略 `APPDATA` 环境变量覆盖，实际隔离工作区位于 `%APPDATA%\dev.apix.desktop.v01008smoke`（identifier 隔离，真实 `dev.apix.desktop` 未读写），交付前已删除；③ 测试用 Environment secret 已通过 UI `清除密钥` 从测试 Keychain account 清除；④ 其他会话并发修改的治理/提示词文档保持原状未触碰。
- **清理**：`.box-agent-scratch/v01008`、`%APPDATA%\dev.apix.desktop.v01008smoke`、`%LOCALAPPDATA%\dev.apix.desktop.v01008smoke` 已删除；隔离桌面进程、Vite 5173、CDP 9348、测试服务 18798 已停止（端口确认关闭）；其他 `.box-agent-scratch/` 目录（`apifox-explore`、`apifox-import-demo`、`dracula`、`postman-demo`）与 `.box-agent-scratch/.planning` 未触碰。
- **下一步**：V0.1-008 已 accepted，解锁 **B04 / V0.1-009 网络设置与 Cookie Jar**；提示词 `docs/prompts/V0.1-009-network-settings-cookie-jar.md` 已生成，可直接转交开发 AI。V0.1-008 验收基线等待用户明确要求后再提交，不 push。

---

## 19. 2026-12-23 V0.1-009 网络设置与 Cookie Jar（复核通过，accepted）

- **状态**：**accepted（2026-12-23 总监复核通过）**；`docs/reviews/V0.1-009-review.md` 为最终复核，`docs/reviews/V0.1-009-summary.md` 为开发总结。V0.1-008 已 accepted；V0.1-009 验收基线尚未 commit、未 push。
- **代码基线**：`6506c16` + 当前未提交工作树（含 V0.1-008 R2 accepted 工作树）；保留其他会话并发修改/未跟踪原型与受保护文件（`design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`vite.config.ts`、`src-tauri/tauri.v01001release.conf.json`、`docs/adr|tdd|design-system|proposals/` 等）。
- **交付范围**：
  - **后端**：`formatVersion: 1` / IPC `"2"` 不变；新增可选 `network.yaml`（默认值/严格 YAML/乐观并发/`prepare_workspace()`/原子写/不加入 apix.yaml）、请求/Example 可选 `network` 覆盖（显式 false/0 保留、空对象省略）；6 个 Command（`network_load`/`network_update`/`network_certificate_set`/`network_certificate_clear`/`cookie_jar_list`/`cookie_jar_clear`）与 DTO；HTTP 执行真实支持手动重定向策略、幂等/非幂等重试（退避/抖动/Retry-After/总截止/取消）、会话内存 CA/mTLS/insecureSkipVerify、HTTP(S) 自定义代理/noProxy/direct、进程内 Cookie Jar（300 条/4096B/64KiB、全属性解析、白名单、手动 Cookie 优先、跨 host 重算、清除与重启/工作区切换清空、视图脱敏）。证书与 Cookie 不写磁盘/Keychain/SQLite/Blob/历史/日志/证据。
  - **前端**：顶栏“网络”面板（`#network-panel`，与变量/环境/Auth/Example 互斥、Route A Token、Escape/焦点、Save/Revert/冲突 Reload、证书 PEM 文件选择仅显示状态/清除、Cookie 脱敏列表按域/全部清除、风险提示、未保存草稿复用统一确认 Toast）；请求编辑器“网络”页签（继承/覆盖三态与显式 false/0、继承摘要、风险提示、随主保存与 Example 恢复）；中英文成对。
  - **测试/文档**：新增 Rust domain/config/runtime/Tauri 命令回归与 `src/network.test.tsx` 11 项；更新 `docs/workspace-format.md` §16、`docs/ipc-events.md` §17、`docs/product/feature-integration-development-plan.md`、`docs/governance/04-roadmap-and-status.md` 与本文件。
- **门禁（最终代码）**：Rust **247 passed + 1 ignored**（fmt/clippy -D warnings/check/test 全 0）；前端 **16 files / 195 passed**、Biome format 82 / lint 83 无修复、`tsc --noEmit`、`typecheck:m0`、`contract:check`、`build:m0`（469.82 kB JS / 102.47 kB CSS）、`git diff --check` 全 0。日志：`docs/reviews/evidence/V0.1-009-{rust,frontend}-gates.log`。
- **真实桌面**：隔离标识符 `dev.apix.desktop.v01009smoke`；`docs/reviews/evidence/V0.1-009-desktop-smoke.json` **72/72 checks PASS**（phase1 57 + restart1 phase2 8 + restart2 phase3 7），`consoleErrors=[]`、`exceptions=[]`，18 张截图；覆盖网络设置保存/冲突/重启持久化、请求覆盖与 Example 往返、重定向/重试/超时尝试计数/取消、Cookie Jar 捕获/发送/手动优先/白名单/脱敏/清除/重启清空、代理与 direct、自定义 CA/mTLS/insecure 与风险提示、三尺寸×明暗×中英无溢出。
- **偏差/说明**：① 证书与 Cookie 按冻结边界仅会话内存；② 重定向/状态重试丢弃响应体不写历史，流式开始后不重试；③ `src/test-setup.ts` 将 Vitest 默认单测超时提高至 20s 以消除并发 CPU 抖动误报，未改断言/生产行为；④ 未验证 macOS/Linux 与安装包、`system` 主题矩阵。
- **清理**：`.box-agent-scratch/v01009`、Roaming/Local `dev.apix.desktop.v01009smoke` 已删除；隔离桌面/Vite 5173/测试服务 18798–18800/代理 18801/CDP 9348 已停止；本轮未创建测试 Keychain secret；`dev.apix.desktop` 未读写。
- **下一步**：V0.1-009 已 accepted，解锁 **B05 / V0.1-010 Auth 扩展与继承**；提示词 `docs/prompts/V0.1-010-auth-extensions-inheritance.md` 已生成，可直接转交开发 AI。V0.1-009 验收基线等待用户明确要求后再提交，不 push。

---

## 20. 2026-12-24 V0.1-010 Auth 扩展与继承（R2 复核通过，accepted）

- **状态**：**accepted（2026-12-24 R2 复核通过）**；最终复核 `docs/reviews/V0.1-010-R2-review.md`，R1 复核 `docs/reviews/V0.1-010-R1-review.md` 与初审 `docs/reviews/V0.1-010-review.md` 保留为历史。C1 的契约/后端/执行部分与前端真实可见性均关闭；V0.1-010 验收基线已随 V0.1-008~010 合并提交为 `ac95c9b`（277 个文件，未 push）。
- **R1 总监复核**：`docs/reviews/V0.1-010-R1-review.md`。独立复跑 Rust 268+1、前端 18/208、桌面 56/56 成立；C1 的 `parentFolderId` 契约/后端校验/文件夹 `none` 阻断/已保存保护/前端解析均已通过。但 `RequestAuthControl` 两行内容放进固定 36px `.tab-strip`：控件 28px + gap 4px + 状态行 18px 至少需 50px，第二行被下方 `.request-pane` 覆盖。真实截图只有控件，看不到“文件夹 · Folder Auth”“无认证”、缺失配置或 Header 冲突；smoke 仅断言 DOM textContent 未测 bounding rect/遮挡。R2 提示词：`docs/prompts/V0.1-010-R2-review-fixes.md`。
- **R2 关闭对照（C1 可见性）**：`docs/reviews/V0.1-010-summary.md` §13。
  - **结构/CSS**：`RequestAuthControl.tsx` 只保留标签栏认证三态下拉/配置选择/管理按钮（172→85 行）；新增 `RequestAuthStatus.tsx`（60 行）挂载到 `.request-pane` 顶部、`.request-bar` 之前的正常文档流状态条，使用 `<section aria-live="polite" aria-label="有效认证">`（隐式 region）；`.request-auth-status` 采用 flex-wrap、`min-width: 0`、`overflow-wrap: anywhere` 与 Route A Token，移除 `.request-auth-block` 溢出结构；App 6626（6634→6626），`withTemporaryVariables`/`resolvePathPlaceholders` 提取到 `workbench.ts` 并补直接单测。
  - **复用**：`authModel.ts` 新增 `resolveRequestAuthView`（聚合 `resolveEffectiveAuth`、有效配置、Header 冲突）与 `findRequestCollection`/`injectedHeaderName`，`RequestAuthStatus` 仅消费该唯一解析结果。
  - **直接回归**：`authPendingFolder.test.tsx` 5→6 项（`resolveRequestAuthView` 直接测试、状态区 role/名称、不在 tab-strip、在 request-pane、warning data 属性、request/folder/collection/none 动态更新）；`auth.test.tsx` 来源/冲突/缺失断言收敛到状态区；`workbench.test.ts` 12→14 项；`styles.guard.test.ts` 纳入 `RequestAuthStatus.tsx`。前端 **18 files / 211 passed**。
  - **真实桌面几何**：最终源码重建 exe + `dist-m0`，`dev.apix.desktop.v01010smoke` 下 **66/66 PASS**（phase1 48 + restart1 10 + restart2 8），`consoleErrors=[]`、`exceptions=[]`，24 张截图。四类状态（folder `文件夹 · Folder Auth`、none `无认证`、missing `引用的认证配置已缺失`、conflict `请求头与认证注入冲突`）在 1280×800 与 800×600 中文均通过：状态区 rect 宽 1000/520、高 26.8、top 84、bottom 110.8，完全位于 `.request-pane` 与视口内、不在 `.tab-strip`、中心 `elementFromPoint` 命中自身或后代；`geometry[]` 与 `checks[].screenshot` 记录 rect/命中/对应截图。folder echo 仅收到 `folder-token-B`，none 无 Authorization，missing 执行被拦截零连接（18799 计数 0），conflict 执行零连接且保存被拦截并保持未保存；原生 outer 与 WebView 视口在 folder/none 状态切换前后不变（1280×800→1294×837/1280×799，800×600→814×637/800×599）。截图：`V0.1-010-folder-draft-source-{1280x800,800x600}-dark-zh.png`、`V0.1-010-folder-none-source-{1280x800,800x600}-dark-zh.png`、`V0.1-010-auth-missing-config-{1280x800,800x600}-dark-zh.png`、`V0.1-010-header-conflict-{1280x800,800x600}-dark-zh.png` + 12 张矩阵与空白/OAuth2/JWT/Example。
  - **门禁（R2 最终源码）**：前端 **18 files / 211 passed**（Biome format 94 / lint 95、`contract:check`、`typecheck:m0`、`build:m0` 507.63 kB JS / 105.37 kB CSS、`git diff --check` 全部退出码 0）；Rust **268 passed + 1 ignored**（fmt/clippy/check/test 全部退出码 0）。
- **总监复核**：`docs/reviews/V0.1-010-review.md` 驳回返工。唯一阻断 **C1（P1）**：在已配置认证或 `none` 的文件夹内新建请求、不保存直接发送时，执行契约没有 `parentFolderId`，后端 `resolve_request_auth` 跳过文件夹链，前端有效来源/冲突提示也只按 requestId 查找。结果会漏发文件夹认证，或在文件夹 `none` 阻断集合凭据时仍错误发送集合根认证；保存后重新加载才正确，现有测试只覆盖已保存请求，因此未捕获。返工提示词：`docs/prompts/V0.1-010-R1-review-fixes.md`。
- **R1 关闭对照（C1）**：`docs/reviews/V0.1-010-summary.md` §12。
  - **契约**：`RequestExecuteParams.parent_folder_id` 可选向后兼容扩展（TS `parentFolderId?: string | null`，缺省省略序列化、`IPC_CONTRACT_VERSION` 保持 `"2"`，未新增 Command/依赖）；`scope_contract_tests` 断言缺省/null/值线形状。
  - **后端**：`core_commands::request_execute_inner` 转交 `parent_folder_id`；`Application::request_execute_with_params` 仅对 `draft.id = None` 校验并传给 `resolve_request_auth`，已保存请求忽略外部值按持久化位置解析；新增 `application/auth_ext.rs::validate_pending_parent_folder`，非法/不存在/跨集合/请求 ID 返回脱敏 `INVALID_INPUT`（字段 `parentFolderId`）且零网络发送；文件夹 `none` 正确阻断集合根注入。
  - **前端**：`workbench.ts::buildRequestExecuteParams` 统一构造并直接单测，`App.tsx::handleExecute` 启动时快照 placement 调用（新草稿传 `collectionId + parentFolderId`，集合根传 `null`，已保存请求不带 placement）；`authModel.ts` 新增 `findFolderChainForFolder` 并扩展 `resolveEffectiveAuth`（saved 用树位置、未保存草稿用 pending `parentFolderId`）；`RequestAuthControl.tsx` 摘要/缺失配置/Header 冲突共用有效认证结果，文件夹 `none` 显示无认证且不提示集合根冲突。
  - **回归**：Rust +2（`auth_inheritance_execution.rs::unsaved_draft_in_folder_uses_folder_context_and_rejects_invalid_placement` 真实回环覆盖最近文件夹 B、Inner `none` 阻断 Bearer/API Key、Outer 回落、集合根回落、已保存请求抗伪造 placement、非法 placement 零连接；`scope_contract_tests::request_execute_parent_folder_wire_shape_is_backward_compatible`）；前端 +6（新增 `src/authPendingFolder.test.tsx` 5 项 + `src/workbench.test.ts` 1 项；原 `src/auth.test.tsx` 等 17 files / 202 行为保留）。
  - **真实桌面**：最终源码 debug 构建（隔离标识符 `dev.apix.desktop.v01010smoke`）重跑：**56/56 PASS**（phase1 38 + restart1 10 + restart2 8），`consoleErrors=[]`、`exceptions=[]`，19 张截图（17 张刷新 + `folder-draft-source` / `folder-none-source` 两张新增）。实测集合根 Bearer A + Inner 文件夹 Bearer B：Inner 新建请求不保存直接发送，界面有效来源“文件夹 · Folder Auth”，echo 实际收到 `Authorization: Bearer folder-token-B` 且不含 A；Inner `none`：界面“无认证”，发送无 `Authorization` 且不含 A/B；保留 OAuth2 client credentials + `/oauth/resource`、JWT HS256 `/jwt-verify`、两次重启持久化、Keychain UI 删除清理、三尺寸×明暗×中英矩阵。
  - **门禁（R1 最终源码）**：Rust **268 passed + 1 ignored**（fmt/clippy/check/test 全 0，`V0.1-010-rust-gates.log`）；前端 **18 files / 208 passed**（Biome format 93/lint 94、`contract:check`、`typecheck:m0`、`test`、`build:m0` 507.29 kB JS / 105.31 kB CSS、`git diff --check` 全 0，`V0.1-010-frontend-gates.log`）。
  - **文件体量**：`App.tsx` 6634（持平不增长，参数构造外提到 `workbench.ts`）；`authModel.ts` 410、`RequestAuthControl.tsx` 172、`workbench.ts` 679、新测试 545、`auth.test.tsx` 保持 845；Rust 测试 `auth_inheritance_execution.rs` 1121（≤1200）。
- **代码基线**：`6506c16` + 当前未提交工作树（含 V0.1-008/009 accepted 工作树）；保留其他会话并发修改/未跟踪原型与受保护文件（`design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`vite.config.ts`、`src-tauri/tauri.v01001release.conf.json`、`docs/adr|tdd|design-system|proposals/` 等）。
- **交付范围**：
  - **后端**：`formatVersion: 1` / IPC `"2"` 不变；`AuthType` 新增 `oauth2`/`jwtBearer` 与严格互斥 YAML 配置；OAuth2 `authorizationCode`（PKCE S256 + 手动授权 URL/粘贴回调）与 `clientCredentials`；`auth_oauth2_begin/complete/acquire/refresh/clear` 5 个 Command；client secret / access token JSON / refresh token / JWT 签名密钥只存 OS Keychain（`auth/<authId>/{client-secret,access-token,refresh-token,signing-key}`），`auth_delete` 前缀清理覆盖；JWT HS256 已知向量签名/执行注入 `Authorization: Bearer`、保留 claims 拒绝、32..=4096 字节密钥校验；Token endpoint 复用工作区网络设置（TLS/CA/insecure/proxy/noProxy，不写 Cookie Jar/历史，超时 ≤30s、响应 ≤64 KiB），失败固定脱敏 `AUTH_REFRESH_FAILED`；执行期过期（30s skew）有 refresh token 时刷新一次、无 refresh 返回 `SECRET_NOT_FOUND`、401 不自动重放；集合/文件夹/请求三级认证继承（请求 config → none → inherit 沿文件夹向上 → 集合根），旧请求/旧 Example 缺省保持无认证；有效认证 Header 冲突检查覆盖保存/Example/执行；`tree_auth_update` 复用 OS 锁/`prepare_workspace()`/原子写/乐观并发；Example 快照保留原始 `authMode/authRef`；新增正向依赖 `ring = 0.17.14`（Cargo.lock 既有，许可证已登记）与 `ts-rs` 的 `serde-json-impl` feature。
  - **前端**：新增 `src/features/auth/`（`AuthPanel`/`AuthItem`/`AuthFields`/`RequestAuthControl`/`NodeAuthDialog`/`useAuthController`/`authModel`/`messages`/`auth.css`）；Auth 面板 OAuth2/JWT 创建与编辑、字段校验、状态徽标、密钥设置/清除、授权 URL 复制 + 回调完成、获取/刷新/清除 Token；请求认证三态 + 有效来源摘要 + 缺失配置/Header 冲突提示；集合/文件夹树菜单“认证…”对话框（含乐观冲突与重新加载、缺失配置提示）；Example 加载恢复原始认证字段；中英文成对、字段错误映射、Route A Token 与 `styles.guard.test.ts` 守护。既有 16 files / 195 tests 全部保留（请求认证下拉两处断言按三态规格更新）；新增 `src/auth.test.tsx` 6 项与 `src/contract/client.test.ts` 1 项。
- **门禁（R2 最终源码）**：Rust **268 passed + 1 ignored**（`fmt --check`、`clippy -D warnings`、`check`、`test --workspace --offline` 全 0，日志 `docs/reviews/evidence/V0.1-010-rust-gates.log`）；前端 **18 files / 211 passed**（Biome format 94 / lint 95、`contract:check`、`typecheck:m0`、`test`、`build:m0` 507.63 kB JS / 105.37 kB CSS、`git diff --check` 全 0，日志 `docs/reviews/evidence/V0.1-010-frontend-gates.log`）。
- **真实桌面（Windows 11 + WebView2，R2 最终源码）**：隔离标识符 `dev.apix.desktop.v01010smoke`；`docs/reviews/evidence/V0.1-010-desktop-smoke.json` **66/66 checks PASS**（phase1 48 + restart1 phase2 10 + restart2 phase3 8），`consoleErrors=[]`、`exceptions=[]`，24 张截图；覆盖旧请求字节不变与 legacy 无认证、Auth 面板创建/重启持久化、OAuth2 client credentials 获取 + Keychain 持久化 + `/oauth/resource` 回环、JWT HS256 `/jwt-verify`、集合/文件夹/请求继承与覆盖、**未保存文件夹新草稿直接发送继承文件夹 B 且不发送 A、文件夹 none 零 Authorization**、**四类状态在 1280×800 与 800×600 的 bounding rect/可见容器/遮挡几何断言与可读截图**、缺失配置与 Header 冲突拦截、已保存请求与 Example 恢复文件夹来源、密钥/Token 不进 DOM、三尺寸×明暗×中英无横溢/面板越界、Keychain 测试账户经 UI 删除清理。
- **偏差/说明**：① 发布包与 macOS/Linux 原生桌面未验证（与既有阶段一致）；② 960×600 / 800×600 使用 Win32 `SetWindowPos/GetWindowRect` 原生窗口校准，WebView 视口实测 1280×800 / 960×600 / 800×600；③ `ring` 由既有传递依赖提升为直接 workspace 依赖（无新包/新许可证，`license-inventory.md` 已登记）；④ 旧测试中 2 处请求认证下拉断言按三态规格更新（其余旧测试全部保留）；⑤ 授权码流程按冻结边界采用手动复制 URL + 粘贴回调 URL，无内嵌浏览器/回环回调服务。
- **R2 总监复核**：`docs/reviews/V0.1-010-R2-review.md`。独立复跑 Rust **268 passed + 1 ignored**（fmt/clippy/check/test 全 0）；前端 Biome format 94 / lint 95、`contract:check`、`typecheck:m0`、Vitest **18 files / 211 passed**、`build:m0` 507.63 kB JS / 105.37 kB CSS、`git diff --check` 全 0；桌面 JSON **66/66 PASS**、24 张截图、空错误，四类状态几何/截图与最终源码时间链一致。人工查看 folder/none/missing/conflict 四张截图均清晰可读。确认 C1 可见性关闭、无新阻断项；登记 3 项 P2 观察（缺失配置显示长规范 ID、`findRequestCollection` 串扫描可优化、状态条空白态常驻）。
- **清理**：`.box-agent-scratch/v01010r2`、`%APPDATA%\dev.apix.desktop.v01010smoke`、`%LOCALAPPDATA%\dev.apix.desktop.v01010smoke` 已删除；隔离桌面/WebView2、测试服务 18798、零连接监听 18799 与 CDP 9348 已停止；测试 Keychain 账户已通过 UI 删除认证配置清理（`cmdkey /list` 无残留 auth id）；`dev.apix.desktop` 未读写；其他 `.box-agent-scratch/` 目录未触碰。
- **下一步**：V0.1-010 已 accepted 且验收基线已提交 `ac95c9b`，解锁 **B06 / V0.1-011 导入导出 MVP 与诊断**；提示词 `docs/prompts/V0.1-011-import-export-mvp.md` 已随基线提交，可直接转交开发 AI。当前未 push，等待后续开发与复核。


---

## 21. 2026-12-24 V0.1-011 导入导出 MVP 与诊断（B06，R2 复核通过，accepted）

- **状态**：**accepted（2026-12-24 R2 复核通过）**；最终复核 `docs/reviews/V0.1-011-R2-review.md`，初审/R1/R2 历史记录保留。V0.1-011 验收基线已提交 `dd77591`（123 个文件，未 push）；V0.1-012 已解锁。
- **R2 复核结论**：独立复跑 Rust **342 passed + 1 ignored**、前端 **19 files / 221 passed**、构建三资产/隔离 exe 哈希一致、真实样本计数保持、最终源码桌面 **33/33 PASS**（4 张 R2 截图、空错误；R1 55/55 与 28 张基线证据保留）。独立探针确认 CDATA form/JSON、注释、PI、DOCTYPE/ENTITY 敏感内容全部脱敏或省略，普通 `user=a`/`Ada` 保留，草稿与导出均无 sentinel；C1-E 关闭，P2 仅记录脱敏标记重复扫描多一个 `]` 与普通字段 `key` 过度脱敏。
- **R1 复核结论**：独立复跑 Rust **337 passed + 1 ignored**、前端 **19 files / 221 passed**、真实样本与最终源码桌面 **55/55 PASS**（28 张截图、空错误）成立；C1-A（常见 API Key Header）、C1-B/C（OpenAPI server/参数/请求体）、C1-D（GraphQL variables）、C1-F（cURL 导出）与初审原始复现均关闭。但 C1-E 仍有合法 XML 不透明段绕过：`<root><![CDATA[password=CDATA-SECRET&user=a]]></root>` 及 CDATA JSON/注释/处理指令被 `sanitize_xml_inner` 原样复制，进入 draft/导出；因此继续 `changes_required`。P2 观察：普通字段 `key` 被过度脱敏。
- **初审结论**：独立复跑 Rust **320 passed + 1 ignored**、前端 **19 files / 221 passed**、真实桌面 **49/49 PASS**、真实本地样本计数均成立；主体导入管线、Query 规范化、事务恢复与 UI 通过。但 **C1（P1）**：脱敏边界存在多条可复现绕过路径——`X-Goog-Api-Key` 等常见 API Key Header 未识别；OpenAPI `servers[0].url` userinfo/敏感 query 与 query 参数 literal 原样进入变量/请求；Postman v2.1/v3 GraphQL variables 未脱敏；非法 JSON/无 mime HAR raw fallback 保留密码；`request_export_curl` 的 JSON/raw/XML/GraphQL variables 导出未脱敏。违反提示词“密钥/密码不得写入请求 YAML/预览/报告/导出”和 D-005 默认脱敏要求。详细复现与关闭标准见 `docs/reviews/V0.1-011-review.md`。
- **代码基线**：`69a0dcd`（main，V0.1-008~010 合并基线 `ac95c9b` 的交接记录提交）+ 当前未提交工作树；保留其他会话并发文件与受保护路径（`vite.config.ts`、`design-demos/`、`output/`、`src/design-*`、`.workbuddy/`、`src-tauri/tauri.v01001release.conf.json`、`docs/adr|tdd|design-system|proposals/` 等）。
- **交付内容**：
  - **后端**：`formatVersion: 1` / IPC `"2"` 不变；新增 `domain/url_query.rs`（Query 规范化/投影/脱敏/模板）、`domain/import_export.rs`（格式/ImportSource/六类 MappingReport/约束/上限/冲突分区/稳定哈希）、`domain/curl_export.rs`（shell 安全 cURL 导出）、`application/import_export.rs`（内存计划会话最多 4 个、TTL 30 分钟、工作区切换失效、已应用缓存驱逐/幂等重试、变量补全与确认、校验、导出；新集合不覆盖），`apix-adapters/src/import/`（cURL/HAR 1.2/Postman v2.1/Postman v3 Local View/OpenAPI 3.0/3.1 本地 JSON/YAML 适配器，零 FS/网络/Keychain 访问，内部 `$ref` 深度 ≤32/环检测，外部 ref 拒绝，YAML anchor 拒绝，敏感凭据/字段不落盘），`workspace/import.rs` 与 `recovery.rs`（新集合 `collection.yaml` + 按需 `variables.yaml` + 请求文件原子写、`applyImport` journal 回滚/前滚、OS 锁与 `prepare_workspace`、只读预览不写盘）；`RequestDefinition`/请求 YAML 可选 `importSource`（旧字节不变，普通保存保留）；4 个 Command（`import_plan_create`/`import_plan_discard`/`import_apply`/`request_export_curl`）+ DTO + 错误码 `IMPORT_INVALID/IMPORT_UNSUPPORTED/IMPORT_TOO_LARGE/IMPORT_PLAN_NOT_FOUND/IMPORT_PLAN_EXPIRED/IMPORT_CONFLICT/EXPORT_INVALID`；无 SQLite schema/`import_jobs` 变化、无新依赖。
  - **前端**：新增 `src/features/importExport/`（模型、控制器、`ImportExportArea`/`ImportExportPanel`/`ImportPlanPreview`/`ImportExportResult`、i18n、Route A CSS、共享错误映射 `toast/errorMapping.ts`）与 `src/importExport.test.tsx`；顶栏“导入 / 导出”入口打开 `#import-export-panel`，支持粘贴 cURL、单文件（HAR/Postman v2.1/OpenAPI）与 v3 目录（`webkitdirectory`），格式自动/手动选择，预览汇总/逐项勾选/诊断筛选展开/可编辑待确认变量/集合名/`skip`/`keepBoth`，应用结果与工作区刷新/首个请求定位，导出复制 cURL/下载 `.sh` 与脱敏/未导出提示；统一 Toast 确认 `import-confirm`、面板互斥、Escape/焦点归还、中英文；`App.tsx` 6626 持平，`styles.css` 顶栏媒体断点调整为 1024px 避免 960 English 横溢，`styles.guard.test.ts` 纳入新 CSS/组件。
- **门禁**：Rust **320 passed + 1 ignored**（`fmt --check`、`clippy -D warnings`、`check`、`test --workspace --offline` 全 0，日志 `docs/reviews/evidence/V0.1-011-rust-gates.log`）；前端 **19 files / 221 passed**（Biome format 104 / lint 105、`contract:check`、`typecheck:m0`、`test`、`build:m0` 543.03 kB JS / 115.99 kB CSS、`git diff --check` 全 0，日志 `docs/reviews/evidence/V0.1-011-frontend-gates.log`）；真实样本只读回归日志 `V0.1-011-real-samples.log`（Postman v2.1 13 items/16 scripts；v3 665 文件/318 请求/24 源冲突/44 disabled query 行/1 缺 URL unsupported；OpenAPI 3.0/3.1 各 274 operations、20 待确认变量、0 源冲突；仅记录哈希/计数/耗时）。
- **真实桌面（Windows 11 + WebView2，最终源码）**：隔离标识符 `dev.apix.desktop.v01011smoke`，最终源码→`dist-m0`→debug exe；`docs/reviews/evidence/V0.1-011-desktop-smoke.json` **49/49 checks PASS**，`consoleErrors=[]`、`exceptions=[]`，**23 张截图**；覆盖无效 cURL 错误保留输入、cURL 预览/脱敏/应用/重启打开/回环发送、导出复制/下载 `.sh`/脱敏、HAR 多 entry、Postman v2.1 folder/query/script/auth、v3 目录与 query 源冲突、OpenAPI 3.0/3.1 本地文件、集合名冲突 `keepBoth` 后缀与来源冲突 `keepBoth`/`skip`、模拟崩溃 `pending-tx.json` 重启清理恢复、三尺寸（1280×800/960×600/800×600）×暗/亮×中/英矩阵 12/12 无横溢与本地化、BUG-001 原生 outer/client/inner 稳定；exe SHA-256 `4db2585a...9c47`，构建 11:37:05、smoke 11:39:13，时间链见 JSON。
- **偏差/说明**：OpenAPI 真实样本无 `servers` → `baseUrl` 默认 `http://localhost` 且必须确认；真实 v3 样本 1 个请求缺 URL 按 unsupported 报告不伪造；Postman collection/folder auth 继承仅报告不自动建 Auth；导出仅当前请求 cURL，认证占位不读 Keychain；顶栏断点 900→1024；应用缓存满时驱逐最旧已应用计划保证活跃预览 ≤4；macOS/Linux、安装包、远程 URL/SSRF、v3 Example/Mock/Dataset/ProjectSettings 与长尾格式按冻结边界未做。
- **清理**：`.box-agent-scratch/v01011/`、隔离 appdata（Roaming/Local）、测试下载/临时文件、隔离桌面/WebView2、测试服务 18820、CDP 9348 已清理/停止；未创建测试 Keychain 凭据；`dev.apix.desktop` 未读写；其他 `.box-agent-scratch/` 未触碰；证据保留于 `docs/reviews/evidence/`。
- **R1 关闭对照（C1-A～C1-F，详见 summary §13）**：
  - **公共 helper**：新增 `domain/sanitize.rs`（敏感名识别、JSON/GraphQL/raw/XML/form 统一 fail-closed 脱敏、通用赋值扫描、行级 sanitizer）与 `domain/sanitize_xml.rs`；`url_query::sanitize_server_url` 复用同一规则；`domain.rs` 移除旧 header 规则；五适配器与 `curl_export` 全部调用 domain helper，无适配器内重复规则；旧 `url_query` 公共 helper 路径兼容 re-export。
  - **修复**：C1-A 压缩名 header 规则覆盖 `X-Goog-Api-Key`/`Ocp-Apim-Subscription-Key`/`X-Subscription-Key`/`X-Auth-Key`/`X-Functions-Key`/`Api-Key`/`Api_Key`/`X-Api-Token`，普通 `Accept`/`Content-Type`/`X-Request-ID` 保持；C1-B/C OpenAPI server URL userinfo/query 与 server variable default、query/path/header literal、requestBody JSON/urlencoded/multipart/XML/text/fallback 全量脱敏；C1-D Postman v2.1/v3 GraphQL variables 递归脱敏、非法/非 object 清空 `{}` 报告；C1-E 非法 JSON/无 mime form/XML/raw fallback 在草稿构建前脱敏并报告；C1-F cURL 导出 JSON/raw/XML/GraphQL variables/form/multipart/query/header 默认脱敏、已脱敏字段入 `redactedFields`、不修改传入 draft。
  - **回归**：新增 `domain/sanitize_tests.rs` 9 项、`url_query` server URL 单测 1 项、`tests/import_security.rs` 7 项公开 API sentinel 测试（断言不出现在 draft 序列化、MappingReport/诊断、ImportPlanResponse 预览、apply 后请求/变量 YAML、CurlExport/导出 DTO、错误消息；不打印 sentinel 值）。
  - **门禁（R1 最终源码）**：Rust **337 passed + 1 ignored**（fmt/clippy/check/test 全 0，`V0.1-011-rust-gates.log`）；前端 **19 files / 221 passed**（Biome format 104/lint 105、contract、typecheck:m0、build:m0 543.03 kB JS / 115.99 kB CSS、diff-check 全 0，`V0.1-011-frontend-gates.log`）；真实样本只读计数不减少（`V0.1-011-real-samples.log` 刷新）。
  - **真实桌面（最终源码重建）**：`dev.apix.desktop.v01011smoke`，dist 13:06:38 → exe 13:08:52（SHA-256 `10b0398367fde48c9bd3947181b2653f8558d70eea20db257a5de493ddb44194`）→ smoke 13:09:49；`V0.1-011-desktop-smoke.json` **55/55 PASS**、`consoleErrors=[]`、`exceptions=[]`、**28 张截图**（新增 5 张 C1 sentinel/导出/GraphQL/OpenAPI server 截图）；真实端到端覆盖 cURL/Postman/OpenAPI sentinel 预览→apply→重启→发送/导出无泄露、DOM/请求 YAML/变量 YAML 无 sentinel、崩溃恢复、冲突 `skip`/`keepBoth`、三尺寸×明暗×中英 12/12、BUG-001 稳定；证据 JSON/日志无 sentinel。
  - **体量/清理**：新增 `sanitize.rs` 644、`sanitize_xml.rs` 258、`sanitize_tests.rs` 186、`import_security.rs` 741（≤800/1200）；`App.tsx` 6626、`workspace.rs` 6267 持平，`domain.rs` 5119→5103；无新增依赖/表/Command/DTO/UI 变化；R1 scratch、遗留 `tauri-r1-build.log`、隔离 appdata/下载/进程/CDP 已清理，未创建 Keychain 凭据。
- **R2 关闭对照（C1-E XML 不透明段，详见 summary §14）**：
  - **修复**：`sanitize_xml.rs` 的 `sanitize_xml_inner(raw, depth)` 不再复制 `CDATA`/注释/处理指令/`DOCTYPE`/`ENTITY`；CDATA 按形态走 `sanitize_json_payload`、递归 XML（`MAX_XML_DEPTH=8`，超限替换 `[REDACTED]` 并诊断）或 `sanitize_text_assignments`，脱敏后保留 CDATA 包裹与普通内容；注释/PI 内部走同一扫描并保留脱敏包裹或原样普通声明；DOCTYPE/ENTITY 整段省略并按字段名/实体名报告（不回显值）；敏感外层元素 `<password><![CDATA[...]]></password>` 仍整体替换 `[REDACTED]` 并保留闭合标签；`curl_export` 当前草稿/已保存请求继续共用同一 sanitizer 且不修改 draft。
  - **回归**：`sanitize_tests.rs` +3（共 12）、`import_security.rs` +2（共 9）覆盖 cURL/HAR/Postman v2.1/v3/OpenAPI 公开入口 CDATA/注释/PI/DOCTYPE/敏感外层与当前草稿/已保存导出，公共管线逐个断言所有创建请求导出与 YAML/报告/预览/错误零 sentinel。
  - **门禁（R2 最终源码）**：Rust **342 passed + 1 ignored**（旧 337+1 保留，fmt/clippy/check/test 全 0，`V0.1-011-rust-gates.log`）；前端 **19 files / 221 passed**（format/lint/contract/typecheck:m0/build:m0/diff-check 全 0，`V0.1-011-frontend-gates.log`）；真实样本只读计数保持（v2.1 13/16、v3 318 请求/24 冲突/44 disabled query、OpenAPI 3.0/3.1 各 274 ops）。
  - **真实桌面（最终源码，按 §3.5 不重复 12 张视觉矩阵）**：`dev.apix.desktop.v01011smoke`，dist 13:57:13 → exe 13:58:49（SHA-256 `02590e36274525c4898a52b1a7d1dd2491248b8f7f1928ff1a90729f37952312`）→ smoke 14:03:59；`V0.1-011-desktop-smoke.json` **33/33 PASS**、`consoleErrors=[]`、`exceptions=[]`、**4 张 R2 截图**（预览/导入正文/导出/重启后导出，均无 sentinel，下载 `.sh` 无 sentinel），工作区 YAML 6 文件无 sentinel；原生 outer 1294×837 / client 1280×799。
  - **体量/清理**：`sanitize_xml.rs` 258→446、`sanitize_tests.rs` 186→315、`import_security.rs` 741→1044；无新增生产文件/依赖/表/Command/DTO/UI 改动；R2 scratch/下载、隔离 appdata/进程/CDP 已清理，未创建 Keychain 凭据。
- **下一步**：V0.1-011 验收基线已提交 `dd77591`；V0.1-012 已按执行协议拆为 **S1 集合搜索/过滤**（已 accepted，基线 `371f95a`，见 §22）与 **S2 多标签/独立草稿/执行上下文**（已解锁，见 §22）。当前不 push。

---

## 22. 2026-12-24 V0.1-012 S1 集合侧栏搜索与按方法过滤（B07，复审通过，accepted）

- **状态**：**accepted（2026-12-24 总监复核通过）**；复核 `docs/reviews/V0.1-012-S1-review.md`、开发总结 `docs/reviews/V0.1-012-S1-summary.md`；验收基线 `371f95acfd9b0901a52886b947ea447a57966f8f`（`371f95a`，28 个文件，未 push）。父任务 V0.1-012 仍 `in_development`，S2 已解锁。
- **唯一用户结果**：集合侧栏可按文本（请求名/URL/method/collection/folder 路径，trim 后大小写不敏感 substring、特殊字符字面量）与 HTTP 方法（完整 7 方法含 `OPTIONS`，文本+方法 AND）过滤当前工作区请求，平铺展示含完整路径的结果并安全打开；无过滤时原集合树、折叠状态、键盘与 CRUD 不变；过滤状态仅驻留 React 会话内存，不写 YAML/SQLite/localStorage。
- **交付与复用**：新增 `src/features/collections/`（`collectionSearch.ts` 63、`useCollectionSearch.ts` 44、`CollectionSearchBar.tsx` 84、`CollectionSearchResults.tsx` 70、`CollectionSidebarActions.tsx` 70、`treeKeyboard.ts` 156、`messages.ts` 26、`index.ts` 29、`collectionSearch.css` 174）；`treeModel.ts` 227→276 新增 DFS `collectRequestSearchEntries`（祖先路径、忽略折叠、不改树），复用 `requestNameOf/requestRowText/requestFullTitle`；`App.tsx` 6626→6561（-65，仅最小接线），`styles.css` 2892→2893（仅 1 行 `@import`），`i18n.ts` 展开 feature 中英文案；复用既有 `navigateRequest`/`guardRequestById`/`loadRequestByIdNow`/`loadSeqRef`/草稿保护/失败 Toast 与既有安全确认 Toast。无后端/IPC/契约/`formatVersion`/SQLite/依赖变化。
- **独立复核结论**：风险矩阵全部关闭——空过滤恢复原树与折叠；文本/方法/组合/空态/清除；折叠深层命中；dirty 草稿打开结果复用既有 `confirm` Toast（取消零新增 `requestLoad`、保留草稿/过滤/结果并归还焦点，确认后加载目标且过滤保留）；受控 Promise 验证晚到响应被 `loadSeqRef` 丢弃；真实文件缺失加载失败保留 dirty 草稿/过滤/结果；同 workspace 刷新保留、workspaceId 变化与重启清空；工作区 10 个 YAML 哈希全程不变。
- **独立验证**：Rust `fmt --all -- --check`、`clippy --workspace --all-targets --offline -- -D warnings`、`check --workspace --all-targets --offline`、`test --workspace --offline` 全 0，**342 passed + 1 ignored**；前端 Biome format 115 / lint 116 无修复、`generate-contract --check`、`tsc --noEmit -p tsconfig.m0.json`、Vitest **21 files / 236 passed**、`vite build --config vite.m0.config.ts` **549.71 kB JS / 120.27 kB CSS**、`git diff --check` 全 0；`styles.guard.test.ts` 6 项通过。构建同源：`main-BAWFoDJE.js` SHA-256 `72feed9c8ffee8db47d11ce4880b20a6c2c6982fbbc9b4ebfe5b57ad8d5671d3`、`main-C9MnAE-Y.css` SHA-256 `de8e47c378159ef86df78fb1b967d8b371630cbdedefa408e8a1a376eae85b92`、隔离 exe SHA-256 `ed450882d9eb5562180e1cadc3eee08966d2b31a7a4ab15bd341434888749f7d`。
- **真实桌面（最终源码）**：隔离标识符 `dev.apix.desktop.v01011smoke`，`docs/reviews/evidence/V0.1-012-S1-desktop-smoke.json` **32/32 checks PASS**、`consoleErrors=[]`、`exceptions=[]`、**5 张截图**（人工核对结果态 1280×800 dark zh、空态 800×600 dark zh、结果态 800×600 light en、dirty 取消确认 1280×800 dark zh、重启清除恢复树 1280×800 dark zh）；1280×800 dark zh、800×600 dark zh、800×600 light en 三组状态的搜索框/方法/清除/结果/空态满足 bounding rect、sidebar/viewport 内、`elementFromPoint` 命中、无横溢；原生窗口 1280×800→outer 1294×837/client 1280×799，800×600→outer 814×637/client 800×599；最终源码构建链 dist 14:56:37 → exe 14:57:46 → smoke 14:59:08。按协议未重复无关视觉矩阵，完整三尺寸×明暗×中英矩阵留待父任务 V3（S2）。
- **非阻塞观察（P2）**：①工作区本身零请求且过滤已激活时，可能同时出现搜索空态与底部“暂无请求”提示，后续可只保留搜索空态；②S1 桌面证据复用隔离标识符 `dev.apix.desktop.v01011smoke`，仍与真实 appdata 隔离，后续可按批次换独立 identifier；③**S2 必须显式演进 dirty 语义**：多标签下 dirty 标签打开另一请求应保留 dirty 标签并新开/切换标签，不能沿用 S1“dirty 打开触发丢弃确认”；S1 相关测试需按 S2 多标签语义更新，其余 dirty 导航/变量守卫/失败保护不得回退。
- **清理**：`.box-agent-scratch/v01012s1`、隔离 appdata（Roaming/Local）、桌面/WebView2 进程与 CDP 9348 已清理；未启动测试服务、未创建 Keychain 凭据；未触碰其他 scratch 与真实 `dev.apix.desktop`；证据保留于 `docs/reviews/evidence/`。
- **下一步**：转交 `docs/prompts/V0.1-012-S2-multitab-drafts-execution.md`；S2 首次开发先提交一页预检并等待确认（唯一结果：多标签、独立草稿/revision、保存冲突与执行/响应上下文隔离、安全关闭与回落；若预算不足由预检建议拆 S2a/S2b）。S2 accepted 后 V0.1-012 才整体 accepted。当前不 push。

---

## 23. 2026-12-24 V0.1-012 S2a 多标签、独立草稿/revision、保存冲突与执行上下文隔离（B07，R1 复审通过，accepted）

- **状态**：**accepted（2026-12-24 R1 复审通过）**；最终复核 `docs/reviews/V0.1-012-S2a-R1-review.md`，初审 `docs/reviews/V0.1-012-S2a-review.md`（驳回 C1-C5）与开发总结 `docs/reviews/V0.1-012-S2a-summary.md` 保留；验收基线 `2726c928444a3a2e9fcaa1c8d60f4ef05e04005a`（`2726c92`，48 个文件，未 push）。父任务 V0.1-012 仍 `in_development`，S2b 已解锁。
- **唯一用户结果**：同一工作区会话内可并行打开多个请求标签；每标签独立草稿、baseRevision、dirty/saving、保存/冲突状态、执行握手与响应/历史视图；切换零 `requestLoad`、零丢弃确认、不串数据；树/S1 搜索打开另一请求保留 dirty 标签；关闭 dirty/运行中经统一交互 Toast 确认收口，最后标签回落 pristine 空白；仅会话内存，不写 YAML/SQLite/localStorage。
- **交付与复用**：新增 `src/features/tabs/`（`types.ts` 72、`tabModel.ts` 374、`tabExecutionModel.ts` 94、`useTabsController.ts` 397、`useTabSetters.ts` 198、`useTabExecution.ts` 394、`useTabSave.ts` 216、`useTabConfirm.ts` 115、`useTabFileOrigin.ts` 72、`tabWorkspaceSummary.ts` 22、`tabNotifications.ts` 55、`RequestTabs.tsx` 141、`tabs.css` 56、`messages.ts` 29、`index.ts` 53；测试 `tabModel.test.ts` 439/15、`tabs.test.tsx` 1102/14、`tabsR1.test.tsx` 705/7、`tabsTestSupport.tsx` 248）；Toast 按批准最小扩展 `tab-confirm`/`tabError`/`tabRefreshConfirm`（`toast.ts` 153、`Toasts.tsx` 455、`confirmation.ts` 256、`toastContent.tsx` 56、i18n 968）；`App.tsx` 6561→6295（单活动上下文重构为标签控制器最小接线）；`styles.css` 仅 +1 import，`styles.guard.test.ts` 纳入 tabs；复用 `workbench.ts` 握手/事件/取消/草稿/乐观保存 reducer、既有 Toast 焦点契约、变量守卫、S1 入口与测试夹具。无后端/IPC/contract/YAML/SQLite/依赖变化。
- **R1 关闭对照（初审 C1-C5）**：C1 移除一次性 suppress，改为 `variablesPinnedContext`：面板关闭时 live 跟随活动标签，打开首帧即当前集合、打开期间冻结、关闭/重开重同步（独立测试 `collectionVariablesLoad` 仅 col-a/仅 col-b、面板内容/草稿保留）；C2 新增 `useTabFileOrigin.ts`，二进制/多部分文件 await 前捕获 tabId+contextEpoch+bodyKind（multipart 行对象），只写回原标签且代次/行未变，切标签/关闭/重载丢弃；C3 移除扫描 effect，终态边沿/执行拒绝/已移除或重置标签迟到终态按 executionId 去重触发历史+Cookie 刷新一次、不复活/不抢焦点/无串 Toast；C4 `loadInitialWorkspace` 改为 env→auth→history 完成后单次 setWorkspace+reset，启动期间加载占位，workspace 监听仅处理后续 id 变化，延迟 env/auth 实测首请求仅 1 次；C5 `historySeqRef` 仅最新刷新写列表/游标/loading/Toast，旧成功/失败静默丢弃，并发终态乱序测试通过。
- **独立验证**：前端全量 `vitest run` **24 files / 275 passed**；`biome format .` 134 files 无修复 exit 0、`biome lint .` 135 files 无修复 exit 0、`tsc --noEmit -p tsconfig.m0.json` exit 0；标签专项 `tabModel` 15 + `tabs` 14 + `tabsR1` 7 = **36 passed**；旧 App 82、S1 搜索 6、variables/requestBuilder/examples/importExport/toast/styles 等全部保留。Rust R1 日志 `V0.1-012-S2a-rust-gates.log` fmt/clippy/check/test exit 0、**342 passed + 1 ignored**（无 `crates/` 改动，独立未重跑 cargo）。同源链：源码 19:29:39 → dist 19:44:35（JS `main-CXODdMLe.js` 575351 B SHA-256 `0daede00ced4cb9359b7387826238bdbadee957bd7820daaa45f5f83ca7a2c3e`、CSS `main-DZq9XBpR.css` SHA-256 `d2da93f89e12fc84dfa16e101d3fafff959064efe19d1ca4acb48ffae94b596f`）→ 隔离 exe 19:48:21（SHA-256 `7b5d8a24de9c33bd60bbdfe2372471836620befa2a48e583b236098b3eea9fec`）→ smoke 19:51:15–19:51:26；哈希独立复核一致。
- **真实桌面（最终源码）**：`docs/reviews/evidence/V0.1-012-S2a-desktop-smoke.json` **20/20 PASS**、`consoleErrors=[]`、`exceptions=[]`、4 张 R1 截图（variables-alpha/beta、history-cancelled、multitab-restored，1280×800 dark zh，已人工核对可读无遮挡）+ 原 S2a 5 张截图保留；覆盖两集合变量面板冻结/重开、关闭运行中标签后历史侧栏出现 cancelled 执行、正常多标签保存/执行/dirty 关闭确认与 Escape 焦点归还/回落、重启单首标签/无 tab 存储/YAML 不变、4 组 rect/容器/`elementFromPoint`/无横溢。未重跑 S2b 三尺寸×明暗×中英矩阵。
- **体量/清理**：`App.tsx` 6295≤6300；`useTabsController.ts` 397、`useTabExecution.ts` 394、新增 `useTabFileOrigin.ts` 72、`tabWorkspaceSummary.ts` 22，均≤400；测试 ≤1200；无新依赖/Command/表。隔离标识符 `dev.apix.desktop.v01012s2ar1smoke`、隔离 appdata、scratch、测试服务/CDP/桌面进程已清理；未触碰其他会话文件、真实 `dev.apix.desktop`、Keychain/用户下载目录。
- **非阻塞观察（P2）**：后台保存成功 Toast 未带标签标题（失败已带）；后台冲突重载确认 Toast 为通用文案（错误 Toast 已带标题）；`terminalSideEffectsRef` 会话内只增不减，长期会话可按需清理。
- **下一步**：转交 `docs/prompts/V0.1-012-S2b-workspace-refresh-keyboard-v3.md`；S2b 首次开发先提交一页预检并等待确认（同 workspace 刷新干净/脏/运行中语义、完整标签键盘/6+ 横向滚动、三尺寸×明暗×中英矩阵与父任务最终 V3）。S2b accepted 后 V0.1-012 才整体 accepted。当前不 push。

---

## 24. 2026-12-24 V0.1-012 S2b 同 workspace 刷新安全收口、完整标签键盘/V3 矩阵（B07，复审通过，accepted）

- **状态**：**accepted（2026-12-24 总监复核通过）**；复核 `docs/reviews/V0.1-012-S2b-review.md`、开发总结 `docs/reviews/V0.1-012-S2b-summary.md`；验收基线 `14c349fa4381b523fddce172f4fe900142d9b293`（`14c349f`，56 个文件，未 push）。父任务 V0.1-012 与 Wave 1 整体 accepted。
- **唯一用户结果**：同 workspace 刷新干净保留标签/草稿/选中；dirty/saving/running 经统一 tab-confirm（复用 tabRefreshConfirm）安全确认，取消零请求另配焦点归还，确认后批量单次 cancel 运行中执行、单次 workspaceOpen、代次失效并单次重建首标签（焦点落新活动标签）；标签栏完整 roving/Home/End/Enter/Space/Tab、关闭按钮原生 Enter/Space 同一流程、6+ 长标题横向滚动、认证槽固定、三尺寸×明暗×中英 12 组合 V3 矩阵与父任务最终相关桌面阶段/重启通过。
- **交付与复用**：新增 `src/features/tabs/tabRefreshModel.ts` 49、`useTabWorkspaceRefresh.ts` 172、`useTabCancel.ts` 107、`useTabQueries.ts` 23；测试 `tabRefreshModel.test.ts` 94/4 项、`tabsRefresh.test.tsx` 522/11 项、`tabsKeyboard.test.tsx` 293/5 项；`App.tsx` 6295→6279（≤6280）；`RequestTabs.tsx` 141→178、`tabs.css` 56→60；`useTabExecution.ts` 394→347（cancel 与 batch cancel 抽入 `useTabCancel`）、`useTabConfirm.ts` 115→124（onCancel 解锁）、`useTabsController.ts` 397→391（resetForWorkspace cancelRunning 选项 + useTabQueries 抽取）。未改 Toast 文件/key，无新依赖/Command/契约/表。复用既有 tab-confirm/焦点契约/workspaceSeqRef/终态副作用去重/S1/S2a 测试夹具。
- **独立复核结论**：工作区刷新干净保留、dirty/saving/running 确认/取消/重建、单次 cancel/workspaceOpen、取消失败/workspaceOpen 失败保留、重复点击 no-op、旧响应丢弃、面板守卫顺序无叠加、键盘 roving/Home/End/Enter/Space/Tab/关闭/焦点归还/滚动可见、6+ 长标题 12 组合矩阵与父任务 V3 回归全部通过。
- **独立验证**：标签专项 `tabModel(15)+tabRefreshModel(4)+tabs(14)+tabsR1(7)+tabsRefresh(11)+tabsKeyboard(5)=56 passed`；`biome format 142/lint 143` exit 0；构建 `dist-m0` `main-DsrJgjTW.js` SHA-256 `afdeb19b...9a`、`main-DUVkgQEB.css` `8fe8a560...98`、exe SHA-256 `9f290e6c...ed` 与 JSON `build` 一致。Rust R1 日志 `V0.1-012-S2b-rust-gates.log` fmt/clippy/check/test exit 0、**342 passed + 1 ignored**（无 crates 改动）。
- **真实桌面（最终源码）**：`docs/reviews/evidence/V0.1-012-S2b-desktop-smoke.json` **38/38 PASS**、V3 矩阵 **12/12**（1280×800/960×600/800×600 × dark/light × zh/en focus/confirm）、**28 张截图**、`consoleErrors=[]`、`exceptions=[]`；覆盖 S1 搜索→多标签→保存/冲突→A/B 执行/取消→关闭 dirty/running/确认→刷新确认/取消/重建→键盘→重启单首标签/YAML 不变。同源链：源码 20:39:12→dist 20:45:23→exe 20:47:44→smoke 20:48:35–58。
- **体量/清理**：`App.tsx` 6279≤6300；新增/修改生产文件均≤400、测试≤1200、CSS≤600；无新依赖/表。隔离标识符 `dev.apix.desktop.v01012s2bsmoke`、隔离 appdata/scratch/进程/CDP 已清理；未触碰其他会话文件、真实 `dev.apix.desktop`、Keychain。
- **下一步**：Wave 1 收官，下次按 Gate A 进入 v0.2 资产层（Wave 2，B08–B13）。当前不 push。

---

## 24. 2026-12-24 V0.1-012 S2b 刷新安全确认/重建、完整标签键盘与父任务 V3（B07，自检提交，changes_required 待复审）

- **状态**：**changes_required（自检完成等待复审）**；父任务 V0.1-012 仍 `in_development`，S2b accepted 后整体 accepted；未 commit、未 push。
- **唯一用户结果**：多标签刷新按需统一 `tab-confirm`（`tabRefreshConfirm`）确认/取消/重建；干净刷新保持列表刷新与标签/草稿/选中；确认后按 executionId 单次批量 cancel、单次 `workspaceOpen`、代次失效并 `resetForWorkspace(firstId,{cancelRunning:false})` 重建单首标签（首请求 1 次加载/空工作区单 blank/焦点新活动标签）；`workspaceOpen` 失败保留标签/草稿并释放锁。标签栏 6+ 长标题横向滚动、完整 roving/Home/End/Enter/Space/Tab、关闭按钮 Enter/Space 同一流程、活动标签与关闭按钮滚动可见、认证槽固定；12 组合（1280×800/960×600/800×600 × dark/light × zh/en）全矩阵通过。
- **交付/复用**：新增 `tabRefreshModel.ts` 49、`useTabWorkspaceRefresh.ts` 172、`useTabCancel.ts` 107、`useTabQueries.ts` 23；`RequestTabs.tsx` 141→178、`useTabConfirm.ts` 115→124、`useTabExecution.ts` 394→347、`useTabsController.ts` 397→391、`tabs.css` 56→60、`messages.ts` 29→31、`styles.guard.test.ts` 401→407；`App.tsx` 6295→6279（≤6280≤6300）；测试 `tabRefreshModel.test.ts` 94/4、`tabsRefresh.test.tsx` 522/11、`tabsKeyboard.test.tsx` 293/5、`tabsS2bSupport.tsx` 211；`tabs.test.tsx`/`tabsR1.test.tsx`/`App.test.tsx`/`variables.test.tsx` 仅按 S2b 刷新确认/标签名称/关闭 Enter 语义更新。未修改 `toast.ts`/`Toasts.tsx`/`confirmation.ts`/`toastContent.tsx`，无新 key/依赖/Command/契约/表。
- **验证**：Rust `V0.1-012-S2b-rust-gates.log` fmt/clippy/check/test exit 0、**342 passed + 1 ignored**；前端 `V0.1-012-S2b-frontend-gates.log` format 142/lint 143/contract/typecheck:m0/test **27 files / 295 passed**/build:m0（`main-DsrJgjTW.js` 579.34 kB / `main-DUVkgQEB.css` 121.33 kB）/diff-check 全 0；最终源码同源链：源码 20:39:12 → dist 20:45:23（JS SHA-256 `afdeb19b8338379872ebef4af10801e83aca30ed88d88f2307afbe56e9a7159a`、CSS `8fe8a56071c3b36f07761cfd9713f0cdce8f2a35916c7bc2581cce8e20955198`）→ exe 20:47:44（SHA-256 `9f290e6c6fb471a4d8a121b7a23b5895e9074ca743efa7e4cc3163345ebbb7ed`）→ smoke 20:48:35–20:48:58（`V0.1-012-S2b-tauri-build.log` exit 0）。
- **真实桌面 V3**：`V0.1-012-S2b-desktop-smoke.json` **38/38 PASS**、**矩阵 12/12**、**28 张截图**、`consoleErrors=[]`/`exceptions=[]`；阶段覆盖启动单首标签→S1 搜索→干净刷新保留→保存/冲突隔离→A/B 执行取消隔离→原生 Enter/Space dirty 关闭确认/焦点→运行中关闭→7 标签长标题 dirty+running 矩阵（每组合 focus/confirm 两截图+rect/容器/`elementFromPoint`/滚动到底新建可达/焦点可见）→workspaceOpen 失败保留标签/草稿并释放锁→确认刷新重建单首标签/焦点/取消历史→重启单首标签/无 tab 存储/YAML 哈希不变；几何 4 组全通过。
- **清理**：`.box-agent-scratch/v01012s2b/`、隔离 appdata `%APPDATA%`/`%LOCALAPPDATA%\dev.apix.desktop.v01012s2bsmoke` 已删除；测试服务/CDP/桌面进程已停；证据保留 `docs/reviews/evidence/V0.1-012-S2b-*`。
- **下一步**：总监复核 `docs/reviews/V0.1-012-S2b-summary.md` 与证据；通过后提交 S2b 验收基线并整体 accepted V0.1-012。

---

## 25. 2026-12-25 V0.2-002 S1 DataModel 域模型、JSON Schema 与多状态响应（B09，复审通过，accepted）

- **状态**：**accepted（2026-12-25 总监复核通过）**；复核 `docs/reviews/V0.2-002-S1-review.md`、开发总结 `docs/reviews/V0.2-002-S1-summary.md`；验收基线 `9c4c167aa58e51fcb4c86f4b2843d68856f85fb2`（`9c4c167`，未 push）。父任务 V0.2-002 仍 `in_development`。
- **唯一用户结果**：在 v2 工作区建立 DataModel 域模型与 JSON Schema 文档校验器、多状态响应定义（HTTP 状态码 → headers/body Schema），以及项目级 `$ref` 解析与文件持久化。纯 Rust，不接 Command。
- **独立验证**：MSVC fmt/clippy/check/test 全 0，Rust **410 passed + 2 ignored**；前端 format/lint/contract/typecheck/test/build/diff-check 全 0，**32 files / 321 passed**。无 UI 变化，不做桌面证据。
- **非阻塞观察（P2）**：预检文件曾缺确认痕迹；`$ref` 展开深度与 schema 深度共用上限 16；ResponseMap 部分 CRUD 测试未逐项点名。
- **下一步**：S2 已 accepted，基线 `ab849cb`。S3 已解锁。不 push。

---

## 26. 2026-12-25 V0.2-002 S2 DataModel / ResponseMap Command 与只读展示（B09，复审通过，accepted）

- **状态**：**accepted（2026-12-25 总监复核通过）**；复核 `docs/reviews/V0.2-002-S2-review.md`、开发总结 `docs/reviews/V0.2-002-S2-summary.md`；验收基线 `ab849cb2162e0d42836e23367295e7c8fbed550e`（`ab849cb`，未 push）。父任务 V0.2-002 仍 `in_development`。
- **唯一用户结果**：v2 工作区可通过 9 个 Tauri Command 调用 S1 DataModel 与 ResponseMap CRUD；前端在集合内列出 DataModel 并打开只读详情；Endpoint 只读区可见已绑定多状态响应。
- **独立验证**：MSVC fmt/clippy/check/test 全 0，Rust **412 passed + 2 ignored**；前端 **35 files / 328 passed**；桌面 `V0.2-002-S2-desktop-smoke.json` **9/9 PASS**，3 张截图。
- **非阻塞观察（P2）**：缺 gate log（已独立重跑）；examples 只展示 label；未绑定空态缺少专项断言；list 失败显示空态；B08 既有 v1-only Toast。
- **下一步**：S3 已 accepted，基线 `488a387`。S4 已解锁。不 push。

---

## 27. 2026-12-25 V0.2-002 S3 DataModel 前端创建、编辑与删除（B09，复审通过，accepted）

- **状态**：**accepted（2026-12-25 总监复核通过）**；复核 `docs/reviews/V0.2-002-S3-review.md`、开发总结 `docs/reviews/V0.2-002-S3-summary.md`；验收基线 `488a387a2a1e16d3a96f6992b545fc5e57ca334f`（`488a387`，未 push）。父任务 V0.2-002 仍 `in_development`。
- **唯一用户结果**：v2 工作区可在前端创建、编辑并保存 DataModel（name、JSON Schema 对象、examples、`$ref`），删除经确认后生效；保存冲突走 DataModel 内 `SAVE_CONFLICT` 两步确认 Toast。
- **独立验证**：MSVC fmt/clippy/check/test 全 0，Rust **412 passed + 2 ignored**；前端 **37 files / 338 passed**。总监另在隔离桌面 `dev.apix.desktop.s3review` 亲手点击：创建 → 保存 → 冲突取消/确认重载 → 删除 → 重启后仍列出已保存模型。
- **非阻塞观察（P2）**：引用删除 `STORAGE_ERROR` 与 v1 无写入口仍主要靠 jsdom；`$ref` 成功用例未真正跨集合；`DataModelPlaceholder` 仍导出；B08 既有 v1-only Toast。
- **下一步**：S4 已 accepted，基线 `575ec81`。S5 已解锁，提示词 `docs/prompts/V0.2-002-S5-response-validation.md`。首次开发先提交一页预检并等待确认。不 push。

---

## 28. 2026-12-25 V0.2-002 S4 Endpoint 多状态响应前端创建、编辑与删除（B09，复审通过，accepted）

- **状态**：**accepted（2026-12-25 总监复核通过）**；复核 `docs/reviews/V0.2-002-S4-review.md`、开发总结 `docs/reviews/V0.2-002-S4-summary.md`；验收基线 `575ec81871f2df126952c5d9699ef2321616e35d`（`575ec81`，未 push）。父任务 V0.2-002 仍 `in_development`。
- **唯一用户结果**：v2 Endpoint 可在只读占位的 ResponseMap 区创建、编辑并保存多状态响应（状态码、headers/body Schema、examples），删除经确认后生效；保存冲突走 ResponseMap 内 `SAVE_CONFLICT` 两步确认 Toast。Endpoint 字段保持只读。
- **独立验证**：MSVC fmt/clippy/check/test 全 0，Rust **412 passed + 2 ignored**；前端 **39 files / 349 passed**。总监另在隔离桌面 `dev.apix.desktop.s4review` 亲手点击：创建 → 保存 → 冲突取消/确认重载 → 删除 → 重启后仍显示 `200, 201` 与 `$ref`。
- **偏差**：空 headers/body 提交 `{ "type": "null" }`，因为冻结的 S2 `schema_from_ipc` 不接受 JSON `null`；界面仍按无契约显示为空。未改 Command/IPC。
- **非阻塞观察（P2）**：B08 既有 v1-only Toast；1280×800 下 body Schema 文本区需滚动。
- **下一步**：S5 已解锁，提示词 `docs/prompts/V0.2-002-S5-response-validation.md`。首次开发先提交一页预检并等待确认。不 push。
