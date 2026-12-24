# APIX Apifox + Postman 功能融合开发计划

- 文档版本：v1.1
- 整理日期：2026-12-23
- 状态：开发批次基线（用于后续拆分提示词；任务只有完成评审后才算 accepted）
- 依据：`docs/product/apifox-feature-baseline.md`、`docs/governance/04-roadmap-and-status.md`、`docs/governance/03-delivery-governance.md`、`docs/governance/07-decision-register.md`
- 本机实测：Apifox **2.8.59**；Postman Desktop **12.42.2**；Postman CLI **1.94.0**
- 当前版本门禁：沿用 D-072 / D-073。v0.1 已提前启动，继续使用 `formatVersion: 1`；v2 信封与多协议资产推迟到 v0.2。

## 0. 开发总览仪表盘（2026-12-23）

### 0.1 计数口径

- **1 个需求任务 = 1 个可独立验收的开发批次**，不是单个按钮或单个接口。
- **已完成**只计算总监复核 accepted；开发中、未复核代码不算完成。
- 返工任务（R1）修复原任务缺陷，不重复计为新需求。
- 主计划 **Wave 1–5 = 31 个任务**；Wave 6 服务端产品线单列，不计入桌面主计划。
- M0 是已完成基础，不计入未来 31 个任务，但计入全项目总进度。

### 0.2 需求任务总数与当前进度

| 统计范围 | 总数 | 已验收 | 开发中 | 未开始 | 已验收完成率 |
| --- | ---: | ---: | ---: | ---: | ---: |
| 全项目：M0 4 + v0.1 12 + 后续主计划 24 | **40** | **15** | **1** | **24** | **37.5%** |
| v0.1 发布范围：V0.1-001..012 | **12** | **11** | **1** | **0** | **91.7%** |
| 主融合计划：Wave 1–5，B01–B31 | **31** | **6**（V0.1-006..011） | **1**（V0.1-012：S1/S2a accepted、S2b 自检待复审） | **24** | **19.4%** |

- 当前任务：**V0.1-012 工作台效率增强（B07，父任务 `in_development`）** 已拆为 **S1 集合侧栏搜索/过滤**（accepted，基线 `371f95a` 未 push）与 **S2 多标签/独立草稿/revision/执行上下文**；S2 经预检再拆 **S2a**（初审 C1-C5 驳回，R1 关闭后复审 **accepted**，基线 `2726c92` 未 push：`src/features/tabs/`，App 6295≤6300，前端 24 files/275 passed、真实桌面 20/20 PASS、4 张 R1 截图；最终复核 `docs/reviews/V0.1-012-S2a-R1-review.md`、总结 `docs/reviews/V0.1-012-S2a-summary.md`）与 **S2b**（同 workspace 刷新确认/取消/重建、完整标签键盘/横向滚动、三尺寸×明暗×中英矩阵与父任务最终 V3；已开发自检提交 **changes_required 待复审**：App 6279≤6280，前端 27 files/295 passed、真实桌面 38/38 PASS、矩阵 12/12、28 张截图、空错误；总结 `docs/reviews/V0.1-012-S2b-summary.md`）。V0.1-011 已通过 R2 复核 accepted 且基线提交 `dd77591`（未 push）；S2b accepted 后 V0.1-012 才整体 accepted。
- 当前已验收能力：M0 基础（存储/HTTP/安全/视觉/Toast）+ V0.1-001 请求编辑器、V0.1-002 环境变量、V0.1-003 Auth/Keychain、V0.1-004 敏感变量、V0.1-005 集合树（含 R1 返工）、V0.1-006 Saved Example / DebugCase（含 R1 返工）、V0.1-007 请求编辑器补全 + BUG-001 窗口稳定性（含 R1 返工）、V0.1-008 变量作用域与动态变量（含 R1/R2 返工）、V0.1-009 网络设置与 Cookie Jar、V0.1-010 Auth 扩展与继承（含 R1/R2 返工）、V0.1-011 导入导出 MVP 与诊断（含 R1/R2 返工）。

### 0.3 Wave 进度

| 波次 | 版本 | 任务范围 | 任务数 | 已验收 | 开发中 | 未开始 | 状态 |
| --- | --- | --- | ---: | ---: | ---: | ---: | --- |
| Wave 1 | v0.1 | B01–B07 / V0.1-006–012 | 7 | 6 | 1 | 0 | V0.1-011 accepted；V0.1-012 S1 accepted（`371f95a`）、S2a accepted（`2726c92`），S2b changes_required 待复审 |
| Wave 2 | v0.2 | B08–B13 / V0.2-001–006 | 6 | 0 | 1（S1a） | 5 | V0.2-001 S1a changes_required 待复审；S1b 未解锁 |
| Wave 3 | v0.2 | B14–B21 / V0.2-007–014 | 8 | 0 | 0 | 8 | 未开始，含 JS/性能 PoC 门禁 |
| Wave 4 | v0.3 | B22–B27 / V0.3-001–006 | 6 | 0 | 0 | 6 | 未开始 |
| Wave 5 | v0.3 | B28–B31 / V0.3-007–010 | 4 | 0 | 0 | 4 | 未开始，含安全门禁 G2 |
| **主计划合计** | — | **B01–B31** | **31** | **7** | **0** | **24** | **V0.1-011 accepted；V0.1-012 Wave 1 完成** |
| Wave 6 | 服务端 | 云同步/云 Mock/云 Monitor/云 Performance/Shared Vault/API Catalog/SSO-RBAC 等 10 个产品线 Epic | 10 Epic | 0 | 0 | 10 | 独立立项，不阻塞桌面主计划 |

### 0.4 Apifox + Postman 融合度模型

“融合度”按主产品能力覆盖估算，不等于任务完成率。主计划权重只覆盖 APIX 本地优先桌面/CLI 目标，Wave 6 服务端另计：

