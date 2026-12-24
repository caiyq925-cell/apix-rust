# apix-rust 工程实施规范 V1.0（草案）

- 日期：2026-12-22（依据 D-058/D-049/D-050/D-051；推进顺序见 D-062）
- 状态：工程规范草案（待永哥确认后生效；与 `docs/governance/03-delivery-governance.md` 配套，**冲突以 03 为准并回写**）；其中 §2.4–§2.6“公共复用与文件体量”已于 2026-12-23 经永哥确认，自 **V0.1-009** 起对所有新任务强制生效；V0.1-008 已在进行，不追溯约束；仅当 V0.1-008 进入返工时，将该项补入返工提示词
- 适用：apix-rust（API Studio）全部开发任务；开发 AI、评审、CI
- 原则：**不新建仓库、不重排现有目录**（D-058）；现有仓库 `D:\Users\AI\apix-rust` 即 apix-rust 仓库。

---

## 1. Git 工作流

### 1.1 基本规则（与 03/HANDOFF 一致）

- 分支：`main` 为基线；不 push、不 amend、不 rebase、不 reset/clean、不改 Git 配置，除非永哥明确要求。
- 提交：**永哥明确要求才提交**；未 accepted 的任务不得提交为验收基线；提交前 `git status --short --branch` 并逐项核对暂存清单。
- **禁止 `git add .` / `git commit -a`**：选择性暂存（只选本任务明确归属的文件/hunk）。
- 排除项（不纳入产品提交）：`vite.config.ts` 的 design-demos 入口、`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`.workbuddy/`。
- 证据目录 `*.log` 被全局 gitignore 忽略；需纳入基线时显式 `git add -f` 并在总结列出。
- 提交信息：遵循既有风格（`feat: ...` / `docs: ...`），对应明确任务与验收结果；提交后 `git log -1` 核对。

### 1.2 文档与决策提交（D-062）

- 设计决策确认后由总监更新治理文档，**随对应任务提交**，不做“决策即提交”的碎片提交。
- 治理文档（`docs/governance/`、`docs/HANDOFF.md`、`docs/product/PRD.md`、`docs/tdd/`）的更新与代码任务同步；不单独散提交。

### 1.3 任务分支（建议，可选）

- 大任务（多轮返工/跨模块）可在本地开短分支，合并前由总监评审；不强制，不 push。
- 临时 PoC 代码放仓库外或 `.box-agent-scratch/`（已 gitignore），不长期留仓库；要保留的以受控小目录提交并在总结说明（POC 纪律，D-047）。

---

## 2. 代码规范

### 2.1 Rust

- `cargo fmt`（格式门禁）；`cargo clippy` 零告警（新代码；历史告警不扩大）；`cargo test` 全绿。
- 依赖方向（01 §2）：Domain 不依赖 Tauri/React/SQLite/reqwest/DTO；Application 不依赖 Tauri Command；Execution 不依赖 UI；Agent/MCP/Plugin 不绕过 Application 用例。
- 端口/适配器：新能力先定义端口（`ports.rs`）与用例，再加适配器；错误统一 `AppError`（`code/message/retryable/details`，无密钥）。
- 数据库迁移：`PRAGMA user_version` 递增 + 迁移测试（新库/旧库/未知版本拒绝）。
- 契约：Rust 为契约源头，TS 类型由 `generate-contract` 生成；新增 Command/有参接口必须补 Rust + 前端参数/返回/错误契约测试。
- 时间 UTC RFC 3339；u64 在线格式十进制字符串；ID 稳定字符串；`is_safe_local_id`/路径校验不得绕过。
- 日志：`tracing`（引入后）统一关联 ID，**脱敏层**先于输出；禁止 `println!`/`eprintln!` 输出敏感信息；`eprintln!` 仅限现有固定启动清理消息（后续迁移 tracing）。

### 2.2 TypeScript / React

- `tsc --noEmit`（`typecheck:m0`）、`biome format:check`、`biome lint`、`vitest run`、`build:m0` 全过。
- 样式必须遵循 `05` 视觉基线**当前生效 §14 v3.0 Route A 精密工业极客风**与 `src/tokens.css`：仅用 Route A / `--apix-*` Token；不得新增裸色值/裸字号/裸行高/裸圆角/裸阴影，禁止旧紫色 Hex、`9999px`/`--apix-radius-full` 胶囊与模糊阴影（`styles.guard.test.ts` 守护）；新增页面/组件先在 `05` 登记受控偏差（如多标签/AI 面板/底部运行区，D-043）。
- 状态管理：不把所有业务数据塞入全局 store；服务端状态经 Tauri Commands/统一服务接口；保留 `workbench.ts` 单活动上下文/握手/草稿版本保护（R-011）不被破坏。
- i18n：新增文案同时进中英文（现有 `src/i18n.ts`；Toast 随译）；不得硬编码中文/英文到组件。
- 无障碍：对比度 ≥4.5、键盘可达、焦点管理、`role="alertdialog"` 等（05/06）。
- 不引 Tailwind（与 05 Token 冲突，D-019）；新增前端库需更新许可证清单并经评审（D-050）。

### 2.3 安全编码

- 路径：项目内相对路径 + 禁止 `..`/绝对路径/符号链接逃逸；ID 安全校验。
- 网络：不暴露任意代理/任意 URL；外部 URL 抓取走导入服务 + SSRF 策略；Mock 仅 127.0.0.1；Local IPC 不用裸 loopback TCP。
- 密钥：只存 SecretRef + OS Keychain；日志/历史/导出/证据/Agent 上下文脱敏。
- 不引入未评审 JS 运行时/Shell 执行面/插件代码；不绕过硬限制。

### 2.4 复用、抽象与公共方法（强制）

**先找再写**：

1. 实现前必须检索仓库内已有的函数、组件、hook、校验器、错误映射、YAML/文件助手、Toast 确认、样式模式和测试夹具；能扩展现有抽象时不得复制一份“差不多”的实现。
2. 同一语义逻辑出现第二处真实复用，或新增后将达到第三处调用点时，必须提炼为命名清晰的公共方法/组件/hook；一次性特例不得为了“看起来通用”提前抽象。
3. 提炼出的公共方法必须：单一职责、显式输入输出、类型完整、命名表达业务语义、可直接单测；禁止把无关参数塞进一个巨大的 context/options 袋。
4. 不允许建 `utils.ts` / `common.rs` / `helpers` 作为无边界垃圾桶。公共代码按所属领域放置：

```text
Rust 纯领域规则/校验/解析     → crates/apix-core/src/domain/<concern>.rs
应用编排/用例                 → apix-core application 或按用例拆出的子模块
YAML/SQLite/HTTP/Keychain IO  → apix-adapters 对应领域模块
Tauri Command                 → src-tauri 薄转发，不复制业务规则
IPC DTO/TS 类型               → Rust contract 源 + generated.ts，不手写重复类型
React 通用控件/hook            → src/components/、src/hooks/（按新增文件处理）
React 功能面板/编辑器           → src/features/<feature>/
纯前端状态/格式/展示函数        → workbench.ts / responseFormat.ts / presentation.ts 或对应 feature 模块
中英文文案                     → src/i18n.ts，不在组件内复制硬编码文案
```

**必须抽公共方法的典型重复**：

- 变量解析、作用域优先级、字段校验、路径/ID 校验与错误归一化；
- Tauri Command 参数/错误映射、前端 `ApiError` 到 Toast/字段错误的映射；
- 环境/Globals/Collection/Request 的行编辑、enabled/重复行/乐观并发保存流程；
- 统一 Toast 安全确认、焦点归还/Escape/Tab 循环、对话框键盘契约；
- JSON/响应格式、下载文件名净化、搜索匹配、Base64/文件大小计算；
- 相同语义的 CSS 布局模式、Token 消费与可访问名称生成。

**禁止事项**：

- 禁止复制粘贴后只改变量名/组件名；禁止在 `App.tsx` 内再造第二套确认框、第二套错误映射或第二套行编辑器。
- 禁止绕过 domain/Application 校验，在适配器、Tauri Command 或 React 组件里复制同一业务规则。
- 禁止在多个文件各定义一份相同 DTO/常量；必须从 contract/domain 共享源引用。
- 禁止为了复用把密钥、原始响应正文或整个大状态对象无条件暴露给公共组件/hook；公共抽象同样遵守最小数据原则。

**重构纪律**：

1. 纯提炼重构与行为变更分开提交/说明；先以当前测试锁定行为，再移动代码并让所有调用点切到新抽象。
2. 拆分/提取后保留原公共 API（Rust `pub use`、TS re-export/兼容 wrapper），不得要求无关模块同时大改。
3. 公共方法必须有直接单测；替换调用点后删除旧复制实现，禁止长期保留两套逻辑。
4. 新增公共抽象若改变模块边界、依赖方向或对外 API，按 ADR/架构偏差流程报告，不能自行扩权。

### 2.5 文件体量与模块拆分（强制）

行数不是唯一质量标准，但当前仓库已有数千行生产文件，必须设置可执行边界，防止继续臃肿：

| 类型 | 目标 | 硬上限/规则 |
| --- | ---: | --- |
| 新增/修改生产源码（Rust/TS/TSX） | ≤400 行 | 新文件 >800 行禁止合入；现有超限文件只能下降，不能增长 |
| 单个 React 功能组件文件 | ≤250 行 | >400 行应拆出子组件/hook/纯函数 |
| 单个 Rust 函数/React 组件 | ≤80/250 行 | 超出需在总结说明职责，复杂状态机优先拆子函数 |
| 测试文件 | ≤800 行 | >1,200 行按功能域拆分；不得用巨型测试文件包住所有功能 |
| CSS 文件 | ≤400 行 | >600 行按壳层/请求/响应/面板/对话框分层拆分 |
| generated / lockfile / 证据 JSON | 不按行数限制 | 不得手改生成文件；证据与业务源码分开 |

- **现有 God File 基线（不得增长）**：`src/App.tsx` 7348、`workspace.rs` 6392、`domain.rs` 6133、`App.test.tsx` 4794、`contract.rs` 3989、`styles.css` 3061、`integration.rs` 2675、`src-tauri/src/lib.rs` 2454。后续拆分后基线只能下调。
- 每个文件用一句话说明单一职责；文件名表达领域，不使用 `misc`、`temp`、`new`、`helpers2`。
- 触达存量超大文件时执行“**先提取再新增**”：本功能的新逻辑必须进入独立模块，并为被拆出的逻辑补回归；不得以“只是再加 50 行”为由继续膨胀。
- 拆文件优先在现有 crate/目录内做 Rust 子模块、React feature 目录或 CSS 分层，不新建空 Crate、不重排仓库顶层目录（D-058）。
- 文件拆分的公共入口从 `mod.rs`/feature `index.ts` 重导出，保持现有调用方与测试稳定。

### 2.6 复用与体量评审门禁

每个任务的开发总结必须新增：

1. **复用了什么**：列出复用的现有公共方法/组件/校验器，以及为避免重复抽取了哪些新公共方法；
2. **新增公共抽象**：位置、输入输出、直接测试、所有替换调用点；
3. **文件体量变化**：对超限存量文件列改前行数→改后行数，证明没有增长；新增文件列行数；
4. **未抽象理由**：仅当逻辑确实一次使用或领域不同，简短说明为什么未抽公共方法。

评审时出现以下情况直接返工：

- 复制了已有的校验、错误映射、确认框、行编辑器、文件/路径助手或变量解析逻辑；
- 在适配器/Command/UI 中复制 domain 规则，造成双真相源；
- 新增生产文件 >800 行、测试 >1200 行、CSS >600 行；
- 任一存量超限文件行数增长，或新增逻辑继续塞入这些文件；
- “公共方法”成为无边界 `utils/common` 且没有直接测试。

工程阶段应补一个无第三方依赖的 `check:file-size`（源码扫描 + 存量基线 allowlist）并接入 `pnpm lint`/CI；脚本落地前由总监按本节人工复核，效果等同硬门禁。

### 2.7 风险矩阵与可观察验收（强制，2026-12-24 起）

1. 首次子批次开发前必须按 `docs/governance/08-task-execution-playbook.md` 提交预检；风险矩阵至少 5～10 行，列为“场景/状态｜操作或边界｜预期可观察结果｜自动化判据｜失败回退”。
2. **UI 可见性**：“节点存在”“DOM 文本正确”不等于用户可见。真实桌面必须检查实际宽高、位于可见容器/视口、未被后续元素遮挡（`getBoundingClientRect` + `elementFromPoint`）并保留可读截图；只有用户流程或视觉发生变化时才做，但相关变化不可省略。
3. **安全全链路**：先定义统一脱敏/校验内核，再接入各输入格式与导出器；每条 source→sink 路径用唯一 sentinel 验证，不允许各适配器 private fallback 绕过公共策略。错误、诊断、日志、证据同样属于 sink。
4. **异步与草稿**：必须列新/旧对象、未保存草稿、切换、取消、晚到响应、保存失败和回落；不得只测静态成功路径。
5. **持久化与恢复**：旧文件只读字节、首次写入、重启、冲突、崩溃中间态和清理是不同判据，不能互相替代。
6. 验收测试应断言用户结果或外部可观察值，不用与实现同义的内部变量、恒真条件或仅计数的断言代替。

---

## 3. 测试规范（D-038/D-051/D-053）

### 3.1 层级与门禁

| 层级 | 要求 |
| --- | --- |
| 单元 | 覆盖核心逻辑与边界；新逻辑必须有正/反例 |
| 契约 | IPC 契约、ts-rs 生成一致性、事件 DTO、ToolSpec↔用例映射（守护测试） |
| 集成 | 模块协作、端口故障注入、多进程锁/恢复（沿用 `crates/apix-adapters/tests`） |
| E2E/真实桌面 | 用户场景走真实 WebView smoke（Windows）；macOS 走 CI Runner（D-049） |
| 安全 | 注入/路径穿越/SSRF/XXE/资源耗尽/越权/日志泄露 |
| 性能（软件自身） | 基准脚本，按阶段建立 |

- 每次交付：`cargo test`、`vitest run`、`typecheck`/`lint`/`fmt`、`build:m0`、真实桌面证据，全部列命令 + 退出码 + 关键输出（03 §4 总结强制内容）。
- **既有回归不得减少**：Rust 89+1 ignored、前端 73 持续通过；删除/改动既有断言必须在总结说明理由并经总监复核。
- 分层验证节奏见 §3.5；§3.5 生效后，提交/返工按对应的 V2/Rx 等级执行，父任务最终验收按 V3 执行。

### 3.2 验收三硬规则（D-051）

1. **可重复**：验收场景有自动化测试/脚本（cargo test/vitest/smoke），不是一次性手动截图。
2. **含反例与故障**：超时、取消、TLS 错误、保存冲突、大响应、崩溃重启、未解析变量失败、权限拒绝、SSRF、路径穿越、审计不可删等至少覆盖一项。
3. **有证据**：日志/截图/退出码入 `docs/reviews/evidence/<任务>-*`；未验证项列“未验证”；总结逐项对应。

### 3.3 临时脚本与残留清理（固定段落，写入每个开发提示词）

1. 正式回归测试必须进仓库测试套件（cargo test / vitest），不用一次性脚本冒充测试。
2. 一次性 smoke/探测脚本、临时 Tauri 配置、bat/ps1、pid、临时日志只放仓库外或已 gitignore 的临时目录（如 `.box-agent-scratch/`），不得放根目录、`src/`、`docs/`。
3. 交付前清理自己创建的临时脚本、进程、测试工作区和中间产物（`*.pid`、临时日志、临时 dist 等）；不动用户数据和其他会话文件。
4. 开发总结必须新增「临时脚本与残留清理」小节：创建了什么、清理了什么、残留了什么及原因；总监评审用 `git status` + 目录检查核对。

### 3.4 跨平台

- Windows：本地 + CI。macOS：CI Runner 优先；正式发布前真实 Mac 环境完成安装/运行/升级/核心功能验收。Linux 暂缓正式支持但架构不设限（D-049）。

### 3.5 验证分级与证据复用（强制，2026-12-24 起）

| 等级 | 要求 |
| --- | --- |
| V1 开发验证 | 修改代码时先跑受影响模块的聚焦单测/契约/集成测试，快速校正实现；不作为最终验收证据 |
| V2 子批次提交 | 最终版本上运行一次全量自动门禁（Rust fmt/clippy/check/test；前端 format/lint/contract/typecheck/test/build 与 diff-check）；涉及 UI 或可达用户运行时则运行最终源码核心真实桌面路径；只记录本批状态的有效证据 |
| V3 父任务最终验收 | 全量自动门禁；完整相关真实桌面阶段/重启；UI 父任务执行三尺寸×明暗×中英矩阵与完整截图；汇总全部子批次结果 |
| Rx 返工 | 先跑受影响直接回归；核心关闭后在最终源码上跑一次全量自动门禁；只有产品/运行时/UI 变化才重建并重跑一次最终桌面核心路径 |

1. **必须同源**：最终源码→最终 `dist-m0`→最终 exe→真实桌面证据的时间与必要哈希必须一致；修改产品源码后，旧证据不能继续冒充最终验收。
2. **不做无关重复**：纯后端/安全脱敏修复不重复 12 张三尺寸×主题×语言截图；未改布局/主题/i18n 的 R1 不重跑完整视觉矩阵，但必须保留受影响状态的几何与实发/落盘证据。
3. **不可省略**：UI 可见性、焦点、实际网络凭据、重启持久化、安全 sentinel 与最终构建同源不能以“节省时间”为由跳过。
4. **复用边界**：仅本次源码未改变且适用性明确的非关键基线证据可复用，并在总结注明；核心变更路径必须重新取证。日志只反映所执行的最终命令，不能用历史日志代替本轮全量门禁。

---

## 4. 许可证与依赖（D-050）

- 维护 `docs/governance/license-inventory.md`：组件、版本、SPDX、使用方式（`bundled`/`linked`/`external-process`/`user-provided`/`dev-only`）、商业兼容结论（allowed/pending/restricted）、义务、验证人/日期、证据。
- **未登记许可证的组件不得进入依赖/打包清单**；新增依赖的 PR/总结必须更新清单。
- 法务确认周期长的事项（k6/扩展、WASM runtime、JS runtime）在阶段 0/1 并行推进；未确认前不打包。
- `cargo audit`、前端审计纳入 CI（工程阶段落地具体脚本）。

---

## 5. AI 编码协作规范

- 开发 AI 不自行变更架构与范围；需要变更时提交“架构偏差申请”（原因/影响/替代/回退），由总监评审。
- 不伪造测试/运行/截图/审查结果；没有证据即未验证；不把“自检通过”当验收。
- 先读：`docs/HANDOFF.md` §0 → `docs/governance/08-task-execution-playbook.md` → 当前子批次提示词 → 提示词明确引用的治理/格式/代码文档；历史任务只在被引用时读取。
- 新任务提示词统一由 `docs/prompts/_TEMPLATE.md` 生成，固定包含：一个用户结果、范围外、风险矩阵、可观察验收、验证等级、复用/体量、临时脚本清理、不触碰清单；详细规范用链接，不重复粘贴。
- 首次子批次先交预检并等待确认；R1/R2 返工只处理阻断与直接回归，不扩展范围。
- 输出物：`docs/reviews/<任务>-summary.md`（总结）、证据 `docs/reviews/evidence/<任务>-*`；由永哥转交总监。

---

## 6. ADR（架构决策记录）流程

- 位置：`docs/adr/ADR-<三位编号>-<slug>.md`；与 `docs/governance/07-decision-register.md` 的 D 编号建映射（ADR 记“为什么/备选/后果”，D 编号是治理入口）。
- 状态：`proposed` / `accepted` / `superseded`。未验证的技术决策标 `proposed`，不得写成不可变约束（PRD §12）。
- 必须为 ADR 的三项（D-057）：ADR-001 三路共用业务服务层；ADR-002 Harness 自持 + Model Gateway；ADR-003 JMeter 按等级选引擎（不按组件混合执行）。
- 触发：新增/变更模块边界、数据格式、安全边界、依赖方向、第三方运行时或许可证结论时。

---

## 7. CI 门禁（目标）

- Windows + macOS 矩阵；Rust：fmt/clippy/test；前端：typecheck/lint/format/test/build:m0；契约生成检查；许可证登记检查（脚本）；真实桌面 smoke（Windows）。
- 现阶段以本地命令 + 真实证据为准；CI 落地在工程阶段补齐（D-049/D-062）。

---

## 8. 来源

`docs/governance/03-delivery-governance.md`、`07-decision-register.md`、`docs/governance/01-architecture-baseline.md`、`05-visual-style-baseline.md`、`docs/HANDOFF.md`、`docs/proposals/2026-12-22-{roadmap-and-risk-design,prd-v02-and-tdd-v01-review,tdd-v02-scope-and-architecture-refinement}.md`。
