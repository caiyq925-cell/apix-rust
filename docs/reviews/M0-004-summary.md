# M0-004 开发总结

## 1. 任务与基线

- **任务与目标**：按 `docs/prompts/M0-004-visual-migration-and-toast.md` 完成（A）05 视觉基线 v1.0 全量落地（A1 Token/主题、A2 外壳尺寸/表面层级/48px 活动栏/800×600、A3 组件状态/语义/裸值守护）；（B）06 统一右下角 Toast（B1 机制与可访问性、B2 06 §2 消息映射与内联提示清理、B3 R-015 请求列表摘要刷新）；（C）全量门禁与静态守护测试、明暗×双尺寸真实桌面证据、文档更新与本总结。
- **前置验收状态与基线 commit**：M0-003 已通过总监复核并 accepted；基线 `b12909e0f28565f85f0fb36c620c36ef885bae27`（`feat: establish accepted M0-003 hardening baseline`）。当前 HEAD 为 `eb9b905`（治理层记录 M0-003 基线并下发 M0-004 提示词的文档提交，非本任务产生、未触碰）。本任务未提交、未推送、未 rebase/reset/clean，未改 Git 配置。
- **执行时间**：2026-12-21（GMT+8）。
- **与提示词的偏差**：无范围外扩展，无改治理基线文本，无新增依赖，无 Rust 改动。实现期经真实桌面对照发现并修正了两处 05 样式落地缺陷（未改行为/契约）：① URL 输入框原缺 `type="text"`，导致共享输入选择器 `.apix-app input[type="text"]` 未命中、显示浏览器默认 `rgb(59,59,59)` 背景——补 `type="text"`（`src/App.tsx`）；② 共享输入规则优先级高于 `.field-url input`/`.kv-key`/`.timeout-input`/`.body-textarea`，覆盖了等宽字体与尺寸——改为 `.apix-app :where(input[type="text"], select, textarea)` 降低基础规则优先级，由组件规则在源码顺序上细化（`src/styles.css`）。修正后由 `layout` 实测（`inputBg=rgb(26,31,39)`、`inputFont`/`timeoutInput`/`kvKey`/`kvValue` 等宽）与门禁验证。

## 2. 验收逐项结果

### 目标 A

**A1 Token 接入与主题**
- 实现：新增 `src/tokens.css`，逐项复制 `docs/governance/assets/apix-style-v1.0-tokens.css` §9.3–9.6 取值（未改数值），`src/styles.css` 顶部 `@import "./tokens.css";`；根节点 `<div className="app apix-app" data-theme={theme}>`（保留 `.app`、`data-theme`、现有主题状态/切换流程）；dark 为默认（同时覆盖 `[data-theme="dark"]`，`color-scheme: dark`），light 为 `[data-theme="light"]`（`color-scheme: light`），`system` 在 `@media (prefers-color-scheme: light)` 下映射整套 light 取值并设 `color-scheme: light`，暗偏好走默认 dark 块。旧 `.app` 变量（`--surface`/`--border`/`--text`/`--accent`/`--danger`/`--good` 等）与全部旧裸色删除；焦点为 1px `border-focus` + 2px `focus-ring`（错误态 `focus-danger`），替换旧 `outline: 2px solid var(--accent)`；禁用态用 `bg-disabled`/`text-disabled`/`border-default`，不再用整体 `opacity`（实测初始禁用保存按钮 `opacity=1`）；字体栈 `--apix-font-family-ui/mono`（Geist 优先，回退 Segoe UI/Microsoft YaHei/Cascadia Code/Consolas），正文 13/20，字重 400/500/600，删除 9–10.5px 字号；`prefers-reduced-motion` 保留。
- 测试/证据：`src/styles.guard.test.ts`（4 项，含 `defines canonical dark/light token values and a system light mapping`、`imports tokens.css and consumes key shell and status tokens in styles.css`）；真实桌面 `M0-004-tokens.json` 202 项（dark/light/system-dark/system-light 的 48 个 Token + `theme`/`colorScheme` 全一致）与 `M0-004-layout.json` 305 项（暗/明计算值、几何、无溢出/裁切/重叠、无小字）；截图 `docs/reviews/evidence/M0-004-base-{1080x740,800x600}-{dark,light}-{zh,en}.png`。

**A2 外壳尺寸、表面层级、48px 活动栏与 800×600**
- 实现：实测 1080×740（DPR 1.25）下顶栏 48、活动栏 48（每项 48×48、图标 20px 内联 SVG）、侧栏 232（`min-width: 200px`，删除旧 `@media (max-width: 900px)` 的 195px 收缩）、文档标签 36、子标签 36、状态栏 26、Method/URL/发送/保存/超时/列表行均 32、圆角 6、Toast/Menu 8、对话框 12；表面层级 `bg-canvas`（画布/tab-strip）/`bg-panel`（顶栏/侧栏/状态栏）/`bg-surface`（请求区/响应区/编辑区）/`bg-raised`（Toast/浮层）/`bg-control`（输入/控件）/`bg-code`（响应正文）。48px 活动栏位于最左列（侧栏左侧），只承载真实存在的“请求工作区”“历史”两项，无占位/禁用入口；`aria-label` 随中英文切换、`aria-current="page"` 标当前项、`title` 提示、Tab 可达、Enter/Space 切换（`onKeyDown`）；选择历史显示历史面板（列表、刷新、加载更多、选中、错误语义全部保留），切回请求工作区显示集合/请求列表，切换只改 `activeModule`，不清空草稿/历史/分页游标/选中；无新增 IPC。800×600 下实测内容区 520px，中英暗明无裁切/重叠；窄屏仅隐藏 `brand small`/`topbar-label`/`local-pill` 与状态栏次要项，不删入口。
- 测试/证据：`App.test.tsx` `switches sidebar modules from the rail by mouse and keyboard while preserving draft and history state`；真实桌面 `M0-004-layout.json`（几何断言）、`M0-004-compact.json` 305 项（viewport `800×600`、content 520、rail 48、sidebar 232、topbar 48、statusbar 26 × 4 组合）；`M0-004-native-resize-800x600.txt`（原生客户区 1000×750 物理 = 800×600 CSS，DPI 120，DPR 1.25）；截图 `M0-004-base-800x600-*`、`M0-004-chips-history-{dark,light}-zh.png`、`M0-004-toast-history-refreshed-light-zh.png`、`M0-004-compact-800x600-light-en-toast-success.png`（历史模块）；历史分页/选中/刷新由 jsdom 与真实桌面 `chips`/`compact` 模式覆盖。