| 能力域 | 权重 | 当前已验收覆盖 | Wave 1–5 完成后目标 | 主要剩余缺口 |
| --- | ---: | ---: | ---: | --- |
| 资产设计、Schema、文档 | 22% | 15% | **92%** | 在线文档站/云协作在 Wave 6 |
| 请求调试、认证、网络与协议 | 22% | 60% | **88%** | 长尾认证与部分专有协议按需补齐 |
| 脚本、测试、Runner、Dataset、数据库步骤 | 22% | 0% | **86%** | Postman 完整包生态、复杂场景生态不照搬 |
| Mock、Simulation、Monitor、Performance | 17% | 0% | **88%** | 云 Mock/云调度/分布式压测在 Wave 6 |
| CLI/CI、Git、Spec、治理与 SDK | 17% | 5% | **86%** | 组织级 API Catalog/治理云服务在 Wave 6 |
| **加权结果** | **100%** | **≈17%** | **≈88%** | — |

结论：

- **当前已验收融合度：约 17%**（按能力覆盖加权；V0.1-008 变量作用域、V0.1-009 网络设置/Cookie Jar、V0.1-010 Auth 扩展与继承验收后，请求调试域 40%→45%→55%→60%；资产/自动化/工程化尚未形成）。
- **Wave 1–5 全部完成后：约 88%**（合理目标区间 **85%–90%**），达到本地优先 API 工作台对 Apifox + Postman 主要高价值能力的高度融合。
- **Wave 6 服务端也完成后：约 90%–92%**，补齐云协作、企业治理与云端运行能力。
- 剩余 **8%–10%** 属于有意保留差异：云厂商/团队 SaaS 专属流程、Postman 完整第三方包生态、Apifox 线上协作运营能力与各自专有扩展；APIX 目标是本地优先统一内核，不追求 100% 逐项复制。

### 0.5 当前下一步

0. **V0.2-001 请求模型 v2 与 Endpoint 层（B08）S1a**：已开发自检提交 **changes_required 待复审**（v2 域/文件模型、严格校验、纯 v1→v2 映射、v2 加载器 v1 只读兼容与写守卫、`WORKSPACE_FORMAT_VERSION_V2=2` 契约常量），基线与提交 `48c0650`，总结 `docs/reviews/V0.2-001-S1a-summary.md`、证据 `docs/reviews/evidence/V0.2-001-S1a-*`；Rust 366 passed + 1 ignored、前端 27 files/295 passed。S1a accepted 后解锁 S1b（六步迁移编排/备份/journal/原子替换/回滚）。
1. **V0.1-012 S2b 同 workspace 刷新安全收口、完整标签键盘/响应式与父任务最终 V3**：已开发自检提交（changes_required 待复审），总结 `docs/reviews/V0.1-012-S2b-summary.md`、证据 `docs/reviews/evidence/V0.1-012-S2b-*`（真实桌面 38/38、矩阵 12/12、28 张截图）；S1 基线 `371f95a`、S2a 基线 `2726c92` 均已提交未 push。
2. S2b accepted 后父任务整体 accepted，完成 Wave 1 并按 Gate A 进入 v0.2 资产层。
3. Wave 1 完成并通过 Gate A 后，才进入 Wave 2 的 v0.2 资产层。

### 0.6 BUG-001：主窗口/内容视口尺寸跳动（已随 V0.1-007 关闭）

- 状态：`closed`，随 B02 / V0.1-007 关闭；R1 复核确认三尺寸 117 步原生窗口/视口/滚动断言零变化，后续新增 UI 继续保留该回归。
- 现象：AI 启动真实桌面应用并切换菜单/面板时，主应用窗口或 WebView 内容视口会出现变大变小。
- 初步排查：
  - `src-tauri/tauri.conf.json` 当前初始窗口为 `1080×740`、最小 `800×600`；`src/` 与 `src-tauri/` 未发现 `resizeTo`、`setSize`、`setMinSize`、`LogicalSize` 等窗口尺寸 API。
  - Environment、Auth、Example 面板均为 `position: absolute` 浮层，不是会改变原生窗口的布局面板。
  - 历史 smoke 自动化使用 CDP `Emulation.setDeviceMetricsOverride` 切换 `960×600` / `800×600` 视口；若未在 `finally` 中 `clearDeviceMetricsOverride`，或在用户可见的同一实例上切视口，就会表现为菜单切换时窗口突然变大变小。
  - `src/styles.css` 的 `html/body/#root` 同时硬写 `min-width: 800px; min-height: 600px;`，且根节点未统一 `overflow: hidden`；视口小于 CSS 下限或断点切换时可能产生滚动/内容尺寸跳动。原生长宽下限已由 Tauri 配置承担，无需 CSS 重复。
- V0.1-007 修复要求：
  1. **先复现并分层**：在无 CDP 尺寸模拟的独立桌面实例上，用 Win32 `GetWindowRect` 记录窗口外框，同时记录 `window.innerWidth/innerHeight`、`document.documentElement.scrollWidth/scrollHeight`；依次切换请求/历史、环境面板、认证面板、Example 面板、主题、中英文和树节点。
  2. **原生窗口**：若 `GetWindowRect` 实际变化，禁止应用层任何自动 resize；查明并移除自动化或窗口状态逻辑。用户手工调整窗口大小仍允许，但菜单切换不得触发尺寸变化。
  3. **CSS/布局**：根 `html/body/#root` 改为 `width/height:100%; min-width:0; min-height:0; overflow:hidden`，由 Tauri `minWidth/minHeight` 唯一约束最小窗口；`.apix-app`/面板确保 `max-width/max-height:100%`，任何浮层不得扩大文档 scrollWidth/scrollHeight。
  4. **自动化卫生**：真实桌面 smoke 必须使用隔离 identifier/appdata；`Emulation.setDeviceMetricsOverride` 只允许用于隔离截图阶段，并在 `try/finally` 中始终 `Emulation.clearDeviceMetricsOverride`。测试结束时恢复正常视口，不得把模拟视口留给用户实例。
  5. **回归门禁**：在 Windows 11 真实桌面测量并断言菜单切换前后 `GetWindowRect` 不变、`innerWidth/innerHeight` 不变、`scrollWidth <= clientWidth`、`scrollHeight <= clientHeight`；覆盖 800×600、960×600、1280×800、明暗主题与中英文；jsdom/styles guard 增加根容器约束与禁止自动 resize API 的静态守护。
  6. **证据**：保存窗口矩形前后对比、视口/滚动指标、真实桌面日志与关键截图，写入 V0.1-007 证据；未解决前 V0.1-007 不得 accepted。

