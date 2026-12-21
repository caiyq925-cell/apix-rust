# M0-002 总监评审

- 日期：2026-12-21
- 基线：`f660c88f6395f14d2843c358fa85731efc1625e6`
- 对象：M0-002 总结、实际源码、独立门禁复跑、桌面 smoke JSON 与截图
- 结论：**有条件通过，主体保留；M0-003 暂不解锁**
- 返工：M0-002-R1

## 1. 总评

核心架构方向和大部分实现符合任务：统一 Application、端口适配器、YAML 真相源、SQLite/Blob 分层、真实流式与取消、单 tag 事件、u64 字符串、UTC 时间、Domain/DTO 转换均有实质实现，不是空壳或静态演示。

但开发自检“B1–B10 全部通过”过于乐观。总监在代码和已提交证据中发现三项 P1：B2 的真实冲突缺失、执行早期取消竞态、未提交草稿保存竞态；另有明确的 P2 状态标签样式缺陷。不能用 55/55 Rust、21/21 前端或 smoke 全 PASS 代替这些场景。

## 2. B1–B10 判定

| 标准 | 判定 | 审核意见 |
| --- | --- | --- |
| B1 YAML 重载/删除 SQLite | 通过 | 逐请求 YAML、重启加载和删除数据库证据充分。 |
| B2 过期 revision 拒绝并显示冲突 | **未通过** | 后端冲突与 jsdom 测试有，但真实桌面未制造过期 revision；原验收要求未完整满足。 |
| B3 统一应用层/薄 Command | 通过 | React→client→8 个薄 Command→Application→ports 边界清楚。 |
| B4 HTTP/流式/异常/取消覆盖 | 基本通过，需补 UI 早取消 | 内核测试覆盖连接中与下载中；桌面只验证下载中，且存在 ID 尚未返回窗口。 |
| B5 有界预览/区间正文 | 通过 | 64KiB 预览、16KiB 单事件、2MiB Blob 分页和数据库体积均有断言。 |
| B6 取消终态与重复取消 | 有条件通过 | 内核真实取消有效；前端异步窗口需修复和桌面验证。 |
| B7 WAL/迁移/分页/状态/Blob | 通过 | 实现和集成测试覆盖四类状态、游标、脱敏及正文引用。 |
| B8 桌面闭环与双尺寸 | **未通过** | 主体流程真实，但冲突未演示，800×600 中文失败状态标签不可读。 |
| B9 验证记录与限制披露 | 部分通过 | 证据丰富，但“无关键布局故障”与截图不符；需补 smoke 可读性断言。 |
| B10 四项契约与 Command 测试 | 通过 | DecimalU64、单 tag、UtcTimestamp、显式转换和契约测试真实存在。 |

## 3. P1 问题

### P1-001：真实桌面过期 revision 冲突未验证

- 位置：`src/App.tsx` 保存流程与 workspace 冲突路径。
- 证据：开发总结第 B2、B8、B9 明确承认未在真实桌面制造冲突。
- 要求：保存草稿 A 后保持其 `baseRevision`，通过第二次真实保存推进同一请求 revision，再保存 A；必须出现冲突、保留 Dirty/草稿，且重新加载前文件内容等于第二次保存值。点击“重新加载最新版本”需有二次确认或保留草稿副本，不能直接无提示丢弃未保存内容。

### P1-002：execute 返回前的 executionId 窗口使取消不可用，并有跨执行串流风险

- 位置：`src/App.tsx` `handleExecute`、`handleCancel`，`src/workbench.ts` `applyExecutionEvent`。
- 证据：点击发送先设置空 ID 的 running；事件可先到并设置 ID，随后 execute Promise resolve 时 `handleExecute` 无条件把执行置为 terminal；此时 UI 已回到发送态，无法取消仍在下载的任务。连续发送还可能让旧执行事件进入新执行状态，reducer 不检查 active executionId。
- 要求：定义清晰的启动握手、活动执行身份与过期事件策略；不能靠延迟/假设 IPC 顺序掩盖。补“Started 先达、execute 后返回”“终态先到、Promise 后 resolve”“旧执行迟到事件”“取消请求先于 Started”测试；在真实桌面用 `/hang-headers` 和慢流验证连接/响应头等待与下载中取消。

