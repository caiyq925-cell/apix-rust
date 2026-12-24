# APIX 项目治理入口

> 新接手的 AI 先读 `docs/HANDOFF.md`，再按以下顺序核对当前基线。

## 阅读顺序

1. `00-project-charter.md`：产品定位、版本边界和已确认决策。
2. `01-architecture-baseline.md`：模块、数据、执行、IPC、安全基线。
3. `02-product-ui-baseline.md`：产品交互和 UI 验收要求。
4. `03-delivery-governance.md`：开发分工、总结、评审与门禁。
5. `04-roadmap-and-status.md`：任务依赖、实际状态和风险。
6. `05-visual-style-baseline.md`：**唯一视觉样式基线**；**当前生效为 §14 v3.0「Route A 精密工业极客风」re-baseline（2026-12-22，取代 §1–§13 中冲突的配色/圆角/阴影/布局密度定义）**，含 Token（实现真相源 `src/tokens.css`）、组件规范、品牌 Header、布局密度、对比度与静态守护；所有新增页面、组件与样式调整必须先遵循 05 §14；`docs/governance/assets/` 中 v1.0 源文档仅作历史归档。
7. `06-notification-toast-design.md`：**通知与反馈设计（统一 Toast 方案，2026-12-21 决策 D-013）**——所有操作成功/错误/确认统一为右下角 Toast（成功绿色文字、错误红色文字），移除页面内提示条/弹框提示；含现状消息映射、生命周期、可访问性、验收清单（已在 M0-004 实现）。
8. `07-decision-register.md`：**决策登记表（D-014–D-063，2026-12-22 确认）**——D1–D50 的治理编号映射、锁定项（项目代号 API Studio / 显示名 apix-rust / v0.1 HTTP 优先 Win+macOS / macOS CI Runner 优先+发布前真实 Mac 验收 / Harness 自持 / MCP 共用 Core / 压测 Native+JMeter 分级+评估 k6 / YAML 内核+project.json / 插件预留 / 推进顺序）。
9. `08-task-execution-playbook.md`：**AI 任务执行协议（2026-12-24 起）**——S1/S2 子批次、首次开发预检、风险矩阵、可观察验收、V1/V2/V3/Rx 验证分级与停止条件；回写 `03` §10、`engineering/standards.md` §2.7/§3.5，新任务提示词统一用 `docs/prompts/_TEMPLATE.md`。
10. `license-inventory.md`：第三方组件许可证清单（未登记不得引入，D-050）。

## 关联文档（非治理基线，但为确认决策的落地材料）

- 产品需求：`docs/product/PRD.md`（产品需求基线 v1.0，长期全景；D-053）
- 技术设计：`docs/tdd/01`–`10`（TDD V0.2 目标设计 + 演进路径；D-061/D-063）
- 工程规范：`docs/engineering/standards.md`（工程实施规范 V1.0；D-058）
- 接口草案：`docs/tdd/drafts/`（ToolSpec/能力点、任务状态表+tool_operations、请求模型 v2 信封；D-059）
- 提案原文/依据：`docs/proposals/2026-12-22-*.md`（11 份提案 + 决策总表，保留作历史与依据）
- ADR：`docs/adr/ADR-001`（三路共用业务服务层）、`ADR-002`（自研 Harness + Model Gateway）、`ADR-003`（JMeter 按等级选引擎）

## 当前可转交任务

- `docs/prompts/M0-001-foundation.md`：已 accepted，包含 R1 复核关闭。
- `docs/prompts/M0-002-walking-skeleton.md`：R1 复核后随 M0-002 转 accepted。
- `docs/prompts/M0-002-R1-review-fixes.md`：已 accepted（复核记录 `docs/reviews/M0-002-R1-review.md`）。
- `docs/prompts/M0-003-hardening-and-acceptance.md`：已执行并通过复核（总结 `docs/reviews/M0-003-summary.md`、复核 `docs/reviews/M0-003-review.md`）；M0-003 转 accepted，基线 `b12909e` 已提交（含 05/06 治理文档与 9 张历史 PNG 脱敏）。
- `docs/prompts/M0-004-visual-migration-and-toast.md`：已执行并通过复核（总结 `docs/reviews/M0-004-summary.md`、复核 `docs/reviews/M0-004-review.md`）；M0-004 转 accepted，基线尚未提交（等永哥明确要求）。范围=05 视觉全量迁移 + D-012 三项决策 + D-013 统一 Toast（06）+ R-015 + 浅色主题真实桌面证据 + 裸值守护。
- **当前任务**：V0.1-011 导入导出已 R2 复核 accepted（基线 `dd77591`）；V0.1-012 工作台效率增强按 `08-task-execution-playbook.md` 拆 `S1/S2`：**S1 集合侧栏搜索/过滤已 accepted**（基线 `371f95a`，复核 `docs/reviews/V0.1-012-S1-review.md`），**S2 再拆 S2a/S2b：S2a 多标签/独立草稿/保存冲突/执行上下文隔离经 R1 复审 accepted**（基线 `2726c92`，最终复核 `docs/reviews/V0.1-012-S2a-R1-review.md`），**S2b 同 workspace 刷新确认/完整标签键盘/三尺寸矩阵与父任务最终 V3 已解锁**，提示词 `docs/prompts/V0.1-012-S2b-workspace-refresh-keyboard-v3.md` 待转交，首次开发先提交一页预检并等待确认；父任务仍 `in_development`。路线与状态以 `04-roadmap-and-status.md` 顶部为准。
- 视觉样式：所有后续任务必须遵循 `docs/governance/05-visual-style-baseline.md` **§14 v3.0 Route A 精密工业极客风** 与 `src/tokens.css`（深色冷炭黑/钛白/电光青、浅色冷中性+深青、2/4/6px 微倒角、1px 微光边界、无模糊阴影、无 9999px 胶囊、无紫色残留）；旧 `docs/design-system/`（已同步退役/指向 05 §14）、`design-demos/` 与历史 M0-004/Dracula 说明不得作为新 UI 依据。D-012 三项落地决策（48px 活动栏、原生 `<select>` 受控偏差、请求/响应分屏 Token 化）继续有效，布局已按 Route A 升级为一体化地址栏、数据网格、可拖拽分割条与响应面板标题栏（见 05 §14）。
- 通知反馈：统一 Toast 方案（2026-12-21，`06-notification-toast-design.md` / HANDOFF D-013）已在 M0-004 实现并验收——所有操作成功/异常提示与确认统一右下角 Toast，成功绿色文字、错误红色文字，移除页面内提示条与弹框提示。

## 评审材料

开发 AI 在 `docs/reviews/` 提交总结。用户将总结和必要证据转交总监后，总监更新评审、任务状态和风险，再下发返工或下一批目标。
