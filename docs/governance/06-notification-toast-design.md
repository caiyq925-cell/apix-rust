# APIX 通知与反馈设计（统一 Toast 方案）

- 文档编号：06
- 状态：产品方案已确认（2026-12-21，永哥；决策 D-013），**已纳入 M0-004 提示词（`docs/prompts/M0-004-visual-migration-and-toast.md`，ready，待开发实现）**
- 适用范围：APIX 桌面应用全部操作反馈、异常信息与确认提示
- 关联基线：`02-product-ui-baseline.md`（§2/§6/§8）、`05-visual-style-baseline.md`（当前生效 **§14 v3.0 Route A** 的 Token 与反馈视觉；§4/§7.7 仅历史参考）、`01-architecture-baseline.md`（不改 IPC/存储）
- 实现归属：**M0-004（已实现并 accepted，复核 `docs/reviews/M0-004-review.md`）**；M0-003 已完成收口，不实现本方案、不移除现有提示。

> 本文是产品交互与呈现规范，不改变任何功能逻辑、数据结构、IPC 契约、执行/取消状态机或保存冲突判定。与 05 视觉基线冲突时，颜色/字体/尺寸取值以 05 §14 v3.0 Route A 为准；本文只规定"什么消息在哪里、以什么方式出现"。

---

## 1. 决策结论

1. **统一通道**：所有点击操作产生的成功提示、异常/错误信息，以及原本以内联提示条、错误横幅、内联确认条或弹框形式出现的提示，全部改为**右下角 Toast 通知**呈现。
2. **颜色语义**：成功提示使用**绿色文字**（`--apix-color-status-success`）；异常/错误提示使用**红色文字**（`--apix-color-status-danger`）。信息类使用 `--apix-color-status-info`，警告类使用 `--apix-color-status-warning`。不得只靠颜色表意，必须同时有状态图标/状态点与文案。
3. **移除内联与弹框提示**：删除当前直接渲染在页面内的提示条/横幅/内联确认条及其展示逻辑。同一条消息只允许出现一次（Toast），不得在请求区、响应区、侧栏或对话框中重复出现；不得保留"toast + 内联横幅"双写。
4. **状态与通知分离**：`未保存`/`已保存` 徽标、执行/历史状态胶囊、空态文案、按钮禁用与进行中文案、输入值属于**持续状态指示**，不是提示消息，必须保留且不迁入 Toast。Toast 消失后用户仍要能从这些状态判断真实状态（例如保存失败后草稿仍是"未保存"）。
5. **不改功能语义**：仅替换反馈的呈现通道，并同步文案、样式、测试断言与证据；不改变数据/存储/IPC/契约/执行握手与取消/保存冲突判定/脱敏规则。

---

## 2. 现状审计与消息映射

> 审计对象：当前工作区 `src/App.tsx`、`src/i18n.ts`、`src/styles.css`（含 M0-003 开发中的实现）。符号名为当前源码标识，下一轮允许重命名，但映射关系必须逐项覆盖。

