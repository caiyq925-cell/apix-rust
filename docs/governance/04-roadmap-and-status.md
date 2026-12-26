# APIX 路线图与进度跟踪

> 新接手角色先读 `docs/HANDOFF.md`；该文件包含职责、架构、Git 边界和当前返工交接。

- 最后更新：2026-12-25（V0.2-002 S5 accepted）
- 当前进行中：**V0.2-002 DataModel 与多状态响应（B09）全部子批次 S1–S5 已 accepted**（基线 `9c4c167` / `ab849cb` / `488a387` / `575ec81` / `18e57c3`，未 push），父任务待 **V3 最终验收**（完整相关真实桌面阶段/重启与三尺寸×明暗×中英矩阵）。V0.2-001 B08 全部 accepted（S1a–S4，未 push）。Rust 423 passed + 2 ignored / 前端 41 files / 358 passed。
- 当前里程碑：M0 已全部 accepted 并推送；**2026-12-22 永哥确认 D-014–D-063 架构决策**（见 `07-decision-register.md`）；v0.1 已按 D-072 提前推进，**V0.1-001~011 均已 accepted**（V0.1-008 经 R1/R2、V0.1-010 经 R1/R2、V0.1-011 经 R1/R2 返工后通过；最终复核 `docs/reviews/V0.1-011-R2-review.md`），**V0.1-008~010 基线 `ac95c9b`、V0.1-011 基线 `dd77591`、V0.1-012 S1 基线 `371f95a`、S2a 基线 `2726c92` 均已提交（未 push）**；**V0.1-012 工作台效率增强（父任务 `in_development`）拆为 S1 集合侧栏搜索/过滤（accepted，复核 `docs/reviews/V0.1-012-S1-review.md`）、S2a 多标签/独立草稿/保存冲突/执行上下文隔离（初审 C1-C5 驳回，R1 关闭后复审 **accepted**，基线 `2726c92`；最终复核 `docs/reviews/V0.1-012-S2a-R1-review.md`）与 S2b 同 workspace 刷新确认/完整标签键盘/三尺寸矩阵与父任务最终 V3（已开发自检提交，**changes_required 待复审**，总结 `docs/reviews/V0.1-012-S2b-summary.md`）**
- 当前阶段：M0-001/R1、M0-002/R1、M0-003、M0-004 均已通过总监复核并 accepted 且基线全部提交（依次 `f660c88`、`799f681`、`b12909e`、`2795d52`），已推送至 GitHub `caiyq925-cell/apix-rust`（main）；架构扩展决策已确认（D-014–D-063）
- 执行协议（2026-12-24 生效）：后续新任务/未解锁子批次按 `docs/governance/08-task-execution-playbook.md` 拆成 S1/S2 子批次，首次开发先预检并提交风险矩阵，验证按 V1/V2/V3/Rx 分级；V0.1-012 起正式按新协议执行。

> 状态是管理记录，不是完成证据。只有评审记录能证明任务通过。

## 1. M0 任务分解

| 顺序 | 任务 | 目标 | 依赖 | 当前状态 | 评审 |
| --- | --- | --- | --- | --- | --- |
| 1 | M0-001 | 可编译的 Rust/React/Tauri v2 工程骨架、契约与质量门禁 | 无 | accepted | R1 复核通过 |
| 1R | M0-001-R1 | 修复格式门禁扫描范围，补 800×600 原生桌面验证 | M0-001 初审 | accepted | 通过 |
| 2 | M0-002 | 工作区 YAML 保存/重载、HTTP 执行/取消、流式响应、历史元数据最小闭环 | M0-001-R1 accepted | accepted | 初审有条件通过；R1 复核通过后转 accepted（`M0-002-R1-review.md`） |
| 2R | M0-002-R1 | 真实冲突、执行/保存竞态、失败状态可读性与证据脱敏 | M0-002 初审 | accepted | 通过（`docs/reviews/M0-002-R1-review.md`） |
| 3 | M0-003 | 工作区多进程锁与恢复、Blob/历史故障注入与清理、TLS 实测、002 遗留 P2 与 M0 总验收 | M0-002-R1 accepted | accepted | 通过（`docs/reviews/M0-003-review.md`）；基线 `b12909e` 已提交（含 05/06 治理文档与 9 张历史 PNG 脱敏） |
| 4 | M0-004 | 视觉基线 v1.0 落地：方案 01 石墨工作台 Token/组件状态/明暗主题迁移、真实 48px 活动栏（请求/历史入口）、原生 select 受控偏差、分屏 Token 化、**统一右下角 Toast 通知并移除内联提示/弹框提示（06 设计）**、R-015 列表摘要刷新修复、旧设计系统退役声明（仅治理声明，不触碰未跟踪文件）、双主题证据与断言更新 | M0-003 accepted | accepted | 通过（`docs/reviews/M0-004-review.md`）；基线 `2795d52` 已提交并推送 |

M0-001 和 M0-002 必须串行。M0-003 的具体目标在评审前两项后下发，不提前假设缺陷。

## 2. v0.1 候选工作流

以下仅表示依赖顺序，不代表已下发：

1. 请求模型与执行内核补强：方法、Body、参数、重定向、超时、代理。
2. 集合与工作区：多工作区、树、排序、复制、搜索、多标签。
3. 环境与变量：作用域、动态变量、敏感值、错误定位。
4. 认证与密钥：继承、Keychain、脱敏、回放。
5. 历史与大数据：Blob、保留策略、清理、回放、性能。
6. 导入导出：Postman v2.1、cURL、脚本保留、不支持项报告。
7. 产品化：快捷键、中英文、主题、自动更新、跨平台发布。

每一工作流在上一依赖验收后再拆成 1–3 个开发目标。

## 3. v0.2/v0.3 门禁

- OpenAPI 之前：请求模型、稳定 ID、文件格式和生成来源关联必须稳定。
- Runner 之前：统一执行管线、变量快照、取消与历史语义必须稳定。
- CLI 与 Runner 同期提前，验证内核不依赖 Desktop。
- Mock 之前：SpecRevision/Operation 与本地服务权限模型必须明确。
- MCP/Agent 之前：ToolSpec、Policy、审批、审计和 SDK 边界必须先评审。
- 脚本执行之前：沙箱资源限制、Host API、兼容清单和恶意输入测试必须通过。

## 4. 当前风险登记

| 编号 | 等级 | 风险 | 当前控制 | 状态 |
| --- | --- | --- | --- | --- |
| R-001 | P1 | 范围过大导致 MVP 拖延 | M0 只走最小闭环；每轮最多 3 个目标 | 持续控制 |
| R-002 | P1 | UI 与内核耦合，后续 CLI/MCP 重写 | Command 薄化、应用层复用、依赖评审 | 已通过 M0-002 初审 |
| R-003 | P1 | 文件与 SQLite 双写导致数据不一致 | 明确真相源、原子写、版本冲突、可重建索引 | 已关闭（M0-003 复核通过：跨进程 OS 锁、pending-tx 恢复、故障注入不变量） |
| R-004 | P1 | 大响应通过 IPC 全量推送导致卡死 | Blob+有界预览+分页读取 | 已通过 M0-002 初审 |
| R-005 | P1 | 密钥进入历史、日志或导出 | SecretRef、脱敏、Keychain、导出检查 | 待后续任务 |
| R-006 | P1 | 三平台支持仅停留在配置 | 每平台实际构建和运行证据 | 未验证 |
| R-007 | P2 | 过度拆分 Crate/空模块拖慢 M0 | 允许有界合并，以依赖方向为准 | 持续控制 |
| R-008 | P1 | 开发总结夸大完成度 | 强制命令、退出状态、桌面证据和偏差清单 | 持续控制 |
| R-009 | P1 | 格式/lint 误扫宿主运行时目录，门禁结果受环境变化影响 | 已限定扫描范围并由总监连续复验，禁止修改运行时文件消错 | 已关闭 |
| R-010 | P2 | 早期事件整数范围、双判别字段和时间字符串可能造成长期契约返工 | 四项契约已落地且独立门禁通过 | 已关闭 |
| R-011 | P1 | execute handshake/旧事件与异步保存响应造成状态串流或草稿覆盖 | M0-002-R1 已冻结单活动上下文、握手 gate、cancel 真实结果驱动与草稿版本/请求序号保护 | 已关闭（R1 复核通过） |
| R-012 | P2 | 状态样式冲突使失败标签不可读，位置型 smoke 漏检 | `.status-chip.status-failed` 样式已修复；原生颜色/背景/对比度/文本断言 + 800×600 中英文截图 | 已关闭（R1 复核通过） |
| R-013 | P1 | 非任务原型进入生产构建，交付边界混杂 | `vite.m0.config.ts`/`tsconfig.m0.json` 已证明主应用独立 typecheck/build；基线提交已按文件清单排除原型、`vite.config.ts` 的 design 入口与 `.workbuddy/` | 已关闭（提交边界已核对） |
| R-014 | P1 | 现有 UI/设计系统（Split Workbench、旧 `src/styles.css`）与冻结的视觉基线方案 01 冲突，继续按旧样式开发会造成双轨视觉与验收漂移 | 已冻结 `05-visual-style-baseline.md` + 源文档归档 + Token CSS 提取 + §11 冲突同步清单；后续新增/改动界面必须先遵循 05；旧 `docs/design-system/` 与 `design-demos/` 声明为非基线；M0-004 已全量迁移并重拍双主题证据 | 已关闭（M0-004 复核通过） |

### 4.1 2026-12-22 追加风险登记（R-016–R-063，来源 11 份提案；完整解释见提案文件）

