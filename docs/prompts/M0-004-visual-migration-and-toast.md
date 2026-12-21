# 开发任务 M0-004：视觉基线 v1.0 全量落地、48px 活动栏与统一右下角 Toast

- 状态：ready，待用户转交开发 AI（2026-12-21）
- 前置条件：M0-003 已通过总监复核并 accepted；M0-003 验收基线 commit `b12909e0f28565f85f0fb36c620c36ef885bae27`（`feat: establish accepted M0-003 hardening baseline`，同批含 05/06 治理文档与 9 张历史 PNG 脱敏）
- 范围：05 视觉基线全量迁移（含 D-012 三项决策）、06 统一右下角 Toast（D-013）、R-015 列表摘要刷新修复、明暗双主题真实桌面证据与文档
- 禁止：提交/推送/rebase/reset/clean/改 Git 配置；覆盖非任务文件；伪造未执行证据或未验证平台结论

## 直接转交开发 AI 的提示词

你是 APIX 开发工程师。项目根目录 `D:\Users\AI\apix-rust`。开始前先读：

1. `docs/HANDOFF.md`、`docs/governance/` 全部基线，**重点 `05-visual-style-baseline.md` 与 `06-notification-toast-design.md` 全文**，以及 `02-product-ui-baseline.md`、`03-delivery-governance.md`、`04-roadmap-and-status.md` 第 8 节
2. `docs/governance/assets/apix-style-v1.0-tokens.css`（规范 Token 原文，取值以它为准）与归档 `docs/governance/assets/APIX-UI-Style-Guide-Scheme01-v1.0.docx`
3. `docs/reviews/M0-003-summary.md`、`docs/reviews/M0-003-review.md`（特别是第 6 节非阻塞项）、`docs/development.md`
4. 当前实际源码：`src/App.tsx`、`src/styles.css`、`src/i18n.ts`、`src/workbench.ts`、`src/App.test.tsx`、`src/workbench.test.ts`、`src/contract/client.test.ts`、`src/contract/client.ts`
5. 当前 `git status --short --branch` 与 `git log -3 --oneline`