| 现状来源（符号/样式） | 触发场景 | 现状呈现 | 目标呈现（Toast） |
| --- | --- | --- | --- |
| `workspaceError` / `.notice.error-banner` | 工作区初始化或刷新失败 | 请求区上方内联错误条 | 错误 Toast（红色、常驻）；可在关闭或后续工作区加载成功后清除 |
| `saveError` + `.conflict-reload-button` | 保存失败：`SAVE_CONFLICT`、`WORKSPACE_LOCKED`、`INVALID_INPUT`、`STORAGE_ERROR` 等 | 请求区内联错误条（冲突时内带按钮） | 错误 Toast（红色、常驻）；`SAVE_CONFLICT` 且草稿已持久化过时，Toast 内提供"重新加载最新版本"动作按钮；保存成功时以成功 Toast 取代 |
| `confirmingReload` / `.conflict-confirm[role="alertdialog"]` | 点击"重新加载最新版本" | 请求区内联警告确认条 | **常驻交互 Toast**（视觉仍为右下角 Toast，不弹独立模态框）：确认文案 + "保留草稿（取消重新加载）"（安全默认焦点）+ "确认重新加载（丢弃草稿）"；Escape 等同保留草稿；Tab/Shift+Tab 不逃出两个按钮；关闭后焦点回到"重新加载最新版本"按钮；未确认前绝不重载、不丢草稿、不改 YAML 字节 |
| `fieldErrors` / `.field-error-banner` | 保存或发送返回 `INVALID_INPUT` 字段错误 | 请求区内联字段错误列表 | 错误 Toast（红色、常驻）：标题 + 字段明细逐行（`字段: 说明`）；用户修改草稿、切换请求或手动关闭后消失；携带字段错误的错误 Toast 不叠加第二条重复标题 |
| `requestError` / `.notice.error-banner` | 发送被拒绝；取消 IPC 失败等 | 请求区内联错误条 | 错误 Toast（红色、常驻）；同一错误不得再在响应区出现 |
| `execution.error`（响应区） | 执行终态 `failed`（`CONNECT_FAILED`、`TRANSPORT_ERROR`、`TIMEOUT`、`TLS_ERROR`、`STORAGE_ERROR`、`CANCELLED` 等） | 响应区错误条（`错误文案 (CODE)`） | 错误 Toast（红色、常驻，包含错误码）；响应区不再重复错误文本，仅保留状态胶囊/摘要（TLS 仍显示"TLS 错误"胶囊与可区分的 TLS 文案） |
| `execution.phase === 'cancelled'` / `cancelledNote` | 用户取消并到达 `cancelled` 终态 | 响应区警告条 | 信息/中性 Toast（非红色），一次提示；状态胶囊显示"已取消" |
| `execution.previewTruncated` / `previewInvalidUtf8`；`historyDetail` 的 `truncationNotice` / `binaryNotice` / `historyBinaryNotice` | 大响应预览截断、非 UTF-8 响应、历史分页/截断 | 响应区 `.notice.info-banner` / `.warn-banner` | 结果产生（终态）或打开历史时发信息/警告 Toast（一次性，同一执行不重复）；响应区不再保留提示条，大小/已接收等仍由响应摘要和状态胶囊承载 |
| `historyDetail.error`；失败历史无正文时的 `errorCode` 提示 | 读取历史正文失败；打开失败执行（如 TLS 错误） | 响应区错误条 | 错误 Toast（红色、可含错误码）；响应区仅保留空态说明（"该执行没有正文"/"正文不可用"），不作为提示重复展示错误文案 |
| `historyError` / `.sidebar-note.error-text` | 历史列表加载或加载更多失败 | 侧栏内联错误文字 | 错误 Toast（红色、常驻）；后续刷新成功清除该错误 |
| `historyPagePrefix` | 打开历史正文且 `hasMore` | 响应区信息条"正文分页：已显示 X/Y 字节" | 信息 Toast（一次性，含已显示/总字节） |
| `historyResponseHeadersNote` | 打开历史后切到"响应头"标签 | 响应区信息条"M0 历史不持久化响应头。" | 信息 Toast（同一历史条目只提示一次，避免反复切换刷屏） |
| 成功提示（新增统一 Toast） | 保存成功；重新加载最新版本成功；显式点击"刷新历史"成功；显式点击"重试健康检查"成功 | 无（仅状态变化）或徽标变化 | 成功 Toast（绿色文字，自动消失）。保存时若保存期间又有新编辑未纳入，成功 Toast 须说明"已保存已提交版本，较新编辑仍未保存"（或等义文案），避免误以为全部已保存 |
| **不弹成功 Toast 的操作** | 切换主题/语言/标签/响应标签、编辑输入、增删行、新建空白请求、选择请求或历史条目、发送请求正常返回（含 4xx/5xx 有效 HTTP 响应） | 结果本身已即时呈现 | 不额外弹 Toast；响应区与状态胶囊即结果。仅 `failed`（传输/TLS/超时/存储等）才发错误 Toast |