| 编号 | 等级 | 风险 | 当前控制 | 状态 |
| --- | --- | --- | --- | --- |
| R-016 | P1 | 多协议模型升级破坏现有 YAML 格式、Rust/TS 契约与全部测试 | `formatVersion: 2` 迁移器 + 备份 + 旧格式只读 + 独立里程碑 | 待处理 |
| R-017 | P1 | 压测/测试复用交互式执行导致历史/Blob/事件通道被打爆 | 内核/Sink 拆分；独立 runtime 与聚合表 | 待处理 |
| R-018 | P1 | 导入的恶意集合/OpenAPI 引发 SSRF、本地文件读取外传、提示词注入 | URL 抓取收口导入服务 + SSRF/`$ref` 约束；fileRef 需确认；文档视为不可信数据 | 待处理 |
| R-019 | P1 | Agent 通过“抓 URL/读文件”绕过权限 | 导入只走 Tool Runtime → Application 用例，Agent 只拿摘要、只输出筛选条件 | 待处理 |
| R-020 | P1 | MCP 进程与桌面端同时直连工作区导致双写/锁冲突/Blob 被清理 | 单一 Core owner（D-024）；MCP 只经 Local IPC；跨进程 MCP 场景纳入锁测试 | 待处理 |
| R-021 | P1 | 权限只靠客户端自律/工具名过滤，被伪造工具名或缓存列表绕过 | 执行期服务端强制 + 工具列表过滤双保险；能力点与工具解耦；守护测试 | 待处理 |
| R-022 | P1 | 外部 MCP 客户端借 `agent.submit` 借用 Agent 权限提权 | 任务权限取交集且冻结、不可回涨；审计记录 principal 链 | 待处理 |
| R-023 | P1 | STDIO 下 stdout 被日志污染，或环境变量泄露凭据 | stdout 仅协议帧、日志走 stderr；启动校验；测试断言 stdout 纯净；脱敏 | 待处理 |
| R-024 | P2 | STDIO 取消/断连语义与后台执行冲突 | `cancelled` 只取消对应调用/执行；断连不默认取消已提交执行；明确失败语义与测试 | 待处理 |
| R-025 | P1 | 崩溃恢复后重复执行有副作用的工具（重复创建/重复压测） | `tool_operations` + 幂等键 + `unknown` 禁止自动重放 + 恢复对账测试 | 待处理 |
| R-026 | P1 | 工具结果/导入文档/记忆中的提示词注入诱导 Agent 越权 | 工具输出视为不可信数据；权限在 Tool Runtime 强制；记忆写入受限；异常自动降级 | 待处理 |
| R-027 | P1 | 密钥经工具结果/上下文/日志/记忆泄露 | 统一脱敏层（上下文/日志/记忆前）；审计摘要脱敏；测试覆盖 | 待处理 |
| R-028 | P1 | 全自动模式/预授权被误解为绕过硬限制 | Policy 硬限制独立于模式；预授权结构化+过期+上限；审批审计 | 待处理 |
| R-029 | P1 | 无限重试/预算失控烧光配额 | Retry 有界 + Budget 熔断 + 超限转挂起回报 | 待处理 |
| R-030 | P2 | 框架/模型能力差异导致结构化输出或工具调用静默失败 | 能力注册表 + 显式降级 + 校验失败报错；不做语义缓存 | 待处理 |
| R-031 | P1 | 测试运行复用 `executions` 导致写爆与卡顿 | 复用内核 + BatchSink；独立 `test_runs` 表；有界正文引用 | 待处理 |
| R-032 | P1 | 测试并行/数据驱动下变量串数据，或死循环/无限重试 | 作用域隔离、循环上限、重试上限、取消级联 | 待处理 |
| R-033 | P1 | 未评审的 JS 运行时提前接入形成后门 | 统一沙箱门禁；声明式优先；`script` 节点保留不执行 | 待处理 |
| R-034 | P1 | Mock 服务暴露到非回环地址或被未授权启动 | 仅 127.0.0.1；`mock.start` 权限点与审批；非回环需显式开关（远期） | 待处理 |
| R-035 | P2 | Mock 规则匹配/优先级不透明，调不通难排查 | 日志记录命中/未命中原因；未匹配 404 + 诊断；UI 展示命中规则 | 待处理 |
| R-036 | P2 | OpenAPI 生成 Mock 在 spec 变化后覆盖手工规则 | 绑定 `operationKey`；重生成 diff 预览；不覆盖用户修改 | 待处理 |
| R-037 | P1 | 承诺 JMX 无损执行导致功能失真或误导用户 | 三级兼容；转换报告；保留原始 XML；Level 3 明确外部执行标识 | 待处理 |
| R-038 | P1 | JMX/k6 脚本执行任意代码（JSR223/插件/JS 联网读文件） | 启动前展示外部内容清单 + 显式确认；外部进程隔离；XXE 防护 | 待处理 |
| R-039 | P1 | k6/扩展许可证（AGPL 系）造成商业分发合规风险 | 法务审查先行；未确认前不打包；扩展逐个审查 | 待处理 |
| R-040 | P1 | 分位数/错误率口径不一致导致报告误导 | 冻结口径；可合并直方图；报告标注引擎与口径差异 | 待处理 |
| R-041 | P1 | 压测误伤生产或压垮本机 | 七项硬限制；白名单默认拒绝；规模阈值二次确认；自动停止 | 待处理 |
| R-042 | P2 | 实时指标逐请求推送打满 IPC/前端 | 聚合快照 + 受控频率；独立 `load_runs` 表 | 待处理 |
| R-043 | P1 | 导航先展示大量空壳模块或照搬旧设计尺寸，破坏 05 视觉基线与 D-012 | 未就绪模块不显示入口（D-042）；多标签/AI 面板/运行区走 05 修订；拒绝旧 Split Workbench 规格 | 待处理 |
| R-044 | P1 | 多标签重构破坏现有单活动执行上下文/草稿保护状态机 | 单独立项；保留并扩展 R-011 握手/草稿版本测试；标签执行隔离测试 | 待处理 |
| R-045 | P1 | Agent/插件/外部引擎绕开安全边界（Tauri ACL 不管进程内代码） | 安全边界在领域/应用层显式强制；插件独立进程+默认无权限+签名；守护测试 | 待处理 |
| R-046 | P1 | 审计可被 Agent 或工具删除/篡改 | append-only 存储；审计写入与清理权限分离；fail-closed 策略 | 待处理 |
| R-047 | P1 | 误给任意终端或任意 shell 暴露面 | 明确不做终端（D-043）；受限 CLI/沙箱脚本另行评审 | 待处理 |
| R-048 | P2 | 项目无用户级备份/回滚，误操作后无法恢复 | 快照备份/恢复（带哈希清单与二次确认） | 待处理 |
| R-049 | P1 | 阶段 2/阶段 4 范围过载，重演 MVP 拖延 | 拆 2A/2B、4A/4B（D-048）；每阶段写退出条件与不做清单；每轮 1–2 目标 | 待处理 |
| R-050 | P1 | 路线依赖倒挂（阶段 3 AI 生成早于 Gateway；插件 API 过早冻结） | 按 D-048 修正；依赖关系写入门禁 | 待处理 |
| R-051 | P1 | 第三方组件许可证未登记导致商业分发合规风险 | `license-inventory` + 未登记不得引入（D-050）；许可证法务确认并行 | 待处理 |
| R-052 | P2 | macOS 验证依赖 CI/硬件未落实，跨平台停留在纸面 | D-049 明确验证方式；每阶段真实运行证据 | 待处理 |
| R-053 | P1 | 阶段 7 团队/云/RBAC/私有化实为服务端产品线，按桌面阶段顺带会失控 | 单列服务端产品线与独立架构评审（D-048）；本地优先 D-001 不变 | 待处理 |
| R-054 | P1 | PRD “V0.1” 与路线图 v0.1 混淆，导致把全景当 v0.1 范围 | PRD 改“产品需求基线 v1.0”（D-053）+ 映射表；阶段退出条件 | 已通过决策解决（D-053） |
| R-055 | P1 | 改名 apix-rust 时误改 `apix.yaml`/`.apix/`/crate 名，破坏已验收格式与测试 | 命名表（D-052）+ 只改显示名；格式/标识符变更走独立迁移 | 已通过决策解决（D-052） |
| R-056 | P2 | PRD 与 00–06 出现多处不一致无人维护 | PRD 为全景基线、00–06 为架构/治理基线，冲突以 00–06 为准并回写 | 待处理 |
| R-057 | P1 | PRD/TDD 与现有仓库事实不一致（称“仓库尚未创建”、目录另起一套） | 文档反映真实基线（M0 accepted、仓库已存在、现有结构）；TDD 目录改为演进路径（D-055/D-056） | 已通过决策解决（D-055/D-056） |
| R-058 | P1 | TDD 把 SQLx/Tailwind/i18next 写成已定，与现有 rusqlite/05 Token/已验收 i18n 冲突 | 标注候选/未锁定；换型单独立项；不引 Tailwind（D-019） | 已通过决策解决（D-019） |
| R-059 | P1 | JMeter“按组件混合执行”语义不可行，导致实现返工 | 按文件/等级选引擎：L2 整份转换 Native、L3 整份交 JMeter（D-057） | 已通过决策解决（D-057） |
| R-060 | P2 | PRD/TDD/提案三份文档重复维护，出现矛盾无人裁决 | 定稿后建索引；已确认项并入治理基线；冲突以 00–06 为准并回写 | 待处理 |
| R-061 | P1 | TDD 8 份文档与现有已验收 M0 代码/格式脱节，变成“纸面新架构” | 每份必含现状映射；先 03/04/05/06；PoC 与文档并行互证（D-061） | 待处理 |
| R-062 | P1 | 状态机新图缺终态/挂起/诊断，导致恢复与取消语义缺失 | 完整状态集 + 精确断点 + 循环有界 + 崩溃恢复测试（D-029） | 已通过决策解决（D-029） |
| R-063 | P2 | “先写完全部设计再碰代码”导致 PoC 证据滞后、设计无实测 | 允许 PoC 与设计并行；PoC 不改已冻结基线，结论回写设计文档（D-062） | 待处理 |

| R-015 | P2 | `request_load`/冲突确认重载后左侧请求列表摘要仍显示旧 URL（编辑器字段与磁盘已是新值），M0-002 既有行为、M0-003 已登记 | M0-004 在加载/重载成功后同步刷新摘要（`method`/`url`/`revision`）并补 jsdom + 真实桌面回归 | 已关闭（M0-004 复核通过） |

## 5. 当前待决但不阻塞 M0 的事项

- 正式产品名、图标与品牌色。
- 最终逐请求 YAML 字段细节及示例工作区。
- Linux Keychain 后端在无桌面密钥服务时的产品提示与回退策略。
- 具体 UI 组件库和代码编辑器选型，由 M0-001 提出并说明理由后评审。
- 三平台 CI/签名/发布证书配置，属于后续发布任务。

## 6. 下一次状态更新条件

M0 四个里程碑（M0-001/R1、M0-002/R1、M0-003、M0-004）均已通过总监复核并 accepted，基线依次 `f660c88`、`799f681`、`b12909e`、`2795d52` 已提交并推送至 GitHub `caiyq925-cell/apix-rust`（main）。v0.1 已按 **D-072** 提前启动并完成 11 个任务（V0.1-001~011，均 accepted）；V0.1-001~004 基线 `11100f5`，V0.1-005 基线 `cedb439`，V0.1-006 基线 `1a08d67`，V0.1-007 基线 `3580b64`，V0.1-008~010 合并基线 `ac95c9b`，V0.1-011 基线 `dd77591`，V0.1-012 S1 基线 `371f95a`，S2a 基线 `2726c92`，均尚未推送。**V0.1-011 导入导出 MVP 与诊断（B06）** R2 独立复核通过并已提交：Rust **342 passed + 1 ignored**、前端 **19 files / 221 passed**、构建哈希与隔离 exe 一致、真实桌面 **33/33 PASS**（4 张 R2 截图、空错误；R1 55/55 与 28 张基线证据保留），C1-A～C1-F 全部关闭；复核 `docs/reviews/V0.1-011-R2-review.md`。**V0.1-012 工作台效率增强** 拆为 **S1 集合侧栏搜索/过滤**（accepted，基线 `371f95a`）与 **S2 多标签/独立草稿/执行上下文**；S2 经预检再拆 **S2a**（初审 C1-C5 驳回，R1 关闭后复审 **accepted**，验收基线 `2726c92`：最终复核 `docs/reviews/V0.1-012-S2a-R1-review.md`、总结 `docs/reviews/V0.1-012-S2a-summary.md`；独立复跑前端 **24 files / 275 passed**、构建哈希一致、最终源码真实桌面 **20/20 PASS**、4 张 R1 截图、空错误）与 **S2b**（同 workspace 刷新确认/取消/重建、完整标签键盘/横向滚动、三尺寸×明暗×中英矩阵与父任务最终 V3；已解锁，提示词 `docs/prompts/V0.1-012-S2b-workspace-refresh-keyboard-v3.md` 待转交，首次先预检）。父任务 V0.1-012 仍 `in_development`，S2b accepted 后才整体 accepted。当前进度见 `docs/HANDOFF.md` §0/§23。视觉基线当前生效为 **05 §14 v3.0 Route A 精密工业极客风**（2026-12-22，取代 §13 Dracula 与旧方案 01 的配色/圆角/阴影/布局定义；实现真相源 `src/tokens.css`）。