## 1. 融合目标与边界

APIX 的最终形态是三层合一：

```text
Apifox 资产一体化
  Endpoint/Operation + DataModel + 多状态响应 + RequestCase + Mock 期望 + 文档 + 分支
+
Postman 专业执行与工程化
  Request Builder + Auth/Network + Scripts/Tests + Runner + Dataset + Mock/Simulation
  + Monitor + Performance + Spec Hub + Lint/Governance + CLI/CI + SDK/Webhook + Agent/MCP
+
APIX 本地优先内核
  Rust + YAML/Git 友好 + Keychain/脱敏/审计 + 独立运行记录 + 沙箱 + 审批 + 可回滚迁移
```

本计划吸收功能并统一到 APIX 数据模型，不制作两个平行工作台，不复制外部格式字段作为内部真相源，不为展示完整度提前放空壳入口（D-042）。

### 1.1 内部模型高于外部格式

- Endpoint 保存协议、方法、路径、参数定义、enabled、Schema、响应、Auth、文档与来源；
- RequestCase/SavedExample 保存可执行变体与响应快照；
- 环境/集合/全局/请求/临时/Dataset 变量按作用域建模，Secret 只存引用；
- URL 模板、参数定义、启用状态、运行时值分开存储；
- Apifox 原生 JSON、Postman v2.1/v3、OpenAPI、cURL、HAR 都是导入源或导出投影；
- 导出 Postman v3 时生成一致的 `url` 与 `queryParams`，禁止把真实样本中的 24 个 `FMT209` 继续带出去。

### 1.2 安全与运行边界

- 脚本在 JS 沙箱 PoC 通过后才允许执行（D-033）；
- Mock 默认只绑定 `127.0.0.1`；
- Monitor/Performance 默认只允许白名单目标；生产目标需要显式确认；
- MCP/Agent 只经 Tool Runtime 与 Application 用例访问资产；
- 交互执行、功能测试、Mock 日志、Monitor 历史、性能运行、导入任务分别落表；
- 云端协作、云 Mock、云 Monitor、云 Performance、API Catalog、RBAC/SSO 单列服务端产品线。

## 2. 当前起点

| 项目 | 当前事实 | 对计划的影响 |
| --- | --- | --- |
| M0 | M0-001/R1、M0-002/R1、M0-003、M0-004 已 accepted | 不重做工程骨架、HTTP、存储、安全和视觉基础 |
| v0.1 已验收 | V0.1-001 请求编辑器、V0.1-002 环境变量、V0.1-003 Auth/Keychain、V0.1-004 敏感变量、V0.1-005 集合树、V0.1-006 Saved Example / DebugCase | 后续在既有 v1 契约上向后兼容扩展 |
| V0.1-005 集合树 | R1 返工复核 **通过**（`docs/reviews/V0.1-005-R1-review.md`）；Rust 189+1、前端 123、真实桌面 88/88 | Wave 1 入口 G1 已通过，解锁 V0.1-006 |
| V0.1-006 Saved Example | R1 返工复核 **通过**（`docs/reviews/V0.1-006-R1-review.md`）；Rust 206+1、前端 138、真实桌面 81/81 | Wave 1 B01 已交付，解锁 B02 / V0.1-007；新请求/Example 字段须继续兼容 `formatVersion: 1` |
| 当前格式 | `formatVersion: 1` 逐请求 YAML；集合 `collection.yaml` 保存树 | v0.1 不引入 v2 信封（D-073） |
| UI 基线 | `05-visual-style-baseline.md` §14 Route A v3.0；`src/tokens.css` 为真相源 | 新 UI 复用 Token 和 `styles.guard.test.ts`，不另起视觉系统 |
| 当前工作树 | 有大量未提交功能、文档和未跟踪原型 | 后续任务只叠加，不回滚、不覆盖、不清理其他会话文件 |

## 3. 功能归属矩阵

| 能力域 | Apifox 主参考 | Postman 主参考 | APIX 融合结果 | 目标波次 |
| --- | --- | --- | --- | --- |
| 接口与目录资产 | 模块/目录/EndPoint/多状态响应/状态机 | Collection/Folder/Request/Spec | Endpoint + Folder + 契约 + 文档 | Wave 2 |
| Schema | 项目级 DataModel、`$ref`、字段字典 | Spec/Collection schema 信号 | DataModel + JSON Schema + 响应校验 | Wave 2 |
| 调试与用例 | DebugCase、独立响应引用、数据绑定 | Request Builder、Example、Auth/Settings | v1 RequestCase + SavedExample，随后绑定 Endpoint | Wave 1/2 |
| 变量与密钥 | 远程/本地/模块/临时/Vault | Collection/Environment/Globals/Dataset/Vault | 统一 Scope、enabled、SecretRef、Keychain/Vault 适配 | Wave 1/2 |
| 认证与网络 | OAuth2/Basic/AWS/代理/证书 | 14 项 Auth、Cookie/TLS/重定向/重试 | AuthProfile + NetworkProfile + CookieJar | Wave 1 |
| 脚本与断言 | 脚本库、前后置、Schema 断言 | HTTP/GraphQL/gRPC/MCP 钩子、`pm.*` | 声明式断言优先，JS 兼容层经沙箱 PoC | Wave 3 |
| 自动化执行 | 场景/套件/测试数据/数据库步骤 | Runner/Dataset/Monitor/Performance | Runner + Dataset + Monitor + Performance 独立运行域 | Wave 3 |
| Mock | 期望优先级、Faker、智能 Mock | static/stateful/AI、Simulation | 本地 static/stateful/期望/Faker，云与 AI Mock 后置 | Wave 3 |
| 文档与 Spec | 文档预览、发布站、Markdown/Word | Spec Hub、OpenAPI/GraphQL/AsyncAPI、AI Readiness | Spec 资产 + 本地文档 + Lint/Readiness；在线站单列 | Wave 2/4 |
| 版本与协作 | 主/迭代/通用/AI 分支、Diff/Merge | Native Git、Local View、Review/Fork/PR | 快照/分支/Diff/Merge + v3 投影 + 本地 Review | Wave 4 |
| 工程治理 | 项目设置、导入导出 | Lint、Governance、Secret Scanner、Scorecards、SDK | 本地检查报告 + Secret 扫描 + SDK 后置 | Wave 4 |
| CLI/CI 与 Agent | Apifox CLI、MCP/A2A Debugger、Skills | 30+ CLI 域、Agent Mode、Context Graph、MCP | 独立 CLI + Tool Runtime + Harness + MCP/Agent | Wave 3/5 |