当前验收基线为 `b12909e`（完整 hash `b12909e0f28565f85f0fb36c620c36ef885bae27`）。本任务**不得提交、不得推送、不得 rebase/reset/clean/改 Git 配置**；不得修改或删除 `design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`vite.config.ts`（含其中 design-demos 入口）、`.workbuddy/`；不得触碰既有用户 workspace `dev.apix.desktop` 与 1420 端口。不得新增 biome 排除范围或把 `src/` 移出门禁。不得回退 M0-001/M0-002/M0-003 已验收的功能、权限、质量门禁与行为语义。

若发现基线与现状冲突，先列出偏差再继续。

### 本任务冻结的契约与边界

1. **纯表现层迁移**：IPC 版本保持 `"2"`、工作区 `formatVersion` 保持 `1`、Tauri Command 列表、DTO/事件形状、错误码、工作区 YAML、SQLite 历史、Blob、执行握手/取消状态机（`src/workbench.ts` 的状态转换）、保存冲突判定与草稿保护、历史/日志脱敏规则**一律不改**。不需要修改 Rust 业务代码；若你认为确有非改不可的 Rust 改动，必须先停在总结中说明理由与影响，不得擅自扩大范围。
2. **不新增运行时依赖**：不引入 UI 组件库、图标包、字体 CDN、CSS 框架或网络请求；图标用内联 SVG 或纯文本符号；字体只用 05 指定字体栈并回退到本机 `Segoe UI` / `Microsoft YaHei` / `Cascadia Code` / `Consolas`，不得下载字体。
3. **不改治理基线文本**：`docs/governance/00`–`06` 与 `docs/governance/assets/` 只读；若发现规范缺口/冲突，记录到总结的「偏差 / 待决」，按最接近 05 的方案实现，不得擅自修改或新增规范 Token 取值。`docs/design-system/` 等未跟踪旧资料不触碰（见 C3）。
4. **不伪造证据**：判断以真实桌面 WebView2 与实测计算值为准；旧 `M0-003-*` / 更早证据不覆盖、不删除，新证据统一前缀 `M0-004-`。

---

## 目标 A（P1）：05 视觉基线全量落地

### A1 Token 接入与主题

- 将 `docs/governance/assets/apix-style-v1.0-tokens.css` 的 Token 落到应用样式入口（建议 `src/styles.css` 顶部独立 Token 区，或 `src/tokens.css` 由 `src/styles.css` `@import`；取值逐项与规范一致，不得改写数值）。规范文件本身保持只读。
- 根节点改为 `<div className="app apix-app" data-theme={theme}>`（保留 `.app` 与现有 `data-theme` 钩子/测试选择器，新增 `.apix-app` 或等效 Token 挂载点）；继续使用现有 `theme` 状态与 `data-theme="dark"|"light"|"system"` 机制，不新增 JS 主题状态、不改主题持久化/系统监听/切换流程。
- **`system` 主题必须补齐**：规范 Token CSS 只给出 dark/light 两套。实现时 dark 作为 `.apix-app` 默认（同时覆盖 `[data-theme="dark"]`），并复制 light 取值块到 `@media (prefers-color-scheme: light)` 下的 `.apix-app[data-theme="system"]`，同时设置 `color-scheme: light`；`data-theme="system"` 在 dark 偏好下继续用默认 dark 块与 `color-scheme: dark`。必须有测试/实测证明三种 `data-theme` 的 Token 解析正确。
- 删除/替换旧 `.app` 变量（`--surface`、`--surface-raised`、`--surface-muted`、`--border`、`--text`、`--muted`、`--accent`、`--accent-background`、`--danger`、`--good` 等）与全部旧裸色；不得两套变量并存。
- 焦点：按 05 使用 `border-focus` 1px + 2px `focus-ring`（错误态 `focus-danger`），替换旧全局 `outline: 2px solid var(--accent)`；按钮、输入、原生 select、标签页、列表项、活动栏、Toast 关闭/动作按钮都必须有清晰可见的键盘焦点，禁止 `outline: none` 无替代。
- 禁用态用 `bg-disabled` / `text-disabled` / `border-default`，不得再用整体 `opacity` 表示禁用（含按钮、输入、图标按钮）。
- 字体：`--apix-font-family-ui` / `--apix-font-family-mono`；默认正文 13/20；层级按 05 §5；字重只用 400/500/600；中文说明行高 1.5–1.7，代码 1.6–1.75；**删除所有 9px–10.5px 字号**——11px 仅限非关键微标签（快捷键、极小注记），正文/标签/表头/元数据/按钮一律 ≥12px。
- 保留/遵守 `prefers-reduced-motion`；如无新动画则不加动画，仅可替换既有过渡为 `--apix-duration-*` / `--apix-easing-standard`。

### A2 外壳尺寸、表面层级、48px 活动栏与 800×600

1. **表面层级**：画布 `bg-canvas`、侧栏/状态栏/顶栏 `bg-panel`、主工作区（请求区/响应区/编辑区）`bg-surface`、抬升浮层 `bg-raised`、输入/控件 `bg-control`、响应正文代码区 `bg-code`；面板与标签页保持直角 `radius-none`，不新增卡片；阴影只用于菜单/Toast/模态。
2. **固定尺寸**：顶栏 `48px`；活动栏 `48px`；侧栏默认 `232px`，最小 `200px`；文档标签 `36px`；标准控件/输入/请求栏控件/列表行 `32px`；状态栏 `26px`；菜单/Toast 圆角 `8px`（`radius-lg`）、对话框 `12px`。
3. **48px 活动栏（D-012，必须实现）**：
   - 最左列、侧栏（232px）左侧；只允许承载当前**真实存在**的两个模块：**请求工作区**与**历史**；禁止禁用态、占位、`即将上线` 入口，不得借机新增功能页。
   - 每项 `48×48` 命中区、图标 `20px`（内联 SVG，`--apix-size-icon-lg`）、中英文可访问名称（`aria-label` 或可见/隐藏文本，随语言切换）、键盘可达（Tab + Enter/Space）。
   - 视觉：默认 `text-muted`；悬停 `bg-hover` + `text-primary`；当前模块 `bg-selected` + `text-primary` + `2px` accent 指示（方向统一，左右皆可但需一致）；focus ring 不被裁切；选中态同时对读屏可辨（如 `aria-current="page"` / `aria-pressed` / tab 语义，任选其一并一致）。
   - 模块切换：默认「请求工作区」；选择「历史」时显示历史面板（列表、刷新按钮、加载更多、选中态、错误语义全部保留），选择「请求工作区」时显示集合/请求列表（新建、计数、集合名、列表、选中全部保留）。切换只改变可见模块，不清空/不丢失草稿、历史数据、分页游标或选中状态；不新增 IPC。
   - 允许为适配活动栏把历史区从侧栏常驻改为按模块显示；**不得删除历史入口或弱化任何历史行为**。现有依赖"历史列表常驻可见"的测试步骤可改为先切换模块，但测试断言只能改写呈现部分，行为断言不得删除或放宽。真实桌面证据必须覆盖两个模块切换与历史分页/选中仍可用。
   - 800×600 下不得裁切/重叠，不得擅自删除入口；若确实放不下须如实报告（预期可放下）。
4. **侧栏**：`width: var(--apix-size-sidebar)`，最小 `var(--apix-size-sidebar-min)`；删除 `@media (max-width: 900px)` 下 195px 的收缩（低于 200 下限），800×600 保持 ≥200px（建议 232px，由实测确认主区域仍可用）；列表行高 32px、圆角 0、字号 ≥12px；默认 `text-secondary`、悬停 `bg-hover`+`text-primary`、选中 `bg-selected`+`text-primary`（历史选中可加 2px accent 左边线）；侧栏小标题/元信息 12px/500–600；`sidebar-note`/计数/`sidebar-footnote` 等 ≥12px（footnote 可用 11px 非关键微标签）；`.method-tag` 固定宽度并按 GET/POST/PUT/DELETE 使用 `--apix-color-method-*`（只给方法名着色），URL 文本从同一竖线开始、长文本省略沿用现有逻辑。
5. **顶栏**：48px 高；品牌标题 18/26 600、品牌标记比例协调、副标题/微标签 11–12px（不得 9px）；工作区名、`local-pill`、主题/语言 `select` 与控件统一 32px 高、radius 6、`bg-control`/`border-control`、`focus-ring`；800×600 中英文下不溢出、不换行错位、不遮挡。
6. **标签页与内容子标签**：`.tab-strip` 36px；请求标签默认 `bg-surface` + `text-muted` 无顶部指示，激活 `bg-canvas` + `text-primary` + 顶部 2px accent；未保存圆点 `.tab-dot` 与 `dirty` 绑定：`dirty=true` 时 `--apix-color-accent-default`，非 dirty 保持中性/按现有语义，不改标签文字颜色；内容子标签（请求参数/请求头/正文、响应体/响应头）统一 36px：默认透明 + `text-secondary`，激活 `text-primary` + 600 字重 + 底部 2px accent（当前边框式激活态需改）。
7. **请求/响应区域**：保留现有上下结构（D-012 第 3 条：不强制 45/55 双栏，不新增拖拽分隔交互）；结构分隔线 1px `border-default`；请求区/响应区 `bg-surface`；响应摘要元信息 12px、状态数字等宽 + `tabular-nums`；响应正文 `<pre>` 使用 `bg-code` + `code-text`、等宽 12–13px、行高 1.6–1.75，按原文保留换行/不自动折行策略；响应头表格：表头 12px/500 `text-muted`，键列 `text-primary` 等宽固定列宽、值列 `text-secondary` 等宽、行分隔 `border-subtle`、行悬停 `bg-hover`、行高 32–36px；空态 `text-secondary` + 简短说明，移除 22px 强调色 `{ }` 大符号（改为 12–13px 中性小字或删除，不加装饰插画）。
8. **状态栏**：26px 高、`bg-panel`、顶部 1px `border-default`、文字 11–12px；健康 LED 使用 `status-success`/`status-danger`（checking 用中性/信息色）；重试按钮 Ghost 图标按钮（16–20px 图标），focus ring 可见；版本/分隔符等元信息不被裁切。

### A3 组件视觉状态与语义映射

1. **按钮**（05 §7.1）：
   - 发送 = 请求栏唯一 Primary：`accent-default` 背景 + `text-on-accent`，hover `accent-hover`、active `accent-active`、disabled `bg-disabled`/`text-disabled`/`border-default`；取消（运行中）= Danger：`status-danger-solid` 背景 + `text-on-danger`，hover/active 可用同色系或明度微调但不得写裸色（若规范未定义 danger hover/active，可保持 `status-danger-solid` 并配 focus ring，在总结注明）。
   - 保存、新建、重新加载/刷新、加载更多、冲突动作按钮 = Secondary（`bg-raised` / `bg-hover` / `bg-selected`、`text-primary`、`border-control` / `border-control-hover`）或 Ghost（透明 / `bg-hover` / `bg-selected`、`text-secondary` → `text-primary`）；统一 32px 高、radius 6、padding-x 12、间距 8。
   - 图标按钮（刷新历史、重试、移除行等）= Ghost；命中区不小于 24–32px、focus ring 可见。
2. **输入框、选择器与编辑器**（05 §7.2，全部状态）：
   - 默认 `bg-control` + `border-control`；悬停 `border-control-hover`；聚焦 `border-focus` + 2px focus ring；错误 `border: status-danger` + `focus-danger`；禁用 `bg-disabled`/`text-disabled`/`border-default`；只读 `bg-panel`/`border-default`/`text-secondary`。
   - Method 选择、URL 输入、发送按钮必须同高 32px、同圆角 6px、同一水平基线；URL 用等宽字体；占位文字 `text-muted`。
   - 原生 `<select>` 保留（D-012 第 2 条，不实现自定义菜单）：触发器与 Method 选择按 §7.3 实现——`bg-control` + `border-control` + 当前方法色文字、悬停仅改边框、展开 `border-focus` + focus ring、禁用态、`color-scheme` 及 `option` 可读兜底（同主题 `bg-raised`/`text-primary` 背景文字）；原生弹出层登记为受控偏差。主题/语言/请求方法/响应正文类型等其余原生 select 同样 Token 化。
   - 键值编辑器（Params/Headers）：表头 12px/500 `text-muted`；行高 32px；键列 `text-primary` 等宽、值列 `text-secondary` 等宽（输入框内文字用 `bg-control`/`text-primary`），行分隔 `border-subtle`；启用复选框可辨焦点与选中；移除按钮 Ghost；"添加一行" Secondary/ghost 小按钮 28–32px 高；列宽/省略行为保持可用，不得横向溢出编辑区。
   - 请求体：类型 select 32px；textarea 使用控件 Token（`bg-control`/`border-control` + 状态，radius 6，等宽 12–13px，行高 1.6–1.75），禁止旧 11.5px/radius 3。
3. **请求方法颜色**：`.method-tag` 与 Method 选择器文字按方法取 `--apix-color-method-get/post/put/delete`；方法色只用于方法名；固定方法标签宽度保证列表 URL 对齐。
4. **状态胶囊（请求摘要与历史一致）**：
   - 胶囊 `radius-full`，文字 11–12px/500–600，内边距按 4px 网格（如 2px 8px），采用「文字 Token + subtle 浅底」成对样式；不得只靠边框着色，不得只靠颜色表意（文案保留）。
   - 视觉分类（仅展示，写成一个可单测的纯函数，不改 `workbench.ts` 状态判定/存储/事件）：2xx / 运行完成正常 → `success` + `status-success-subtle`；3xx → `info`；4xx → `warning`；5xx → `danger`；超时 `TIMEOUT` → `danger`；传输/连接/TLS/存储失败 → `danger`；已取消 → `neutral`；运行中/握手/取消中 → 用 accent/info 中性与以上区分（不得混为失败）；历史 `httpError` 必须按 `httpStatus` 落入 3xx/4xx/5xx，`transportFailed`+`TLS_ERROR` 保持可区分的"TLS 错误"文案。旧类名 `status-*` 可保留兼容但样式按新语义重构；不要再出现 9px/radius 3/无浅底。
   - 失败 chip 文字颜色必须不同于背景色、文本非空、对比度实测并记录；明暗主题都可读。
5. **未保存圆点与徽标**：`.tab-dot` 按 `dirty` 切换 accent/中性；`.dirty-badge` 使用语义 Token（未保存 `accent-subtle` + `text-accent`，已保存中性 muted/surface；圆角/字号符合 05，不用旧 10px/radius 3 裸值），不改保存/脏标记逻辑。
6. **裸值治理**：组件规则中不得出现裸 `#hex`/`rgb()` 颜色、裸 `font-size`/`line-height` px、裸 `border-radius` px、裸 `box-shadow` 字面值、裸控件高度/面板宽度；间距优先 `--apix-space-*`。允许的例外仅限：Token 定义区本身、`0`、`1px` 边框宽度、断点宽度（如 900px）、未定义的极小装饰尺寸（如 6px 圆点）——须在总结列出并说明。**新增一个 Vitest 静态守护测试**读取 `src/styles.css`（及 `src/tokens.css` 若拆分）：校验关键 Token 暗/明取值（如 `--apix-color-bg-canvas` 暗 `#111419` / 明 `#f4f6f9`、`--apix-color-status-success`、`--apix-color-status-danger`）、`system` 映射存在，并断言 Token 定义区之外无裸 hex、裸 `font-size:\s*\d+px`、裸 `border-radius:\s*\d+px`、裸 `box-shadow:` 字面阴影。允许极少数有理由的例外但必须在测试中白名单并写明原因。