## 7. M0-003 必须承接的 M0-002 遗留项（非阻塞 P2，来自 `M0-002-R1-review.md` 第 5 节）

> 以上 6 项已由 M0-003 全部关闭，逐项证据见 `docs/reviews/M0-003-review.md` §2（C1-1 至 C1-6）。

以下问题不影响 M0-002 验收，但必须在 M0-003 提示词与验收中明确承接，不能丢失：

1. **截图/取证中的合成敏感参数**：`M0-002-R1-hang-headers-*`/`M0-002-R1-stall-body-*` 截图侧栏仍截断显示 `?token=r1…`。M0-003 新取证统一使用无敏感参数的种子 URL；smoke 脚本在截图前不得让敏感 query 出现在页面可见文本中。
2. **确认对话框键盘可访问性**：冲突确认 `role="alertdialog"` 缺 Escape 关闭、初始焦点与焦点归还（产品/UI 基线 §6）。补实现与键盘回归测试。
3. **过期保存错误未按上下文过滤**：`handleSave` 的 `catch` 未检查 `draftContextRef`，保存 A 期间切到 B 且 A 失败时错误可能显示在 B 上。按草稿上下文/请求序号丢弃过期保存错误并补竞态测试。
4. **`cancelling` 中间帧可不渲染**：高速取消下终态先到，状态机允许直接 `running→cancelled`；保持文档如实披露，不得伪造中间帧或新增 sleep。若调整呈现，需同步测试与文档。
5. **`loadInitialWorkspace` 过期刷新**：`finally` 未按 `workspaceSeqRef` 守卫，过期刷新可能提前清除 loading 指示；按序号守卫并补测试。
6. **临时脚本清理**：`.box-agent-scratch/` 仍余 M0-002 旧会话遗留的临时脚本/日志（已 gitignore、不在仓库）；M0-003 开工前一并清理，并继续执行“开发 AI 自写测试脚本、交付前清理并在总结中列出”的制度。

## 8. 视觉基线落地（M0-004 accepted，待提交基线）

- **提示词与复核**：`docs/prompts/M0-004-visual-migration-and-toast.md`（已执行）；开发总结 `docs/reviews/M0-004-summary.md`；总监复核 `docs/reviews/M0-004-review.md`（通过）。M0-004 基线 `2795d52` 已提交并推送。

- **唯一基线**：`docs/governance/05-visual-style-baseline.md`。**当前生效标准为 §14 v3.0「Route A 精密工业极客风」**（2026-12-22，冷炭黑 + 钛银白 + 电光青 + 2/4/6px 微倒角 + 1px 微光装配线；深色默认/浅色冷中性+深青；实现真相源 `src/tokens.css`）。§1–§13（方案 01 石墨工作台、§12 v1.1、§13 Dracula）仅保留为历史记录，冲突处一律以 §14 为准；归档源 docx 与 `apix-style-v1.0-tokens.css` 仅作历史参考。
- **强制规则**：任何后续开发必须遵循 05 §14 与 `src/tokens.css`：使用 `--apix-*` 语义/组件 Token 与 Route A 取值，不得新增裸色值、裸字号、裸行高、裸圆角、裸阴影；禁止旧紫色 Hex（`#a78bfa/#8b5cf6/#7c3aed/#bd93f9` 等）、`9999px`/`--apix-radius-full` 胶囊圆角与模糊阴影；不得继续引入 Split Workbench 旧配色/尺寸；不得借视觉调整修改功能逻辑、数据、接口或流程。
- **已同步**：`02-product-ui-baseline.md` §3、`06-notification-toast-design.md` §3.3、`governance/README.md`、`docs/design-system/`、`docs/development.md`、`docs/tdd/01-system-architecture.md`、`HANDOFF.md` 均已更新为 05 §14 Route A v3.0；**M0-004 历史成果**：`src/tokens.css`/`src/styles.css` 全 Token、48px 活动栏、原生 select 受控偏差、统一右下角 Toast、`src/styles.guard.test.ts` 静态守护（已按 Route A 更新断言）。当前 UI 已进一步按 Route A 完成品牌/Header、一体化地址栏、数据网格、可拖拽分割条与响应面板标题栏重构。
- **历史记录（M0-004 当时状态）**：该阶段的 05 §11 石墨工作台/Dracula 取值与旧 `src/styles.css` 问题已由 M0-004 解决，并进一步被 2026-12-22 **05 §14 v3.0 Route A** 取代；`docs/design-system/` 已按用户要求同步更新为 Route A 镜像/退役指向；`design-demos/`、`src/design-*`、`output/` 仍为非基线未跟踪资料，不触碰。当前视觉标准一律以 05 §14 与 `src/tokens.css` 为准。
- **已决策（2026-12-21，05 §11.4）**：① 引入真实 48px 活动栏，只承载“请求/历史”两个已有模块，不放占位入口；② 方法选择保留原生 `<select>`，仅触发器 Token 化，原生弹出层为唯一受控偏差；③ 请求/响应分屏结构可以保留（受控产品扩展），分隔线/面板/间距按 05 Token，不沿用旧 Split Workbench 配色尺寸，M0-004 不强制改为 45/55 双栏。三项均归 M0-004 落地，M0-003 不扩围。
- **仍未确认 / 不做**：Inspector、控制台（112/32 折叠）、旧断点规格不引入、不宣称 05 要求；不加自定义方法菜单；不因视觉迁移改功能逻辑/交互语义。
- **通知机制（2026-12-21 决策 D-013，设计见 `06-notification-toast-design.md`）**：已在 M0-004 实现并验收——统一右下角 Toast（成功绿色文字、错误红色文字），移除页面内提示条/错误横幅/内联确认条及展示逻辑；保存冲突两步确认改为常驻交互 Toast（保留 `role="alertdialog"`、默认焦点安全项、Escape、焦点归还，不自动丢草稿）；错误常驻、成功/信息自动消失；`未保存/已保存`、状态胶囊、空态属持续状态保留。不改 IPC/数据/状态机；旧 `M0-003-*` 证据保留为历史，新证据 `M0-004-*`。
- **M0-003 非阻塞观察（M0-004 承接，见 `M0-003-review.md` §6）**：R-015 `request_load`/冲突重载后左侧列表摘要仍显示旧 URL（修并补回归测试）；M0-004 补齐浅色主题真实桌面截图与对比度实测；旧内联提示样式与 `M0-003-*` 截图按 05/06 重拍替换；`workspace_multiprocess` 的 1 个 ignored 为子进程辅助入口非跳过断言。

## 9. 2026-12-22 确认后的路线（D-047/D-048/D-049/D-053/D-061/D-062）

> 决策全文与映射见 `07-decision-register.md`；产品需求见 `docs/product/PRD.md`（v1.0 长期全景）；技术设计见 `docs/tdd/01`–`10`。

### 9.1 推进顺序（D-062）

```text
1) TDD V0.2（docs/tdd/01–14；03/04/05/06 核心已按评审修订，D-064–D-071；11–14 新增待评审）
2) 工程实施规范 V1.0（docs/engineering/standards.md；引用 03-delivery-governance.md）
3) 3 份接口草案（ToolSpec/能力点、任务状态表+tool_operations、请求模型 v2 信封）
4) 阶段 0 剩余 PoC（Timebox，决策记录/ADR）：MCP STDIO → JS Runtime → JMX → Harness → WASM 插件 → 多协议 → Performance Worker → Keychain → macOS 验证
5) 正式产品开发（每轮 1–2 目标；accepted 后才提交；M0-004 基线已提交 `2795d52`）
```

**不新建仓库、不重排现有目录**（D-058）；现有仓库 `D://Users//AI//apix-rust` 即 apix-rust 仓库。**M0 已验收内容不重做**（D-047）：工程骨架、Windows 构建、Rust 模块化、SQLite+文件存储、HTTP 执行/取消/流式/历史、TLS、视觉基线、Toast 均已 accepted。

### 9.2 阶段 0 剩余验证（D-047/D-059）

- macOS 验证：CI Runner 优先；正式发布前必须有真实 macOS 环境完成安装/运行/升级/核心功能验收（D-049）。
- 5 个 Timebox PoC：JS 运行时、插件沙箱（WASM runtime + 许可证）、MCP STDIO、JMeter 兼容性、AI Harness（+ 多协议/Performance Worker/Keychain 按 D-059 顺序）。
- 3 份接口草案：ToolSpec/能力点、Agent 任务状态表 + `tool_operations`、请求模型 v2 信封。
- PoC 纪律：Timebox、决策记录/ADR、代码放仓库外或 `.box-agent-scratch/` 不长期留仓库、写“通过标准 + 失败后怎么办”。

### 9.3 阶段 0–7 与现有 M0/v0.1/v0.2/v0.3 的映射（D-048/D-055）

| 阶段（PRD v1.0） | 对应现有版本 | 内容摘要 |
| --- | --- | --- |
| 阶段 0 | 已完成 M0 + 剩余验证 | 工程基础/存储/HTTP 已 accepted；剩余 macOS + 5 PoC + 3 草案；TDD V0.2 核心四份已修订（D-064–D-071） |
| 阶段 1 | v0.1（本地优先 API 调试器） | 核心工作台：项目/集合/环境/HTTP/历史/JSON 编辑器/导出备份/基础密钥保护（**不含** OpenAPI/Mock/断言/脚本/MCP/Agent） |
| 阶段 2（2A/2B） | v0.2 | 2A：统一导入管线（Postman/Apifox/OpenAPI）+ JS 沙箱接入 + WS/SSE/GraphQL；2B：gRPC/MQTT/TCP/UDP/SOAP；代码生成后置或单列 |
| 阶段 3 | v0.2 | 自动化测试（DAG/有界循环/数据驱动/声明式断言）+ Mock（Axum 仅 127.0.0.1）；AI 生成测试/Mock 移到阶段 4 接入 |
| 阶段 4（4A/4B） | v0.3 | 4A：Tool Runtime 权限 + Model Gateway + Harness 骨架 + 辅助模式；4B：半自动/全自动 + 子 Agent + 智能导入 + 自动测试；MCP 只读工具可在阶段 3 末提前交付 |
| 阶段 5 | v0.3 后 | 专业压测：Native + JMeter 按等级选引擎（L1/L2/L3，不按组件混合，D-057）+ 外部引擎适配；k6 先验证不打包 |
| 阶段 6 | 远期 | 插件生态：Manifest/权限/签名/SDK（阶段 0 只冻结原则与模型草案；WASM 不覆盖协议/UI 插件） |
| 阶段 7 | 远期 | 团队与企业：**服务端产品线单列**（云同步/团队/RBAC/私有化）；CLI/CI 提前到阶段 3/4；自动更新与签名提前到阶段 5 前 |

