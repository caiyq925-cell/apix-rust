# 返工任务 M0-001-R1：格式门禁与最小窗口证据

- 前置：已完成 M0-001，总监评审为有条件通过
- 范围：只修复评审项，不进入 M0-002
- 目标：让质量门禁在当前项目根目录稳定、可重复通过，并补齐声明的最小窗口验证

## 直接转交开发 AI 的提示词

你是 APIX 的开发工程师。项目根目录为 `D:\Users\AI\apix-rust`。请阅读：

1. `docs/reviews/M0-001-review.md`
2. `docs/reviews/M0-001-summary.md`
3. `docs/governance/03-delivery-governance.md`

本任务只处理 M0-001 评审问题，不得实现工作区、HTTP、SQLite、历史或 M0-002 的任何功能。不要修改治理基线，不要提交或推送代码。

### R1-1：修复格式检查范围（P1）

总监独立复跑发现 `pnpm format:check` exit 1，因为 Biome 扫描了 `.box-agent/artifact-metadata/files/` 下的宿主运行时 JSON。业务源码不是本次报错对象。

要求：

- 修正 Biome 的扫描范围，排除 `.box-agent/`、`.box-agent-scratch/` 等宿主运行时目录，同时继续检查项目源码、配置和适用的文档。
- 不得格式化、修改或删除 `.box-agent/` 内文件来消除错误。
- 不得通过关闭整个 formatter/linter、排除全部 JSON 或排除 `src/` 来规避。
- 检查 `.gitignore`，按项目实际补充宿主运行时目录忽略，避免误提交；保留 `docs/reviews/evidence/` 审核证据。
- 连续两次运行 `pnpm format:check`，均必须 exit 0。
- 再运行 `pnpm lint`，证明 lint 也没有误扫或隐藏项目文件；如有真实源码问题，按原规则修复并说明。

### R1-2：补最小窗口桌面验证（P2）

当前只验证了 1080×740。请实际启动 Tauri 桌面端，在配置声明的 800×600 CSS 像素最小窗口验证：

- 深色主题下中文和英文均无页面横向/纵向异常溢出。
- 顶栏、侧栏、请求区、响应区和状态栏无关键裁切、重叠、乱码或不可达控件。
- 禁用功能仍明确不可用，真实 `health_check` IPC 成功。
- 至少保留一张 800×600 实际 WebView 截图和结构化 smoke 日志。
- 若发现真实布局问题，做最小修复后重新验证；不得仅改截图尺寸或浏览器模拟代替原生桌面。
- 不需要补 macOS/Linux 或安装包，这些仍属后续范围。

### R1-3：契约风险登记，不提前重构

阅读评审中的 P2-002。不要在本返工中大改 DTO，但请在 `docs/development.md` 或 M0-002 技术注意事项中明确：

- 长期 sequence/duration 的整数范围与线格式需重新冻结。
- 事件类型和 payload 必须单一判别或保证一致。
- 时间字段需要统一类型/校验。
- domain 与 contract 的转换边界需在 M0-002 明确。

### 回归验证

修复后实际执行并记录：

```text
pnpm format:check
pnpm lint
pnpm typecheck
pnpm test
pnpm build
cargo fmt --check
cargo clippy --all-targets -- -D warnings
cargo test --workspace
cargo check --workspace
pnpm tauri dev（800×600 桌面 smoke）
```

不得跳过失败项，不得把开发总结中的旧结果当成本轮新结果。

### 交付

创建 `docs/reviews/M0-001-R1-summary.md`，包含：

1. P1-001、P2-001 的逐项修复与证据。
2. 修改文件清单。
3. 本轮命令和真实退出状态。
4. 800×600 原生桌面操作、截图和日志路径。
5. 是否修改 `.box-agent/`（预期为否）。
6. P2-002 契约注意事项的记录位置。
7. 未完成项与自我结论。

完成后停止，不开始 M0-002，等待总监复核。
