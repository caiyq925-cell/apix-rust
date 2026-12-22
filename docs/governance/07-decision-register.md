# 决策登记表（D-014–D-063，2026-12-22 确认）

- 基线版本：Baseline 0.2
- 冻结日期：2026-12-22
- 状态：**已确认（永哥 2026-12-22 正式采纳）**。本表是工程治理的决策入口；确认内容源自 `docs/proposals/2026-12-22-decision-register-d1-d50.md`（D1–D50），编号映射规则：**D-n → D-(n+13)**。
- 使用规则：开发 AI 不得自行修改本表；新增决策按 D-072 起顺延，由总监在永哥确认后登记（D-064–D-071 已登记于 §2.7）。冲突时以本表与 `00`–`06` 为准。

## 1. 锁定项（永哥 2026-12-22 明确）

| 项 | 锁定内容 |
| --- | --- |
| 项目代号 | API Studio（模块/产品代号）；内部显示名 `apix-rust` |
| 技术栈 | Rust + Tauri 2 + React + TypeScript |
| v0.1 | HTTP 优先；Windows + macOS |
| macOS 验证 | CI Runner 优先；**正式发布前必须有真实 macOS 环境完成安装、运行、升级与核心功能验收** |
| Linux | 暂不纳入正式支持承诺；架构不得人为制造平台限制 |
| AI | 自研 Harness；OpenAI Compatible API 优先；不绑 ChatGPT 账号或内置模型 |
| MCP | 共用 Core 业务服务层；v0.1 附着已运行 Core |
| 压测 | Rust Native + JMeter 分级兼容；评估 k6（未确认许可前不打包） |
| 项目文件 | YAML 内核 + 项目目录 + `project.json` 元数据 |
| 插件 | 预留完整插件生态；原则与模型草案前置，具体 API 后冻结 |
| 推进顺序 | TDD V0.2 → 工程规范 → 接口草案 → PoC → 开发 |

## 2. 全量映射 D1–D50 ↔ D-014–D-063

### 2.1 架构与数据

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-014 | D1 | 项目文件格式折中：YAML 内核 + 项目目录 + `project.json` 元数据；不直接换 JSON | 确认 A |
| D-015 | D2 | 工作区布局：`MyWorkspace/` 多项目布局，运行态（锁/恢复/Blob）留 `.apix/`；迁移单独立项 W0 | 确认 A |
| D-016 | D3 | Tool Runtime 边界：只做“映射 ToolSpec + 权限裁决 + 审批 + 审计”，不承载执行/压测/Mock 调度 | 采纳 |
| D-017 | D4 | Harness 与 Model Gateway 拆成两个独立组件 | 采纳 |
| D-018 | D5 | Agent 执行安全默认最严（审批/SSRF/配额/审计/不可绕过 Tool Runtime） | 采纳 |
| D-019 | D6 | 技术选型按 v0.1 需要逐项加（tracing/keyring 先行；不引 Tailwind；不轻易换 SQLx/i18next） | 采纳 |
| D-020 | D7 | 请求模型 v2：共用信封 + 协议判别扩展体 + JSON Schema；`formatVersion: 2` 独立迁移；`assertions` 移出 `RequestDefinition` | 采纳 |
| D-021 | D8 | 导入管线：ImportPlan（不写盘）→ 预览 → `apply_import`；`sourceKey` 幂等；URL 抓取只由 Rust 导入服务做 | 采纳 |
| D-022 | D9 | 执行内核/Sink 拆分（Interactive/Batch/Agent/DryRun）；不复用 `request_execute` | 采纳 |
| D-023 | D10 | v0.1 只 HTTP；模型预留 8 协议枚举；WS/SSE/GraphQL 放 v0.2 第一批 | 确认 A |

### 2.2 MCP

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-024 | D11 | Core owner：v0.1 方案 A（附着已运行 Core）；v0.2 评估 B（headless core）；拒绝 C | 确认 A |
| D-025 | D12 | 权限分层：能力点 + 默认拒绝 + 未授权工具隐藏 + 执行期强制；任务权限取交集不可回涨 | 采纳 |
| D-026 | D13 | 工具命名：对外下划线 `api_execute`，内部 `namespace.action` | 确认 A |
| D-027 | D14 | 首批工具：v0.1 只暴露现有 7 个用例的读 + 基础写；删除/压测/远程抓取默认禁止 | 采纳 |

### 2.3 Harness / Gateway

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-028 | D15 | Agent 跑在 Core 宿主进程；子 Agent 为同进程受限实例 | 采纳 |
| D-029 | D16 | 状态机完整版 + 精确断点 + `tool_operations` 对账 + `unknown` 不自动重放 + COMPLETED 过 VERIFYING | 采纳 |
| D-030 | D17 | 模式是 Policy 输入不是豁免；预授权结构化；可自动降级不可升级 | 采纳 |
| D-031 | D18 | 立 Harness 框架 Timebox 验证任务（6 问），预设自建 Rust Core + 进程边界适配器 | 采纳 |
| D-032 | D19 | Gateway：能力注册表 + 上下文前脱敏 + 无语义缓存 + 故障切换 + 密钥 Keychain；OpenAI Compatible 先行 | 采纳 |

