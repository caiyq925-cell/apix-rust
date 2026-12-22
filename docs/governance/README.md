# APIX 项目治理入口

> 新接手的 AI 先读 `docs/HANDOFF.md`，再按以下顺序核对当前基线。

## 阅读顺序

1. `00-project-charter.md`：产品定位、版本边界和已确认决策。
2. `01-architecture-baseline.md`：模块、数据、执行、IPC、安全基线。
3. `02-product-ui-baseline.md`：产品交互和 UI 验收要求。
4. `03-delivery-governance.md`：开发分工、总结、评审与门禁。
5. `04-roadmap-and-status.md`：任务依赖、实际状态和风险。
6. `05-visual-style-baseline.md`：**唯一视觉样式基线（方案 01 石墨工作台 v1.0）**，含 Token、组件状态、明暗主题、落地检查与现有设计/实现冲突清单；所有新增页面、组件与样式调整必须先遵循此文件（源文档与规范 Token CSS 位于 `docs/governance/assets/`）。
7. `06-notification-toast-design.md`：**通知与反馈设计（统一 Toast 方案，2026-12-21 决策 D-013）**——所有操作成功/错误/确认统一为右下角 Toast（成功绿色文字、错误红色文字），移除页面内提示条/弹框提示；含现状消息映射、生命周期、可访问性、验收清单，归 M0-004 实现（M0-003 不扩围）。

## 当前可转交任务

- `docs/prompts/M0-001-foundation.md`：已 accepted，包含 R1 复核关闭。
- `docs/prompts/M0-002-walking-skeleton.md`：R1 复核后随 M0-002 转 accepted。
- `docs/prompts/M0-002-R1-review-fixes.md`：已 accepted（复核记录 `docs/reviews/M0-002-R1-review.md`）。
- `docs/prompts/M0-003-hardening-and-acceptance.md`：已执行并通过复核（总结 `docs/reviews/M0-003-summary.md`、复核 `docs/reviews/M0-003-review.md`）；M0-003 转 accepted，基线 `b12909e` 已提交（含 05/06 治理文档与 9 张历史 PNG 脱敏）。
- `docs/prompts/M0-004-visual-migration-and-toast.md`：已执行并通过复核（总结 `docs/reviews/M0-004-summary.md`、复核 `docs/reviews/M0-004-review.md`）；M0-004 转 accepted，基线尚未提交（等永哥明确要求）。范围=05 视觉全量迁移 + D-012 三项决策 + D-013 统一 Toast（06）+ R-015 + 浅色主题真实桌面证据 + 裸值守护。
- **当前无进行中任务**：M0 四个里程碑全部 accepted；v0.1 规划待永哥决策后由总监另行设计下发，未下发前不得开工。
- 视觉样式：所有任务（含 M0-004 视觉迁移）必须遵循 `docs/governance/05-visual-style-baseline.md`；旧 `docs/design-system/`、`design-demos/` 与本基线冲突的内容不得作为实现依据。三项落地缺口已决策（2026-12-21，05 §11.4 / HANDOFF D-012：引入 48px 活动栏、方法选择保留原生 `<select>`、请求/响应分屏可保留但视觉按 05），归 M0-004 落地。
- 通知反馈：统一 Toast 方案（2026-12-21，`06-notification-toast-design.md` / HANDOFF D-013）已在 M0-004 实现并验收——所有操作成功/异常提示与确认统一右下角 Toast，成功绿色文字、错误红色文字，移除页面内提示条与弹框提示。

## 评审材料

开发 AI 在 `docs/reviews/` 提交总结。用户将总结和必要证据转交总监后，总监更新评审、任务状态和风险，再下发返工或下一批目标。
