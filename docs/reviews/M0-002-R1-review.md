# M0-002-R1 总监复核

- 日期：2026-12-21
- 基线：`f660c88f6395f14d2843c358fa85731efc1625e6`（M0-001 accepted）；M0-002/R1 仍未提交
- 对象：`docs/reviews/M0-002-R1-summary.md`、R1 源码与测试、`docs/reviews/evidence/M0-002-R1-*` 证据、独立门禁复跑、工作区清理与边界核对
- 结论：**通过**
- 后续状态：M0-002 与 M0-002-R1 转 `accepted`；M0-003 解锁，但仍须总监另行设计下发，不自动开工

## 1. 总评

R1 逐项完成了 `M0-002-review.md` 的 P1-001/P1-002/P1-003、P2-001/P2-002 与环境处置，没有夹带新功能、没有修改 Rust 业务代码/`src/contract/client.ts`/`src-tauri/tauri.conf.json`/`vite.config.ts` 或他人原型文件。真实桌面冲突、`/hang-headers` 早取消、`/stall-body` 下载中取消、失败 chip 可读性都有结构化 JSON 与截图，且我在本机独立复跑了全部前端与 Rust 门禁、独立主应用构建与证据/清理核对，结果与总结一致。

## 2. P1 / P2 逐项判定

| 编号 | 判定 | 复核依据 |
| --- | --- | --- |
| P1-001 真实桌面过期 revision 冲突 | **通过** | `M0-002-R1-smoke-conflict.json` 48/48 PASS、0 failed：种子 rev-c1fe… → 首次真实保存 rev-d84a… → 第二次真实保存 rev-2258…（磁盘 body/url 同步更新）→ 旧 baseRevision 草稿 A 保存返回 `SAVE_CONFLICT`、`currentRevision=rev-2258…`、拒绝前后文件字节一致；确认框期间草稿/文件不变，“保留草稿”关闭确认框且不重载、草稿与 Dirty 保留，“确认重新加载”后加载第二次保存内容并清除 Dirty。3 张截图（banner/确认框/重载后）与 5 份脱敏 YAML 快照、3 条 saveLog 吻合。`App.tsx` 冲突路径保留草稿/Dirty，重新加载必须经 `alertdialog` 确认。Rust 侧过期 revision 与并发仅一胜者负例仍在且 55/55 通过。 |
| P1-002 执行握手与早取消 | **通过** | `workbench.ts` 冻结单活动上下文（`runId`）、`executionId` 首事件/返回值绑定、`handshake` gate、`sequence<=lastSequence` 与终态后忽略、`cancelRequested` 只记意图、`cancelling` 仅由真实 `requested/alreadyRequested` 驱动、`alreadyFinished` 不伪造终态；`App.tsx` 以 `executionRef` + `runId` 合流 Promise/Channel 事件，`canAcceptNewExecution` 要求终态且 settled。前端新增 11 项测试覆盖 Started 先达/execute 先达/终态先到/取消先于 Started/旧回调与错误 executionId/重复取消。真实桌面 `M0-002-R1-smoke-exec.json` 29/29 PASS：`/hang-headers` 等响应头期间取消按钮可用、无元数据、`requested→cancelled`、重复取消 `alreadyFinished`；取消后新执行 `staleIdsSeen=[]`、`/ok` 200/40 字节；`/stall-body` 保留 `partial-chunk\n` 预览（29ms/14 字节）；结构化日志带真实 executionId。 |
| P1-003 异步保存/加载竞态 | **通过** | `handleSave` 以 `draftContextRef`+`draftContentVersionRef` 判定：保存中继续编辑时只推进 `id/baseRevision`、保留新输入与 Dirty，`savingRef` 阻止并发保存；`request_load` 用 `loadSeqRef` 丢弃过期响应；工作区刷新用 `workspaceSeqRef`；新建/切请求同步递增序号与上下文。回归测试 `keeps edits made while a save is pending and advances baseRevision for the next save`、`ignores a slow request load that resolves after a newer selection` 均真实执行并通过（覆盖后续保存使用 rev-2 与旧响应不覆盖 B、B 保存用 req-2/rev-b）。 |
| P2-001 失败状态可读性 | **通过** | `styles.css` 将红色背景限定在 `.status-led.status-failed`，`.status-chip.status-failed/transportFailed/httpError` 仅保留 danger 前景与边框、继承 `--surface-muted`，未删除状态色或隐藏标签。`M0-002-R1-smoke-compact.json` 59/59 PASS：原生窗口 1000×750 物理像素 @DPR 1.25（CJK 800×600 CSS）下中英文失败 chip 均 `color #e2857f` / `background #111923` / `backgroundImage none` / 对比度 6.65:1 / 文本非空（失败/Failed）/ 在视口内，历史 chip（传输失败/Transport failed）同色非空，无溢出无重叠。目视 2 张 800×600 截图确认可读。 |
| P2-002 证据脱敏与工作区隔离 | **通过** | 三份 R1 smoke JSON 均有 `redaction.appliedBeforeWrite=true`；扫描 `docs/reviews/evidence/` 无 `smoke-secret`/`r1-live`/`r1-query`/`Bearer <明文>`/`token=…` 明文（仅 `Bearer [REDACTED]`），旧 `M0-002-workspace-yaml-snapshot.txt` 也已原地脱敏。独立负例 `history_pagination_validation_and_redaction_hold_end_to_end`、`redaction_strips_credentials_and_secret_headers_but_keeps_structure` 存在且通过。新 smoke 使用 `dev.apix.desktop.r1smoke`/`r1smoke2` 独立标识符与 1422/8788/9334，仓库 `tauri.conf.json` 仍为 `dev.apix.desktop` + 1420。 |
| 环境处置 / 构建边界 | **通过** | 新增 `vite.m0.config.ts`（仅 `index.html` 主入口，outDir `dist-m0/`）与 `tsconfig.m0.json`（显式主应用/测试文件，不依赖 `src/design-*`），`package.json` 增加 `typecheck:m0`/`build:m0`，`.gitignore` 增加 `/dist-m0/`，`biome.json` 仅增加 `!dist-m0`，未扩大 `src/` 应用源码排除。`vite.config.ts` 中他人 design-demos 入口未被 R1 修改（文件 mtime 17:58 仍属并发会话）。原位与隔离副本构建日志与我的复跑一致。 |