---

## 目标 B（P1）：06 统一右下角 Toast、移除内联提示与 R-015

> 完整规则以 `docs/governance/06-notification-toast-design.md` 为准；以下为实现与验收要点，不得遗漏。

### B1 Toast 机制与视觉

1. **容器与定位**：单一 Toast 区域挂在根节点内（继承 `.apix-app[data-theme]`），固定右下角、状态栏上方：`right: 16px`、`bottom: calc(var(--apix-size-statusbar) + 12px)`；宽度 `min(360px, calc(100vw - 32px))`；纵向堆叠、间距 8px；同一时刻只保留一个 Toast 容器；不改变主布局、不引起重排/滚动跳动；800×600 下不得遮挡"保存/发送/取消"等主操作按钮点击区域，Toast 自身按钮必须完整可见可聚焦。
2. **视觉（全部 05 Token，无裸值）**：表面 `bg-raised`；1px `border-strong`；`radius-lg`；`shadow-popover`；内边距 12px、图标/文字间距 8px、动作间距 8px；正文 13/20（最小 12px，错误码/路径可等宽）；成功文字 `status-success` + 左侧 3px 状态条/成功图标同色；错误文字 `status-danger` + 左侧 3px 状态条/错误图标同色；信息 `status-info`、警告 `status-warning`；中性取消提示按信息/中性处理，不得用红色；关闭按钮 Ghost 图标按钮（×，`text-muted` → hover `bg-hover`+`text-primary`，有中英文 `aria-label`）；动作按钮 32px 高、radius 6："保留草稿"为安全默认（Secondary），"确认重新加载（丢弃草稿）"不得做成默认强调色（Secondary 或带 danger 文字即可，不得用 Primary accent 背景）；明暗主题文字与 `bg-raised` 对比度 ≥4.5:1 实测记录。
3. **生命周期**：
   - 成功/信息/警告自动消失：成功约 3–3.5s、信息约 4–5s、警告约 5–6s（可整可取），可手动关闭；鼠标悬停或焦点在 Toast 内时暂停计时（实现成本允许时；若不做，总结注明）。定时器由可测试逻辑驱动，测试用 Vitest fake timers，不得 sleep 轮询。
   - **错误常驻**：不自动消失，直到手动关闭或由后续成功/上下文变化清除；常驻错误不得无限累积（堆叠上限 4，超出优先移出最旧非常驻项，然后再移最旧常驻项；交互确认 Toast 始终保留并置顶）。
   - **交互确认 Toast**：常驻，只能由两个动作或 Escape 关闭，不因计时、失焦、切换标签/主题/语言自动消失；它是保存冲突保护的一部分，未确认前绝不重载、不丢草稿、不改 YAML 字节。
   - **去重**：每条 Toast 有稳定 key（如 `workspace`、`save`、`confirm`、`field`、`request`、`execute`、`history`、`history-detail`、`reload`、`history-page`、`history-binary`、`response-truncated`、`response-binary`、`response-cancelled`、`health` 等，可等价命名）；同 key 新 Toast 替换旧条并重置计时，不叠加刷屏。
   - **不抢焦点**：非交互 Toast 出现不移动焦点；交互确认例外（见 B2）。关闭一条后其余自然上移不遮挡。