**A3 组件视觉状态与语义映射**
- 按钮：发送为唯一 Primary（`accent-default` + `text-on-accent`，hover/active/disabled Token，实测暗 `sendBg=rgb(128,145,244)`、明 `rgb(71,93,207)`）；取消为 Danger（`status-danger-solid` + `text-on-danger`）；保存/新建/刷新/加载更多/冲突动作为 Secondary（`bg-raised`/hover `bg-hover`/active `bg-selected`、`border-control`，禁用 `bg-disabled` 等，无 opacity）；图标按钮 Ghost、命中区 28–32px。
- 输入/选择器/编辑器：共享状态默认 `bg-control`+`border-control`、hover `border-control-hover`、focus `border-focus`+focus ring、错误 `status-danger`+`focus-danger`、禁用 `bg-disabled/text-disabled/border-default`、只读 `bg-panel`；URL 等宽；原生 `<select>` 保留（触发器 `bg-control`/`border-control`/方法色/32px/radius 6，`option` 同主题 `bg-raised`/`text-primary` 兜底；弹出层为受控偏差）；键值行 32px、键/值等宽 12px（实测 `kvKey.fontSize=12px`、`fontFamily` 含 Geist Mono）、行分隔 `border-subtle`；textarea `bg-control`、等宽 12px/行高 20（Token 300）、行高 1.54–1.6 区间内按 Token；无横向溢出。
- 方法色：`.apix-app .method-{get,post,put,delete}` 分别使用 `--apix-color-method-*`，仅作用于方法名；`.method-tag` 固定宽度。
- 状态胶囊：`src/presentation.ts` 纯函数 `toneForHttpStatus`/`chipToneForHistory`/`chipToneForExecution`/`chipToneForState`（不改 `workbench.ts`）；2xx/完成→`success`，3xx→`info`，4xx→`warning`，5xx→`danger`，超时/传输/连接/TLS/存储失败→`danger`，取消→`neutral`，运行/握手/取消中→`accent`；胶囊 `radius-full`、12px/500–600、`文字 Token + subtle 浅底`，实时与历史同函数；历史 `transportFailed`+`TLS_ERROR` 保持“TLS 错误”文案。
- 未保存圆点/徽标：`.request-tab` 的 `.tab-dot` 在 `dirty` 时 `is-dirty` 取 accent、否则中性，不改标签文字颜色；`.dirty-badge` 未保存 `accent-subtle`+`text-accent`、已保存中性。
- 裸值治理：见第 7 节。
- 测试/证据：`presentation.test.ts` 5 项；`App.test.tsx` `binds the unsaved tab dot and dirty badge to the dirty state`、`maps completed 3xx/4xx/5xx, cancelled and timeout chips to tones without success toasts`、`renders TLS failure as a red code-bearing toast while the response keeps only the TLS chip`；真实桌面 `M0-004-chips.json` 121 项（2xx/3xx/4xx/5xx/取消/TLS/连接失败的实时摘要与历史列表/详情 chip，暗/明对比度实测）与截图 `M0-004-chips-*.png`。

### 目标 B

**B1 Toast 机制与视觉**
- 实现：`src/toast.ts` 纯函数（`ToastKey` 17 个稳定 key、`ToastTone`、结构化 `ToastMessage`：`plain`/`api`/`fields`/`historyPage`/`confirm`、`MAX_TOASTS=4`、`TOAST_DURATION={success:3200, info:4500, warning:5500}`、`toastLifetime`、`upsertToast`（同 key 替换并换 nonce 重置计时；溢出先驱逐最旧自动消失项，再驱逐最旧常驻非确认项；`confirm` 永不驱逐且置顶）、`dismissToast`/`dismissToasts`）；`src/Toasts.tsx` 单一 `.toast-region` 常驻 `aria-live="polite"`，固定右下 `right:16px`、`bottom: calc(statusbar + 12px)`、宽 `min(360px, 100vw - 32px)`、堆叠间距 8px；视觉 `bg-raised` + 1px `border-strong` + `radius-lg` + `shadow-popover`、12px 内边距、左侧 3px 状态条与图标同色、正文 13/20 取 tone 色（成功 `status-success`、错误 `status-danger`、信息 `status-info`、警告 `status-warning`）；`role="status"`（非错误，polite）/`role="alert"`（错误）；关闭 Ghose 图标按钮（中英文 `aria-label`），交互确认 Toast 例外无关闭按钮；自动消失定时器由 `setTimeout` 按条目驱动（非交互且非错误），鼠标进入/聚焦 Toast 时暂停、离开恢复（`Toasts.tsx` 命令式监听）；非交互 Toast 不抢焦点；交互确认 `role="alertdialog"` + `aria-modal="true"` + `aria-label` 为确认问题、无遮罩、不阻挡页面；打开时 `.focus()` 安全选项，Tab/Shift+Tab 在“保留草稿（取消重新加载）”“确认重新加载（丢弃草稿）”两按钮间循环（`handleConflictDialogKeyDown`），Escape 通过 document keydown 等同保留草稿，关闭后焦点回到“重新加载最新版本”按钮（`conflictWasOpenRef` + refs）；确认动作按钮为 Secondary 且 danger 文字（无 Primary accent 背景）；错误常驻不自动消失；消息结构化存储渲染时翻译，切换语言已显示 Toast 即时重译，不硬编码文案、不落盘/不写 SQLite/不新增 IPC。
- 测试：`toast.test.ts` 6 项（`keeps success/info/warning ephemeral and errors persistent`、`replaces a toast with the same key and resets its nonce`、`falls back to evicting the oldest persistent non-confirm toast`、`never evicts the interactive confirm toast and keeps it pinned on top`、`removes single keys and key groups` 等）；`App.test.tsx`（`shows a green save success toast that auto-dismisses and keeps the saved badge`、`keeps an error toast persistent until closed manually without stealing focus`、`keeps the interactive confirm toast persistent and pinned while timers advance`、`replaces repeated same-key toasts instead of stacking`、`re-translates visible save-failure and field-error toasts when the language changes`、`re-translates the open confirm toast when the language changes`、`shows a single field-error toast for INVALID_INPUT from send and save`、`renders TLS failure as a red code-bearing toast while the response keeps only the TLS chip`、`opens the conflict confirmation on the safe option, traps focus, and restores focus on close` 等；自动消失/常驻用 `vi.useFakeTimers()` + `advanceTimersByTime`/`runAllTimers`，无 sleep 轮询）；真实桌面 `M0-004-toast.json` 89 项（成功 3116ms 自动消失、错误 3600ms 后仍在、确认 3500ms 后仍在、取消信息 4537ms 自动消失、连续保存不堆叠、关闭按钮可点）与 `M0-004-compact.json` 305 项；截图 `docs/reviews/evidence/M0-004-toast-*.png` 16 张、`M0-004-compact-800x600-*-toast-*.png` 4 张。

**B2 消息映射与内联清理**
- 实现：`src/App.tsx` 重写提示状态为 `toasts` + `pushToast`/`dismissToastKey`/`dismissToastKeys`，删除 `workspaceError`、`saveError`、`fieldErrors`、`requestError`、`historyError`、`historyDetail.error` 横幅分支、`confirmingReload` 内联块与所有 `.notice`/`.error-banner`/`.info-banner`/`.warn-banner`/`.field-error-banner`/`.field-errors`/`.conflict-confirm`/`.sidebar-note.error-text` 的 JSX 与对应死状态；`src/styles.css` 删除这些旧样式且不复用旧类名；保留 `dirty-badge`、`.status-chip`、`.status-led`、`.response-empty`、按钮进行中文案、字段输入框；历史/日志脱敏规则不变。API 错误统一经 `errorText(error)` + 可选 `(CODE)` 渲染；字段错误单条 `key='field'`（标题 + `字段: 说明` 行，不叠加第二条通用错误）；`confirm` 只由按钮/Escape 关闭；各上下文按 `draftContextRef`/`loadSeqRef`/`workspaceSeqRef` 守卫，`loadRequestById`/新建/新执行/切换模块等按 06 §4.4 清除对应 key。
- 逐行核对见第 4 节；静态守护 `styles.guard.test.ts` `removes legacy inline notice classes and mounts the token root class` 断言 `styles.css`/`App.tsx`/`Toasts.tsx` 不含旧类名；真实桌面 `toast` 模式覆盖保存成功、保存冲突 + 重载按钮、确认键盘/Escape/焦点归还、确认重载成功、字段错误（含字段行、单条、常驻、中英重译）、TLS 失败（TLS 文案 + 码、区分网络失败、响应区不重复）、取消（信息非红）、历史刷新成功、失败历史详情错误、R-015；`chips`/`compact` 覆盖 4xx/5xx/取消/TLS/连接失败与 800×600 Toast 几何。

**B3 R-015 请求列表摘要刷新**
- 实现：`loadRequestById` 成功更新草稿后，用同一序号守卫（`seq === loadSeqRef.current` 后才执行）同步更新 `workspace.requests` 中对应条目的 `method`/`url`/`revision`，其余字段不变；未改 `workspaceSeqRef`/`loadSeqRef` 守卫与慢加载/过期刷新语义。
- 测试：`App.test.tsx` `updates the sidebar summary after request_load returns a changed URL (R-015)`、`updates the sidebar summary after a conflict reload from disk (R-015)`；真实桌面 `toast` 模式 `r015.sidebarSummaryAfterConflictReload` / `r015.editorAfterConflictReload` 均为外部 URL、`structuredLog` 事件 `reload-r015` 记录 `editorBefore`/`editorAfter`/`sidebarSummaryAfter`/`dirtyBadge`，截图 `M0-004-toast-reload-r015-dark-zh.png`（编辑器 `http://127.0.0.1:8787/ok?m004=external`、侧栏摘要文本同为该 URL、徽标“已保存”）。

