# 返工任务 M0-002-R1：冲突、执行竞态与状态可读性

- 前置：M0-002 总监评审为有条件通过
- 范围：仅修复 `docs/reviews/M0-002-review.md` 的 P1/P2，保持既有架构与功能范围
- 禁止：进入 M0-003、v0.1 新功能或扩大重构

## 直接转交开发 AI 的提示词

你是 APIX 开发工程师。项目根目录 `D:\Users\AI\apix-rust`。先读：

1. `docs/reviews/M0-002-review.md`
2. `docs/reviews/M0-002-summary.md`
3. `docs/prompts/M0-002-walking-skeleton.md`
4. 当前实际源码与 Git 状态

基线为 M0-001 commit `f660c88`，当前 M0-002 尚未提交。不得提交/推送，不得覆盖、删除或格式化他人 `design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`。本任务只修复评审问题。

### R1-1：真实桌面保存冲突与草稿保护（P1）

实现并验证：

- 草稿 A 加载已有请求后，通过第二次真实保存推进 revision；再保存 A，后端拒绝过期 baseRevision，文件仍是第二次保存的内容。
- 原生 WebView 中显示 SAVE_CONFLICT，Dirty 和 A 的内容不丢；未重新加载前 YAML 字节不被 A 覆盖。
- 点击“重新加载最新版本”不能直接无提示丢弃 A：弹出确认，或提供保留草稿副本的明确选择。M0 可选简单确认，不扩展 merge 编辑器。
- 保留后端并发负例，增加真实桌面冲突日志、截图与 YAML 前后证据。

### R1-2：执行启动握手与早期取消（P1）

当前 `handleExecute` 在 Promise resolve 时无条件合并 executionId；Started 可能先达、终态可能先到，导致仍运行任务被 UI 误判完成。修复时冻结明确规则，不允许靠 sleep：

- 同一时刻一个活动执行上下文；启动 handshake 完成前不接受其他 Send。
- 所有事件关联当前 executionId，旧执行迟到事件不得污染新执行。
- Started 先于 execute 返回、execute 先于 Started、终态先于 Promise resolve、取消请求先于 Started，都有确定状态转换。
- 在首个 Started（携带 ID）到达后，等待响应头期间应可取消；不能等下载开始才可取消。
- 取消状态只在真实取消结果/终态下转换；重复取消与已完成取消保持确定性。
- 如修改 client handshake，补 client 与 App 的时序契约测试，不只测试理想顺序。
- 真实桌面 `/hang-headers` 验证等待响应头取消，`/stall-body` 验证下载中取消并保留部分正文；结构化日志记录真实 executionId、requested 和 cancelled。

### R1-3：异步保存/加载不得覆盖新草稿（P1）

- `handleSave` 等待期间，用户新输入不得被旧响应覆盖或错误清除 Dirty。可冻结该草稿编辑，或用 draftVersion 只接受无新编辑的结果。
- `workspaceOpen` 保存后刷新、`requestLoad` 选择请求等异步返回，不得把旧选择覆盖到新请求/新选择上；使用请求序号/活动身份或等效保护。
- 添加至少两个回归测试：保存中编辑；慢加载 A 后快速选择 B。测试必须证明旧响应不覆盖新状态。

### R1-4：失败状态可读性与 smoke 证据（P2）

- 修复 `.status-led` / `.status-chip.status-failed` 的样式冲突，保持紧凑 IDE 风，不通过删除状态颜色或隐藏标签规避。
- 增加真实 WebView 断言：失败 chip 的 `color !== backgroundColor`，文本非空，且截图可读；800×600 中文和英文各保留一张失败状态截图。
- 新增/更新测试证据前脱敏：不再把 Authorization 或敏感 query 明文写入仓库中的 smoke JSON/YAML 快照。保留单独测试证明历史/日志脱敏。
- 新 smoke 使用独立测试工作区/临时 Tauri 配置，不读取或清理用户已有 app-data 工作区；端口不干扰 1420 的并发会话。

### R1-5：构建边界

- 不得把 `vite.config.ts` 中他人新增的 design-demos 构建入口视为 M0-002 成果。
- 不擅自回滚该文件；用独立 M0 构建/类型检查配置或明确归属后的最小隔离，证明 APIX 主应用可以独立 typecheck/build，且不依赖原型文件存在。
- 继续保持 `src/` 应用源码的 fmt/lint/typecheck；不要扩大排除范围。

### 必做验证

1. 原有全部 Rust/前端门禁，测试数不得因删除旧测试而“增长”。
2. 新增保存竞态、加载竞态、执行 handshake/早取消/迟到事件/终态先达测试。
3. 真实桌面：过期冲突、确认/保留草稿、hang-headers 取消、stall-body 取消、失败 chip 颜色、800×600 中英文；保存结构化日志和截图。
4. 独立 APIX 主应用 typecheck/build，报告实际命令与产物，不包含 design-demos。
5. 更新开发文档的启动握手、冲突处理、证据脱敏和已关闭限制。

### 交付

创建 `docs/reviews/M0-002-R1-summary.md`：

- 逐项回应 P1-001/002/003、P2-001/002 与环境处置。
- 列出修改文件、状态机规则、测试命令与退出状态、测试新增/总数。
- 真实桌面步骤、executionId/revision 证据、截图和日志路径。
- 主应用独立构建证据。
- 未完成项与自我结论。

完成后停止，不进入 M0-003，等待总监复核。