4. **可访问性**：Toast 区域为常驻 `aria-live` 容器；成功/信息 `role="status"`（polite），错误 `role="alert"`（assertive），同 key 替换不重复播报；每个 Toast 有关闭按钮（中英文 `aria-label`）；确认 Toast：`role="alertdialog"`、`aria-modal="true"`、`aria-label` 为确认问题、打开时焦点落在"保留草稿（取消重新加载）"、Tab/Shift+Tab 严格在两个按钮间循环、Escape 等同保留草稿并关闭、关闭后焦点回到"重新加载最新版本"按钮（若该按钮随冲突 Toast 重新出现则聚焦它；确认打开期间该按钮可隐藏/禁用，关闭或取消后必须重新出现且可聚焦）。确认 Toast **不渲染遮罩层/不阻挡其余页面**（区别于模态框），但键盘焦点被限制在两个按钮。
5. **i18n**：所有新增文案进 `src/i18n.ts` 中英成对，组件不得硬编码；**Toast 以结构化描述存储（消息 key + 参数/错误码），渲染时翻译**，切换语言后已显示 Toast 文本必须随之切换（保存/错误/TLS/字段错误/确认提示都要测中英切换）；不得把已翻译字符串永久存死。
6. **安全**：Toast 只使用本地化 `errorText`/i18n 文案 + 错误码，不展示 Authorization、Cookie、query 敏感值、证书细节、内部错误堆栈；不写历史/不落盘/不写 SQLite/不新增 IPC。

