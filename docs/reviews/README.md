# 开发总结与评审记录

本目录保存开发 AI 提交的任务总结和总监评审结论。

## 文件命名

- 开发总结：`<TASK-ID>-summary.md`
- 总监评审：`<TASK-ID>-review.md`
- 返工总结：`<TASK-ID>-rework-<序号>-summary.md`

## 提交流程

1. 开发 AI 完成任务和验证后写入总结。
2. 用户将总结全文及必要证据转交总监。
3. 总监依据 `docs/governance/03-delivery-governance.md` 评审。
4. 未通过时按问题清单返工，不直接开始新范围。

当前状态：M0-001/M0-001-R1、M0-002/M0-002-R1 与 M0-003 均已通过复核并 accepted；M0-002/R1 基线已提交（`799f681`），M0-003 基线已提交（`b12909e`）；M0-004 已解锁并为 `ready`，提示词 `docs/prompts/M0-004-visual-migration-and-toast.md` 待用户转交开发 AI（合并 05 视觉全量迁移、D-012 三项决策、D-013 统一 Toast/06、R-015 与 `M0-003-review.md` §6 非阻塞项），待开发提交 `docs/reviews/M0-004-summary.md`。