## 4. 分批执行规则

### 4.1 批次约束

1. 每批最多 1 个主任务；存在互不重叠的辅助任务时最多再带 1 个。
2. 依赖未 accepted 时只写提示词草案，不下发开发。
3. 每个任务先冻结数据模型、Command/IPC、错误码、明确不做项和验收证据。
4. 一个复杂方向拆成 2 个任务；不把多个大模块塞进一个提示词。
5. 任务完成后必须写开发总结、门禁日志、真实桌面证据、临时文件清理说明，并经过总监复核。
6. accepted 后才提交 Git；提交范围只包含当前任务与关联基线，不夹带未验收文件。

### 4.2 每个任务的 DoR

- 前置任务 accepted；
- 依赖的数据模型/接口/错误码已冻结；
- 真实样本或合成夹具齐备；
- 安全边界与非目标明确；
- 最近基线测试全绿。

### 4.3 每个任务的 DoD

- 自动化测试覆盖正常、边界、失败、取消与故障注入中适用项；
- Rust `fmt/clippy/check/test`、前端 `format/lint/typecheck/contract/test/build` 全绿；
- UI 任务完成真实 Tauri 桌面操作与多尺寸/双主题/中英文截图；
- 导入/导出任务同时跑合成样本与真实 Apifox→Postman 样本；
- 无明文密钥、真实项目数据或临时日志进入仓库；
- 开发总结与复核通过，批次退出条件有证据。

## 5. Wave 1：v0.1 日常调试闭环（B01–B07）

**目标**：继续使用 `formatVersion: 1`，把 APIX 做成能承担日常 HTTP API 调试的本地工作台。

**入口门禁 G1（已通过）**：V0.1-005~011 均已通过复核并 accepted；B01–B06 已交付；B07 / V0.1-012 S1 已 accepted（`371f95a`）、S2a 已 accepted（`2726c92`），S2b changes_required 待复审。

| 批次 | 建议任务 | 吸收来源 | 核心交付 | 依赖 |
| --- | --- | --- | --- | --- |
| B01 | **V0.1-006 Saved Example / DebugCase** | Apifox DebugCase + Postman Example | 保存多套请求变体与响应快照；列表/命名/复制/删除/加载；为后续 Endpoint 绑定保留 ID | G1 已通过 |
| B02 | **V0.1-007 请求编辑器补全 + BUG-001 窗口稳定性** | Postman Builder + Apifox Body | Path 参数、multipart、Text/XML/Binary/GraphQL、Headers enabled/Bulk Edit、响应 Preview/Search/Filter/Wrap/Download/Save Response；同时按 §0.6 关闭 BUG-001 窗口/视口尺寸跳动 | V0.1-006 accepted；R1 accepted |
| B03 | **V0.1-008 变量作用域与动态变量** | Postman Collection/Env/Globals + Apifox 优先级 | 集合/全局/请求/临时作用域、enabled、优先级、`{{$guid}}`/时间戳/随机值、未解析定位 | V0.1-007 accepted；R2 复核 accepted |
| B04 | **V0.1-009 网络设置与 Cookie Jar** | Postman Settings + Apifox Proxy | 超时、重试、重定向策略、TLS/CA/mTLS 设置、Cookie Jar、域名白名单、Cookie 查看/清除 | V0.1-008 accepted；总监复核 accepted |
| B05 | **V0.1-010 Auth 扩展与继承** | Postman 14 项 Auth + Apifox Auth 继承 | OAuth2（授权码+PKCE/Client Credentials/Refresh）、JWT Bearer、认证配置复用、集合/目录/请求继承；其余认证分批 | V0.1-003/V0.1-008；R2 复核 accepted |
| B06 | **V0.1-011 导入导出 MVP 与诊断** | Postman v2.1/v3 + Apifox + OpenAPI | cURL 双向、HAR、Postman v2.1、Postman v3 Local View、OpenAPI 3.0/3.1 基础导入；ImportPlan/MappingReport；Query 参数规范化 | V0.1-006/V0.1-008；R2 复核 accepted |
| B07 | **V0.1-012 工作台效率增强** | Postman tabs/search | 拆 S1 集合侧栏搜索/过滤（accepted，`371f95a`）、S2a 多标签/独立草稿/保存冲突/执行隔离/关闭确认（R1 复审 accepted，基线 `2726c92`，复核 `docs/reviews/V0.1-012-S2a-R1-review.md`）、S2b 同 workspace 刷新确认/完整键盘/三尺寸矩阵与父任务最终 V3（已开发自检提交 changes_required 待复审，总结 `docs/reviews/V0.1-012-S2b-summary.md`）；拖拽排序不混做 | V0.1-011 accepted |

### 5.1 B01 / V0.1-006 明确边界

**要做**：

- 定义 v1 兼容的 SavedExample/DebugCase 文件与索引；
- 请求变体保存参数、Body、Headers、Auth 引用与网络设置覆盖；
- 响应快照保存状态码、Headers、Body、耗时、尺寸、响应时间；
- UI 支持保存当前请求为用例、重命名、删除、加载用例、保存响应示例；
- 导入映射预留 Apifox `api.cases` 与 Postman `*.example.yaml`。

**本批不做**：DataModel、多状态响应 Schema、断言脚本、Runner、Endpoint 绑定（v0.2 做）。