### B2 消息映射与内联清理（06 §2 全表必须逐项覆盖）

| 场景 | 目标 |
| --- | --- |
| 工作区加载/刷新失败 | 错误 Toast（key `workspace`，红色常驻）；后续加载成功后清除 |
| 保存失败（`SAVE_CONFLICT`/`WORKSPACE_LOCKED`/`INVALID_INPUT`/`STORAGE_ERROR` 等） | 错误 Toast（key `save`）；`SAVE_CONFLICT` 且 `draft.id !== null` 且未在确认时，Toast 内提供"重新加载最新版本"动作按钮（保留 ref 供焦点归还）；下次保存/切换请求/新建/成功重载时清除 |
| 保存成功 | 成功 Toast（key `save`，自动消失）：正常为"保存成功"；若保存期间用户又有新编辑（现有 `draftContentVersionRef` 分支：`dirty` 仍为 true）用"已保存已提交版本，较新编辑仍未保存"文案，不得误报全部已保存 |
| 点击"重新加载最新版本" | 常驻交互 Toast（key `confirm`，`role="alertdialog"`）：确认问题 + "保留草稿（取消重新加载）"（安全默认焦点）+ "确认重新加载（丢弃草稿）"；Escape/保留草稿关闭并回到冲突 Toast 的触发按钮；确认后才调用加载；确认成功 → 清除冲突错误、成功 Toast（key `reload`，"已重新加载最新版本"，自动消失，Dirty 清除）；重新加载失败 → 错误 Toast（key `save`/`reload`，可重试），不得静默 |
| 字段错误（保存或发送返回 `INVALID_INPUT` 带 `fieldErrors`） | 错误 Toast（key `field`）：标题 + 字段明细逐行（`字段: 说明`）；**同一失败不再叠加第二条通用错误 Toast**（如 `save`/`request` 不再重复显示同一标题）；用户修改草稿/切换请求/新建/手动关闭后清除 |
| 发送被拒绝；取消 IPC 失败 | 错误 Toast（key `request`）；同一错误不得再在响应区出现；新执行/切换请求/新建时清除 |
| 执行终态 `failed`（CONNECT_FAILED/TRANSPORT_ERROR/TIMEOUT/TLS_ERROR/STORAGE_ERROR 等） | 错误 Toast（key `execute`，红色常驻，含错误码），TLS 用 `tlsFailed` 文案且与普通网络失败可区分；响应区不再重复错误文本，仅保留状态胶囊/摘要（TLS 保留可区分的 TLS chip/短文案） |
| 执行取消到 `cancelled` 终态 | 中性/信息 Toast（key `response-cancelled`，非红色，一次性）；状态胶囊显示"已取消" |
| 预览截断/非 UTF-8（实时执行） | 信息/警告 Toast（`response-truncated` / `response-binary`，一次性，同一执行不重复）；响应区不再保留提示条 |
| 历史正文分页/截断/二进制 | 打开历史且 `hasMore` → 信息 Toast（key `history-page`，含已显示/总字节，同一历史条目只提示一次）；`!utf8Valid` → 警告 Toast（`history-binary`）；`previewTruncated` → 信息 Toast；响应区不再保留提示条 |
| 历史详情读取失败；失败历史无正文 | `historyDetail.error` → 错误 Toast（key `history-detail`，可含错误码）；无正文且 `errorCode !== null` → 错误 Toast（key `history-detail`，本地化文案 + `(CODE)`）；响应区只保留空态说明（"该执行没有正文"等），不重复错误文案；成功打开其他历史/清除选择时清除该 Toast |
| 历史响应头说明（打开历史后切"响应头"） | 信息 Toast（key `history-headers`，同一历史条目只提示一次，反复切标签不刷屏） |
| 历史列表加载/加载更多失败 | 错误 Toast（key `history`，红常驻）；后续刷新成功后清除 |
| 显式点击"刷新历史"成功 | 成功 Toast（key `history`，"历史已刷新"，自动消失）；仅用户显式点击时弹，执行终态自动刷新与首次加载不弹 |
| 显式点击状态栏重试按钮后健康检查恢复 | 成功 Toast（key `health`，"内核连接已恢复"）；仅用户显式重试且之前非 ready 时弹，首次启动检查成功不弹 |
| 不弹成功 Toast | 切换主题/语言/标签/响应标签、编辑输入、增删行、新建空白请求、选择请求/历史、发送请求正常返回（含 4xx/5xx 有效 HTTP 响应）；仅 `failed` 才发错误 Toast |