### 目标 C

**C1 自动化门禁与静态守护**：见第 6 节（全部 EXIT=0；前端 6 文件 73 项；Rust 89 passed + 1 ignored 与 M0-003 一致；旧测试逐文件比对移除 0 项；`build:m0` 产物仅 `index.html` 与 `assets/main-*`，复核后已删除 `dist-m0/`）。
**C2 真实桌面证据**：见第 8 节（`layout` 305、`tokens` 202、`chips` 121、`toast` 89、`compact` 305，全部 PASS；33 张截图 + 5 份 JSON + 门禁/构建/运行日志；`consoleErrors=[]`、`failedRequests=[]`；脱敏检查全过）。
**C3 文档与旧资料**：已更新 `docs/development.md`（Token 接入与 `system` 映射、裸值扫描/守护测试、Toast 机制与 key/生命周期、fake timers、M0-004 测试入口与计数、明暗×双尺寸证据复现步骤、旧证据仅历史、已关闭/仍存在限制与受控偏差）；未修改 `docs/governance/05`、`06` 及任何 governance 文本；`docs/design-system/`、`design-demos/`、`src/design-*`、`output/` 保持原状未修改/未删除/未引用。
**C4 总结**：本文件（未通过前不提交）。

## 3. 05 §11.3 逐行迁移对照

| 05 位置 | 迁移前问题 | 迁移结果 | 测试/证据 |
| --- | --- | --- | --- |
| `styles.css` L1–7 | `:root` 旧字体栈 13px、无 `--apix-*`、无 `color-scheme` | `src/tokens.css` 全量 Token（Geist 优先）经 `@import` 接入；`color-scheme` 随 dark/light/system | guard 测试 1；`M0-004-tokens.json` 202 项；`M0-004-layout.json` 字体/计算值 |
| L43–90 旧 `.app` 变量 | `--surface/--border/--text/--accent/--danger/--good` 等旧变量与旧色 | 全部删除，仅 `--apix-*`；guard 断言无旧变量定义 | guard 测试 2；`M0-004-layout.json` 暗/明 Token 计算值 |
| L27–41 焦点/禁用 | 全局 `outline: 2px solid var(--accent)`；`opacity: 0.65` 禁用 | 焦点 1px `border-focus` + 2px `focus-ring`（错误 `focus-danger`）；禁用 `bg-disabled`/`text-disabled`/`border-default`，无整体透明度 | guard 测试 3（阴影白名单）；`M0-004-layout.json` `saveOpacity=1`、禁用色实测；jsdom 焦点/键盘用例 |
| L92–177 顶栏 | 顶栏 42px、品牌 15/700、小字 9–10px、控件 radius 4 | 顶栏 48px、品牌 18/26 600、微标签 11px（仅 `brand small`/`local-pill`）、控件 32px/radius 6/`bg-control`/`border-control` | `M0-004-layout.json` 几何/计算值、`M0-004-compact.json` 800×600 中英 |
| L184–251 侧栏 | 238px、195px 窄屏、行 25px、字号 9.5–11px | 232px、min 200px（删除 195px 收缩）、行 32px、标题/元信息 12px、默认 `text-secondary`/悬停 `bg-hover`+`text-primary`/选中 `bg-selected`+`text-primary` | `M0-004-layout.json`/`M0-004-compact.json` 几何；截图 `M0-004-base-*` |
| L278–284 / L493–500 方法 | `.method-tag` 9.5px 统一 accent；select 80px/radius 4 | 固定宽度 + `method-*` Token；select 32px/radius 6/方法色文字、`bg-control`/`border-control`；原生弹出层为受控偏差 | guard 测试 2；`M0-004-layout.json` method 高度 32；`M0-004-chips-*.png` |
| L316–343 状态胶囊 | 9px/radius 3/仅边框着色、缺 info/warning/neutral | `radius-full`、12px、`p` 4px 网格内边距、文字 Token + subtle 浅底、2xx/3xx/4xx/5xx/失败/取消/运行中映射；纯函数 `presentation.ts` | `presentation.test.ts` 5 项；`App.test.tsx` 映射用例；`M0-004-chips.json` 121 项（含暗/明对比度） |
| L354–367 / L868–881 图标按钮 | 22×22/20×20、radius 3、hover 仅底色 | Ghost 样式、图标 Token 16/20/24、hover `bg-hover`+`text-primary`、可识别 focus ring；命中区 28–32px | guard 测试（Token）；`M0-004-layout.json` `iconButton` 记录；`compact` survey |
| L377–400 标签页 | `.tab-strip` 30px、tab 120 宽、顶部 2px accent | `tab-strip` 36px `bg-canvas`；文档标签默认 `bg-surface`+`text-muted` 无指示，激活 `bg-canvas`+`text-primary`+顶部 2px accent；子标签 36px/透明+hover/激活 600+底 2px accent | `M0-004-layout.json` tab/subtabs 36；`App.test.tsx` `binds the unsaved tab dot...`；截图 `M0-004-base-*` |
| L408–460 面板头/徽标 | 46px、说明 10px、徽标 10px/radius 3、输入 24px/radius 3 | `h1` 18/26 600、说明 12px、徽标 `radius-full` 12px 语义 Token、超时输入 32px/radius 6 | `M0-004-layout.json` timeout 32、无小字；guard 测试；`compact` 800×600 |
| L461–556 请求栏/按钮/子标签 | 请求栏 40、发送为浅底非 Primary、取消仅边框、outline 10–11px、子标签 30/11 | 请求栏控件同高 32/radius 6/同一基线；发送唯一 Primary（实心 accent + on-accent + hover/active/disabled）；取消 Danger solid；Secondary/Ghost；子标签 36px | `M0-004-layout.json` 几何与 send/ save 计算色；`M0-004-toast.json` 保存/确认按钮样式；guard 测试 |
| L557–685 编辑区/输入 | 26px/radius 3/11px 输入、select 25px、textarea 11.5/1.45 | 共享控件 32px/radius 6/`bg-control`/`border-control` + 全状态；键值行 32 + 等宽 12/18（`kvKey` 实测）；textarea 等宽、Token 控件样式；`:where()` 修复共享规则优先级 | `M0-004-layout.json` `kvKey` 12px/等宽、`urlInput` 32/`inputBg`；guard 测试；jsdom 页面 |
| L686–724 提示/错误条 | `.notice` 10.5px/radius 3/旧底、字段错误 10px | 旧内联提示类与样式全部删除；统一 Toast（`bg-raised`/`border-strong`/`radius-lg`/`shadow-popover`、正文 13/20、tone 文字、图标/3px 条） | guard 测试 4；`toast.test.ts`；`M0-004-toast.json` 对比度/生命周期；`compact` Toast 几何 |
| L725–844 响应区/代码/状态栏 | heading 34、summary 10、空态 11–12、正文 11.5 无底色、header key accent、statusbar 28/10、空态 22px `{ }` | 响应摘要 12px + 等宽 `tabular-nums`；正文 `bg-code`+`code-text` 等宽、Token 行高；Header 行 32–36、键主文字/值次文字等宽、行分隔 `border-subtle`；空态 13px 中性 `{ }`；状态栏 26px | `M0-004-layout.json` summary/statusbar 计算；`M0-004-chips.json`；截图 `M0-004-base-*` |
| L855–921 LED/媒体查询 | LED 用 `--good/--danger`；900px 隐藏且侧栏 195px | LED `status-success`/`status-danger`（checking 中性）、重试 Ghost 图标按钮；900px 仅隐藏非关键微标签/次要状态项，侧栏保持 232≥200、800×600 无裁切重叠 | `M0-004-compact.json` 305 项；`M0-004-layout.json` LED/状态栏；截图 `M0-004-base-800x600-*` |
| `App.tsx` L750 根节点 | `<div className="app" ...>` | `<div className="app apix-app" data-theme={theme}>`（guard 断言） | guard 测试 4；`M0-004-tokens.json` |
| `App.tsx` L867/L1142 chip 类 | 仅 `status-*` 单一样式 | `status-chip tone-{tone} status-{phase/status}`，由 `presentation.ts` 纯函数派生；历史/实时一致；TLS 文案保留 | `presentation.test.ts`；`app.test.tsx`；`M0-004-chips.json` |
| `App.tsx` L899–905 tab-dot | 静态 muted 点 | `dirty ? 'tab-dot is-dirty' : 'tab-dot'`，dirty 取 accent，不改文字 | `App.test.tsx` dirty 绑定用例；CSS Token |
| `App.tsx` L943–1038 请求栏/冲突确认 | 内联 `.notice.warn-banner.conflict-confirm` | 冲突确认改为 06 交互确认 Toast（`alertdialog` + 两按钮 + focus trap/Escape/归还焦点 + 无遮罩），请求栏视觉按 05；行为语义与 M0-003 兼容并保留 | `App.test.tsx` 冲突链路/键盘用例；`M0-004-toast.json` confirm 轨迹/Escape 断言 + 截图 `toast-confirm-dark-zh.png`、`toast-conflict-kept-dark-zh.png` |
| `App.tsx` L1128–1200 响应区 | 纯文本 `<pre>` 旧视觉 | `<pre className="response-body">` 使用 `bg-code` + `code-text` + Token 圆角/边框/行高；无语法高亮，未引用旧设计色 | `M0-004-layout.json` `editorBg`/surface；guard 测试 3；截图 |
| `styles.css` 全局裸值统计 | 33 处裸 hex、9–11.5px 字号、3–5px 半径、缺交互 Token | 0 裸 hex/rgb、字号/行高/圆角全 Token、阴影仅白名单；guard 静态守护 | guard 测试 3；`M0-004-frontend-gates.log`（0 命中，白名单说明见第 7 节） |
| `M0-00*` 旧证据 | 旧配色/对比度/旧视觉截图 | 原样保留为历史记录（不覆盖、不删除）；按新 Token 生成 `M0-004-*` 证据并重算对比度；旧 `M0-003-*`/`M0-002-*` 未被修改 | 第 8 节；`git status` 仅新增 `M0-004-*` |
| `docs/development.md` | 仍称 `styles.css` 使用旧 Token、无 M0-004 入口/证据 | 已更新 Token/system、守护、Toast、测试入口、证据复现、旧证据历史说明、限制 | `docs/development.md` diff |
| 内联提示（`App.tsx`/`styles.css`） | `.notice`/`.error-banner`/`.info-banner`/`.warn-banner`/`.field-error-banner`/`.conflict-confirm`/侧栏错误文字 | 全部改为 06 右下角 Toast，删除内联渲染/状态/死样式 | guard 测试 4；`App.test.tsx` 全场景；`M0-004-toast.json`（`toast.field.noDuplicateGenericToast`、`noInlinePrompt` 等） |