### 2.1 必须删除的内联呈现与展示逻辑

- `src/App.tsx`：所有 `.notice`、`.error-banner`、`.info-banner`、`.warn-banner`、`.field-error-banner`、`.field-errors`、`.conflict-confirm`、`.sidebar-note.error-text` 的 JSX 条件渲染，以及仅为渲染这些元素存在的重复状态（如 `workspaceError`、`saveError`、`historyError`、`historyDetail.error` 的横幅分支等）；与 Toast 状态合并或迁移后不得保留死状态。
- `src/styles.css`：删除上述内联提示样式（错误横幅、信息/警告条、字段错误横幅、冲突确认条、侧栏错误文字）；不保留可复用的死 CSS。Toast 样式按 §3 新建。
- 保留：`dirty-badge`、`saved` 徽标、`.status-chip`、`.status-led`、`.response-empty`、按钮文案（保存中/取消中）等持续状态，不属于提示。
- 全局检索验收：`src/` 中不得再存在内联提示横幅渲染；页面 DOM 中同一事件只会命中 Toast，不会再出现页面内 banner/alertdialog（交互确认 Toast 自身带 `role="alertdialog"`，属于 Toast 层）。

---

## 3. Toast 行为与视觉规范

### 3.1 位置、堆叠与布局

- 固定在**右下角**、状态栏上方：`right: 16px`、`bottom: calc(statusbar 高度 + 12px)`（按 05：状态栏 26px）；不遮挡、不替换状态栏，不改变应用整体布局与滚动位置。
- Toast 栈纵向排列、间距 8px；宽度 `min(360px, calc(100vw - 32px))`；正文可换行，长错误允许在 Toast 内部滚动（不把关闭/操作按钮挤出可视区）。
- 800×600 下不得遮挡"保存/发送/取消"等主操作按钮的点击区域（Toast 位于右下角响应区上方，属可接受覆盖；Toast 自身所有按钮必须可见、可点、可聚焦）。打开时不得引起主区域重排或滚动跳动。
- 层级高于内容与普通浮层、低于未来模态；同一时间只保留一个 Toast 区域容器（挂在应用根节点内，继承 `data-theme`）。

### 3.2 生命周期、去重与堆叠

- **成功 / 信息 / 警告**：自动消失（成功约 3–3.5s、信息约 4–5s、警告约 5–6s，具体值实现时可取整），可手动关闭；鼠标悬停或键盘焦点在 Toast 内时暂停计时（实现成本允许时）。
- **错误**：**常驻**，不自动消失，直到用户手动关闭，或由后续成功/上下文变化解决（例如重新保存成功、切换请求、重新加载成功、更新草稿清除字段错误）。避免错误一闪而过导致漏看；常驻错误不得无限累积。
- **交互确认 Toast**（冲突确认）：常驻，只能通过两个动作或 Escape 关闭，不因计时/失焦/切换标签自动消失；它是保存冲突保护的一部分，不得改成直接重载或静默丢弃草稿。
- **去重**：以稳定 key 标识（如 `workspace`、`save`、`confirm`、`field`、`request`、`execute`、`history`、`history-detail`、`reload`、`history-page`、`history-binary`、`response-truncated`、`response-binary`、`response-cancelled`、`health`）。同 key 新 Toast 出现时替换旧条并重置计时，不叠加刷屏。
- **堆叠上限**：同屏最多 4 条；超限时优先移除最旧的非常驻 Toast；仍超限则移出最旧的常驻项（交互确认 Toast 始终保留并置顶）。关闭一条后其余自然上移，不产生遮挡。
- **不抢焦点**：非交互 Toast 出现不移动焦点；交互确认 Toast 例外（见 3.4）。

### 3.3 视觉（严格消费 05 Token，不新增裸色值）