**必须删除的呈现与死代码**：
- `src/App.tsx` 所有 `.notice`、`.error-banner`、`.info-banner`、`.warn-banner`、`.field-error-banner`、`.field-errors`、`.conflict-confirm`、`.sidebar-note.error-text` 的 JSX 条件渲染，以及仅为渲染这些横幅而存在的重复状态（`workspaceError`、`saveError`、`fieldErrors`、`requestError`、`historyError`、`historyDetail.error` 的横幅分支、`confirmingReload` 内联块等）——迁移为统一 Toast 状态后不得保留死状态/死分支。
- `src/styles.css` 删除上述内联提示与确认条样式（含 `.response-scroll .notice` 等派生选择器），不复用 `.notice` 等旧类名充当 Toast 类名。
- 保留（不属于提示，不迁入 Toast）：`dirty-badge`、`saved` 徽标、`.status-chip`、`.status-led`、`.response-empty`、按钮进行中文案（保存中/取消中）、字段输入框本身。
- 状态清理规则（与 06 §4.4 一致）：`field` 在编辑草稿/切换请求/新建时清除；`save` 错误在下次保存、切换请求、新建、成功重载时清除；`workspace` 在下次加载成功后清除；`history` 在刷新成功后清除；`request` 在新执行/切请求/新建时清除；`execute`/`response-*` 在新执行、切请求、新建、打开历史时清除旧结果 Toast；`confirm` 只能由按钮/Escape 关闭；不得让旧上下文 Toast 污染新请求/新选择（沿用现有 `draftContextRef`/`loadSeqRef`/`workspaceSeqRef` 守卫）。

### B3 R-015：请求列表摘要随加载/重载刷新

- 现状：`loadRequestById`（侧栏选择请求、冲突确认重载都会走）成功更新编辑器草稿与 `activeRequestId`，但 `workspace.requests` 摘要（方法/URL）仍是旧值，直到下一次 `workspace_open`，导致 `M0-003-conflict-reloaded-zh.png` 中编辑器已是新 URL、侧栏仍是旧 URL。
- 修复（二选一，最小改动）：加载成功后用返回的 `RequestDefinition` 同步更新 `workspace.requests` 对应条目（`method`/`url` 等摘要字段，其他字段保持不变）；或加载成功后按现有序号守卫重新拉取 `workspaceOpen` 并替换列表。不得破坏 `workspaceSeqRef` / `loadSeqRef` 过期响应守卫与现有「慢加载 A 后快选 B 不被覆盖」「过期工作区刷新不清 loading」测试语义。
- 必须补回归测试（jsdom）：初始列表 URL 为旧值，`request_load` 返回新 URL 后侧栏摘要显示新 URL；冲突确认重载后同样显示最新 URL，且草稿/磁盘/摘要一致。真实桌面证据见 C2。

---

## 目标 C（P1/P2）：门禁、双主题证据、文档与验收

### C1 自动化门禁与静态守护

1. 全部既有门禁通过（Windows MSVC，命令见 `docs/development.md`），报告命令、退出状态、新增/总测试数，并**证明旧测试全部保留**（以基线 `b12909e` 逐文件/逐测试名比较，移除 0 项；只允许改写依赖旧 DOM 位置/类名的呈现断言，行为断言不得删弱）：`pnpm format:check`、`pnpm lint`、`pnpm typecheck`、`pnpm typecheck:m0`、`pnpm contract:check`、`pnpm test`、`pnpm build:m0`；Rust：`cargo +stable-x86_64-pc-windows-msvc fmt --all --check`、`clippy --workspace --all-targets -- -D warnings`、`check --workspace`、`test --workspace`（预期无 Rust 变更，测试数保持 89 passed + 1 ignored，若变化须说明原因）。
2. `pnpm build:m0` 产物仅 `dist-m0/index.html` 与 `assets/main-*`，无 design 入口；复核后删除 `dist-m0/`。
3. 新增测试至少覆盖：
   - 裸值/Token 静态守护（A3 第 6 条）与 `system`/dark/light Token 解析；
   - 状态胶囊视觉分类纯函数（2xx/3xx/4xx/5xx/超时/TLS/其他失败/取消/运行中，历史与实时一致）；
   - Toast 生命周期（成功自动消失、错误常驻、交互确认不自动消失、同 key 去重、最多 4 条与确认置顶、手动关闭、不抢焦点）——用 fake timers；
   - 语言切换后已显示 Toast 文本更新（中→英、英→中，至少覆盖保存失败/字段错误/确认提示）；
   - 06 §2 表中每个场景的 Toast 呈现与内联元素不再存在（`queryByText` 计数为 1、`.notice`/`.error-banner`/`.conflict-confirm` 等不再渲染）；
   - 冲突链路在 Toast 下完整保留：`SAVE_CONFLICT` 红色 Toast + 重新加载按钮 → 打开确认 Toast（初始焦点保留草稿、Tab 循环、Escape、焦点归还）→ 未确认不重载不清草稿 → 确认后重载成功绿色 Toast + Dirty 清除；
   - 保存中编辑仍保留新输入并推进 baseRevision、保存失败保留 Dirty、过期保存错误不污染新请求、慢加载 A 后选 B 不被覆盖、过期工作区刷新不清 loading（既有测试全部保留）；
   - 活动栏：默认模块、切换显示、键盘操作、可访问名称随语言切换、切换不清空草稿/历史状态、历史分页/选中/刷新仍可用；
   - R-015：请求加载/冲突重载后侧栏摘要更新；
   - 未保存圆点与 `dirty` 绑定、状态胶囊与 `httpStatus`/错误码映射（jsdom 断言 class/数据属性即可，真实颜色由桌面实测补证）。