## 3. 独立复跑（2026-12-21 晚，本机）

| 命令 | 退出 | 结果 |
| --- | --- | --- |
| `pnpm format:check` | 0 | Checked 28 files，No fixes |
| `pnpm lint` | 0 | Checked 29 files，No fixes |
| `pnpm typecheck` | 0 | 契约 current + tsc 通过 |
| `pnpm typecheck:m0` | 0 | 独立主应用 tsc 通过 |
| `pnpm test` | 0 | 3 文件 32/32（client 6、workbench 9、App 17），旧 21 项保留 + 新增 11 |
| `pnpm build:m0` | 0 | 35 modules；仅 `dist-m0/index.html`、`assets/main-BvZIH2DP.js`、`assets/main-CBZbaBIN.css`（与证据哈希一致，无 design 入口）；复核后已由总监删除该产物 |
| `cargo +stable-x86_64-pc-windows-msvc fmt --all --check` | 0 | 无差异 |
| `cargo +stable-x86_64-pc-windows-msvc clippy --workspace --all-targets -- -D warnings` | 0 | 零告警 |
| `cargo +stable-x86_64-pc-windows-msvc test --workspace` | 0 | 55/55（adapters 11+14、core 24、desktop 6） |

证据核对：三份 smoke JSON `checks` 计数 48/29/59，`pass:false` 均为 0；7 张截图逐张目视检查；R1 源码 mtime 与范围核对显示 Rust 源码、`src/contract/client.ts`、`src-tauri/tauri.conf.json`、`vite.config.ts` 在本轮未被修改。真实桌面 smoke 依据归档 JSON/截图/日志复核，未重跑（临时脚本已按清理要求删除，属预期）。

## 4. 清理与边界核对

- `.box-agent-scratch/` 中 R1 临时脚本（`m0-002-r1-smoke.mjs`、`tauri.r1*.conf.json`、`run-tauri-r1*.bat` 等）已清理；仅余 R1 之前 M0-002 旧会话遗留（`m0-002-smoke.mjs` 等，位于已忽略目录，不进仓库）。
- `dist-m0/` 与 `%TEMP%\apix-m0-isolated-r1` 不存在；`8788/1422/9334` 无监听；无 `apix-desktop`/`apix-test-server` 残留进程。
- `git status` 中归属未定文件（`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`vite.config.ts` 的 9 行 design 入口、总监记忆 `.workbuddy/`）未被 R1 触碰；提交基线时必须逐项排除。

## 5. 非阻塞观察（P2，登记待后续处理，不影响本次验收）

1. **截图侧栏仍显示截断的合成敏感参数**：`hang-headers`/`stall-body` 截图左侧请求列表仍可见 `…/echo?token=r1…`（合成字面量被 CSS 截断，仅露出 `r1`，JSON/YAML 已无明文）。建议 M0-003 重新取证时统一改用无敏感参数的种子 URL。
2. **冲突确认框缺少键盘关闭与焦点管理**：当前是内联 `role="alertdialog"` 横幅，未实现 Escape 关闭/初始焦点/焦点返回，与产品/UI 基线 §6 的弹窗要求有差距；M0-003 补键盘回归。
3. **保存失败的过期错误未按草稿上下文过滤**：`handleSave` 的 `catch` 未检查 `draftContextRef`，若保存 A 期间切到 B 且 A 失败，错误横幅可能显示在 B 上（不覆盖 B 草稿或文件，B 自身保存会清除）。建议后续按 context/seq 丢弃过期保存错误。
4. **`cancelling` 中间帧在高速取消下不渲染**：总结已如实披露（`cancellingUiNotRendered`），状态机允许 `running→cancelled` 直接终态，`cancelling` 转换已由单元测试覆盖；不视为缺陷，但需在后续 UI 状态说明中保留该事实。
5. **`loadInitialWorkspace` 的 `finally` 未按 `workspaceSeqRef` 守卫**：过期刷新可能提前清除 loading 指示，属轻微显示抖动，非数据问题。

## 6. 结论

**通过。** P1-001/P1-002/P1-003、P2-001、P2-002 与环境处置全部满足复核要求；M0-002 与 M0-002-R1 标记 `accepted`，解锁 M0-003（待总监另行设计下发）。M0-002/R1 基线提交由用户明确要求后再执行，提交时只选择 M0 所属文件/hunk，证据目录中的 `*.log` 被全局 gitignore 忽略，需显式 `git add -f` 或决定取舍。