| 项 | 规范（当前 Route A v3.0，见 05 §14；旧 Dracula/Graphite 色值已废止） |
| --- | --- |
| 表面 | `--apix-color-bg-raised`（深 `#202228` / 浅 `#ffffff`）；不透明背景，避免内容透出影响阅读 |
| 边框/圆角/阴影 | 1px `--apix-color-border-strong`（深 `rgba(255,255,255,.24)` / 浅 `rgba(17,24,39,.24)`）；`--apix-radius-md`（6px，微倒角，非胶囊）；`--apix-shadow-popover`（1px 硬边微光 `0 0 0 1px`，无模糊投影） |
| 内边距/间距 | 12px；图标与文字间距 8px；动作按钮间距 8px；4px 网格 |
| 正文 | `--apix-font-size-300` 13px / `--apix-line-height-300` 20px；错误码、路径等可等宽；正文最小不低于 12px |
| 成功文字 | `--apix-color-status-success`（深 `#10b981` / 浅 `#047857`）；左侧 3px 状态条与成功图标同色 |
| 错误文字 | `--apix-color-status-danger`（深 `#ef4444` / 浅 `#b91c1c`）；左侧 3px 状态条与错误图标同色 |
| 信息 / 警告 | 文字分别用 `--apix-color-status-info`（深 `#22d3ee` / 浅 `#0369a1`）与 `--apix-color-status-warning`（深 `#f59e0b` / 浅 `#b45309`），配套 subtle 底或左侧条；中性取消提示按信息类处理，不得用红色 |
| 关闭按钮 | Ghost 图标按钮（×），默认 `text-muted`，悬停 `bg-hover` + `text-primary`，可聚焦且有 aria-label（中英文） |
| 动作按钮 | 按 05 §14 幽灵/次级/危险按钮 Token（32px 高、`--apix-button-radius` = 4px 微倒角、1px 边框；“保留草稿”为安全默认焦点；“确认重新加载（丢弃草稿）”不得做成默认强调色）；按钮文字不遮挡消息正文 |
| 对比度 | 明暗主题下 Toast 文字与 `bg-raised` 对比度 ≥ 4.5:1，验收需实测并记录 |
| 主题 | 跟随 `.app[data-theme]`（dark/light/system 保持现有机制）；明暗截图都要验证，不新增独立主题状态 |
| 动效 | 可选淡入/轻微位移（160ms 淡入 + 4px 位移）；遵守 `prefers-reduced-motion`，不阻塞操作、不新增长时间动画 |

> 注：Toast 已接入统一 Token 体系；当前生效取值为 05 §14 v3.0 Route A（`src/tokens.css`），禁止在 Toast 样式中写裸 `#xxxxxx` / 裸字号 / 裸圆角 / 裸阴影；状态与持续状态徽标（如 URL 栏 `已保存/未保存` 辅助文本）仍保留在页面内，不进 Toast。

### 3.4 可访问性与国际化

- Toast 区域为常驻 `aria-live` 容器（挂载一次）；成功/信息用 `role="status"`（polite），错误用 `role="alert"`（assertive），不重复播报同一消息（同 key 替换）。
- 交互确认 Toast 保留 M0-003 C1-2 的键盘语义：`role="alertdialog"`、`aria-modal="true"`、`aria-label` 为确认问题、打开时焦点落在"保留草稿（取消重新加载）"、Tab/Shift+Tab 严格在两个按钮间循环、Escape 等同保留草稿、关闭后焦点回到"重新加载最新版本"按钮（若该按钮所在冲突 Toast 重新出现则聚焦它）；不确认绝不重载。
- 每个 Toast 有可访问关闭按钮（`aria-label`：关闭/通知关闭，中英文）；错误码/字段名等关键文本可被读屏读取。
- 文案不得只靠颜色区分：成功/错误须有图标或状态点 + 语义文本；颜色仅强化类别。
- 所有新增文案进 `src/i18n.ts`（中英成对），组件不得硬编码；**已显示的 Toast 在切换语言后文案应随之切换**（保存/错误等 Toast 在英文界面必须显示英文；可用结构化存储并在渲染时翻译，不要把已翻译字符串永久存死）。
- 安全：Toast 文案沿用现有脱敏后的错误文本，不展示 Authorization、Cookie、query 敏感值、证书细节或内部错误堆栈；Toast 不进历史、不落盘、不写 SQLite、不新增 IPC。