### 9.4 待办与门禁（更新）

- ~~v0.1 不得开工~~ 已由 **D-072** 修正：v0.1 提前启动，不再等待 D-062 的 1–3（TDD 11–14 标 provisional 搁置）；~~v0.1 直接采用请求模型 v2~~ 已由 **D-073** 修正：v0.1 在 v1 上做最小向后兼容扩展，v2 信封推迟到 v0.2。
- 每轮任务仍按 `03-delivery-governance.md`：1–2 目标、开发总结含「临时脚本与残留清理」、真实证据入 `docs/reviews/evidence/`、accepted 后才提交。
- D-072/D-073 已登记于 `07-decision-register.md` §2.8；v0.1 已推进 4 个任务（V0.1-001~004，均 accepted），进度见 `docs/HANDOFF.md` §15。

## 10. Apifox + Postman 功能融合开发计划（2026-12-22）

- 主计划：`docs/product/feature-integration-development-plan.md`
- 功能基线：`docs/product/apifox-feature-baseline.md`
- 执行约束：继续遵守 D-072/D-073、D-048（每批 1–2 目标）、D-051（可重复 + 反例故障 + 证据）、Route A v3.0 视觉基线与本地优先边界。

### 10.1 版本波次

| 波次 | 版本 | 建议任务 | 目标 |
| --- | --- | --- | --- |
| Wave 1 | v0.1 | V0.1-006~012 | 日常 HTTP 调试闭环：Saved Example、请求编辑器、变量作用域、网络/Cookie、OAuth2/JWT、导入导出、多标签/搜索 |
| Wave 2 | v0.2 | V0.2-001~006 | API 资产层：v2 迁移、Endpoint、DataModel、Apifox 原生导入、Postman v3/ProjectSettings、Spec Hub、Lint/Readiness/文档 |
| Wave 3 | v0.2 | V0.2-007~014 | 自动化：Runner、Dataset、JS 沙箱、Mock、Simulation/Monitor、CLI/CI、Performance、数据库步骤 |
| Wave 4 | v0.3 | V0.3-001~006 | 工程化：Git/分支/v3 投影、Proxy/Capture、GraphQL/WS/SSE/Webhook、gRPC/MQTT/Kafka、治理/文档站、SDK/Webhook/Runner |
| Wave 5 | v0.3 | V0.3-007~010 | AI：Tool Runtime/Harness、MCP、Agent/Context Graph/Flows、A2A/AI 分支/插件门禁 |
| Wave 6 | 服务端独立线 | 待独立立项 | 云同步、云 Mock/Monitor/Performance、Shared Vault、API Catalog、SSO/RBAC 等 |

### 10.2 当前立即顺序

1. **V0.1-005 集合树** 已完成 R1 返工并复审通过（`docs/reviews/V0.1-005-R1-review.md`），状态 accepted。
2. **V0.1-006 Saved Example / DebugCase** 已完成 C1–C4 返工并复审通过（`docs/reviews/V0.1-006-R1-review.md`），状态 accepted；验收基线已提交 `1a08d67`（未 push）。
3. **V0.1-007 请求编辑器补全 + BUG-001 窗口稳定性** 已完成 C1–C5 返工并复审通过（`docs/reviews/V0.1-007-R1-review.md`），状态 accepted；验收基线已提交 `3580b64`（未 push）。
4. **V0.1-008 变量作用域与动态变量** 已 **accepted**（R2 复核 `docs/reviews/V0.1-008-R2-review.md`；C1/C2 与 §2.4–§2.6 全部关闭；验收基线已随 `ac95c9b` 提交，未 push）。
5. **V0.1-009 网络设置与 Cookie Jar** 已 **accepted**（`docs/reviews/V0.1-009-review.md`；P2 观察登记后续小修；验收基线已随 `ac95c9b` 提交，未 push）。
6. **B05 / V0.1-010 Auth 扩展与继承** 已 **accepted**（最终复核 `docs/reviews/V0.1-010-R2-review.md`）：R1 关闭契约/后端/执行与前端继承计算；R2 将有效来源、缺失配置与 Header 冲突移入 `.request-pane` 顶部正常文档流状态条，拆分 `RequestAuthControl` + `RequestAuthStatus`，复用 `resolveRequestAuthView`，App 降至 6626 行。独立复跑 Rust **268 passed + 1 ignored**、前端 **18 files / 211 passed**、真实桌面 **66/66 PASS**（phase1 48 + 10 + 8，24 张截图，空 consoleErrors/exceptions），四类状态在 1280×800 与 800×600 的 rect/容器/遮挡断言与截图成立；登记 3 项 P2 观察。验收基线已随 `ac95c9b` 提交，未 push。
7. **B06 / V0.1-011 导入导出 MVP 与诊断** 已 **accepted** 且基线提交 `dd77591`（未 push；最终复核 `docs/reviews/V0.1-011-R2-review.md`）：R2 关闭 C1-E XML 不透明段脱敏，独立复跑 Rust **342 passed + 1 ignored**、前端 **19 files / 221 passed**、真实桌面 **33/33 PASS**。登记 P2（脱敏标记多一个 `]`、普通 `key` 过度脱敏）。
8. **V0.1-012 工作台效率增强** 拆为 **S1 集合侧栏搜索/过滤**（已复审 **accepted**，基线 `371f95a`，未 push）与 **S2 多标签/独立草稿/revision/执行上下文**；S2 经预检再拆 **S2a**（多标签、独立草稿/revision、保存/冲突归属、A/B 并发执行与取消隔离、dirty/running 关闭确认与回落、workspaceId 变化/重启清空；初审 C1-C5 驳回，R1 关闭后复审 **accepted**，基线 `2726c92`：`src/features/tabs/`，App 6561→6295，Rust 342+1、前端 24 files/275 passed、真实桌面 20/20 PASS、4 张 R1 截图；最终复核 `docs/reviews/V0.1-012-S2a-R1-review.md`、总结 `docs/reviews/V0.1-012-S2a-summary.md`）与 **S2b**（同 workspace 刷新确认/取消/重建、完整标签键盘/横向滚动、三尺寸×明暗×中英矩阵与父任务最终 V3；已解锁，提示词 `docs/prompts/V0.1-012-S2b-workspace-refresh-keyboard-v3.md` 待转交，先预检）。父任务仍 `in_development`。
9. 脚本执行、性能任务分别以 POC-JS-001、POC-PERF-001 为门禁。

### 10.3 计划状态