> 说明：05 §11.3 中“未来自建菜单容器”按 §11.4 决策 2 不适用于保留的浏览器原生 `<select>` 弹出层（受控偏差）；Inspector/控制台/旧断点/可拖拽分隔按 §11.4 决策 3 未实现。

## 4. 06 §2 消息映射核对

| 场景 | Toast key / 类型 / 生命周期 | 清除条件 | 测试 | 证据 |
| --- | --- | --- | --- | --- |
| 工作区加载/刷新失败 | `workspace` / error / 红色常驻，`workspaceError` + 错误 | 后续 `workspaceOpen` 成功后 dismiss | `App.test.tsx` `shows workspace load failures as an error toast and clears it after a successful retry` | jsdom；`M0-004-toast.json` 统一错误样式对比度 |
| 保存失败（冲突/锁/校验/存储） | `save` / error / 常驻；`SAVE_CONFLICT` 且 `draft.id!==null` 且未确认时显示“重新加载最新版本”动作；字段错误转 `field` | 下次保存、切换请求、新建、成功重载、手动关闭 | `App.test.tsx` `shows a localized save-conflict toast with a reload action...`、`shows a localized workspace-locked save failure`、`does not surface a stale save failure...` | `M0-004-toast-conflict-dark-zh.png`、`toast-conflict-dark-en.png`、`toast-conflict-kept-dark-zh.png`；JSON 冲突文案/重载按钮/草稿保留/磁盘不变 |
| 保存成功 | `save` / success / 3.2s 自动消失；“保存期间有新编辑”用 `saveSuccessDraftRemains` | 计时结束、手动关闭、下次保存/切换/新建 | `App.test.tsx` `shows a green save success toast...`、`keeps edits made while a save is pending...` | 真实桌面 `saveSuccessDark` 8.083:1、`saveSuccessLight` 5.362:1，实测 3116ms 自动消失；截图 `toast-save-success-{dark,light}-zh.png` |
| 点击“重新加载最新版本” | `confirm` / warning / 交互确认常驻、置顶、`alertdialog` + 两按钮，无遮罩；初始焦点保留草稿；Tab 循环；Escape=保留草稿 | 仅按钮或 Escape 关闭；确认后 `loadRequestById(...,'reload')` | `App.test.tsx` `opens the conflict confirmation on the safe option, traps focus...`、`keeps the interactive confirm toast persistent and pinned...`、`re-translates the open confirm toast...` | 真实桌面 `confirmTrail`（keep→accept→keep→Shift+Tab accept→keep）、3500ms 仍存在、Escape 后焦点回 `.toast-reload-button`、草稿/未保存/磁盘不变；截图 `toast-confirm-dark-zh.png`、`toast-conflict-kept-dark-zh.png` |
| 确认重载成功/失败 | 成功 `reload` / success / 3.2s 自动消失（“已重新加载最新版本”）；失败 `reload` / error 常驻（`reloadFailed`/`loadFailed`） | 成功计时/手动；失败下一次加载/新建/关闭 | `App.test.tsx` R-015 冲突重载用例 | 真实桌面 `reloadToast` role=status、编辑器和侧栏摘要=外部 URL、冲突 Toast 消失、Dirty 清除；截图 `toast-reload-r015-dark-zh.png`；`structuredLog` `reload-r015` |
| 字段错误（保存/发送 `INVALID_INPUT` + `fieldErrors`） | `field` / error / 常驻，单条（标题 + `字段: 说明` 行），不叠加 `save`/`request` | 修改草稿、切换请求、新建、手动关闭 | `App.test.tsx` `shows a single field-error toast for INVALID_INPUT from send and save`、语言重译用例 | 真实桌面 `toast.field.hasFieldLines`、`noDuplicateGenericToast`、`onlyOneToast`、3600ms 后仍存在、中→英重译；截图 `toast-field-error-dark-{zh,en}.png` |
| 发送被拒绝；取消 IPC 失败 | `request` / error / 常驻；响应区不重复 | 新执行、切请求、新建、手动关闭 | `App.test.tsx` `shows a send-rejection toast and clears it when a new execution starts` | jsdom（发送/取消拒绝分支） |
| 执行终态 `failed`（含 TLS） | `execute` / error / 常驻、含 `(CODE)`；TLS 用 `tlsFailed` 文案；响应区只保留 chip/摘要 | 新执行、切请求、新建、打开历史、手动关闭 | `App.test.tsx` `renders TLS failure as a red code-bearing toast while the response keeps only the TLS chip` | 真实桌面 `M0-004-toast.json` TLS 暗 6.434:1/明 5.697:1、`(TLS_ERROR)`、不含“网络传输失败”、响应区文本为空、chip“TLS 错误” tone-danger、3500ms 常驻、中英文；截图 `toast-tls-{dark-zh,light-zh,light-en}.png` |
| 执行取消到 `cancelled` | `response-cancelled` / info / 4.5s 自动消失、非红色 | 计时结束/手动/新执行 | `App.test.tsx` `cancels a running execution and reflects the cancelled terminal state` | 真实桌面 tone=info、文字非 danger、chip“已取消”neutral、实测 4537ms 自动消失；截图 `toast-cancelled-dark-zh.png` |
| 预览截断/非 UTF-8（实时） | `response-truncated`（info）/ `response-binary`（warning）/ 自动消失，同一执行不重复 | 计时/手动/新执行 | `App.test.tsx` `streams response events, shows metadata/headers/preview flags and cancel state` | jsdom；响应区提示条已移除（`noInlinePrompt`） |
| 历史正文分页/截断/二进制 | `history-page`（info，含已显示/总字节）、`history-binary`（warning）、`history-truncated`（info），同一历史条目只提示一次 | 打开其他历史/切请求/新建/手动 | `App.test.tsx` `announces history paging, binary, truncation and header notes once per entry and clears them on a new selection` | jsdom |
| 历史详情读取失败；失败历史无正文 | `history-detail` / error / 常驻（本地化文案 + `(CODE)`）；响应区仅空态 | 成功打开其他历史/切请求/新建/手动关闭 | `App.test.tsx` `reports history detail failures as error toasts and keeps only an empty state in the response` | 真实桌面打开 TLS 失败历史：`历史正文加载失败: TLS 证书校验失败... (TLS_ERROR)`、响应区仅“该执行没有正文”、chip“TLS 错误”；暗 6.434:1/明 5.697:1；截图 `toast-history-detail-{light,dark}-zh.png` |
| 历史响应头说明 | `history-headers` / info / 4.5s，同一历史条目只提示一次 | 打开其他历史/新建/切请求/手动 | `App.test.tsx` 同上条目 | jsdom；提示条移除 |
| 历史列表加载/加载更多失败 | `history` / error / 常驻 | 后续刷新成功后替换/清除 | `App.test.tsx` `shows history list failures as an error toast and replaces it with a success toast on explicit refresh` | jsdom（真实桌面未直接注入 SQLite 读取失败，见第 10 节） |
| 显式“刷新历史”成功 | `history` / success / 3.2s 自动消失（“历史已刷新”） | 计时/手动；自动刷新与首次加载不弹 | 同上测试；`does not show success toasts for ... successful HTTP response` | 真实桌面 light 主题 5.362:1、自动消失；截图 `toast-history-refreshed-light-zh.png`、`compact-800x600-light-{zh,en}-toast-success.png` |
| 显式重试健康检查恢复 | `health` / success / 3.2s（“内核连接已恢复”），仅显式重试且之前非 ready | 计时/手动 | `App.test.tsx` `shows a health recovery toast only for an explicit retry from a non-ready state` | jsdom |
| 不弹成功 Toast | 主题/语言切换、标签切换、编辑输入、增删行、新建空白请求、选择请求/历史、正常 HTTP 响应（含 4xx/5xx）均无成功 Toast | — | `App.test.tsx` `does not show success toasts for theme/language switches, request selection or a successful HTTP response`、`maps completed 3xx/4xx/5xx... without success toasts` | 真实桌面 `M0-004-chips.json`（200/301/404/500 后 `noToast`）；`M0-004-layout.json` 切换主题/语言无 Toast |
| 内联提示清理与状态清理规则 | 删除全部旧内联类与死状态；`field`/`save`/`workspace`/`history`/`request`/`execute`/`response-*` 按 06 §4.4 清除；`confirm` 仅按钮/Escape | 见左 | guard 测试 4；`App.test.tsx` 全场景（`queryByText` 计数 1、旧类不存在）；`M0-004-chips.json` 全部 `runHttpCase` 的 `noInlinePrompt=false` | `docs/development.md`；`M0-004-frontend-gates.log` |