### 2.4 测试 / Mock / 压测

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-033 | D20 | JS 统一后置到沙箱 PoC 后；先声明式断言/提取 + 受限表达式语言 | 确认 A |
| D-034 | D21 | 测试流程：DAG + 有界循环（`maxIterations` 强制）+ 受限条件表达式 + 作用域隔离 | 采纳 |
| D-035 | D22 | 测试运行独立 `test_runs`/`test_run_steps`/`test_reports`；中断不自动续跑；JUnit XML | 采纳 |
| D-036 | D23 | Mock 由 Core 托管 Axum，仅 127.0.0.1，每项目一端口；规则 `mocks/`、日志 SQLite；场景/JS 后置 | 采纳 |
| D-037 | D24 | 压测三路线：PerformancePlan 唯一模型；Native 默认；JMeter L1/L2/L3；不做无损承诺 | 采纳 |
| D-038 | D25 | k6：立验证任务；许可确认前不打包，仅用户自备可执行文件 | 确认 A |
| D-039 | D26 | 指标口径：四量分别上报；TPS 边界；错误率口径可配；可合并直方图；独立 `load_runs` 表 | 采纳 |
| D-040 | D27 | 分布式：第一阶段仅本地 Worker；Master/Worker 从第一天端口化 | 采纳 |
| D-041 | D28 | 压测保护七项硬限制 + 外部引擎边界明示 + `performance.run` 默认拒绝 | 采纳 |

### 2.5 导航 / 交互 / 安全

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-042 | D29 | 导航：活动栏放顶级模块、侧栏按模块切换；未就绪模块不显示占位入口 | 确认 A |
| D-043 | D30 | 多标签/AI 面板/底部运行区作为 05 受控扩展单独立项；不做任意 shell 终端 | 确认 A |
| D-044 | D31 | 双核心交互：同一资产/执行/权限/审计；Agent 改动 UI 同步可接管；外部修改检测 | 采纳 |
| D-045 | D32 | 安全五层体系 + 10 条；补 Keychain/脱敏层、快照备份、append-only 审计 | 采纳 |
| D-046 | D33 | Tauri capabilities 只管入口；进程内代码独立审查；插件默认无权限+签名+独立进程 | 采纳 |

### 2.6 路线 / 风险 / 验收 / 设计文档

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-047 | D34 | 阶段 0 = 剩余验证 + 3 份接口草案；不重做 M0；PoC 纪律 | 采纳 |
| D-048 | D35 | 路线修正：3 处依赖修正 + 拆 2A/2B、4A/4B + CLI/CI 提前 + 签名提前 + 阶段 7 服务端单列 | 采纳 |
| D-049 | D36 | 跨平台：Windows 本地+CI；macOS CI Runner 优先、发布前真实 Mac 验收；Linux 暂缓但架构不设限 | 确认 A + 细则 |
| D-050 | D37 | `license-inventory` 制度：未登记不得引入；k6/WASM/JS runtime 法务确认并行 | 采纳 |
| D-051 | D38 | 验收三硬规则（可重复 + 含反例故障 + 有证据）+ 阶段 1 补充断言 | 采纳 |
| D-052 | D39 | 命名表：显示名 `apix-rust`；内部标识保留；identifier/exe 分发前定；模块名保留 “API Studio” | 确认 A |
| D-053 | D40 | PRD 定位为“产品需求基线 v1.0（长期全景）”；路线图独立管理版本 | 确认 A |
| D-054 | D41 | PRD 补齐元信息/目标用户/NFR/阶段退出条件/术语表/决策索引/补充验证 | 采纳 |
| D-055 | D42 | PRD V0.2 按六项必改 + 三处事实冲突修订 | 采纳 |
| D-056 | D43 | TDD V0.1 按九项必改修订为 V0.2；OpenAI 澄清为 API 兼容方案（不绑 ChatGPT） | 采纳 |
| D-057 | D44 | 三决策固化：三路共用 / Harness 自持 / JMeter 按等级选引擎（不按组件混合）→ ADR + 守护测试 | 采纳 |
| D-058 | D45 | 工程实施规范引用 `03-delivery-governance.md` 并新增 Git/代码/测试/许可证/ADR；不新建仓库 | 采纳 |
| D-059 | D46 | 阶段 0 剩余：先 3 份接口草案再剩余 PoC（MCP→JS→JMX→Harness→插件→多协议→Worker→Keychain→macOS） | 采纳 |
| D-060 | D47 | 五条架构约束固化进 TDD 01/03/04/05/06/07/08；状态机保留完整状态集 | 采纳 |
| D-061 | D48 | TDD V0.2 拆 8 份 + 09 测试质量 + 10 指标报告；每份含现状映射/决策清单/验收点/未验证项 | 采纳 |
| D-062 | D49 | 推进顺序：TDD V0.2（先 03/04/05/06）→ 工程规范 → 3 份接口草案 → 剩余 PoC → 开发 | 确认 A |
| D-063 | D50 | TDD 文档落地 `docs/tdd/01…10`，在 `governance/README.md` 与 `HANDOFF.md` 建索引 | 采纳 |