- 2026-12-22：V0.1-005 总监复核为 **驳回返工**（P0 草稿数据丢失 ×1、P1 同父级移入失败 ×1、P2 严格 null 解析 ×1、P2 证据自洽 ×1）；V0.1-005 为 `changes_required`，V0.1-006~012 未下发。
- 2026-12-23：V0.1-005-R1 复核 **通过**（Rust 189+1、前端 123、真实桌面 88/88），C1–C4 全部关闭；V0.1-005 accepted，V0.1-006 已解锁，等待生成提示词。
- 2026-12-23：V0.1-005 验收基线提交为 `cedb439`（90 文件）；V0.1-006 提示词 `docs/prompts/V0.1-006-saved-example-debug-case.md` 已随基线提交；未 push。
- 2026-12-23：**V0.1-006 开发自检提交**（`docs/reviews/V0.1-006-summary.md`）：Rust 202 passed + 1 ignored、前端 8 files / 137 passed（旧 123 保留）、真实桌面 81/81 checks PASS、`consoleErrors=[]`/`exceptions=[]`、13 张截图、隔离标识符 `dev.apix.desktop.v01006smoke`；覆盖旧工作区字节不变、级联删除/恢复、响应头脱敏、只读示例响应与 Route A 面板。状态 `in_review`，等待总监复核，未提交基线、未 push。
- 2026-12-23：**V0.1-006 总监复核为 `changes_required`**（`docs/reviews/V0.1-006-review.md`）：P1×1（`{{payload}}` JSON body 等合法变量模板被 repository 解析态校验重复拒绝，保存/load 失败），P2×3（list/delete 竞态、面板关闭全量 example_load、响应 Header 校验缺口）；未 accepted，V0.1-007 未解锁。
- 2026-12-23：**V0.1-006 返工自检重新提交**（`docs/reviews/V0.1-006-summary.md` §11）：C1 存储结构校验修复模板保存/list/load/重启，C2 并发 list/delete 跳过消失条目，C3 面板关闭零详情读取 + 打开后可见行懒加载/200 项 ≤8 有界，C4 响应 Header token/CRLF/数量/总长校验先于脱敏；Rust 206 passed + 1 ignored、前端 8 files / 138 passed、真实桌面 81/81 checks PASS、13 张截图刷新；状态仍为 `changes_required`，等待复审，V0.1-007 未解锁，未提交基线、未 push。
- 2026-12-23：**V0.1-006-R1 返工复核通过**（`docs/reviews/V0.1-006-R1-review.md`）：C1–C4 全部关闭；独立复跑 Rust 206 passed + 1 ignored、Example 专项 13 passed、前端 8 files / 138 passed、Biome 无修复，桌面证据 81/81 + 13 张截图；V0.1-006 转 **accepted**，解锁 **B02 / V0.1-007（含 BUG-001）**；验收基线尚未 commit / push。
- 2026-12-23：**V0.1-006 验收基线提交为 `1a08d67`**（49 个文件，未 push），包含代码、测试、格式/IPC 文档、开发总结/初审/R1 复核、81 项桌面证据、13 张截图、4 个门禁日志，以及 `docs/prompts/V0.1-007-request-editor-and-window-stability.md`；`vite.config.ts`、设计原型与其他会话文件未混入。
- 2026-12-23：**V0.1-007 开发自检提交**（`docs/reviews/V0.1-007-summary.md`）：完成 8 种 BodyKind（Path/multipart/Binary/GraphQL/XML/Text）、Headers Bulk Edit、响应 HTML 安全预览/搜索/过滤/换行/下载/保存响应，以及 BUG-001 窗口稳定性修复；Rust 212 passed + 1 ignored、前端 9 files / 147 passed、真实桌面 170/170 checks PASS（117 个原生 BUG-001 步骤、17 张截图、`consoleErrors=[]`/`exceptions=[]`，无 CDP 视口模拟）；隔离标识符 `dev.apix.desktop.v01007smoke`，临时脚本/隔离 appdata/下载目录已清理。状态 **in_review**，等待总监复核，未提交基线、未 push，未进入 V0.1-008。
- 2026-12-23：**V0.1-007 初审驳回返工**（`docs/reviews/V0.1-007-review.md`）：C1（Body 模式切换覆盖草稿）、C2（Search 上一处/下一处仅改计数无高亮/定位）P1×2，C3（隐藏/disabled multipart 校验串扰）、C4（boundary 未检查解码文件字节）、C5（桌面证据非最终源码同源）P2×3；状态 `changes_required`，V0.1-008 保持未解锁。
- 2026-12-23：**V0.1-007 返工自检重新提交**（`docs/reviews/V0.1-007-summary.md` §11）：C1 独立会话草稿与清缓存回归、C2 安全 mark 高亮/当前命中/scrollIntoView/Filter 作用域联动、C3 校验按激活模式与 disabled 分流、C4 按最终字节检查 boundary 并重试、C5 在最终源码构建上重跑真实桌面；同时加入 meta refresh/base/iframe Preview 向量。Rust 215 passed + 1 ignored、前端 9 files / 149 passed、真实桌面 184/184 checks PASS（117 步 BUG-001 原生断言、17 张截图、`consoleErrors=[]`/`exceptions=[]`，无 CDP 视口模拟）；隔离 appdata/临时脚本/下载目录已清理。状态保持 **changes_required**，等待总监复审，未提交基线、未 push，未进入 V0.1-008。
- 2026-12-23：**V0.1-007 总监复核为 `changes_required`**（`docs/reviews/V0.1-007-review.md`）：P1×2——Body 模式切换共享 `body` 导致已输入草稿互删，Search 上一处/下一处只改计数且无高亮/定位；P2×3——隐藏模式/disabled multipart 校验串扰、boundary 冲突未检查解码文件字节、真实桌面 smoke 早于最终源码。主体、BUG-001 与独立门禁成立，但需关闭 C1–C5 并重跑最终同源证据后复审；V0.1-008 未解锁。
- 2026-12-23：**V0.1-007-R1 返工复核通过**（`docs/reviews/V0.1-007-R1-review.md`）：C1–C5 全部关闭；独立复跑 Rust 215 passed + 1 ignored、前端 9 files / 149 passed、Biome 无修复，最终同源桌面 184/184 + 17 张截图，117 步 BUG-001 原生断言零变化；V0.1-007 转 **accepted**，解锁 **B03 / V0.1-008 变量作用域与动态变量**；验收基线尚未 commit / push。
- 2026-12-23：**V0.1-007 验收基线提交为 `3580b64`**（62 个文件，未 push），包含请求编辑器/BUG-001 代码与测试、格式/IPC 文档、开发总结/初审/R1 复核、184 项桌面证据、17 张截图、3 个门禁日志，以及 `docs/prompts/V0.1-008-variable-scopes-dynamic-variables.md`；`vite.config.ts`、设计原型与其他会话文件未混入。
- 2026-12-23：**V0.1-008 开发自检提交**（`docs/reviews/V0.1-008-summary.md`）：实现 Globals/Collection/Request/Temporary 作用域与统一变量面板；`formatVersion: 1`、IPC `"2"` 不变，新增 4 个 Command（`globals_load`/`globals_update`/`collection_variables_load`/`collection_variables_update`）与请求/Example/Temporary 可选参数兼容扩展；五层固定优先级 `Temporary > Environment > Request > Collection > Global`、动态 5 token、未解析字段定位/聚焦高亮、Globals/Collection 乐观并发冲突保留草稿与重载；Rust **227 passed + 1 ignored**、前端 **10 files / 163 passed**（旧 9/149 全部保留，styles.guard 6 项通过）；真实桌面 `dev.apix.desktop.v01008smoke` **153/153 checks PASS**、`consoleErrors=[]`/`exceptions=[]`、17 张截图、两次重启持久化/临时变量清空、三尺寸×明暗×中英原生窗口/视口 BUG-001 断言；隔离 appdata/临时脚本/服务/进程与测试 Keychain secret 已清理；未 commit、未 push，状态 **in_review**，未进入 V0.1-009。
- 2026-12-23：**V0.1-008 总监复核为 `changes_required`**（`docs/reviews/V0.1-008-review.md`）：C1（P1）Collection 变量跨集合导航丢失未保存草稿、在途保存旧响应串写新集合、加载失败残留旧集合行；C2（P2）Globals/Collection 变量写入绕过 `prepare_workspace()` 恢复/初始化流程。主体优先级/动态/脱敏/定位与独立门禁成立；R1 返工同时执行 `docs/engineering/standards.md` §2.4–§2.6；V0.1-009 未解锁。
- 2026-12-23：**V0.1-008 R1 返工自检重新提交**（`docs/reviews/V0.1-008-summary.md` §11）：C1 以 `collectionId + load/save 代次` 与统一安全确认守卫跨集合草稿/在途保存/加载失败/工作区刷新/关闭重开（新增 `src/variablesCollection.test.tsx` 5 项 jsdom 回归 + 真实桌面 16 项）；C2 两处变量写入持锁后统一执行 `prepare_workspace()`（新增 `variable_workspace_prepare.rs` 5 项：未初始化根目录、pending transaction 恢复、陈旧 `.tmp` 清理、旧环境迁移）；按 §2.4–§2.6 提取变量作用域/动态/契约/应用用例/执行快照/工作区恢复与变量持久化/Tauri 命令/前端 feature hooks+确认+校验+Toast 公共抽象并补直接单测，触碰 God File 行数均下降或持平；Rust **232 passed + 1 ignored**、前端 **14 files / 176 passed**、`docs/reviews/evidence/V0.1-008-desktop-smoke.json` **171/171 checks PASS**（105+16+25+25）、19 张截图、`consoleErrors=[]`/`exceptions=[]`；隔离 appdata/临时脚本/服务/进程与测试 Keychain secret 已清理。状态保持 **changes_required** 等待复审，未 commit、未 push，V0.1-009 未解锁。
- 2026-12-23：**V0.1-008 R1 复核仍未通过（changes_required）**（`docs/reviews/V0.1-008-R1-review.md`）：独立复跑 Rust **232 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **14 files / 176 passed**（Biome/tsc/contract/build:m0/diff-check 全 0）、真实桌面 **171/171 PASS**（105+16+25+25，19 张截图，空错误）；确认 C2 关闭、§2.4–§2.6 执行有效。C1 主路径修复成立，但守卫未覆盖无活动请求时的集合/文件夹标签与 Enter、新建集合/文件夹/移入，以及删除活动空集合、删除活动请求跨集合回落（先删后确认），仍可静默丢草稿或取消后停留在已删除请求。已生成 `docs/prompts/V0.1-008-R2-review-fixes.md`；V0.1-009 未解锁，未 commit/push。
- 2026-12-23：**V0.1-008 R2 返工自检重新提交**（`docs/reviews/V0.1-008-summary.md` §12）：C1 守卫全覆盖——新增 `useVariableGuards` 统一守卫 hook 覆盖集合/文件夹标签点击与 Enter、新建集合/文件夹、移入（API 前守卫）、删除活动空集合（`collectionDelete` 前）、删除活动请求跨集合回落（`requestDelete` 前；同集合/无回落不追加确认）；取消保留集合/请求/草稿且零写调用，确认后才丢弃并执行；新增 `variablesCollectionGuards.test.tsx` 8 项 jsdom 回归并保留全部旧测试。Rust **232 passed + 1 ignored**、前端 **15 files / 184 passed**、真实桌面 **190/190 checks PASS**（105+16+25+25+19，25 张截图，`consoleErrors=[]`/`exceptions=[]`，新增 R2 请求删除/树操作/删除集合守卫场景）；隔离 appdata/脚本/进程/服务与测试 Keychain secret 已清理。状态保持 **changes_required** 等待复审，未 commit、未 push，V0.1-009 未解锁。
- 2026-12-23：**V0.1-008 R2 返工复核通过**（`docs/reviews/V0.1-008-R2-review.md`）：独立复跑 Rust **232 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **15 files / 184 passed**（Biome 68/69、tsc、contract、build:m0 426.20 kB、diff-check 全 0）、真实桌面 **190/190 PASS**（105+16+25+25+19，25 张截图，空错误）；确认 R1-C1-A/B/C 全部关闭、C2 与 §2.4–§2.6 保持通过；V0.1-008 转 **accepted**，解锁 **B04 / V0.1-009 网络设置与 Cookie Jar**；提示词 `docs/prompts/V0.1-009-network-settings-cookie-jar.md` 已生成，验收基线尚未 commit / push。
- 2026-12-23：**V0.1-009 网络设置与 Cookie Jar 开发自检提交**（`docs/reviews/V0.1-009-summary.md`）：完成 `network.yaml` 乐观并发设置、请求/Example 可选网络覆盖、6 个 Command/DTO、重定向/重试/TLS CA+mTLS+insecure/代理/Cookie Jar 真实执行与前端网络面板/请求网络页签/Cookie 脱敏与清除；`formatVersion: 1`、IPC `"2"` 不变，无新依赖；Rust **247 passed + 1 ignored**、前端 **16 files / 195 passed**、真实桌面 **72/72 checks PASS**（57+8+7，18 张截图，`consoleErrors=[]`/`exceptions=[]`，两次重启/冲突/代理/TLS/mTLS/Cookie/三尺寸矩阵）；隔离 appdata/scratch/服务/代理/桌面进程已清理，未创建测试 Keychain secret。状态 **in_review** 等待总监复核，未 commit、未 push，V0.1-010 未解锁。
- 2026-12-23：**V0.1-009 总监复核通过**（`docs/reviews/V0.1-009-review.md`）：独立复跑 Rust **247 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **16 files / 195 passed**（Biome 82/83、tsc、contract、build:m0 469.82 kB、diff-check 全 0）、真实桌面 **72/72 PASS**（57+8+7，18 张截图，空错误）；确认网络设置/请求覆盖/重定向/重试/TLS/CA/mTLS/代理/Cookie Jar/前端面板均满足冻结范围，文件体量与无新依赖边界成立；P2 观察（字段错误中英文映射、Cookie/重定向安全加固、测试断言质量、TLS 区块整理）登记后续小修。V0.1-009 转 **accepted**，解锁 **B05 / V0.1-010 Auth 扩展与继承**；提示词 `docs/prompts/V0.1-010-auth-extensions-inheritance.md` 已生成，验收基线尚未 commit / push。
- 2026-12-24：**V0.1-010 Auth 扩展与继承开发自检提交**（`docs/reviews/V0.1-010-summary.md`）：在 `formatVersion: 1` / IPC `"2"` 下新增 `oauth2`/`jwtBearer` 认证配置与 Keychain 账户（client-secret/access-token/refresh-token/signing-key）、OAuth2 authorizationCode+PKCE 手动回调与 clientCredentials 获取/刷新/清除、JWT HS256 执行签名、集合/文件夹/请求三级认证继承与旧请求 legacy none 兼容、有效认证 Header 冲突检查、`tree_auth_update` 乐观并发与树移动保留、请求三态认证/有效来源摘要/树“认证…”对话框/Example 恢复与中英文；`ring 0.17.14` 既有传递依赖提升为直接依赖并登记许可证；Rust **266 passed + 1 ignored**、前端 **17 files / 202 passed**（旧 16/195 全保留）、真实桌面 `dev.apix.desktop.v01010smoke` **65/65 checks PASS**（两阶段重启、17 张截图、空 consoleErrors/exceptions）、隔离 appdata/scratch/服务/进程/测试 Keychain 账户已清理；未 commit、未 push，状态 **in_review**，未进入 V0.1-011。
- 2026-12-24：**V0.1-010 初审驳回返工（changes_required）**（`docs/reviews/V0.1-010-review.md`）：独立复跑 Rust **266 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **17 files / 202 passed**（Biome、contract、typecheck:m0、build:m0、diff-check 全 0）、真实桌面 **65/65 PASS**（17 张截图、空错误，证据与最终源码同源）；OAuth2/JWT、Keychain、树认证更新、已保存请求继承与工程边界通过。C1（P1）：新请求在已配置认证/`none` 的文件夹内未保存直接发送时，`RequestExecuteParams` 与 `handleExecute` 不带文件夹上下文，`resolve_request_auth` 对 `draft.id=None` 得到空文件夹链，前端有效来源/冲突提示也同样只看 requestId；可导致漏发文件夹认证，或忽略文件夹 `none` 阻断而误发集合根凭据。生成 `docs/prompts/V0.1-010-R1-review-fixes.md`；V0.1-011 保持未解锁，未 commit/push。
- 2026-12-24：**V0.1-010 R1 返工自检提交（仍 changes_required 待复审）**（`docs/reviews/V0.1-010-summary.md` §12）：C1 关闭——`RequestExecuteParams` 可选 `parentFolderId` 向后兼容（IPC `"2"`、无新 Command/依赖）；`request_execute_inner`/`request_execute_with_params` 对未保存草稿校验并传入文件夹链，非法/跨集合/不存在 `parentFolderId` 返回 `INVALID_INPUT`（字段 `parentFolderId`）零网络，已保存请求忽略外部 placement；前端 `buildRequestExecuteParams` 快照 placement，`authModel::findFolderChainForFolder`/`resolveEffectiveAuth` 与 `RequestAuthControl` 对未保存文件夹草稿使用同一最近优先链，文件夹 `none` 显示无认证且不触发集合根冲突。Rust **268 passed + 1 ignored**（+2）、前端 **18 files / 208 passed**（+6，新增 `authPendingFolder.test.tsx`）、真实桌面最终源码 **56/56 PASS**（38+10+8，19 张截图，新增文件夹 B 未保存直发与集合根 A + 内层 `none` 零 Authorization 实测，`consoleErrors=[]`/`exceptions=[]`）；`App.tsx` 6634 持平，隔离 appdata/scratch/服务/CDP/桌面进程与 Keychain 测试账户已清理。未 commit、未 push，V0.1-011 未解锁。
- 2026-12-24：**V0.1-010 R1 复核继续驳回（changes_required）**（`docs/reviews/V0.1-010-R1-review.md`）：独立复跑 Rust **268 passed + 1 ignored**、前端 **18 files / 208 passed**、真实桌面 **56/56 PASS**（19 张截图、空错误，最终源码同源）；契约/后端/执行/继承逻辑与回归全部通过。剩余 C1（P1）：`.tab-strip` 固定 36px，而 `.request-auth-block` 控件 28px + gap 4px + 有效来源 18px 需约 50px，第二行向下溢出并被 `.request-pane` 覆盖；`folder-draft-source`、`folder-none-source`、`header-conflict` 真实截图只有控件，看不到任何来源/警告。smoke 仅测 textContent，未测 bounding rect/遮挡。生成 `docs/prompts/V0.1-010-R2-review-fixes.md`；V0.1-011 保持未解锁，未 commit/push。
- 2026-12-24：**V0.1-010 R2 可见性返工自检提交（仍 changes_required 待复审）**（`docs/reviews/V0.1-010-summary.md` §13）：拆分 `RequestAuthControl`（仅标签栏控件）与 `RequestAuthStatus`（`.request-pane` 顶部正常文档流状态条，`<section aria-label="有效认证">`），移除 `.request-auth-block` 溢出结构，Route A Token 与 flex-wrap 防横溢；`authModel::resolveRequestAuthView` 统一来源/缺失/冲突数据源；`App.tsx` 6634→6626，`withTemporaryVariables`/`resolvePathPlaceholders` 外提到 `workbench.ts`。前端 **18 files / 211 passed**（+3，新增状态区结构/动态更新与 helper 直接测试）、Rust **268 passed + 1 ignored**、真实桌面最终源码 **66/66 PASS**（48+10+8，24 张截图，空 consoleErrors/exceptions）：folder/none/missing/conflict 四类状态在 1280×800 与 800×600 中文均通过 bounding rect 在 `.request-pane` 与视口内、`elementFromPoint` 中心命中自身/后代、不在 `.tab-strip` 的几何断言；folder echo 仅 `folder-token-B`、none 无 Authorization、missing/conflict 执行零网络、conflict 保存保持未保存，原生外框/视口跨状态不变。隔离 appdata/scratch/服务/18799 监听/CDP/桌面进程与 Keychain 测试账户已清理。未 commit、未 push，V0.1-011 未解锁。
- 2026-12-24：**V0.1-010 R2 复核通过（accepted）**（`docs/reviews/V0.1-010-R2-review.md`）：独立复跑 Rust **268 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **18 files / 211 passed**（Biome 94/95、contract、typecheck:m0、build:m0 507.63 kB JS / 105.37 kB CSS、diff-check 全 0）、真实桌面 **66/66 PASS**（24 张截图，空错误）；人工查看四类状态截图，确认状态区位于 `.request-pane` 正常文档流、不在 `.tab-strip`、几何 rect 与 `elementFromPoint` 命中成立、警告清晰可读；最终源码→dist→exe→smoke 时间链同源，独立构建哈希一致。登记 P2 观察（缺失配置长 ID 可读性、`findRequestCollection` 可改用树遍历、空白态状态条常驻）。V0.1-010 转 **accepted**，解锁 **B06 / V0.1-011 导入导出 MVP 与诊断**；提示词 `docs/prompts/V0.1-011-import-export-mvp.md` 已生成待转交，验收基线未 commit / push。
- 2026-12-24：**V0.1-008~010 验收基线提交为 `ac95c9b`**（277 个文件，未 push）：包含 V0.1-008 变量作用域/动态变量、V0.1-009 网络设置/Cookie Jar、V0.1-010 Auth 扩展与继承的代码、测试、23 项任务评审/总结、全部合成与真实桌面证据、公共复用/许可证/格式/IPC/交接更新，以及 V0.1-011 导入导出 MVP 提示词；受保护原型、TDD/ADR/提案/PRD 草案、发布配置与 `vite.config.ts` 未混入。当前下一步为转交 V0.1-011。