**退出证据**：重启后用例与响应快照保持；旧请求 YAML 不迁移；敏感 Header/变量值脱敏；真实桌面完成保存/加载/删除/重启验证。

### 5.2 B02 / V0.1-007 请求编辑器补全 + BUG-001

- 提示词：`docs/prompts/V0.1-007-request-editor-and-window-stability.md`。
- 当前状态：**accepted**（`docs/reviews/V0.1-007-R1-review.md`，C1–C5 全部关闭）。
- 前置：V0.1-006 accepted；继续使用 `formatVersion: 1`，不引入 v2 信封。
- 请求侧：Path 参数（`:name` / `{name}` + `pathParams`）、multipart 文本/文件字段、Text/XML/Binary/GraphQL Body、Headers enabled 语义与 Bulk Edit。
- 路线约束：本批 GraphQL 仅是 HTTP POST 的 JSON Body 编码，不改变 **D-023**；协议级 GraphQL 仍归 v0.2。
- 响应侧：HTML 安全 Preview、正文 Search/Highlight、Filter、Wrap、Download，以及从当前 completed 响应直接创建 Example 的 Save Response。
- 窗口稳定性：按 §0.6 以原生 Win32 窗口矩形和 WebView 视口/滚动指标关闭 BUG-001；不得用 CDP 视口模拟替代原生测量。
- 兼容边界：旧请求与旧 Example 缺省新字段时按空值读取且不改写字节；Binary/multipart 文件必须由用户显式选择，发送前不得静默读取导入文件中的任意路径，也不新增任意路径写接口。本批采用的有界自包含表示只是 D-073 下的 v1 最小增量，不构成 v0.2 通用 `fileRef`/资产层决策。

### 5.3 B03 / V0.1-008 变量作用域与动态变量

- 提示词：`docs/prompts/V0.1-008-variable-scopes-dynamic-variables.md`。
- 当前状态：**accepted**（R2 复核 `docs/reviews/V0.1-008-R2-review.md`；初审与 R1/R2 返工历史保留；C1/C2 与 §2.4–§2.6 全部关闭）。
- 前置：V0.1-007 accepted；继续使用 `formatVersion: 1`、IPC `"2"`，不引入 v2 信封。
- 固定优先级：`Temporary > 当前 Environment > Request > Collection > Global`；Request 是集合组内更具体的持久化子层，不修改 01 §5 的高层顺序。
- 持久化：根 `globals.yaml`、`collections/<collectionId>/variables.yaml`、请求 YAML 内 `variables`；均按需创建、乐观并发、旧文件不改写；Temporary 只驻留会话内存。
- 动态变量白名单：`{{$guid}}`、`{{$timestamp}}`、`{{$isoTimestamp}}`、`{{$randomInt}}`、`{{$randomAlphaNumeric}}`；保存校验用确定值，执行用真实值，同一解析调用同 token 同值。
- Secret 边界：现有 Environment plain/secret 与 Keychain/脱敏保持；新 Globals/Collection/Request/Temporary 本轮仅 plain，不新增 SecretRef owner/Vault。
- UI：统一变量面板、五层生效顺序摘要、Globals/Collection 乐观并发保存、Request 随主保存、Temporary 会话态、未解析字段切页/聚焦；不做内联 `{{` 自动补全 popover。

### 5.4 Wave 1 退出条件

- V0.1-005 已复审 accepted，V0.1-006~012 均按串行顺序通过；
- 旧 `formatVersion: 1` 工作区可继续打开与保存，不出现 v2 信封；
- 日常 HTTP 调试具备：集合树、多请求、用例/响应、主要 Body/Headers/设置、变量作用域、OAuth2/JWT、Cookie Jar、cURL/HAR/Postman/OpenAPI 导入；
- 所有导入对未知字段、脚本、认证、Secret、源冲突输出结构化报告；
- 多标签不破坏单活动上下文状态机、草稿保护与取消语义；
- Route A 视觉守护、真实桌面 800×600/960×600/1280×800 证据全部通过。

### 5.5 第一步下发顺序

```text
G1  V0.1-005 总监复核（当前工作树）
→ B01 V0.1-006 Saved Example
→ B02 V0.1-007 请求编辑器补全 + BUG-001（提示词已生成）
→ B03 V0.1-008 变量作用域（已 accepted）
→ B04 V0.1-009 网络与 Cookie（已 accepted）
→ B05 V0.1-010 Auth 扩展（已 accepted）
→ B06 V0.1-011 导入导出 MVP（已 accepted）
→ B07 V0.1-012 多标签与搜索（S1 accepted `371f95a`、S2a accepted `2726c92`；S2b 自检提交 changes_required 待复审）
```

## 6. Wave 2：v0.2 API 资产层（B08–B13）

**目标**：从“请求中心”升级为“Endpoint + DataModel + Spec + 文档”的 API 资产中心。此波是 Apifox 能力吸收的主战场，同时吸收 Postman 的 Spec Hub 与 Local View 工程结构。

| 批次 | 建议任务 | 吸收来源 | 核心交付 | 依赖 |
| --- | --- | --- | --- | --- |
| B08 | **V0.2-001 请求模型 v2 与 Endpoint 层** | Apifox Operation + Postman Request | v2 信封、协议判别、显式迁移器、Endpoint/Operation、目录继承框架、旧 v1 只读/迁移/回滚；**S1a 已自检提交待复审（v2 模型/纯映射/v1 只读兼容），S1b 未解锁** | Wave 1 完成 |
| B09 | **V0.2-002 DataModel 与多状态响应** | Apifox DataModel/响应定义 | 项目级 DataModel、JSON Schema、`$ref`、字段顺序、示例/中文名/Mock 提示、多状态响应、响应校验 | V0.2-001 |
| B10 | **V0.2-003 Apifox 原生导入** | Apifox 原生包 | 318 API/361 模型/300 DebugCase 导入；Module/Folder/Endpoint/DataModel/Case；ImportPlan、rawPreserved、幂等 | V0.2-001/002 |
| B11 | **V0.2-004 Postman v3 与 ProjectSettings** | Postman Local View + 集合继承 | v3 目录导入/导出、ProjectSettings、目录 Auth/变量/脚本继承、Example 往返、真实样本 24 个 `FMT209` 规范化 | V0.1-011、V0.2-001 |
| B12 | **V0.2-005 Spec 资产与转换** | Postman Spec Hub + Apifox OpenAPI | OpenAPI/GraphQL/AsyncAPI 资产、文件树、预览、Spec→Collection、Collection→OpenAPI、重导入合并 | V0.2-001/002 |
| B13 | **V0.2-006 Lint、AI Readiness 与文档预览** | Postman Lint/Readiness + Apifox 文档 | 集合/Spec lint、0–100 AI Readiness、错误面/分页/鉴权/限流信号、本地文档预览、Markdown/HTML 导出 | V0.2-005 |

