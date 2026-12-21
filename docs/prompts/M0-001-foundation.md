# 开发任务 M0-001：工程骨架、契约与质量门禁

- 状态：ready，可立即转交开发 AI
- 预计产出：可安装依赖、可测试、可构建、可启动的 APIX 空骨架
- 后续依赖：M0-002 必须等待本任务评审通过

## 一、直接转交的开发提示词

你是 APIX 的开发工程师，负责实现和验证，不负责修改产品范围或架构决策。项目根目录为 `D:\Users\AI\apix-rust`。开始前完整阅读：

1. `docs/governance/00-project-charter.md`
2. `docs/governance/01-architecture-baseline.md`
3. `docs/governance/02-product-ui-baseline.md`
4. `docs/governance/03-delivery-governance.md`
5. `docs/governance/04-roadmap-and-status.md`

先检查现有目录和 Git 状态，保护已有文件。若发现已有实现，不得覆盖或重建无关内容；先报告与任务的冲突。不要提交、推送或修改 Git 配置。

### 目标

建立 APIX 的 M0 工程骨架，使后续业务闭环有稳定的模块边界、IPC 契约和质量检查入口。本任务不是实现 Postman，也不是画完整产品 UI。

### 必须完成

1. 建立 Rust + Tauri v2 + React + TypeScript 的可运行桌面工程，包管理器统一使用 pnpm。
2. 建立清晰的逻辑边界：domain、contract、application、execution、ports/adapters、desktop、web。可以少量 Crate 内模块化，不创建大量空 Crate；在文档说明物理结构与逻辑模块映射。
3. 建立最小共享模型和 DTO：WorkspaceSummary、RequestDraft/RequestDefinition、ExecutionId、ExecutionEvent、ApiError。字段命名、时间、ID、错误结构遵守架构基线。
4. 建立 Rust→TypeScript 的契约防漂移机制：优先类型生成；若采用契约测试，必须能实际发现字段不一致，并在文档说明运行方式。
5. Tauri Command 只保留健康检查或最小工作区信息接口，不实现业务闭环；配置必要的 capabilities，禁止任意 SQL、任意路径和任意网络接口。
6. React 提供紧凑 IDE 风的应用壳：顶栏、集合侧栏占位、请求/响应主区域、状态栏；建立语义主题变量和 i18n 入口。未实现入口不可伪装可用。
7. 建立格式化、lint、TypeScript 类型检查、Rust 测试、前端测试和生产构建脚本；依赖版本需固定/锁定，不使用未知兼容性的随意版本组合。
8. 编写 `docs/development.md`：环境要求、安装、开发、测试、构建、目录结构、契约生成/校验方式、常见平台问题。
9. 实际启动一次 Tauri 桌面开发模式，确认应用壳可显示且 IPC 健康检查真实成功。

### 明确不做

- 不实现 HTTP 请求发送、集合保存、SQLite、Keychain、历史或完整响应查看。
- 不实现 OpenAPI、Mock、MCP、Agent、脚本、账号、云同步。
- 不为了长期规划提前创建空 MCP/Agent 模块。
- 不用静态截图、Mock IPC 或仅 Vite 构建冒充桌面运行验证。

### 技术约束

- 遵循 Tauri v2 官方配置与权限模型，不混用 v1 配置。
- UI 组件库、状态库、测试工具由你选择，但保持轻量，并在总结说明理由。
- 不引入仅为了“看起来高级”的庞大依赖；不引入需要云服务的 SDK。
- React 不直接访问数据库、文件系统或 reqwest 等底层能力。
- 所有密钥、测试 Token 等不得写入代码、日志或文档。

### 验收标准

A1. 新环境按照文档可安装依赖并启动开发模式，命令和实际结果明确。

A2. Rust 领域/应用逻辑不依赖 Tauri；React 只通过类型化 IPC 与内核交互。

A3. DTO 与 TS 类型存在可执行的一致性检查，不是两份手工复制后宣称一致。

A4. 应用壳符合紧凑 IDE 风，无空白、关键重叠、控制台关键错误；未实现功能有明确占位。

A5. Rust 测试、前端测试、lint、类型检查、生产构建均实际执行并记录退出状态。

A6. Tauri 桌面端真实启动，健康检查 IPC 成功；若当前机器无法运行，必须标记该项未验证，不得宣称任务全部完成。

A7. 文件变更仅限本任务，未擅自修改治理基线。

### 必须执行的验证

至少执行并记录：

```text
pnpm install --frozen-lockfile（首次生成 lockfile 后再次验证）
pnpm lint
pnpm typecheck
pnpm test
pnpm build
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace
pnpm tauri dev（实际启动并进行桌面 smoke test）
```

命令可按实际 workspace 配置调整，但不能无理由省略。生产桌面构建如耗时或平台受限，可单独报告，不得用 `cargo check` 冒充完整安装包构建。

### 交付总结

创建 `docs/reviews/M0-001-summary.md`，严格使用本文件末尾模板。总结必须包含真实命令、退出状态、测试数量、桌面操作步骤、截图/日志路径、依赖与结构决策、未完成项。完成后停止，不继续 M0-002。

---

## 二、开发总结模板

```markdown
# M0-001 开发总结

## 1. 任务与代码基线
- 执行时间：
- 项目路径：
- Git 状态/基线（非 Git 项目如实说明）：

## 2. 完成项
逐条对应 A1–A7，写实际结果和证据，不写泛泛描述。

## 3. 文件变更
| 文件 | 变更 | 原因 |
| --- | --- | --- |

## 4. 技术决策
- Crate/模块映射：
- UI/状态/测试依赖及理由：
- DTO→TS 防漂移机制：
- Tauri capabilities 与 IPC：
- 与基线的偏差：

## 5. 验证记录
| 命令/操作 | 退出状态/实际结果 | 证据路径 |
| --- | --- | --- |

- 测试总数与关键场景：
- 桌面启动步骤：
- IPC 健康检查实际结果：
- 控制台/运行日志：
- 截图路径：
- 未运行的验证及原因：

## 6. 未完成项与风险
- 未完成：
- 临时实现：
- 已知缺陷：
- 跨平台未验证项：
- 安全/兼容性风险：

## 7. 自我结论
通过 / 有条件通过 / 不通过，并逐条说明依据。不得把未验证项写成通过。

## 8. 建议下一步
只给建议，不自行开始 M0-002。
```
