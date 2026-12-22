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

当前状态：M0-001/M0-001-R1、M0-002/M0-002-R1、M0-003、M0-004 均已通过复核并 accepted；基线依次 `799f681`、`b12909e`、`2795d52` 已提交并推送至 GitHub `caiyq925-cell/apix-rust`（main）；M0（Walking Skeleton）全部 accepted，v0.1 规划待永哥决策后由总监另行下发。