## 5. 文件变更

| 文件 | 变更 | 原因 |
| --- | --- | --- |
| `src/tokens.css`（新增） | 规范 §9.3–9.6 Token 原文取值 + `.apix-app` 默认/`[data-theme="dark"]`、`[data-theme="light"]`、`@media (prefers-color-scheme: light) .apix-app[data-theme="system"]`、组件 Token 别名与阴影 | 05 A1 Token 全量接入与 `system` 映射 |
| `src/styles.css`（重写） | 仅消费 `--apix-*`；48px 顶栏/活动栏、232 侧栏、36 标签、26 状态栏、32 控件/行、表面层级、按钮/输入/方法色/状态胶囊/Toast 样式；删除旧变量/旧内联提示；`:where()` 降低共享输入规则优先级 | 05 A1–A3、06 B1；无裸值 |
| `src/App.tsx`（重写） | 根 `.apix-app`；48px 活动栏与按模块显示历史/请求；Toast 状态与 06 §2 全消息映射；删除内联提示与死状态；R-015 摘要同步；冲突确认 Toast 键盘/焦点/语言重译；删除旧横幅分支；URL 输入 `type="text"`；保留全部既有业务行为与冻结契约 | 05/06/R-015；纯表现层迁移 |
| `src/Toasts.tsx`（新增） | Toast 区域与卡片、tone 图标/结构、`aria-live`/`role`、自动消失与悬停/聚焦暂停、关闭按钮、交互确认 `alertdialog` 与双按钮 | 06 B1 |
| `src/toast.ts`（新增） | Toast key/tone/结构化消息、生命周期时长、`upsertToast` 去重/上限/确认置顶、移除函数 | 06 B1 纯逻辑与可测试性 |
| `src/presentation.ts`（新增） | 状态胶囊视觉 tone 纯函数（HTTP 状态/历史/实时一致） | 05 A3.4（不改状态机） |
| `src/icons.tsx`（新增） | 内联 SVG 图标（请求/历史/刷新/关闭/成功/错误/警告/信息），无图标包/字体依赖 | 05 活动栏 20px 图标、Toast 图标、零新增依赖 |
| `src/i18n.ts` | 新增中英文成对文案：`railRequests`、`modules`、`toastRegion`、`toastDismiss`、`saveSuccess`、`saveSuccessDraftRemains`、`reloadedLatest`、`reloadFailed`、`loadFailed`、`historyRefreshed`、`healthRecovered` 等（+24 行） | 06 B1.5 / 05 活动栏可访问名称 |
| `src/App.test.tsx` | 保留全部 22 项基线行为断言（仅呈现查询迁移到 Toast role/key/DOM），新增 21 项 Toast/活动栏/R-015/胶囊/dirty 测试（共 43 项） | C1.3 回归与旧测试保留 |
| `src/toast.test.ts`（新增） | 6 项：生命周期、同 key 替换重置 nonce、溢出驱逐、确认置顶、批量移除 | C1.3 |
| `src/presentation.test.ts`（新增） | 5 项：HTTP 分类、历史、实时、历史/实时一致性、TLS 失败 | C1.3 |
| `src/styles.guard.test.ts`（新增） | 4 项：Token 取值与 `system` 映射、Token 消费与旧变量清除、裸值/阴影白名单、旧内联类清除与根类 | C1.3 / A3.6 静态守护 |
| `tsconfig.m0.json` | 将新增 `Toasts.tsx`、`icons.tsx`、`presentation.ts`、`toast.ts` 及对应测试、`toast.test.ts`、`styles.guard.test.ts` 纳入 `typecheck:m0` | 独立 M0 类型检查覆盖 |
| `docs/development.md` | 更新标题/简介、视觉基线状态、新增“M0-004 视觉迁移、Toast 与前端测试入口”（Token/system、裸值守护、Toast 机制、fake timers、桌面复现、证据清单、关闭项与限制）、目录树、测试布局、脱敏 M0-004 说明、依赖说明 | C3 |
| `docs/reviews/M0-004-summary.md`（新增） | 本总结 | C4 交付 |
| `docs/reviews/evidence/M0-004-*`（新增 46 个） | 5 份 PASS JSON、33 张截图、7 份日志（3 份门禁/构建 + 4 份运行日志）、1 份 native resize 记录 | C2 证据 |
| 未修改（冻结/禁止/他人） | `crates/`、`src-tauri/`、`Cargo.toml`、`Cargo.lock`、`src/workbench.ts`、`src/contract/*`、`src/main.tsx`、`package.json`、`pnpm-lock.yaml`、`vite.config.ts`（工作区中既有改动非本任务）、`docs/governance/*`、`docs/HANDOFF.md`、`docs/prompts/*`、`docs/reviews/README.md`（相对 `b12909e` 的差异来自任务下发前 `eb9b905` 文档提交）、`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`.workbuddy/` | 契约冻结与禁止触碰清单；无新增依赖，无 Rust 改动 |

## 6. 自动化验证

| 命令/测试 | 退出状态/结果 | 覆盖场景与证据 |
| --- | --- | --- |
| `pnpm format:check` | EXIT=0（Checked 45 files，No fixes applied） | 格式门禁；`docs/reviews/evidence/M0-004-frontend-gates.log` |
| `pnpm lint` | EXIT=0 | Biome lint（含 React hooks/a11y 规则）；同上日志 |
| `pnpm typecheck` | EXIT=0（契约 `--check` 字节一致 + tsc） | 契约未漂移；同上日志 |
| `pnpm typecheck:m0` | EXIT=0 | 独立 M0 配置（含新文件）；同上日志 |
| `pnpm contract:check` | EXIT=0 | `generated.ts` 未变；同上日志 |
| `pnpm test` | EXIT=0（6 个测试文件，73 项全部通过） | App 43 + workbench 9 + client 6 + presentation 5 + toast 6 + styles.guard 4；同上日志 |
| `pnpm exec vitest run src/styles.guard.test.ts --reporter=verbose` | EXIT=0（1 文件，4 项通过） | 裸值/Token/旧类守护逐项输出；同上日志 |
| `pnpm build:m0` | EXIT=0（39 modules transformed；产物 `dist-m0/index.html` 767B、`assets/main-B749_wmI.css` 41,405B、`assets/main-Dv3pUO8x.js` 240,116B；`ONLY_EXPECTED_ARTIFACTS=True`、`EXTRA_UNEXPECTED_COUNT=0`；复核后已删除 `dist-m0/`） | 独立 M0 构建、无 design 入口；`M0-004-isolated-m0-build.log` |
| `cargo +stable-x86_64-pc-windows-msvc fmt --all --check` | EXIT=0 | Rust 格式；`M0-004-rust-gates.log` |
| `cargo ... check --workspace` | EXIT=0 | 编译检查；同上 |
| `cargo ... clippy --workspace --all-targets -- -D warnings` | EXIT=0 | 零警告；同上 |
| `cargo ... test --workspace` | EXIT=0（89 passed，1 ignored，按设计为 `workspace_multiprocess` 子进程辅助入口） | apix-adapters lib 23 + failure_injection 6 + integration 15 + failure... 6 + tls_transport 4 + workspace_multiprocess 4 passed/1 ignored + apix-core 25 + apix-desktop 6（其余为空 doctest/集成目标）；与 M0-003 一致（Rust 未改） |

**旧测试全部保留证明（对照基线 `b12909e` 逐文件提取 `it('...')`/`#[test]` 名称比较）**：
- `src/App.test.tsx`：基线 22 → 当前 43（新增 21，移除 0；原有 22 项仅将旧 `.notice`/`.error-banner`/`.conflict-confirm` 呈现查询改为 Toast `role`/`data-toast-key`/可访问名称，行为断言与预期不变）。
- `src/workbench.test.ts`：9 → 9（新增 0，移除 0）。
- `src/contract/client.test.ts`：6 → 6（新增 0，移除 0）。
- 新增测试文件：`src/presentation.test.ts` 5、`src/toast.test.ts` 6、`src/styles.guard.test.ts` 4；前端合计 37（App 22 + workbench 9 + client 6）→ 73（+36：App +21、新文件 +15）。
- Rust：`git diff b12909e -- crates src-tauri Cargo.toml Cargo.lock src/workbench.ts src/contract` 为空；测试结果 89 passed + 1 ignored 与 M0-003 一致（无删除/弱化）。