### 6.1 迁移硬门禁

V0.2-001 必须按以下步骤实现，任何一步失败可恢复：

```text
扫描 v1 工作区
→ 生成迁移计划与资产统计
→ 校验目标模型与冲突
→ 创建带哈希清单的备份
→ 写临时工作区
→ 重载并执行业务不变量校验
→ 原子替换
→ 失败回滚或保留原工作区
```

禁止边读边覆盖，禁止迁移失败后留下半 v1/半 v2 工作区，禁止只按文件名作为身份。

### 6.2 真实导入验收基线

| 样本 | 最低验收 |
| --- | --- |
| Apifox 原生含用例包 | 318 API、47 目录、361 模型、300 DebugCase、15 响应示例可统计、可映射、可幂等重导 |
| Apifox 导出 Postman v2.1 | 318 请求、46 目录、300 Example 可导入；未映射字段进入报告 |
| Apifox→Postman v3 迁移样本 | 318 请求、47 定义、300 Example；规范化导出后 Postman v3 lint 为 0 个 `FMT209` |
| OpenAPI 3.0/3.1 | Operation/Schema/Response/Example/Server 导入；报告与 Apifox 原生差异 |
| 合成 13 请求样本 | 完整往返；脚本、Auth、变量、Cookie/GraphQL/XML/form-data 映射清楚 |

### 6.3 Wave 2 退出条件

- `formatVersion: 2` 有一键迁移、备份、校验、回滚与旧 v1 只读兼容；
- Endpoint/DataModel/SpecRevision/SavedExample 关系稳定，稳定 ID 可被文档、Mock、测试、MCP 引用；
- Apifox 原生包与 Postman v3 双向投影有真实样本证据；
- 导入报告区分 Complete/Partial/Unsupported/PreservedOnly/SourceConflict/TargetConstraint；
- 本地文档预览与 Markdown/HTML 导出可用；在线文档站留到 Wave 4/服务端。

## 7. Wave 3：v0.2 自动化、数据、Mock、CLI 与性能（B14–B21）

**目标**：吸收 Postman Runner/Dataset/Mock/Simulation/Monitor/CLI/Performance 与 Apifox 自动化测试资产，所有运行记录分域存储。

### 7.1 前置 PoC 门禁

| 门禁 | 触发任务 | 通过标准 | 未通过处理 |
| --- | --- | --- | --- |
| **POC-JS-001** | V0.2-009 | 有内存/CPU/超时/网络/文件边界；无宿主逃逸；核心 `pm.*` 子集可验证；恶意脚本用例通过 | 继续保留脚本、做兼容报告；不开放执行 |
| **POC-PERF-001** | V0.2-013 | 本机 Worker 可取消、可限流、能聚合 p90/p95/p99/error_rate/rps；独立记录；白名单保护 | 性能测试延后，不阻塞 Runner/Mock/CLI |

| 批次 | 建议任务 | 吸收来源 | 核心交付 | 依赖 |
| --- | --- | --- | --- | --- |
| B14 | **V0.2-007 Functional Runner 与声明式断言** | Postman Runner + Apifox 自动化 | 选择 Collection/Folder/Request、迭代、延迟、失败停止、变量保持、断言、独立 `test_runs/test_run_steps/test_reports` | Wave 2 |
| B15 | **V0.2-008 Dataset 与数据驱动** | Postman Dataset + Apifox 测试数据 | `.dataset.yaml`、CSV/JSON、多表/视图、查询、批量编辑、迭代视图、步骤间变量隔离 | V0.2-007 |
| B16 | **V0.2-009 JS 沙箱与 `pm.*` 兼容层** | Postman Scripts | 协议级前后置钩子、`pm.test/expect/response/variables/request` 子集、Packages/Snippets、兼容报告 | POC-JS-001、V0.2-007 |
| B17 | **V0.2-010 本地 Mock 引擎** | Apifox 期望 + Postman static/stateful Mock | Example 回放、状态 CRUD、期望匹配优先级、Faker、调用日志、未命中诊断；仅 127.0.0.1 | V0.2-001/002 |
| B18 | **V0.2-011 Simulation 与本地 Monitor** | Postman Simulation/Monitor | 多 Mock 路由/端口、场景；Monitor cron/时区/选择请求/重试/超时/历史/暂停恢复 | V0.2-008/010 |
| B19 | **V0.2-012 APIX CLI/CI 与报告器** | Postman CLI/Apifox CLI | `run/request/import/lint/dataset/mock/monitor/performance/report`；退出码、JUnit/JSON/NDJSON、脱敏开关、取消与恢复 | V0.2-007/010 |
| B20 | **V0.2-013 本地性能测试** | Postman Performance | fixed/ramp-up/spike/peak、base/peak VU、负载分段、setup/teardown、Dataset 分发、SLO 条件、`load_runs/load_samples` | POC-PERF-001、V0.2-012 |
| B21 | **V0.2-014 数据库连接与受控步骤** | Apifox 数据库步骤 | MySQL/PostgreSQL/SQLite 连接资产、SecretRef、SSH/SSL 字段预留、测试步骤查询与结果校验 | V0.2-007 |

### 7.2 独立运行域