### 3.5 建议新增 i18n 键（名称可调整，中英必须齐全）

`saveSuccess`（保存成功 / Saved successfully）、`saveSuccessDraftRemains`（已保存已提交版本，较新编辑仍未保存 / Saved the submitted revision; newer edits are still unsaved）、`reloadedLatest`（已重新加载最新版本 / Latest version reloaded）、`reloadFailed`（重新加载失败 / Reload failed）、`loadFailed`（加载失败 / Load failed）、`historyRefreshed`（历史已刷新 / History refreshed）、`healthRecovered`（内核连接已恢复 / Kernel connection restored）、`toastDismiss`（关闭通知 / Dismiss notification）、`responseBodyUnavailable`（正文不可用 / Body unavailable）。其余沿用现有 `saveFailed`、`saveConflict`、`conflictReload`、`conflictConfirmPrompt`、`conflictConfirmReload`、`conflictKeepDraft`、`requestInvalidFields`、`historyLoadError`、`historyDetailError`、`truncationNotice`、`binaryNotice`、`historyBinaryNotice`、`historyPagePrefix`、`historyResponseHeadersNote`、`cancelledNote`、`tlsFailed`、`networkFailed`、`timeoutFailed`、`workspaceLocked`、`validationFailed` 等键。

---

## 4. 实现约束（给下一轮的边界）

1. **只改反馈通道**：不新增 IPC Command、不改 IPC `"2"`、不改 `formatVersion 1`、不改工作区 YAML、SQLite 历史、Blob 与执行/取消状态机；不引入网络或新运行时依赖。
2. **单一来源**：同一错误/提示只能由一个 Toast 渲染；不允许"Toast + 内联横幅"同时存在，也不允许同一失败在请求区和响应区各显示一次。
3. **删除彻底**：删除 `§2.1` 列出的内联提示 JSX 与死状态、死 CSS；不复用旧 `.notice` 类名作 Toast 类名，避免选择器与断言混淆。
4. **错误常驻与上下文清理**：`save`/`field` 错误在用户修改草稿或切换请求后可清除；`workspace` 错误在下次加载成功后清除；`history` 错误在刷新成功后清除；`confirm` 只能由显式动作/Escape 关闭；不要用 sleep/轮询伪造状态或动画。
5. **状态机与保护不回退**：保存失败保留 Dirty；`SAVE_CONFLICT` 必须先点"重新加载最新版本"再经确认才重载，YAML 不被草稿覆盖；执行握手/早取消/旧事件隔离/终态先达等规则不变；`TLS_ERROR` 仍与 `CONNECT_FAILED`/`TRANSPORT_ERROR`/`TIMEOUT` 区分。
6. **不改测试标准的底线**：可以改写依赖内联 DOM 位置/类名的断言，但不得删除或弱化行为断言；测试总数只增不减。

---

## 5. 与既有验收条款、证据的关系

| 既有条款 | 处理 |
| --- | --- |
| M0-002-R1 P1-001（保存冲突两步确认、草稿保护） | **语义保留**，仅载体从内联确认条变为常驻交互 Toast；键盘与焦点行为保留并补 Toast 下的回归测试 |
| M0-003 C1-2（冲突确认键盘可访问） | 同上：`role="alertdialog"`、初始焦点、Tab 循环、Escape、焦点归还保留；旧截图 `M0-003-conflict-*.png` 为历史证据，下一轮重拍 |
| M0-003 C2（TLS 失败状态与 800×600 中英文证据） | TLS 失败从"横幅 + chip"改为"红色错误 Toast + chip"；旧 `M0-003-compact-*.png` / `M0-003-smoke-*.json` 保留为历史，下一轮以 `M0-004-*` 重拍并更新断言 |
| M0-003 其它内联提示断言（历史错误、字段错误、取消/截断提示等） | 下一轮改为 Toast 断言（文本与角色不变或升级，位置变化） |
| `05-visual-style-baseline.md` §7.7 | Token 规则已覆盖 Toast；本方案不修改任何 Token 取值，只确定 Toast 为唯一反馈载体 |