- 2026-12-24：**V0.1-011 导入导出 MVP 与诊断开发自检提交（changes_required 待复核）**（`docs/reviews/V0.1-011-summary.md`）：在 `formatVersion: 1` / IPC `"2"` 下新增统一 import 管线（cURL 双向、HAR 1.2、Postman v2.1、Postman v3 Local View 基础、OpenAPI 3.0/3.1 本地文件）、ImportPlan/MappingReport（六类 + sourceConflict/targetConstraint）、Query 规范化与真实 v3 样本 24 个源冲突报告、可选 `importSource` 保留与幂等冲突 `skip`/`keepBoth`、新集合原子落盘与 `applyImport` journal 崩溃恢复、4 个 Command/DTO/7 个新错误码、Route A `#import-export-panel` 与诊断/导出 UI；无新依赖、无 SQLite schema 变化。门禁：Rust **320 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **19 files / 221 passed**（Biome/contract/typecheck:m0/build:m0/diff-check 全 0）、真实桌面隔离标识符 `dev.apix.desktop.v01011smoke` **49/49 checks PASS**（三阶段重启、23 张截图、矩阵 12/12、`consoleErrors=[]`/`exceptions=[]`；exe SHA-256 `4db2585a...9c47`、dist mtime 11:36:15、exe mtime 11:37:05、smoke 11:39:13）；真实样本只读回归记录哈希/计数（v3 318 请求/24 冲突/44 disabled query 行；OpenAPI 3.0/3.1 274 operations）。隔离 appdata/scratch/服务/CDP/桌面进程已清理。未 commit、未 push、未进入 V0.1-012，保持 **changes_required** 等待总监复核。
- 2026-12-24：**V0.1-011 总监初审驳回返工（changes_required）**（`docs/reviews/V0.1-011-review.md`）：独立复跑 Rust **320 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **19 files / 221 passed**（Biome 104/105、contract、typecheck:m0、build:m0 543.03 kB JS / 115.99 kB CSS、diff-check 全 0）、真实样本只读回归与真实桌面 **49/49 PASS**（23 张截图、空 consoleErrors/exceptions）成立，主体功能通过；但 C1（P1）脱敏边界存在六类可复现泄露路径，违反提示词安全边界和 D-005：C1-A 常见 API Key Header（如 `X-Goog-Api-Key`）未识别；C1-B/C1-C OpenAPI server URL userinfo/敏感 query 与 query literal 原样进入 collectionVariables/请求；C1-D Postman v2.1/v3 GraphQL variables 未脱敏；C1-E 非法 JSON/无 mime HAR raw fallback 保留密码；C1-F `request_export_curl` 的 JSON/raw/XML/GraphQL variables 导出未脱敏。R1 提示词 `docs/prompts/V0.1-011-R1-review-fixes.md`；V0.1-012 保持未解锁，未 commit/push。
- 2026-12-24：**V0.1-011 R1 脱敏返工自检提交（仍 changes_required 待复审）**（`docs/reviews/V0.1-011-summary.md` §13）：按 `docs/prompts/V0.1-011-R1-review-fixes.md` 仅关闭 C1（P1），未重做五格式主流程、Query 规范化、事务恢复或 UI，无新依赖/SQLite schema 变化。新增 domain 公共脱敏模块 `crates/apix-core/src/domain/sanitize.rs`（644 行）、`sanitize_xml.rs`（258 行）与 `url_query::sanitize_server_url`，统一 fail-closed 敏感 Header/Query/Variable/Data key 识别、JSON 递归、GraphQL variables、XML、raw/form/文本赋值兜底与导出脱敏；五格式导入适配器与 `curl_export` 全部复用。C1-A 常见 API Key Header（`X-Goog-Api-Key` 等）识别；C1-B/C1-C OpenAPI server URL userinfo/敏感 query、query/path/header literal、server variable default 与 request body 脱敏；C1-D Postman v2.1/v3 GraphQL variables 合法对象递归脱敏、非法/非对象清空为 `{}` 并报 targetConstraint；C1-E 非法 JSON/无 mime form/XML/raw fallback 全适配器脱敏；C1-F cURL 导出 JSON/raw/XML/GraphQL variables/form/multipart/query/header 默认脱敏且不改草稿。新增 `sanitize_tests.rs` 9 项、server URL 1 项、`import_security.rs` 7 项 sentinel 回归（共 17 项），断言密钥不出现在 draft/诊断报告/ImportPlan DTO/落盘 YAML/导出 cURL/错误消息与证据。门禁：Rust **337 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **19 files / 221 passed**（format/lint/contract/typecheck:m0/test/build:m0/diff-check 全 0）、真实样本只读回归计数与哈希保持（v3 318 请求/24 源冲突/44 disabled query 行；OpenAPI 3.0/3.1 各 274 operations）、最终源码真实桌面隔离标识符 `dev.apix.desktop.v01011smoke` **55/55 checks PASS**（28 张截图、矩阵 12/12、`consoleErrors=[]`/`exceptions=[]`；exe SHA-256 `10b0398367fde48c9bd3947181b2653f8558d70eea20db257a5de493ddb44194`、dist mtime 13:06:38、exe mtime 13:08:52、smoke 13:09:49）。隔离 appdata/scratch/下载/服务/端口/桌面进程已清理。未 commit、未 push、未进入 V0.1-012，保持 **changes_required** 等待复审。
- 2026-12-24：**V0.1-011 R1 复核驳回继续返工（changes_required）**（`docs/reviews/V0.1-011-R1-review.md`）：独立复跑 Rust **337 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **19 files / 221 passed**、真实桌面 **55/55 PASS**（28 张截图、空错误）成立；确认 C1-A/B/C/D/F 与初审全部原始复现关闭、公共 sanitizer 与体量边界通过。但 C1-E 仍存在合法 XML 不透明段绕过：`sanitize_xml_inner` 对 `CDATA`/注释/处理指令直接复制，`<root><![CDATA[password=CDATA-SECRET&user=a]]></root>` 在 cURL XML 导入 draft 与导出中保留 sentinel；同路径可保留 CDATA JSON token/注释赋值。R2 提示词 `docs/prompts/V0.1-011-R2-review-fixes.md`；P2 记录普通字段 `key` 被过度脱敏；V0.1-012 未解锁，未 commit/push。
- 2026-12-24：**V0.1-011 R2 XML 不透明段返工自检提交（仍 changes_required 待复审）**（`docs/reviews/V0.1-011-summary.md` §14）：按 `docs/prompts/V0.1-011-R2-review-fixes.md` 只关闭 C1-E XML `CDATA`/注释/处理指令/`DOCTYPE`/`ENTITY` 不透明段绕过，未重做 C1-A/B/C/D/F 或主体功能，无新依赖/表/Command/DTO/UI 改动。`sanitize_xml_inner(raw, depth)` 不再原样复制不透明段：CDATA 按 JSON/XML（`MAX_XML_DEPTH=8` 递归保护）/form-assignment 形态走统一 sanitizer 并保留安全 CDATA 包裹与 `user=a`/`Ada` 普通内容；注释/PI 内部扫描后保留脱敏包裹或原样普通声明；DOCTYPE/ENTITY 引号与括号感知省略并按字段/实体名报告（不回显值）；`<password><![CDATA[...]]></password>` 与子元素仍整体 `[REDACTED]` 且闭合完整；`curl_export` 当前草稿与已保存请求同源脱敏且不改 draft。新增 `sanitize_tests.rs` 3 项（共 12）与 `import_security.rs` 2 项（共 9，覆盖 cURL/HAR/Postman v2.1/v3/OpenAPI 公开入口、所有创建请求导出、错误/证据零 sentinel）。门禁：Rust **342 passed + 1 ignored**（旧 337+1 保留，fmt/clippy/check/test 全 0）、前端 **19 files / 221 passed**（format/lint/contract/typecheck:m0/test/build:m0/diff-check 全 0）、真实样本只读计数保持（v2.1 13/16；v3 318/24 冲突/44 disabled query/1 unsupported；OpenAPI 3.0/3.1 各 274 ops/20 variables）、最终源码真实桌面隔离标识符 `dev.apix.desktop.v01011smoke` **33/33 checks PASS**（4 张 R2 截图、`consoleErrors=[]`/`exceptions=[]`；按 §3.5 不重复 12 张视觉矩阵；exe SHA-256 `02590e36274525c4898a52b1a7d1dd2491248b8f7f1928ff1a90729f37952312`、dist mtime 13:57:13、exe mtime 13:58:49、smoke 14:03:59）。隔离 appdata/scratch/下载/桌面进程/CDP 已清理。未 commit、未 push、未进入 V0.1-012，保持 **changes_required** 等待复审。
- 2026-12-24：**V0.1-012 S1 集合侧栏搜索与按方法过滤自检提交（仍 changes_required 待复审）**（`docs/reviews/V0.1-012-S1-summary.md`）：按执行协议先提交一页预检并获确认后实现；唯一结果“集合侧栏按文本与 HTTP 方法搜索/过滤请求并安全打开”完成。新增 `src/features/collections/{collectionSearch.ts,useCollectionSearch.ts,CollectionSearchBar.tsx,CollectionSearchResults.tsx,CollectionSidebarActions.tsx,treeKeyboard.ts,messages.ts,index.ts,collectionSearch.css}`；`treeModel.ts` 新增 DFS 祖先路径 `collectRequestSearchEntries` 并复用 `requestRowText/requestNameOf/requestFullTitle`；`App.tsx` 6626→6561（侧栏操作与树键盘原样迁入 feature，最小接线），`styles.css` 仅新增 1 行 feature CSS import，`i18n.ts` 展开 feature messages；无后端/IPC/格式/依赖/表改动，搜索状态仅会话内存，dirty 草稿打开结果复用既有安全确认 Toast（取消零 `requestLoad` 并归还焦点），保留现有 `loadSeqRef`/`guardRequestById`/失败 Toast 语义。新增纯函数+键盘 helper 单测 9 项、jsdom 集成 6 项；旧测试全保留。门禁：Rust **342 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **21 files / 236 passed**（format/lint/contract/typecheck:m0/test/build:m0 549.71 kB JS / 120.27 kB CSS/diff-check 全 0）、`styles.guard.test.ts` 6 项全过（OPTIONS 完整枚举）。最终源码真实桌面 `dev.apix.desktop.v01011smoke` **32/32 checks PASS**、**5 张截图**、`consoleErrors=[]`/`exceptions=[]`；1280×800 dark zh / 800×600 dark zh / 800×600 light en 搜索、方法、清除、结果与空态 rect/`elementFromPoint`/无横溢断言全过，折叠深层搜索、AND 过滤、OPTIONS、清空恢复折叠树、键盘 Enter、dirty 取消/确认、真实文件缺失加载失败保草稿、重启清空过滤与工作区 10 YAML 哈希不变均实测；dist 14:56:37 → exe 14:57:46（SHA-256 `ed450882d9eb5562180e1cadc3eee08966d2b31a7a4ab15bd341434888749f7d`）→ smoke 14:59:08。隔离 appdata/scratch/进程/CDP 已清理。未 commit、未 push、未进入 S2，保持 **changes_required** 等待复审。
- 2026-12-24：**V0.1-012 S1 复审通过（accepted）**（`docs/reviews/V0.1-012-S1-review.md`）：独立复跑 Rust **342 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **21 files / 236 passed**（Biome format 115 / lint 116 无修复、contract、typecheck:m0、build:m0 549.71 kB JS / 120.27 kB CSS、diff-check 全 0）、`styles.guard.test.ts` 6 项；构建 `main-BAWFoDJE.js`/`main-C9MnAE-Y.css` 哈希与隔离 exe `ed450882…9f7d` 一致；`V0.1-012-S1-desktop-smoke.json` **32/32 PASS**、5 张截图人工核对（结果态 1280×800 dark zh、空态 800×600 dark zh、结果态 800×600 light en、dirty 取消确认、重启清除恢复树）、`consoleErrors=[]`/`exceptions=[]`；三组状态 rect/容器/`elementFromPoint`/无横溢与工作区 10 个 YAML 哈希不变成立。S1 转 **accepted**，父任务 V0.1-012 仍 `in_development`；S2 已解锁。P2 记录：零请求过滤空态可能叠加底部提示、隔离标识符复用 `v01011smoke`、S2 必须显式演进 dirty 打开语义（保留 dirty 标签并新开/切换）并更新 S1 对应测试。
- 2026-12-24：**V0.1-012 S1 验收基线提交为 `371f95a`**（28 个文件，未 push）：含 `src/features/collections/`、`treeModel.ts`/`App.tsx`/`i18n.ts`/`styles.css`/`styles.guard.test.ts` S1 改动、纯函数与 jsdom 测试、S1 总结/复核与 10 个证据文件（桌面 JSON、5 张截图、4 个门禁/构建日志）；另以文档提交记录该基线、同步交接/路线图/功能计划/README 并纳入 S2 提示词 `docs/prompts/V0.1-012-S2-multitab-drafts-execution.md`；受保护原型、TDD/ADR/提案/PRD、`vite.config.ts`、`.workbuddy/`、`output/`、发布配置未纳入。
- 2026-12-24：**V0.1-012 S2a 开发自检提交（changes_required 待复审）**（`docs/reviews/V0.1-012-S2a-summary.md`）：按 S2 预检确认将 S2 拆为 S2a/S2b，本轮仅交付 S2a。新增 `src/features/tabs/`（`types.ts`、`tabModel.ts`、`tabExecutionModel.ts`、`useTabsController.ts`、`useTabSetters.ts`、`useTabExecution.ts`、`useTabSave.ts`、`useTabConfirm.ts`、`tabNotifications.ts`、`RequestTabs.tsx`、`tabs.css`、`messages.ts`、`index.ts`）；Toast 按批准最小扩展 `tab-confirm`/`tabError` 及中英文；`App.tsx` 6561→6267（单活动上下文重构为标签控制器最小接线，异步路径全部 tabId+代次归属）；S1 dirty 打开语义演进为“开新标签保留 dirty A”，旧 App 保存失败/慢加载用例按 S2a 更新并保留其余回归。Rust **342 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **23 files / 268 passed**（format/lint/contract/typecheck:m0/test/build:m0/diff-check 全 0，`main-Bkz-UxBv.js` 573.64 kB / `main-DZq9XBpR.css` 121.23 kB）、`styles.guard.test.ts` 6 项、最终源码真实桌面 `dev.apix.desktop.v01012s2asmoke` **39/39 checks PASS**、5 张截图、`consoleErrors=[]`/`exceptions=[]`（同源链：源码 18:54:03 → dist 18:54:20 哈希 `22cd4a…`/`d2da93…` → exe 18:54:58 SHA-256 `001ad361…bb68` → 门禁重建 dist 19:06 同哈希 → smoke 19:06:25–38）；覆盖 5 标签与 S1 搜索开新标签、A/B 保存/冲突隔离、C/D 并发执行与仅取消活动标签、后台重命名保存、running 删除阻止与清理、dirty/running 关闭确认/焦点/回落、最后空白、workspaceId 变化重建、重启单首标签/无 tab 存储/YAML 不变、4 组 1280×800 几何。偏差/未覆盖：同 workspace 刷新确认重建、完整键盘/6+ 滚动专项、三尺寸×明暗×中英矩阵与父任务 V3 留 S2b；cancel IPC 失败与后台失败归属由 jsdom 覆盖。隔离 appdata/scratch/进程已清理。未 commit、未 push、未进入 S2b/V0.2，保持 **changes_required**。
- 2026-12-24：**V0.1-012 S2a 初审驳回，R1 返工（changes_required）**（`docs/reviews/V0.1-012-S2a-review.md`）：主体状态模型/保存执行隔离/关闭确认与桌面 39/39 证据方向成立；独立聚焦测试 29 项通过、构建哈希与 5 张截图核对一致。独立代码审查+4 个受控探针复现 5 个阻断：C1 标签切换/关闭后变量上下文不跟随活动标签（面板关闭切回 A 后打开变量面板先加载旧集合 `['col-b','col-a']`，应只 `['col-a']`）；C2 二进制/多部分文件 `await readFileAsBase64` 后写活动 setter，切标签后把新活动标签标脏；C3 关闭运行中标签于终态同步移除导致扫描 effect 漏掉历史/Cookie 刷新（`historyList` 增量 0）；C4 启动时 `loadInitialWorkspace` 与 workspaceId effect 双重 reset（延迟 env 时首请求 `requestLoad` 2 次）；C5 `loadHistory` 无代次守卫，并发终态旧响应可覆盖新结果/提前清 loading。返工提示词 `docs/prompts/V0.1-012-S2a-R1-review-fixes.md`；只关闭 C1-C5 与直接回归，S2b 继续未解锁；未 commit、未 push。
- 2026-12-24：**V0.1-012 S2a 初审驳回（changes_required）**（`docs/reviews/V0.1-012-S2a-review.md`）：主体状态模型/App 拆分/per-tab 保存执行/关闭确认与 39/39 桌面证据方向成立，但复现 C1 变量上下文不跟随活动标签、C2 二进制/多部分文件异步读取写错标签、C3 关闭运行中标签漏终态历史/Cookie 刷新、C4 启动双重重置/重复 `request_load`、C5 并发历史刷新旧响应覆盖；S2b 保持未解锁。
- 2026-12-24：**V0.1-012 S2a R1 返工自检提交（仍 changes_required 待复审）**（`docs/reviews/V0.1-012-S2a-summary.md` §7）：按 R1 提示词只关闭 C1–C5 与直接回归。C1 以 `variablesPinnedContext` 仅在面板打开期间固定打开瞬间上下文、关闭即跟随活动标签并保留显式导航/加载同步；C2 新增 `useTabFileOrigin` 捕获 `tabId+contextEpoch+bodyKind+multipart 行身份` 回写原标签，关闭/重载/行变化丢弃；C3 `useTabExecution` 以 `executionId` 去重 `triggerTerminalSideEffects`（历史+`networkRefreshCookies(false)`），终态边沿先触发并覆盖已移除/重置标签迟到终态；C4 启动在 env→auth→history 后单一 `setWorkspace + resetForWorkspace`，主区加载期间不出现可交互空白，workspaceId 监听仅负责后续变化；C5 `loadHistory` 加 `historySeqRef` 最新请求守卫与工作区重置失效。新增 `tabsR1.test.tsx` 7 项（C1–C5 受控回归）；Rx 全量 Rust **342 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **24 files / 275 passed**（format 134/lint 135、contract、typecheck:m0、test、build:m0 `main-CXODdMLe.js` 575.35 kB / `main-DZq9XBpR.css` 121.23 kB、diff-check 全 0）、`styles.guard.test.ts` 6 项、App 6295≤6300、生产文件均≤400；最终源码隔离 exe SHA-256 `7b5d8a24…9fec`、dist 19:44:35（JS `0daede00…c3e`、CSS `d2da93f8…596f`）→ exe 19:48:21 → 真实桌面 R1 20/20 PASS、4 张 R1 截图、`consoleErrors=[]`/`exceptions=[]`（C1 两集合变量可读/冻结/重开跟随、C3 关闭运行中标签后历史出现 cancelled、保存/执行/dirty 关闭确认与 Escape 焦点/回落/重启单首标签/YAML 不变；1280×800 dark zh rect/容器/`elementFromPoint` 通过）。隔离 appdata/scratch/进程已清理。未 commit、未 push、未进入 S2b/V0.2，保持 **changes_required**。
- 2026-12-24：**V0.1-012 S2a R1 复审通过（accepted）**（`docs/reviews/V0.1-012-S2a-R1-review.md`）：独立运行前端 `vitest run` **24 files / 275 passed**、Biome format 134 / lint 135 无修复、`tsc --noEmit -p tsconfig.m0.json` exit 0；标签专项 `tabModel` 15 + `tabs` 14 + `tabsR1` 7 = **36 passed**；构建哈希独立复核与证据一致（`main-CXODdMLe.js` `0daede00…`、CSS `d2da93f8…`、exe `7b5d8a24…`）；`V0.1-012-S2a-desktop-smoke.json` **20/20 PASS**、4 张 R1 截图人工核对可读、空 consoleErrors/exceptions。C1-C5 全部关闭；S2a 转 **accepted**，父任务仍 `in_development`，S2b 已解锁。Rust R1 日志 342+1 exit 0（无 crates 改动，独立未重跑 cargo）。
- 2026-12-24：**V0.1-012 S2a 验收基线提交为 `2726c92`**（48 个文件，未 push）：含 `src/features/tabs/`（标签模型/控制器/执行/保存/确认/文件来源/标签栏/样式/消息/测试与夹具）、`App.tsx` 6561→6295、Toast 最小扩展（`toast.ts`/`Toasts.tsx`/`confirmation.ts`/`toastContent.tsx`）、i18n/styles/styles.guard、S1/App 测试演进、S2a 总结、初审与 R1 复核、9 张截图、桌面 JSON 与 4 个门禁/构建日志；未纳入其他会话/受保护文件；后续文档提交记录该基线并解锁 S2b。
- 2026-12-24：**V0.1-012 S2b 开发自检提交（changes_required 待复审）**（`docs/reviews/V0.1-012-S2b-summary.md`）：按预检确认不拆分，单批完成最后子批次与父任务 V3。新增 `tabRefreshModel.ts`、`useTabWorkspaceRefresh.ts`、`useTabCancel.ts`、`useTabQueries.ts`；`RequestTabs.tsx` 完整 roving/滚动组含关闭按钮/关闭按钮 Enter-Space/交互锁；`useTabConfirm` 新增 onCancel 释放刷新锁；`tabs.resetForWorkspace` 支持确认刷新跳过重复 cancel；`App.tsx` 6295→6279（≤6280≤6300），移除 refreshWorkspaceView/handleTreeRefresh 主体接入刷新 hook，未改 Toast 文件/key。刷新锁覆盖确认/取消/失败/重建；确认后单次 `workspaceOpen`、按 executionId 单次批量 cancel、单次重建首标签/焦点；`workspaceOpen` 失败保留标签草稿与锁释放；面板变量→网络守卫顺序保留。新增纯函数 4、刷新集成 11、键盘/ARIA/长标题 5 项；更新 S2b 演进相关既有用例。门禁：Rust **342 passed + 1 ignored**（fmt/clippy/check/test 全 0）、前端 **27 files / 295 passed**（format 142/lint 143/contract/typecheck:m0/test/build:m0 `main-DsrJgjTW.js` 579.34 kB / `main-DUVkgQEB.css` 121.33 kB/diff-check 全 0）、`styles.guard.test.ts` 6 项；最终源码隔离 exe SHA-256 `9f290e6c…b7ed`、dist 20:45:23（JS `afdeb19b…159a`、CSS `8fe8a560…5198`）→ exe 20:47:44 → V3 桌面 smoke 20:48:35–58 **38/38 PASS、矩阵 12/12、28 张截图、`consoleErrors=[]`/`exceptions=[]`**（启动/S1 搜索/干净刷新/保存冲突/执行取消/Enter-Space 关闭/运行中关闭/12 组合长标题横向滚动与认证固定/失败保草稿/确认重建/重启单首标签/YAML 不变）；人工抽查代表截图可读无遮挡。隔离 appdata/scratch/进程已清理。未 commit、未 push、未进入 V0.2，保持 **changes_required**。
- 2026-12-24：**V0.1-012 S2b 复审通过（accepted）**（`docs/reviews/V0.1-012-S2b-review.md`）：独立复跑标签专项 `tabModel(15)+tabRefreshModel(4)+tabs(14)+tabsR1(7)+tabsRefresh(11)+tabsKeyboard(5)=56 passed`；`biome format 142/lint 143` exit 0；构建哈希与 JSON 一致；S2b 与父任务 V0.1-012 转 **accepted**，Wave 1 全部验收完成。
- 2026-12-24：**V0.1-012 S2b 验收基线提交为 `14c349f`**（56 个文件，未 push）：含 S2b 代码/测试/评审/总结、28 张桌面截图、38 项桌面 JSON 与 4 个门禁日志；未纳入其他会话/受保护文件；后续文档提交记录该基线与父任务整体 accepted 状态。
- 2026-12-24~25：**V0.2-001 请求模型 v2 与 Endpoint 层（B08）全部 accepted**：S1a `930b08c`（v2 模型/映射/只读兼容）、S1b `4374e23`（六步迁移/备份/journal/回滚）、S2 `f13bed8`（Endpoint/继承/稳定 ID）、S3 `bab702b`（Command+前端树+只读占位）、S4 `70e7d21`（Endpoint 编辑器+树菜单 CRUD）。
- 2026-12-25：**V0.2-002 DataModel 与多状态响应（B09）全部 accepted**：S1 `9c4c167`（DataModel/JSON Schema/多状态响应域模型与持久化）、S2 `ab849cb`（Command+只读展示）、S3 `488a387`（DataModel 编辑器）、S4 `575ec81`（ResponseMap 编辑器）、S5 `18e57c3`（响应 payload 对照 Schema 校验，只读 `response_map_validate`，25/25 桌面证据、Rust 423+2、前端 41 files/358 passed）。父任务 B09 待 V3 最终验收（三尺寸×明暗×中英矩阵与重启）。全部基线未 push。