### C2 真实桌面证据（Windows 11 + WebView2，必须真实执行）

- 隔离条件：临时 Tauri 配置/独立应用标识符（如 `dev.apix.desktop.m004smoke`）、独立临时工作区、非 1420 的 Vite 端口（如 1424+）、独立 CDP 端口、临时测试服务端口；**不得读写既有 `dev.apix.desktop` 或 1420**；结束后停止全部进程、释放端口、删除隔离 app-data/临时工作区/临时配置与脚本。复用现有 M0-003 smoke 方法（独立标识符/临时配置/不触碰用户工作区），不得访问公网。
- 证据至少覆盖（明/暗 × 1080×740 与 800×600 × 中/英 的组合按下列场景落图，文件存 `docs/reviews/evidence/M0-004-*`）：
  1. **基础界面**：暗色 + 浅色、1080×740 与 800×600、中文与英文——完整工作台（顶栏 48、活动栏 48、侧栏 232/≥200、标签 36、状态栏 26、请求栏/按钮/输入、响应正文与头表格）；无裁切/重叠/溢出，无 9–10.5px 小字；CSS 计算值实测记录顶栏/活动栏/侧栏/标签/状态栏/控件/列表行高度与 Token 色值。
  2. **活动栏**：默认「请求工作区」与点击「历史」后两个模块分别截图，历史分页/选中仍可用；键盘 Tab/Enter 可达并可切换；中英文可访问名称；800×600 不裁切。
  3. **状态胶囊与语义**：至少 2xx 完成、4xx（如 404/400）、5xx（如 500）、取消、TLS 失败、连接失败；实测文字色/背景色/对比度且 text≠background、文本非空；历史列表与响应摘要一致。
  4. **Toast 成功/错误**：保存成功绿色 Toast（文字为 `status-success` 取值）；保存冲突红色 Toast（文字 `status-danger`）带"重新加载最新版本"；TLS 失败红色 Toast（与通用网络失败可区分）+ TLS chip，响应区不再重复错误文案；历史加载/历史详情失败红色 Toast；字段错误 Toast（含字段行、无重复标题）；取消/截断/分页信息类 Toast 不误用红色。
  5. **Toast 生命周期**：成功 Toast 自动消失（真实等待后 DOM 不再存在）；错误 Toast 持续存在可手动关闭；重复点击保存/刷新不产生重复堆叠；最多 4 条与确认置顶；关闭按钮可访问。
  6. **冲突确认 Toast 键盘**：真实 CDP 键盘验证初始焦点在"保留草稿（取消重新加载）"、Tab/Shift+Tab 只在两按钮间循环、Escape 保留草稿且不丢 Dirty、焦点回到"重新加载最新版本"按钮；点击"确认重新加载（丢弃草稿）"后成功重载并出现成功 Toast、Dirty 清除；记录键盘轨迹与结构化日志（execution/revision 视需要）。
  7. **R-015**：冲突确认重载后编辑器与侧栏摘要均为最新 URL，截图与结构化日志记录前后值。
  8. **800×600 中英文**：基础界面与至少一个 Toast（成功与错误各一）在中英文 800×600 下完整可见、不遮挡保存/发送/取消按钮、不溢出/裁切；英文文案不截断关键操作。
  9. **对比度实测**：明暗主题下成功 Toast / 错误 Toast 文字与 `bg-raised` 对比度 ≥4.5:1；状态胶囊代表色对比度记录；关键 Token 暗/明值实测（`bg-canvas`、`bg-surface`、`text-primary`、`accent-default`、`status-success`、`status-danger` 等）。写进 JSON 与总结，由总监复核复算。
  10. **脱敏与清洁**：seed URL 不含敏感 query/Authorization；截图可见文本与 smoke JSON 序列化文本扫描无敏感字面量（`[REDACTED]` 允许，旧历史证据不动）；`consoleErrors=[]`、`failedRequests=[]`；结构化日志记录关键操作（保存/冲突/确认/重载/Toast 出现消失/活动栏切换/尺寸/主题/语言）。
- 证据形式沿用 M0-003（JSON 主检查 + `redaction.checks` + `structuredLog` + 截图 + 门禁/构建/运行时日志）；日志文件 `*.log` 被全局 gitignore 忽略属已知环境事实，总结注明需 `git add -f`。

### C3 文档与旧设计资料处置

- 更新 `docs/development.md`：视觉 Token 接入与 `system` 映射、裸值扫描/静态守护测试、Toast 机制与消息 key/生命周期、测试入口与 fake timers 说明、明暗×双尺寸证据复现步骤、旧 `M0-003-*` 截图/断言为历史证据且呈现断言已迁移、已关闭与仍存在的限制。
- 不修改 `docs/governance/05`、`06` 的规则文本（迁移完成后由总监复核更新 §11.3 状态）；若迁移中发现 05/06 与既有交互的冲突或规范缺口，写进总结「偏差 / 待决」。
- `docs/design-system/`、`design-demos/`、`src/design-*`、`output/` 是未跟踪/非任务资料：**不修改、不删除、不引用**；生产代码不得引用其配色/Token/文件；在总结中说明它们保持原状，退役/重写由总监在治理层另行声明。

### C4 交付总结

创建 `docs/reviews/M0-004-summary.md`（未通过前不提交），按文件末尾模板填写。

## 明确不做