## 2.7 TDD 评审补充决策（D-064–D-071，2026-12-22 永哥拍板 T1–T8 全部按总监建议）

| 治理编号 | 原编号 | 决策内容 | 状态 |
| --- | --- | --- | --- |
| D-064 | T1 | v0.1 直接采用请求模型 v2 格式（信封 + http 扩展体），一次性迁移器并入 v0.1 前置；不先扩 v1 再迁 v2 | 确认 |
| D-065 | T2 | UI 路径不经 Tool Runtime：本机用户为最高主体，UI 直调 Application 用例；高危操作审计下沉到用例内；改 01 §4 图 | 确认 |
| D-066 | T3 | MCP/Agent 触发的执行走 InteractiveSink 并写 `executions` 历史（`source=mcp/agent`），UI 历史可见；正文保留策略与 UI 一致 | 确认 |
| D-067 | T4 | 补 4 份 TDD 文档：`11-test-engine.md`、`12-mock-engine.md`、`13-import-pipeline.md`、`14-performance-engine.md`，与 03–06 一起评审 | 确认 |
| D-068 | T5 | 审批与预授权存 `approvals`：加 `kind(per_call/preauth)` + `args_digest` + `scope_json`，审批绑定参数摘要，参数变化即失效；不另建表 | 确认 |
| D-069 | T6 | 能力点以 `drafts/toolspec-and-capabilities.md` 为唯一注册表；统一用 `specification.*`（05 改）；插件专用能力走 `plugin.*` 命名空间；写密钥只接受 `secretRef` | 确认 |
| D-070 | T7 | 插件不直连网络、不直读密钥：一律经 Core host function（复用 SSRF 抓取器与 Keychain 注入式句柄，写审计） | 确认 |
| D-071 | T8 | MCP 客户端信任模型：v0.1 明确“同用户进程同信任域”，不做配对码；profile 创建/授权/撤销必须在 UI 有入口，首次连接需 UI 确认 | 确认 |

- 评审依据：`docs/reviews/TDD-V0.2-core-03-04-05-06-review.md`（03/04/05/06 四份核心有条件通过；跨文档问题 C1–C10 与阻塞项随本轮修订关闭）。
- 其他随 T1–T8 一并落地的统一（C1–C5）：`ExecutionSource` 唯一枚举；统一用 `AppError`（不新增 `ExecutionError`）；内核 `Policy` 阶段改名 `Guard`；`ExecutionStatus` 保留现有四值 + 新增 `protocolError`；`source` 枚举三处统一。

## 2.8 v0.1 启动调整决策（D-072–D-073，2026-12-22）

| 治理编号 | 决策内容 | 状态 |
| --- | --- | --- |
| D-072 | v0.1 提前启动：不再等待 TDD 11–14 评审、工程规范定稿、3 份接口草案与全部 9 个 PoC；v0.1 第一个开发目标 V0.1-001 已按此下发并 accepted（复核 `docs/reviews/V0.1-001-review.md`）。**修正 D-062** 的「v0.1 未完成前置不得开工」门禁 | 确认（2026-12-22） |
| D-073 | v0.1 不做请求模型 v2 信封迁移：在现有 v1 请求模型（`formatVersion: 1`）上做最小向后兼容扩展；v2 信封（协议判别 + 协议扩展体 + `assertions` 移出）推迟到 v0.2 引入多协议/断言时单独立项。**修正 D-064** 的「v0.1 直接采用 v2 格式」 | 确认（2026-12-22） |

- 依据：总监 2026-12-22 对项目「设计过度前置、交付不足」的评审结论（见本轮评审）；用户随后转交 V0.1-001 提示词并完成开发，构成对上述调整的事实确认。
- 生效范围：v0.1 全部开发目标按此执行；D-062 中 TDD V0.2 / 工程规范 / 接口草案 / PoC 不再阻塞 v0.1；其中 11–14 四份新增 TDD 标 `provisional` 搁置，待对应模块临近开发时再评审。

## 3. 既有决策 D-001–D-013（保持有效）

D-001–D-013 仍有效，见 `00-project-charter.md`（D-001–D-010）与 `HANDOFF.md`（D-011–D-013）。D-014 起为本表新增，二者不冲突；有冲突时以本表与 00–06 的显式说明为准。

## 4. 关联索引

- 提案原文（依据/历史）：`docs/proposals/2026-12-22-*.md`（11 份 + 决策总表）
- 产品需求：`docs/product/PRD.md`（v1.0，长期全景）
- 技术设计：`docs/tdd/01`–`10`
- 许可证清单：`docs/governance/license-inventory.md`
- 风险登记：`docs/governance/04-roadmap-and-status.md` §4（R-001–R-063）