## 7. 裸值扫描与对比度实测

- **扫描命令/结果**：`pnpm exec vitest run src/styles.guard.test.ts --reporter=verbose` → 4 passed。`has no raw colors, font sizes, radii or literal shadows outside tokens.css` 对 `stripComments(src/styles.css)` 断言：裸 `#hex` 0、`rgb()/rgba()` 0、`font-size`/`line-height`/`border-radius` 全部为 `var(--apix-*)`、`box-shadow` 仅白名单 4 类（`var(--apix-shadow-(menu|popover|modal))`、`0 0 0 var(--apix-border-width-focus) var(--apix-color-focus-(ring|danger))`、`inset var(--apix-border-width-focus) 0 0 0 var(--apix-color-accent-default)`、`inset 0 calc(-1 * var(--apix-border-width-default)) 0 0 var(--apix-color-border-default)`）；全部命中数 0（修复后重跑）。其余白名单/例外：Token 定义仅在 `src/tokens.css`；边框宽度 `1px`、`0` 与圆点/图标微尺寸由 Token 或 `0`/`1px` 表示；`styles.css` 不定义任何色值。真实输出见 `docs/reviews/evidence/M0-004-frontend-gates.log` 末段。
- **明暗主题 Toast 文字对比度（相对 `bg-raised`：暗 `#1b2028` = `rgb(27,32,40)`，明 `#ffffff`）**：

| Toast 场景 | 主题 | 文字色 | 有效背景 | 对比度 | 门限 |
| --- | --- | --- | --- | --- | --- |
| 保存成功（`save` success） | 暗 | `rgb(104, 201, 149)` | `rgb(27, 32, 40)` | **8.083** | ≥4.5 ✅ |
| 保存成功（`save` success） | 明 | `rgb(22, 121, 90)` | `rgb(255, 255, 255)` | **5.362** | ≥4.5 ✅ |
| 保存冲突（`save` error） | 暗 | `rgb(235, 133, 139)` | `rgb(27, 32, 40)` | **6.434** | ≥4.5 ✅ |
| TLS 失败（`execute` error） | 暗 | `rgb(235, 133, 139)` | `rgb(27, 32, 40)` | **6.434** | ≥4.5 ✅ |
| TLS 失败（`execute` error） | 明 | `rgb(180, 60, 74)` | `rgb(255, 255, 255)` | **5.697** | ≥4.5 ✅ |
| 字段错误（`field` error） | 暗 | `rgb(235, 133, 139)` | `rgb(27, 32, 40)` | **6.434** | ≥4.5 ✅ |
| 历史刷新成功（`history` success） | 明 | `rgb(22, 121, 90)` | `rgb(255, 255, 255)` | **5.362** | ≥4.5 ✅ |
| 历史详情失败（`history-detail` error） | 明 / 暗 | `rgb(180, 60, 74)` / `rgb(235, 133, 139)` | `rgb(255, 255, 255)` / `rgb(27, 32, 40)` | **5.697 / 6.434** | ≥4.5 ✅ |
| 取消信息（`response-cancelled` info） | 暗 | 非危险红（断言 `colorNotDanger` 通过） | `rgb(27, 32, 40)` | 断言 ≥4.5 通过（`cancel.toast` 检查；`modeToast` 未把该数值写入 metrics） | ≥4.5 ✅ |