> 旧证据不覆盖、不删除；新证据统一前缀 `M0-004-`。

---

## 6. M0-004 验收清单（本方案部分）

1. **无内联提示残留**：`src/` 无 `.notice`/`.error-banner`/`.info-banner`/`.warn-banner`/`.field-error-banner`/`.conflict-confirm` 的渲染与死样式；页面、侧栏、响应区不再出现提示横幅或内联确认条；同一事件不会同时在 Toast 与页面出现。
2. **颜色正确**：成功 Toast 文本实测为绿色（`status-success` 取值）、错误 Toast 为红色（`status-danger` 取值）；明暗主题对比度 ≥4.5:1 并记录；非只靠颜色表意。
3. **冲突链路**：红色冲突 Toast 带"重新加载最新版本"→ 点击出现常驻确认 Toast（不自动消失、不重载）→ Escape/保留草稿不丢草稿且焦点回到触发按钮 → 确认后才重载 → 成功绿色 Toast 且 Dirty 清除 / 失败红色 Toast；`role="alertdialog"` 键盘回归通过。
4. **生命周期**：成功自动消失、错误常驻可关、同 key 去重、堆叠上限、关闭按钮可访问、非交互 Toast 不抢焦点；重复点击保存/刷新不刷屏。
5. **消息映射全覆盖**：§2 表中每一行都有对应 Toast 与测试（保存成功/失败/冲突/确认、字段错误、发送拒绝、执行失败/TLS、取消、历史加载/正文读取/失败原因、分页、响应头说明、工作区失败、刷新历史成功、健康检查重试成功）。
6. **回归**：全部前端与 Rust 门禁通过；既有保存/执行/取消/历史分页/脱敏/TLS/800×600 行为测试保留并通过（只改呈现断言）；新增 Toast 单测与 App 集成测试（含语言切换后已显示错误 Toast 文案更新）。
7. **真实桌面证据**（Windows 11 + WebView2，隔离标识符/工作区/端口，不读写既有 `dev.apix.desktop`）：保存成功绿色 Toast、保存冲突红色 Toast + 操作、确认 Toast 键盘、TLS 失败红色 Toast、历史失败、明/暗主题与 800×600 中英文截图；结构化日志与证据存 `docs/reviews/evidence/M0-004-*`。
8. **文档与清理**：`docs/development.md` 更新测试/证据说明；按既定制度清理临时脚本与残留，总结列清单。

---

## 7. 明确不做 / 待确认

- 不做通知中心、通知历史、Toast 持久化/跨重启重放、声音、系统通知、托盘提醒。
- 不做可配置位置/样式主题/拖拽排序；不做 Undo（冲突重载已有显式确认）。
- 不改任何状态机、错误码、数据格式、IPC、存储；不把复杂表单/多字段弹窗整体塞进 Toast。
- **默认不为"发送成功"弹成功 Toast**（响应区与状态胶囊即结果，避免每次请求都弹提示）。若产品希望所有发送也弹绿色成功提示，请在 M0-004 开工前确认，可在不改变本方案结构的前提下加入 `execute` 成功 toast。
- 旧 `docs/design-system/`、`design-demos/`、`src/design-*` 不参与本方案；视觉一律以 05 为准。

---

## 附：与 05 视觉基线的关系

- 05 §7.7 已规定 "Toast、错误条和状态栏反馈使用 `bg-raised`、`border-strong`、`shadow-popover`"；本方案将 Toast 确立为**唯一**操作反馈载体（错误条被移除），因此旧的内联条样式不再实现。
- 05 §4 的状态色 Token（`status-success` / `status-danger` / `status-warning` / `status-info` 及 subtle 变体）是本方案颜色映射的唯一来源；明暗取值与对比度以 05 及规范 Token CSS 为准。