```text
executions         交互请求历史
test_runs          功能 Runner 与套件运行
mock_request_logs  Mock 命中/未命中与响应摘要
monitor_runs       定时运行与告警摘要
load_runs          性能运行配置、聚合指标、SLO 结果
import_jobs        导入计划、执行、诊断、回滚
```

各域可以引用统一执行内核与 Blob，但不得把大体积正文或高频负载样本写入 `executions`。

### 7.3 Wave 3 退出条件

- Runner、Dataset、Mock、Simulation、Monitor、CLI、Performance 都具备独立资产与运行记录；
- 数据驱动下变量隔离、循环上限、重试上限、取消级联、崩溃恢复有测试；
- Mock 只回环监听，非回环入口默认关闭；Performance 有目标白名单、规模阈值二次确认与自动停止；
- 脚本执行只经沙箱；外部包清单、网络/文件权限与超时限制可审计；
- CLI 在没有 Desktop UI 时可运行，退出码和报告格式稳定；
- 云 Mock/云 Monitor/分布式压测不在本波实现。

## 8. Wave 4：v0.3 工程治理、版本、捕获与协议（B22–B27）

**目标**：把本地工具升级为可版本化、可捕获、可扩展协议、可发布与可做 CI 治理的 API 工程工作台。

| 批次 | 建议任务 | 吸收来源 | 核心交付 | 依赖 |
| --- | --- | --- | --- | --- |
| B22 | **V0.3-001 快照、分支、Git 与 v3 投影** | Apifox 分支 + Postman Native Git/Local View | 快照/迭代/通用/AI 分支、Diff/Merge、冲突确认、本地 Git 连接、Postman v3 Local View 导出/导入、Review 记录 | Wave 2/3 |
| B23 | **V0.3-002 本地代理、Capture 与 HAR 回溯** | Postman Proxy/Interceptor + Apifox 抓包 | 本地 HTTP 捕获、域名过滤、敏感 Header 脱敏、HAR 保存/回放、Cookie 同步与白名单 | V0.3-001 |
| B24 | **V0.3-003 GraphQL/WebSocket/SSE/Webhook** | Postman 协议请求 + Webhook | GraphQL schema/query、WebSocket/SSE 会话与消息、Webhook 创建/启停/请求查看/重放/脚本/转发/鉴权 | Wave 2 协议信封 |
| B25 | **V0.3-004 gRPC/MQTT/Kafka/Socket.IO** | Postman 多协议 | proto/reflection gRPC；MQTT/Kafka 连接与消息；Socket.IO 会话；各协议超时/取消/重连测试 | V0.3-003 |
| B26 | **V0.3-005 本地治理与文档站** | Postman Lint/Governance + Apifox 文档 | Secret Scanner、Scorecards、规则集、报告；本地文档站预览/导出、搜索、Slug、鉴权文档组件；在线发布后置服务端 | V0.2-006 |
| B27 | **V0.3-006 SDK、Webhook 工程化与自托管 Runner** | Postman SDK/Webhook/Runner | OpenAPI/AsyncAPI→SDK 生成与变更跟踪；Webhook 生命周期；自托管 Runner 注册/心跳/执行/升级协议 | V0.2-012、V0.3-003 |

### 8.1 版本与 Git 验收要点

- Diff/Merge 以稳定 ID 与 `operationKey` 为主，不以文件路径或数组下标为主；
- 分支冲突不能静默覆盖；所有合并先预览差异并保留回滚点；
- Postman v3 投影是生成物，允许重新生成，但用户手工修改要进入冲突检测；
- 外部脚本、Flow、Agent 修改默认写 AI 分支；
- 审计记录 append-only，Agent/工具无删除权限。

### 8.2 协议验收要点

每种协议至少包含：

- 正常请求/消息；
- 超时、取消、断连、重连；
- 认证与 SecretRef；
- 错误码和可读诊断；
- 响应/消息保存与脱敏；
- Windows 真实运行；macOS 发布前真实验收。

### 8.3 Wave 4 退出条件

- v0.3 工作区支持快照、分支、Diff/Merge、回滚与本地 Review；
- Postman v3 导出可被 Postman CLI 运行并通过 lint；
- Capture、HAR 回放、Cookie 同步在回环环境通过；
- GraphQL/WebSocket/SSE/Webhook 已交付；gRPC/MQTT/Kafka/Socket.IO 有真实样本与故障测试；
- 本地治理报告、Secret 扫描、文档站导出与 SDK 生成可用；
- 在线文档发布、云协作与 SaaS 治理保持单列。

## 9. Wave 5：v0.3 AI Harness、MCP、Agent 与 A2A（B28–B31）

**目标**：融合 Apifox Agent/A2A Debugger、MCP Server 与 Postman Agent Mode/Context Graph/MCP Client，同时保留 APIX 自研 Harness 与 Gateway。

**入口门禁 G2**：ToolSpec/能力点、任务状态/审计、Policy/审批、MCP 信任模型必须先评审冻结。

| 批次 | 建议任务 | 吸收来源 | 核心交付 | 依赖 |
| --- | --- | --- | --- | --- |
| B28 | **V0.3-007 Tool Runtime + Model Gateway + Harness 骨架** | APIX 自研基线 + Postman Agent | 能力注册表、Policy、审批、预授权、预算/重试、append-only 审计、OpenAI Compatible 模型接入、提示词/会话骨架 | G2 |
| B29 | **V0.3-008 MCP Server/Client/Debugger** | Apifox MCP + Postman MCP CLI | Server 暴露授权文档/Schema/测试/Mock 摘要；Client 支持 HTTP/stdio、OAuth、tools/resources/prompts、超时与凭据优先级；请求/响应/日志 UI | V0.3-007 |
| B30 | **V0.3-009 Agent Mode、Context Graph、Skills 与 Flows** | Postman Agent/Context Graph + Apifox Skills | 项目上下文检索/ingest、init/search/describe/skills、AI Toolset、Flow 可视化编排、工具调用追踪与模型对比 | V0.3-008 |
| B31 | **V0.3-010 A2A、AI 分支治理与插件门禁** | Apifox A2A + Postman Plugins | Agent Card/消息/附件/认证/Metadata 调试；AI 分支 Diff/审批/合并/回滚；插件 Manifest/签名/独立进程/权限与许可证门禁 | V0.3-009 |