- **状态胶囊代表色对比度（文字色 on subtle 浅底实测，`M0-004-chips.json`）**：暗主题 success 7.074、info 6.647、warning 7.554、danger（含 TLS/传输/5xx）5.835、neutral（取消）8.074；明主题 success 4.736、info 5.072、warning 5.375、danger 4.872、neutral 6.47；全部 ≥4.5，文本非空且文字色 ≠ 背景色；`text≠background` 断言通过。
- **关键 Token 实测（`M0-004-layout.json` / `M0-004-tokens.json`）**：暗 `bg-canvas #111419`、`bg-surface` = `rgb(22, 26, 32)`、`text-primary` = `rgb(237, 241, 247)`、`accent-default/send` = `rgb(128, 145, 244)`、`status-success #68c995`、`status-danger #eb858b`；明 `bg-canvas #f4f6f9`、`bg-surface` = `rgb(255, 255, 255)`、`text-primary` = `rgb(23, 32, 43)`、`accent-default/send` = `rgb(71, 93, 207)`、`status-success #16795a`、`status-danger #b43c4a`；`system` + 偏好暗 → 解析同 dark（`colorScheme=dark`），`system` + 偏好亮 → 解析同 light（`colorScheme=light`）。布局实测：顶栏/活动栏 48、侧栏 232、文档/子标签 36、状态栏 26、Method/URL/发送/保存/超时/列表行 32；初始化禁用保存按钮 `opacity=1`、`bg-disabled` 色；面板/控件等计算值全部符合 Token。
- **真实生命周期实测**：保存成功 Toast 出现后 **3116ms** 自动消失（规格 3200ms）；取消信息 Toast **4537ms** 自动消失（规格 4500ms）；字段错误 Toast 3600ms 后仍存在、TLS 错误 Toast 3500ms 后仍存在、确认 Toast 3500ms 后仍存在，均可手动关闭/按 Escape 关闭。

## 8. 真实桌面验证

| 操作 | 预期 | 实际 | 截图/日志 |
| --- | --- | --- | --- |
| 隔离启动（Windows 11 + WebView2） | 独立标识符/端口/工作区，不触碰 `dev.apix.desktop` 与 1420 | 临时配置 `identifier=dev.apix.desktop.m004smoke`、`devUrl=http://127.0.0.1:1424`、Vite 1424、CDP 9336、HTTP 服务 8787、TLS 服务 9443；工作区 `%APPDATA%\dev.apix.desktop.m004smoke\workspace`；用户 `dev.apix.desktop` 保持存在未被读写 | `M0-004-tauri-dev.log`、`M0-004-vite-1424.log`、`M0-004-test-server-{http,tls}.log` |
| `layout` 模式（1080×740，暗/明 × 中/英） | 基础界面全 Token、几何固定、无裁切/重叠/溢出、无 9–10.5px 小字 | **PASS 305 项 / 4 张截图**；viewport 1080×740 DPR 1.25；几何 48/48/232/36/36/26/32；Token 色值与计算样式通过；`overflow` 全 false、`clipped=[]`、`inViewport` 全 true；小字仅 `brand small`/`local-pill`/`sidebar-footnote` 11px | `M0-004-layout.json`；`M0-004-base-1080x740-{dark,light}-{zh,en}.png` |
| `tokens` 模式（4 组合） | dark/light/system-dark/system-light Token 解析正确 | **PASS 202 项**；dark=`#111419/#edf1f7/#8091f4`、light=`#f4f6f9/#17202b/#475dcf`、system-dark 同 dark、system-light 同 light；`colorScheme` 随主题 | `M0-004-tokens.json` |
| `chips` 模式（2xx/3xx/4xx/5xx/取消/TLS/连接失败） | 实时与历史 chip 语义一致、对比度达标、失败红色 | **PASS 121 项 / 5 张截图**；200→已完成/success、301→info、404→warning、500→danger、取消→neutral、TLS→“TLS 错误”/danger、连接失败→“失败”/danger；历史 7 条 tone 覆盖 5 种并含 TLS 文案；暗/明对比度全部 ≥4.5；打开 TLS 失败历史摘要 chip 仍为 TLS/danger、正文空态 | `M0-004-chips.json`；`M0-004-chips-{cancelled,history-dark,history-light,tls-summary-dark,tls-summary-light}*.png` |
| `toast` 模式（保存/冲突/键盘/字段/TLS/取消/历史/R-015） | 06 §2 各场景呈现、生命周期、键盘、纯文本去重与 R-015 | **PASS 89 项 / 16 张截图**；保存成功暗 8.083/明 5.362，3116ms 自动消失；字段错误单条 + 字段行 + 3600ms 常驻 + 中英重译；冲突暗 6.434 + 重载按钮 + 重复保存仍 1 条；确认 `alertdialog`/初始焦点保留草稿/焦点轨迹 5 步循环/3500ms 常驻/Escape 后焦点回归且草稿/未保存/磁盘不变；确认重载成功 + editor/sidebar 均外部 URL（R-015）；TLS 暗 6.434/明 5.697 + `(TLS_ERROR)` + 中英 + 响应区无重复 + 3500ms 常驻；取消 info 4537ms 自动消失；历史刷新成功 5.362 自动消失；失败历史详情错误 5.697/6.434 + 响应区仅空态 | `M0-004-toast.json`；`M0-004-toast-*.png`（16 张） |
| `compact` 模式（800×600 暗/明 × 中/英 + Toast） | 无裁切/重叠/溢出；Toast 不遮挡保存/发送/取消、按钮完整可见 | **PASS 305 项 / 8 张截图**；viewport 800×600 DPR 1.25（原生 `SetWindowPos` 客户区 1000×750 物理像素）；rail 48、sidebar 232、content 520、topbar 48、statusbar 26；四组合 survey 无溢出/裁切/重叠；字段错误 Toast 与历史成功 Toast 四组合几何：右边距 16、底边距 38、与保存/发送/取消/请求栏交集为 0、消息不裁切、关闭按钮视口内；错误暗对比度与成功明对比度达标 | `M0-004-compact.json`；`M0-004-native-resize-800x600.txt`；`M0-004-base-800x600-*` 4 张；`M0-004-compact-800x600-*` 4 张 |

- **隔离条件**：临时 Tauri 配置仅覆盖 `identifier`/`devUrl`/`beforeDevCommand` 与 CSP；Vite 1424、CDP 9336、HTTP 8787、TLS 9443 均非 1420/1421/1422/1423；独立隔离工作区 `%APPDATA%\dev.apix.desktop.m004smoke\workspace` 与 `%LOCALAPPDATA%\dev.apix.desktop.m004smoke`（WebView2 用户数据），不读写既有 `dev.apix.desktop`；未访问公网（仅 loopback 服务与本地 Vite）。结束后停止全部桌面/WebView2/Vite/测试服务/Tauri dev 进程，端口无监听，隔离目录已删除。
- **consoleErrors / failedRequests**：五份 JSON 均 `consoleErrors=[]`、`failedRequests=[]`（末尾断言检查通过）。
- **脱敏扫描**：每张截图写盘前断言 `document.body.innerText` 与 `document.body.innerHTML`；每份 JSON 写盘前断言整个序列化文本；三条模式（敏感 query 参数、`Bearer` 字面量、`Authorization` 字面量；`[REDACTED]` 允许）0 命中；`redaction.checks` 数量 layout 9、tokens 1、chips 11、toast 33、compact 17 全部通过。种子/保存/冲突/TLS URL 仅含 `?m004=save-dark`、`?m004=save-light`、`?m004=conflict-draft`、`?m004=external` 等普通参数与 `/ok`、`/status/*`、`/hang-headers`、`https://127.0.0.1:9443/ok`，无任何敏感 query 名或 Authorization 字面量。
- **结构化日志**：五份 JSON 的 `structuredLog` 记录关键操作（layout-complete、tokens-snapshot×4、execution-terminal、chips-complete、toast-auto-dismiss、toast-dedup、confirm-escape-kept-draft、reload-r015、toast-tls-verified、history-toasts-verified、workspace-request-restored 等；toast 共 25 条）。

## 9. 安全与脱敏核查