- 不进入 v0.1 或新功能：变量、环境、认证、Keychain、多工作区/集合树/多标签、导入导出、历史正文翻页 UI、历史保留清理、自动更新、安装包、macOS/Linux 实机验证。
- 不做自定义方法菜单（保留原生 `<select>`，弹出层为受控偏差）；不做 Inspector、控制台（112/32）、旧断点（961–1100px 等）或 45/55 强制分栏；不新增可拖拽分隔交互；不做通知中心/声音/托盘/Toast 持久化/跨重启重放/通知历史。
- 不新增 IPC Command、事件类型、错误码、依赖；不修改 Rust 业务逻辑；不做运行中事件重放/重连；不引入任意 FS/SQL/网络入口或跳过 TLS 校验的入口。
- 不为了通过测试修改断言预期迁就错误实现；不删除或弱化既有测试、不缩小质量门禁范围；不修改旧证据、不伪造未执行证据。

## 必须执行的验证与证据

1. 全部前端与 Rust 门禁（Windows MSVC，见 `docs/development.md`），报告命令、退出状态、测试新增/总数与旧测试保留证明。
2. 新增测试见 C1 第 3 条，另加裸值扫描真实输出（命令 + 命中数/白名单说明）。
3. 真实桌面按 C2 执行并记录步骤、预期/实际、截图与日志路径；结构化日志与脱敏核查结果写进总结。
4. 更新文档并在总结列出修改文件、05 §11.3 逐行迁移对照、06 §2 逐行消息映射、受控偏差、未完成项与限制。

## 临时脚本与清理（必做）

- 正式回归测试必须写入仓库测试套件（vitest / cargo test），不得用一次性脚本冒充自动化测试。
- 自写的 smoke / 探测 / 启动脚本、临时 Tauri 配置、bat/ps1、pid 文件、临时日志只能放在仓库外或已 gitignore 的临时目录（如 `.box-agent-scratch/`），不得放在仓库根目录、`src/`、`docs/` 或其它源码文档目录。
- 交付前清理自己创建的临时脚本、后台进程、临时测试工作区和中间产物（`*.pid`、临时日志、临时 `dist-m0/` 等）；不动用户数据、原有 `dev.apix.desktop` 工作区和其他会话文件。
- 开发总结必须新增「临时脚本与残留清理」小节：创建过哪些脚本/文件、清理了哪些、残留了哪些及原因；总监评审会用 `git status` 和目录检查逐项核对。

## 交付

创建 `docs/reviews/M0-004-summary.md`：

- 任务编号、目标、执行时间、代码基线（`b12909e` 起）、与提示词的偏差声明。
- 按 A1–A3、B1–B3、C1–C4 逐项给出实现、测试名、证据路径。
- 单列「05 §11.3 逐行迁移对照」与「06 §2 消息映射核对」两张表（逐行状态：已迁移/说明/证据）。
- 修改/新增文件清单及用途；Token 接入方式与 `system` 映射；是否新增依赖（预期无）；Rust 是否改动（预期无）。
- 实际命令、退出状态、测试新增/总数、旧测试保留证明；裸值扫描结果与白名单；明暗对比度实测值。
- 真实桌面步骤、截图/日志路径；隔离条件、`consoleErrors`/`failedRequests`、脱敏扫描。
- 受控偏差（原生 select 弹出层、无 Inspector/控制台、`cancelling` 瞬态等）、未完成项、已知限制、未验证平台，以及自我结论（通过/有条件通过/不通过及依据）。
- 「临时脚本与残留清理」小节。

完成后停止，不进入 v0.1 / 下一阶段，不自行提交或推送，等待总监复核。

---

## 开发总结模板

```markdown
# M0-004 开发总结

## 1. 任务与基线
- 任务与目标：
- 前置验收状态与基线 commit：
- 执行时间：
- 与提示词的偏差：

## 2. 验收逐项结果
### 目标 A（A1 Token/主题、A2 外壳/活动栏/分屏、A3 组件状态/语义/裸值守护）
### 目标 B（B1 Toast 机制、B2 消息映射与内联清理、B3 R-015）
### 目标 C（C1 门禁与测试、C2 真实桌面、C3 文档）

## 3. 05 §11.3 逐行迁移对照
| 05 位置 | 迁移前问题 | 迁移结果 | 测试/证据 |
| --- | --- | --- | --- |

## 4. 06 §2 消息映射核对
| 场景 | Toast key / 类型 / 生命周期 | 清除条件 | 测试 | 证据 |
| --- | --- | --- | --- | --- |

## 5. 文件变更
| 文件 | 变更 | 原因 |
| --- | --- | --- |

## 6. 自动化验证
| 命令/测试 | 退出状态/结果 | 覆盖场景与证据 |
| --- | --- | --- |

## 7. 裸值扫描与对比度实测
- 扫描命令/结果/白名单：
- 明暗主题 Toast 文字对比度：
- 状态胶囊/关键 Token 实测：

## 8. 真实桌面验证
| 操作 | 预期 | 实际 | 截图/日志 |
| --- | --- | --- | --- |
- 隔离条件：
- consoleErrors / failedRequests：
- 脱敏扫描：

## 9. 安全与脱敏核查

## 10. 受控偏差、未完成项与已知限制
- 受控偏差：
- 未验证平台/场景：
- 已知缺陷/临时方案：

## 11. 临时脚本与残留清理
- 创建：
- 已清理：
- 保留及原因：

## 12. 自我结论
```