### 9.1 安全硬门禁

- 外部 AI、MCP 客户端、插件默认无写主分支权限；
- 写操作只走 Tool Runtime → Application 用例；
- 工具权限取任务主体与会话能力交集，冻结后不可回涨；
- 审批绑定参数摘要，参数变化即失效；
- stdio MCP 进程默认禁止，需显式允许；stdout 只传协议帧，日志走 stderr；
- 工具输出、导入文档、网页与记忆都视为不可信数据，不获得执行指令权；
- 密钥只在执行期注入，结果/日志/记忆/导出前统一脱敏；
- 插件独立进程、默认无权限、签名校验、许可证登记；未登记不得引入。

### 9.2 Wave 5 退出条件

- Harness、MCP、Agent、A2A 全链路具备权限、审批、取消、超时、预算、审计与恢复测试；
- MCP 不直接读文件/数据库/Keychain，只经 Application；
- AI 分支改动可查看、比较、合并、回滚；主分支写入需显式权限；
- 插件不直连网络、不直读密钥，只经 Core host function；
- 所有 PoC 结论有 ADR，未验证平台明确标记。

## 10. Wave 6：服务端产品线（不进入当前桌面批次）

以下能力与本地桌面核心解耦，待单独服务端架构评审、许可与运营方案：

- 云同步、Workspace、成员/组织/团队；
- 云端 Mock/Simulation、云端 Monitor 调度、云端 Performance/静态 IP Runner；
- Shared Vault、1Password/AWS/Azure/HashiCorp/Google Secret Manager 集成；
- API Catalog、API Governance SaaS、Scorecards、组织级报告；
- Comments、Live Sessions、Fork/PR/Review 云协作；
- SSO/SCIM、RBAC、组织配额、计费与审计导出；
- 在线文档站发布、自定义域名、SEO、自定义 CSS/JS；
- 云 Agent/Context Graph 托管、团队 MCP 注册表。

桌面端只保留本地协议、导入导出与离线等价能力；不把云端依赖写进 Wave 1–5 的阻塞链。

## 11. 全局发布门禁

### Gate A：v0.1 完成

- Wave 1 全部任务 accepted；
- 日常 HTTP 调试闭环稳定；
- 旧 v1 工作区完全兼容；
- 无 v2 信封进入 v0.1。

### Gate B：v0.2 资产层完成

- Wave 2 全部任务 accepted；
- v1→v2 迁移可回滚；
- Apifox 原生与 Postman v3 真实样本导入通过；
- DataModel/Endpoint/SpecRevision 稳定 ID 冻结。

### Gate C：v0.2 自动化完成

- Wave 3 全部任务 accepted；
- Runner/Dataset/Mock/Monitor/Performance/CLI 各自独立运行域；
- 脚本沙箱与性能 PoC 有正式结论；
- CLI 可在无桌面 UI 环境运行。

### Gate D：v0.3 工程与 AI 完成

- Wave 4 与 Wave 5 全部任务 accepted；
- Git/分支/协议/治理/文档/CLI/CI 可用；
- Tool Runtime、Policy、审批、审计、MCP/Agent/A2A 通过安全评审；
- 跨平台与许可证清单完成。

### Gate E：服务端产品线

- 独立 PRD、架构、威胁模型、许可证、成本与运维方案；
- 不反向污染本地桌面版本节奏。

## 12. 立即执行顺序

```text
1. V0.1-005 集合树已 accepted（R1 复核通过）
2. V0.1-006 Saved Example / DebugCase 已 accepted（R1 复核通过）
3. V0.1-011 导入导出 MVP 与诊断已 accepted；V0.1-012 S1 已 accepted（`371f95a`）、S2a 已 accepted（`2726c92`），S2b 自检提交 changes_required 待复审
4. v0.1 收口并过 Gate A 后，进入 V0.2-001 v2/Endpoint 迁移
5. Wave 2 资产层完成后再启动 Runner/Dataset/Mock/CLI/Performance
6. 脚本与性能任务必须分别等待 POC-JS-001 与 POC-PERF-001 结论
7. Wave 4 工程化完成后再进入 Harness/MCP/Agent/A2A
8. 云端与企业能力始终单列 Wave 6
```

后续每次只生成当前批次的 `docs/prompts/<TASK-ID>-*.md`，不得提前下发多个未解锁批次。

### 12.1 后续拆批与推进方式（2026-12-24 生效）

- 从 V0.1-012 及后续尚未启动的任务起，父任务按 `docs/governance/08-task-execution-playbook.md` 拆为 `S1/S2/...` 子批次；每个子批次只交付一个可独立验收的用户结果并单独复核。
- 新提示词统一使用 `docs/prompts/_TEMPLATE.md`。首次开发先提交预检与 5～10 行风险矩阵，确认后实现；R1/R2 只修阻断与直接回归。
- 提交与返工按 V1/V2/V3/Rx 分级验证：最终源码真实性、安全 sentinel、真实可见性和必要桌面证据不降级，完整三尺寸×明暗×中英矩阵只在父任务最终验收或布局/主题/i18n 变化时执行。
- V0.1-011 已 accepted；V0.1-012 起正式启用 `S1/S2` 拆批、首次预检与 `V1/V2/V3/Rx` 分级验证。
- V0.1-012 当前拆批：S1 = 集合侧栏文本搜索 + HTTP 方法过滤（accepted，`371f95a`，未 push）；S2 拆为 S2a = 多标签/独立草稿/revision/保存冲突/执行上下文隔离与关闭收口（R1 复审 accepted，基线 `2726c92`，未 push）与 S2b = 同 workspace 刷新确认/取消/重建、完整标签键盘/横向滚动、三尺寸×明暗×中英矩阵与父任务最终 V3（已开发自检提交 changes_required 待复审，总结 `docs/reviews/V0.1-012-S2b-summary.md`）。S2b accepted 后父任务 V0.1-012 才整体 accepted。