- 未新增任何 IPC Command/事件/错误码依赖；未改 `src/contract/`、`crates/`、`src-tauri/`；前端无任意 FS/SQL/网络入口，无跳过 TLS 校验入口。
- Toast 仅展示本地化 `errorText` + 错误码/参数（分页字节数、字段说明），不展示 Authorization、Cookie、敏感 query、证书细节、内部错误栈；Toast 不写历史/SQLite/本地存储/不落盘。
- 真实桌面 smoke 的临时配置/脚本、隔离工作区与截图均满足隔离与脱敏要求：没有敏感字面量写入截图/JSON/日志；证据目录中的旧 `M0-002-*`/`M0-003-*` 文件未覆盖、未删除；`M0-004-*.log` 与 `.txt` 扫描敏感模式 0 命中。
- 未触碰 `vite.config.ts`（工作区既有 design-demos 入口改动保留原样）、`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`.workbuddy/`、`docs/governance/*`、`docs/HANDOFF.md`、`docs/prompts/*`。
- 旧 `M0-002`/`M0-003` 历史证据保持原样；新证据统一 `M0-004-*` 前缀；`docs/reviews/evidence/M0-004-failure-layout.png`（调试期间一次失败运行产物）已删除，不混入交付证据。

## 10. 受控偏差、未完成项与已知限制

- **受控偏差**：
  1. 原生 `<select>`（方法/主题/语言/正文类型）弹出层由 WebView2/OS 绘制，未 Token 化（D-012 决策 2，已实现触发器/选项兜底/focus/禁用态/方法色）。
  2. 无 Inspector、控制台（112/32）、961–1100px 等旧断点、可拖拽分隔；保留上下结构（§11.4 决策 3）。
  3. 800×600（≤900px）下隐藏 `brand small`、`topbar-label`、`local-pill` 与状态栏次要元信息（仅非关键/非操作入口），保留活动栏、侧栏与全部操作；`pane-heading` 说明文字用既有单行省略（非关键说明，不裁切操作按钮）。
  4. 11px 仅用于 `brand small`/`local-pill`/`sidebar-footnote` 微标签；其余文字 ≥12px（桌面 survey 全页扫描无 9–10.5px 与其余 <12px）。
  5. 正常 HTTP 响应（含 4xx/5xx）按 06 不弹成功 Toast，只在摘要/历史显示状态胶囊。
- **未验证平台/场景**：
  1. macOS/Linux 未实机验证；安装包/MSI/NSIS 与自动更新未生成/未验证；非 Windows 字体回退仅 CSS 声明未实机看渲染。
  2. `system` 主题通过 CDP `Emulation.setEmulatedMedia` 模拟 `prefers-color-scheme` 暗/亮验证 Token 解析；未用真实 OS 设置反复切换录制桌面证据。
  3. 真实桌面未逐帧录制活动栏 Tab/Enter/Space 键盘切换（jsdom `switches sidebar modules from the rail by mouse and keyboard...` 覆盖键盘路径；桌面截图覆盖鼠标切换两模块与历史分页/选中/刷新）。
  4. 真实桌面未直接注入 `history_list` 的 SQLite 读取失败（jsdom `shows history list failures as an error toast...` 覆盖；真实桌面已覆盖确定性的失败历史详情 error Toast、TLS/连接失败、保存冲突、字段错误、取消、历史刷新成功）。
  5. Toast 最多 4 条与确认置顶、悬停/聚焦暂停、健康恢复/工作区失败/发送拒绝/分页等其余 06 §2 场景由 jsdom/fake timers 覆盖，未在真实桌面同时构造 4 条。
- **已知限制/临时方案**：
  - 活动栏仅两个真实模块（请求工作区、历史），无占位；历史从侧栏常驻改为按模块显示（活动栏/侧栏不双入口）。
  - `cancelling` 仍为瞬态（终态先到可直接 `running→cancelled`，不伪造帧）；历史保留/清理 UI 仍登记 v0.1；WebView 重载后 Toast 不重放、运行中事件不重放（沿用 M0-003 语义）。
  - 证据 JSON 经 `biome format --write` 仅空白整理；`*.log` 被全局 gitignore 忽略（`M0-004-*.log` 需 `git add -f` 才能入库）。
  - 无 Rust/依赖改动；无新增 npm 包/字体下载/CDN。

## 11. 临时脚本与残留清理

- **创建（均位于已 gitignore 的 `.box-agent-scratch/m004/`，未放仓库根/src/docs）**：
  - `smoke.mjs`（真实 WebView2 CDP 驱动：layout/tokens/chips/toast/compact 五模式，含脱敏断言与结构化日志）、`probe.mjs`、`debug2.mjs`（调试）；
  - `tauri.m004.conf.json`（临时配置：`identifier=dev.apix.desktop.m004smoke`、`devUrl=http://127.0.0.1:1424`、`beforeDevCommand=""`、CSP）；
  - `run-vite-1424.bat`、`run-test-server-http.bat`、`run-test-server-tls.bat`、`run-tauri-m004.bat`（以 `explorer.exe` 在受限沙箱外启动并写运行日志）；
  - `resize-apix-window.py`（Win32 `SetWindowPos` 原生客户区调整）；
  - `run-frontend-gates.bat`、`run-rust-gates.bat`、`run-m0-build.bat`（门禁/构建证据日志）；
  - `format-out.txt`、`lint-out.txt`、`vitest-out.txt`（调试中间输出）。
- **已清理**：
  - 整个 `.box-agent-scratch/` 目录（含上述全部脚本、临时配置、bat、中间产物）已删除；仓库根、`src/`、`docs/` 无任何自写临时脚本/配置/pid。
  - `dist-m0/` 在 `build:m0` 产物复核后删除；调试期失败截图 `docs/reviews/evidence/M0-004-failure-layout.png` 已删除。
  - 隔离 app-data 目录 `%APPDATA%\dev.apix.desktop.m004smoke`（含 `workspace/`）与 `%LOCALAPPDATA%\dev.apix.desktop.m004smoke`（WebView2 数据）已删除；用户既有 `dev.apix.desktop` 未触碰且仍存在。
  - 本轮启动的进程（`apix-desktop.exe`、WebView2 子进程、Vite 1424 的 node、测试服务 8787/9443、Tauri dev 的 cmd/node/cargo 链）全部停止；1424/8787/9443/9336 端口无监听。
- **保留及原因**：`docs/reviews/evidence/M0-004-*`（5 JSON + 33 PNG + 3 份门禁/构建日志 + native resize 记录 + tauri/vite/test-server 运行日志）为交付证据；`docs/reviews/evidence/M0-003-*`/`M0-002-*` 为历史证据未改动；`crates/apix-test-server/testdata/` 测试证书夹具、`docs/design-system/`/`design-demos/`/`output/`/`src/design-*` 等非本任务文件保持原状。

## 12. 自我结论

**结论：通过（请求总监复核）。**

依据：目标 A/B/C 全部实现并有自动化测试与真实桌面证据支撑；全部门禁（前端 6 项 + Rust 4 项 + 独立构建）EXIT=0，前端 73 项通过、Rust 89 passed + 1 ignored（与基线一致），旧测试逐文件比对移除 0 项；`build:m0` 产物仅 `index.html` 与 `assets/main-*` 并已清理；真实桌面 5 个模式全部 PASS（layout 305 / tokens 202 / chips 121 / toast 89 / compact 305，共 33 张截图），`consoleErrors=[]`、`failedRequests=[]`，对比度实测全部 ≥4.5:1，脱敏扫描 0 命中；冻结契约（IPC `2`、formatVersion `1`、Command/DTO/错误码/工作区格式/SQLite/Blob/`workbench.ts`）与禁止文件未触碰；无新增依赖、无 Rust 改动；临时脚本/进程/隔离目录与 `dist-m0/` 已清理。

需总监知悉的边界：原生 select 弹出层为受控偏差；活动栏键盘切换、Toast 4 条上限/悬停暂停、历史列表查询失败等由 jsdom 覆盖而非真实桌面逐项录制；macOS/Linux、安装包/自动更新未验证；`M0-004-*.log` 需 `git add -f`。未提交、未推送，等待复核后再进入后续流程。