### P1-003：未提交草稿的保存竞态可能覆盖用户新输入

- 位置：`src/App.tsx` `handleSave`。
- 证据：保存请求携带旧 draft，用户等待期间仍可编辑；返回后 `setDraft(draftFromDefinition(saved))` 和 `setDirty(false)` 无条件覆盖新输入。`workspaceOpen` 或加载请求等异步返回也存在旧响应覆盖新选择的风险。
- 要求：保存期间冻结该草稿编辑，或基于 draftVersion 仅提交无新编辑的结果；新输入不得被旧保存响应清除。并发加载/工作区刷新同样需避免旧响应覆盖新选择，并补对应测试。

## 4. P2 问题

### P2-001：失败状态标签红底红字，实际不可读

- 位置：`src/styles.css` `.status-led` 与 `.status-chip.status-failed`。
- 机制：`.status-led` 提供红色 background，`.status-chip.status-failed` 以更高 specificity 将文字也设为 danger，形成红底红字。
- 证据：`docs/reviews/evidence/M0-002-compact-800x600-dark-zh.png` 中失败标签呈实心红块。现有 smoke 只查存在/边界，没查颜色对比。
- 要求：最小修复状态样式；新增桌面断言，失败 chip 的文本 color 与 backgroundColor 不得相同，且可见文本不是空值；重新截取 800×600 中文和英文失败状态。

### P2-002：测试工作区及 smoke 证据含固定测试 Authorization

- 证据：`M0-002-workspace-yaml-snapshot.txt` 与 smoke JSON 中有 `Bearer smoke-secret`，属于本地字面量而非真实凭据。
- 要求：R1 的 smoke 不再把 Authorization/敏感 query 明文写入仓库证据；证据序列化前脱敏，同时保留“历史与日志已脱敏”的独立负例。不要改动用户已有 app-data 工作区，新增测试使用独立工作区/测试配置。

## 5. 环境处置评审

- `src/design-concepts`/`src/design-main.tsx` 的具体排除可临时接受，应用源码仍在 typecheck/lint/format 范围；本任务未修改他人原型的声明与 Git 状态一致。
- **不可接受把 `vite.config.ts` 中对 `design-demos` 的构建入口带入 M0-002 提交**。该变更不属于本任务且让生产构建额外打包原型。R1 应通过独立 M0 构建配置或在明确归属后隔离，不得擅自删除/回滚他人文件。提交时由总监只选择 M0 所属变更。
- 临时 1421 smoke 配置可接受，仓库 Tauri 配置保持 1420；R1 仍需说明端口与测试工作区隔离。

## 6. 独立复跑

- `pnpm format:check` 连续两次 exit 0；`pnpm lint` 连续两次 exit 0。
- `pnpm typecheck` exit 0，Rust/TS 契约 current。
- `pnpm test` exit 0，3 文件 21/21。
- `pnpm build` exit 0；包含非本任务的 design 入口，见环境处置。
- `cargo +stable-x86_64-pc-windows-msvc test --workspace` exit 0，实际输出 11+14+24+6=55/55。
- 此前组合 MSVC fmt/clippy/test/check exit 0；本轮直接 MSVC 测试进一步核实计数。
- smoke JSON 程序复核：save 79/79、verify 55/55、compact 147/147，状态均 PASS；这不能覆盖未测试的冲突、早取消和颜色可读性。

## 7. 不纳入 R1 的延期项

macOS/Linux、安装包、自动更新、完整事件重放/运行中重连、全量历史正文翻页 UI、多进程 OS 文件锁、完整 HTTPS/TLS、多标签、变量/Keychain/OpenAPI/MCP/Agent 均不借本返工扩大范围。多进程文件锁、崩溃恢复、跨平台与 HTTPS 进入 M0-003 计划。
