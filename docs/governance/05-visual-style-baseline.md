# APIX 视觉样式基线（方案 01「石墨工作台 / Graphite Professional」→ 当前：v3.0 Route A 精密工业极客风）

- **当前生效版本**：v3.0（2026-12-22，Route A「精密工业极客风」re-baseline）。**§14 为当前唯一生效的实现标准**，取代 §1–§13 中与之冲突的配色、圆角、阴影、布局密度、组件尺寸与状态样式；§1–§13 仅保留为历史变更记录。令牌实现真相源为 `src/tokens.css`，静态守护为 `src/styles.guard.test.ts`。
- 历史基线版本：v1.0（2026-12-21 冻结）→ §12 v1.1（2026-12-22）→ §13 v2.0 Dracula（2026-12-22，已被 §14 取代）
- 源文档：`APIX界面样式 规范（方案01·明暗主题）.docx`（用户在工作区外提供，原路径 `C:/Users/baozi/WorkBuddy/2026-12-21-20-22-30/output/9ad3bb74-f221-4c47-acc3-bd8f47b0ea57/stage3/`）
- 归档副本：`docs/governance/assets/APIX-UI-Style-Guide-Scheme01-v1.0.docx`（SHA-256 `98e04145eb2aa12744b93f4de0d01a6b7955e321368ffd2f23acd130bf43b300`）
- 规范 Token 提取：`docs/governance/assets/apix-style-v1.0-tokens.css`（§9.3–9.6 CSS 原文逐字提取，**仅 token 参考，尚未接入应用**）
- 适用范围：APIX 桌面应用全部可见界面（应用外壳、集合/历史导航、请求标签、请求配置、响应查看、状态栏、菜单、弹窗、提示、空态、代码展示及主题切换后的全部视觉表现），以及后续所有新增页面、组件、样式规范。
- 效力：本文件是 APIX **唯一视觉样式基线**。与 `02-product-ui-baseline.md` 旧 §3、`docs/design-system/`（Split Workbench 1.0）、`design-demos/` 原型、现有 `src/styles.css` 及任何旧样式说明冲突时，**一律以本文件与方案 01 取值/规则为准**；冲突位置见 §11。

> **当前生效标准（2026-12-22）**：§14「v3.0 Route A 精密工业极客风」是唯一生效的视觉实现基线。新页面、新组件、新样式与后续 UI 任务必须遵循 §14 与 `src/tokens.css`；旧 §2/§4（石墨工作台）、§12 v1.1、§13 Dracula 的配色/圆角/阴影/尺寸若与 §14 冲突，一律以 §14 为准。归档源 docx 与 `docs/governance/assets/apix-style-v1.0-tokens.css` 保持 v1.0 原样，仅作历史参考，不再接入实现。

> **历史说明**：以下 §1–§13 为 v1.0（2026-12-21 方案 01 石墨工作台）、§12 v1.1 与 §13 v2.0 Dracula 的历史记录，不再作为当前实现或新 UI 依据；其中与 §14 冲突的配色、圆角、阴影、布局密度与组件样式均已被 §14 取代，**当前唯一生效标准为 §14 v3.0 Route A 精密工业极客风**。

> 硬边界（源规范 §1.2）：本基线只约束视觉样式（颜色、字体、间距、尺寸、圆角、边框、阴影、组件状态、主题映射）。不得据此修改功能逻辑、交互行为（点击/键盘/焦点顺序/拖拽/滚动）、数据结构、接口、路由、快捷键、状态管理、持久化或业务流程。

---

## 1. 结论与硬边界

TL;DR（源规范）：

1. 以方案 01「石墨工作台」为唯一视觉基线：冷中性深色、高密度、细线分区、低饱和靛蓝强调。
2. 明暗主题共享同一套语义 Token 名称，只替换主题取值；明色不是暗色的机械反色。
3. 组件只能消费语义 Token 或组件 Token，不得在业务组件中写裸色值、裸字号、裸圆角和裸阴影。
4. 落地只替换样式入口、主题变量和组件视觉状态，不修改功能、交互、数据、接口或流程。
5. 新增页面必须同时通过暗色/明色与默认/悬停/聚焦/按下/禁用/选中状态检查。

- **已允许**：背景、文字、边框、状态/方法/代码颜色、字体族/字号/行高/字重、纯 CSS 间距与控件视觉高度、面板宽度/行高、hover/focus/disabled/selected/error 视觉、主题语义 Token 取值、原生控件 `color-scheme`、代码/语法视觉。
- **禁止**：用颜色变化代替业务状态判断；改变 DOM 文案/截断规则；改变拖拽/缩放/滚动/命中/焦点顺序/事件绑定/状态机；改变主题持久化、系统主题监听、切换流程；改变请求/响应/数据/接口/存储。
- **现有主题机制**：仓库当前根节点为 `.app[data-theme="dark"|"light"|"system"]`（`src/App.tsx` L750，主题状态 L131/L770）。落地时**保留现有 `data-theme` 切换与持久化逻辑**，只把 Token 注入到根（可新增 `.apix-app` 类或等效挂载点）并替换 CSS 变量；`data-theme="system"` 继续用现有 `prefers-color-scheme` 机制选择明色取值，不新增 JS 主题状态。
- **交互尺寸保护**：若 `overflow`、`position`、`min-width`、`height`、`z-index` 同时参与现有交互计算（拖拽、命中、滚动等），迁移时只做等值 Token 替换，不得改变数值或语义；需要改变布局行为时必须单独评审。

---

## 2. 风格定义与视觉原则（历史 v1.0，冲突处以 §14 为准）

方案 01 名称：**石墨工作台 / Graphite Professional**。面向长时间、高频率、多面板 API 调试：冷中性深色为默认主题，低饱和靛蓝为唯一主要交互色，通过表面明度、细边框和文字层级建立秩序。

| 关键词 | 视觉含义 | 不采用 |
| --- | --- | --- |
| 石墨 | 近黑但不死黑，带轻微冷色的中性灰阶 | 纯黑大面积背景、高饱和霓虹 |
| 专业 | 信息密度高、标签明确、状态完整、URL/代码易扫描 | 营销式大标题、装饰插画、夸张渐变 |
| 工作台 | 导航、请求、响应、状态栏形成稳定工作区 | 大量悬浮卡片、层层嵌套容器 |
| 克制 | 强调色只用于主要动作、选中和焦点 | 每个区域不同品牌色 |
| 技术感 | URL、状态码、耗时、大小、代码使用等宽字体 | 装饰性字体替代清晰层级 |

视觉原则：表面优先（先靠背景明度分层，边框辅助）；单一强调（同一区域一个主要强调动作）；语义稳定（成功/警告/危险/信息/方法色含义固定）；密度可控（默认紧凑但正文/URL/关键状态 ≥ 可读下限，11px 仅非关键微标签，13px 为默认界面字号）；状态完整（默认/悬停/聚焦/按下/禁用）；代码可扫读；主题等价（明暗层级/状态一致，无内容消失或层级反转）。

### 表面层级

| 层级 | 暗色 | 明色 | 用途 |
| --- | --- | --- | --- |
| Canvas 画布 | 最暗应用底层 `#111419` | 带冷灰页面底层 `#F4F6F9` | 主工作区背景、页面底层 |
| Panel 面板 | 略亮于画布 `#14181E` | 接近白但低于主表面 `#F8FAFC` | 侧栏、状态栏、次级区域 |
| Surface 表面 | 主要工作表面 `#161A20` | 纯白 `#FFFFFF` | 请求区、响应区、主要内容 |
| Raised 抬升 | 比表面略亮 `#1B2028` | 白色加轻阴影 `#FFFFFF` | 菜单、弹窗、浮层 |
| Control 控件 | 独立输入表面 `#1A1F27` | 白色输入表面 `#FFFFFF` | 输入框、选择器、按钮 |
| Code 代码 | 比响应表面略暗 `#12161B` | 浅灰代码底 `#F8FAFC` | JSON、YAML、响应正文 |
| Overlay 遮罩 | 半透明深色 `rgba(5,7,10,.62)` | 半透明冷灰 `rgba(23,32,43,.48)` | 模态层背景 |

---

## 3. 信息层级、布局尺寸与密度

| 层级 | 内容 | 视觉处理 |
| --- | --- | --- |
| L0 应用层 | 工作区、环境、连接状态、全局设置 | Panel 表面 + 次级文字，不抢主任务 |
| L1 资源层 | 集合、历史、请求标签 | 稳定导航宽度、清晰选中态、行级对齐 |
| L2 主任务层 | 方法、URL、发送 | 最高视觉权重，控件同高并处于同一视觉组 |
| L3 请求细节 | 参数、请求头、正文、授权 | 内容标签和表格，不新增卡片层级 |
| L4 结果层 | 状态码、耗时、大小、响应正文 | 状态摘要固定，代码正文独立滚动 |
| L5 元信息 | 保存状态、编码、版本、连接信息 | 11–12px + Muted，但保持可读 |

### 固定尺寸基线（Token）

| 元素 | Token | 取值 |
| --- | --- | --- |
| 顶部栏 | `--apix-size-titlebar` | 48px |
| 活动栏 | `--apix-size-rail` | 48px |
| 资源侧栏 | `--apix-size-sidebar` | 232px |
| 侧栏最小宽度 | `--apix-size-sidebar-min` | 200px（仅视觉最小值，不改变拖拽逻辑） |
| 文档标签 | `--apix-size-tab` | 36px |
| 标准控件 | `--apix-size-control-md` | 32px（Method/URL/按钮默认高度） |
| 列表行 | `--apix-size-row-md` | 32px |
| 菜单项 | `--apix-size-menu-item` | 32px |
| 菜单宽度 | `--apix-size-menu-width` | 152px |
| 状态栏 | `--apix-size-statusbar` | 26px |
| 图标 | `--apix-size-icon-sm/md/lg/xl` | 12 / 16 / 20 / 24px |
| 控件档位 | `--apix-size-control-sm/md/lg` | 28 / 32 / 36px |
| 行高档位 | `--apix-size-row-sm/md/lg` | 28 / 32 / 36px |

密度：4px 基础网格；常用 8/12px，功能组 16px，大区块 20–24px。不得为“紧凑”把正文压到 11px，也不得改成大面积卡片布局。

| 场景 | 规则 |
| --- | --- |
| 工具栏 | 控件间距 8px；同一功能组 ≤12px |
| 面板内容 | 内边距 12–16px；主要工作区可用 16–20px |
| 表格行 | 行高 32–36px；表头与单元格稳定列宽 |
| 空状态 | 简短文字 + 必要操作，无装饰插画 |
| 边框 | 结构分隔 1px；焦点与当前指示 2px |
| 阴影 | 只用于浮层/模态，普通面板不依赖阴影 |

---

## 4. 色彩体系

比例建议：中性表面与文字约 85%，强调色约 10%，状态色与方法色约 5%。强调色只表达可交互/选中/焦点/主要动作；状态色只表达结果语义；方法色只用于 HTTP 方法标签；代码色不与状态色混用；状态必须配合文字/图标，不只靠颜色。

### 中性表面与文字

| 语义 Token（省略 `--apix-color-` 前缀，完整见 CSS 文件） | 暗色 | 明色 | 用途 |
| --- | --- | --- | --- |
| `bg-canvas` | `#111419` | `#F4F6F9` | 应用画布 |
| `bg-panel` | `#14181E` | `#F8FAFC` | 侧栏、状态栏 |
| `bg-surface` | `#161A20` | `#FFFFFF` | 主要工作表面 |
| `bg-raised` | `#1B2028` | `#FFFFFF` | 菜单、弹窗、抬升表面 |
| `bg-control` | `#1A1F27` | `#FFFFFF` | 输入与按钮表面 |
| `bg-code` | `#12161B` | `#F8FAFC` | 代码与响应正文 |
| `bg-hover` | `#29313D` | `#EEF2F7` | 悬停 |
| `bg-selected` | `#303A51` | `#E4EAF8` | 选中 |
| `bg-disabled` | `#1A1F27` | `#F1F4F7` | 禁用 |
| `bg-overlay` | `rgba(5,7,10,.62)` | `rgba(23,32,43,.48)` | 遮罩 |
| `text-primary` | `#EDF1F7` | `#17202B` | 主要文字 |
| `text-secondary` | `#ADB7C6` | `#4A5868` | 次要文字 |
| `text-muted` | `#8591A3` | `#5F6E80` | 元信息、占位 |
| `text-disabled` | `#6F7A8C` | `#7B8798` | 仅禁用 |
| `text-inverse` | `#111419` | `#FFFFFF` | 反色文字 |
| `text-accent` | `#8091F4` | `#475DCF` | 链接、强调文字 |
| `text-on-accent` | `#101424` | `#FFFFFF` | 强调按钮文字 |

### 强调、状态、方法

| Token | 暗色 | 明色 | 用途 |
| --- | --- | --- | --- |
| `accent-default` | `#8091F4` | `#475DCF` | 主要动作、当前、焦点 |
| `accent-hover` | `#91A0F6` | `#3D52BD` | 主要动作悬停 |
| `accent-active` | `#7283E6` | `#3347A8` | 主要动作按下 |
| `accent-subtle` | `rgba(128,145,244,.14)` | `#E4EAF8` | 强调浅底 |
| `focus-ring` | `rgba(169,184,255,.28)` | `rgba(71,93,207,.22)` | 焦点环 |
| `focus-danger` | `rgba(235,133,139,.28)` | `rgba(180,60,74,.22)` | 错误焦点环 |
| `status-success` / `-subtle` | `#68C995` / `rgba(104,201,149,.12)` | `#16795A` / `#E7F4EC` | 2xx、成功连接 |
| `status-warning` / `-subtle` | `#E2B76D` / `rgba(226,183,109,.12)` | `#8A5A00` / `#FFF3D6` | 4xx、注意 |
| `status-danger` / `-subtle` | `#EB858B` / `rgba(235,133,139,.12)` | `#B43C4A` / `#FBE9EB` | 5xx、错误、超时 |
| `status-danger-solid` / `text-on-danger` | `#C24752` / `#FFFFFF` | `#B43C4A` / `#FFFFFF` | 危险按钮 |
| `status-info` / `-subtle` | `#7DB6E8` / `rgba(125,182,232,.12)` | `#2F67A8` / `#E8F1FA` | 3xx、信息 |
| `status-neutral` / `-subtle` | `#ADB7C6` / `#1B2028` | `#4A5868` / `#EEF2F7` | 取消、中性 |
| `method-get` | `#75CDA3` | `#16795A` | GET |
| `method-post` | `#E2B76D` | `#8A5A00` | POST |
| `method-put` | `#7DB6E8` | `#2F67A8` | PUT |
| `method-delete` | `#EB858B` | `#B43C4A` | DELETE |

结果状态映射：2xx = `status-success` / `status-success-subtle`；3xx = `status-info` / `status-info-subtle`；4xx = `status-warning` / `status-warning-subtle`；5xx = `status-danger` / `status-danger-subtle`；已取消 = `status-neutral` / `status-neutral-subtle`（不等同服务器失败）；超时 = `status-danger` / `status-danger-subtle`；空响应 = `text-muted` / transparent。

### 边框、代码与完整 Token

边框：`border-subtle #252B35/#E6EBF1`（弱分隔，不用于交互控件边界）；`border-default #2B323E/#D7DEE8`（面板/状态栏结构线）；`border-strong #424D5E/#AEBAC9`（浮层/强调分隔）；`border-control #64718A/#7F8DA1`（控件边界，明暗均 ≥3:1）；`border-control-hover #7A879D/#6B7A90`；`border-focus #A9B8FF/#475DCF`（1px 边框 + 2px 焦点环）。

代码：`code-text #D8DFEB/#25303D`、`code-key #9BB5F4/#3F55C2`、`code-string #A8D5AC/#1F6F50`、`code-number` 与 `code-boolean #E2B76D/#8A5A00`、`code-comment #8591A3/#5F6E80`、`code-line-number #6F7A8C/#7B8798`、`code-selection rgba(128,145,244,.24)/rgba(71,93,207,.18)`。完整取值以 `docs/governance/assets/apix-style-v1.0-tokens.css` 为准。

对比度验收：普通文字 ≥4.5:1，大号文字 ≥3:1，控件边界/状态/焦点等非文字视觉信息 ≥3:1。源规范参考值：Primary/Canvas 16.28:1（暗）/15.18:1（明）；Secondary/Surface 8.62/7.27；Muted/Canvas 5.78/4.81；Muted/Menu 4.63/5.21；Accent/Canvas 6.39/5.19；On Accent/Accent 6.34/5.62；Control Border/Control 3.37/3.37；Focus Border/Canvas 9.66/5.19。带透明度的焦点环/遮罩/状态底色必须在实际相邻表面复核；改动表面色后重新计算。

---

## 5. 字体层级

| Token | 推荐字体栈 | 用途 |
| --- | --- | --- |
| `--apix-font-family-ui` | `"Geist", "Segoe UI", "Microsoft YaHei", sans-serif` | 界面、标题、说明 |
| `--apix-font-family-mono` | `"Geist Mono", "Cascadia Code", Consolas, monospace` | URL、请求头、状态数字、代码 |

本地打包或使用系统字体，不依赖运行时 CDN；替换字体后做视觉回归（不改变文本测量/截断/编辑逻辑）。

| Token | 字号 / 行高 | 用途 |
| --- | --- | --- |
| `font-size-100` | 11px / 16px | 非关键微标签、快捷键提示 |
| `font-size-200` | 12px / 18px | 元信息、表头、代码 |
| `font-size-300` | 13px / 20px | 默认界面文字 |
| `font-size-400` | 14px / 22px | 长说明、舒适正文 |
| `font-size-500` | 16px / 24px | 区域标题 |
| `font-size-600` | 18px / 26px | 页面标题（600 字重，不依赖浏览器默认 h1） |
| `font-size-700` | 20px / 28px | 大标题 |
| `font-size-800` | 24px / 32px | 空状态主标题 |

规则：默认界面 13px/20px，不为紧凑统一降到 11px；标签与表头 12px/18px，大写标签可 `0.08em` 字距；URL 与代码 12–13px 等宽并垂直对齐；状态数字等宽 + `tabular-nums`；字重正文 400、标签 500、标题与关键值 600，避免 ≥700；中文说明行高 1.5–1.7，代码 1.6–1.75。

---

## 6. 间距、尺寸、圆角、边框与阴影

- **间距 Token**：`space-050 2 / 100 4 / 200 8 / 300 12 / 400 16 / 500 20 / 600 24 / 700 32 / 800 40 / 900 48`（px）。
- **圆角 Token**：`radius-none 0`（面板、标签页、代码区）；`xs 2`（行内代码、微型标记）；`sm 4`（小按钮、表格操作）；`md 6`（标准按钮、输入、选择器）；`lg 8`（菜单、提示、Toast）；`xl 12`（对话框）；`full 9999`（状态胶囊、圆形图标）。**普通工作面板保持直角，不使用卡片圆角**；源原型菜单 7px 已统一归并为 8px。
- **边框宽度**：默认 1px；焦点 2px 焦点环（`border-focus` 1px + 2px focus ring）。
- **阴影**（仅浮层，普通面板/请求区/响应区/侧栏/状态栏 `shadow-none`）：

| Token | 暗色 | 明色 | 用途 |
| --- | --- | --- | --- |
| `shadow-menu` | `0 14px 32px rgba(0,0,0,.38)` | `0 14px 32px rgba(23,32,43,.14)` | 下拉菜单 |
| `shadow-popover` | `0 8px 20px rgba(0,0,0,.32)` | `0 8px 20px rgba(23,32,43,.10)` | Tooltip、Popover |
| `shadow-modal` | `0 24px 64px rgba(0,0,0,.50)` | `0 24px 64px rgba(23,32,43,.20)` | 对话框 |

- **动效**：`duration-fast 120ms`、`duration-normal 160ms`、`easing-standard cubic-bezier(0.2,0,0,1)`；只替换已有过渡，不新增动画。

---

## 7. 组件视觉状态

### 7.1 按钮

| 类型 / 状态 | 背景 | 文字 | 边框 / 焦点 |
| --- | --- | --- | --- |
| Primary 默认/悬停/按下 | `accent-default` / `accent-hover` / `accent-active` | `text-on-accent` | 同背景色 |
| Primary 聚焦 | 保持当前背景 | 保持当前文字 | `border-focus` + focus ring |
| Primary 禁用 | `bg-disabled` | `text-disabled` | `border-default` |
| Secondary 默认/悬停/按下 | `bg-raised` / `bg-hover` / `bg-selected` | `text-primary` | `border-control` / `border-control-hover` / `border-control-hover` |
| Ghost 默认/悬停/按下 | transparent / `bg-hover` / `bg-selected` | `text-secondary` / `text-primary` / `text-primary` | transparent |
| Danger 默认 | `danger-solid` | `text-on-danger` | `danger-solid` |

发送按钮是请求栏唯一 Primary 按钮；保存、设置、复制等使用 Secondary 或 Ghost；图标按钮必须保留可识别焦点，不因透明背景丢失状态反馈。

### 7.2 输入框与请求栏

| 状态 | 背景 | 边框 | 文字 | 附加视觉 |
| --- | --- | --- | --- | --- |
| 默认 / 悬停 | `bg-control` | `border-control` / `border-control-hover` | `text-primary` | 无 |
| 聚焦 | `bg-control` | `border-focus` | `text-primary` | 2px focus ring |
| 错误 | `bg-control` | `status-danger` | `text-primary` | danger focus ring |
| 禁用 | `bg-disabled` | `border-default` | `text-disabled` | 无 |
| 只读 | `bg-panel` | `border-default` | `text-secondary` | 无 |

方法选择、URL 输入与发送按钮必须同高（32px）、同圆角（6px）、同一水平基线；URL 使用等宽字体；占位文字 `text-muted`，不承担永久标签。

### 7.3 方法选择与下拉菜单

触发器：`bg-control` + `border-control` + 当前方法色文字；悬停仅改 `border-control-hover` 不改方法色；展开用 `border-focus` + focus ring（`aria-expanded` 由现有逻辑维持）。菜单容器：`bg-raised` + `border-strong` + `radius-lg` + `shadow-menu`；选项默认透明 + `text-primary`，方法色只用于方法名；悬停/键盘聚焦 `bg-hover` + `text-primary`；选中 `bg-selected` + `text-primary` + accent 勾选标记；禁用 `text-disabled` 且不使用透明度叠加；明暗主题四态都必须可读。

> 决策（2026-12-21，永哥）：当前方法选择器**保留原生 `<select>`**，仅触发器按上述 Token 实现；原生弹出选项层由浏览器/OS 绘制，登记为受控偏差（见 §11.4 第 2 条）。上述自定义菜单容器规范保留给未来自建菜单/其它浮层，不要求为方法选择器自建菜单。

### 7.4 标签页

文档标签默认 `bg-surface` + `text-muted`、顶部无指示；悬停 `bg-hover` + `text-primary`；激活 `bg-canvas` + `text-primary` + 顶部 2px accent；未保存使用 accent 圆点，不改变标签文字颜色。内容标签默认透明 + `text-secondary`；激活 `text-primary`、600 字重、底部 2px accent；响应标签同内容标签，不用不同颜色体系。

### 7.5 列表与树

行状态：默认透明 + `text-secondary`；悬停 `bg-hover` + `text-primary`；选中 `bg-selected` + `text-primary`（历史可用 2px accent 左边线）；键盘聚焦保持背景/文字 + 2px focus ring；禁用透明 + `text-disabled`。方法标签固定宽度，名称与 URL 从同一竖线开始；长文本视觉省略由现有逻辑决定。

### 7.6 表格

表头 `text-muted`、12px、500 字重、大写可 `0.08em`；键列 `text-primary`、等宽、固定列宽；值列 `text-secondary`、等宽、长值视觉省略；行分隔 1px `border-subtle`；行悬停 `bg-hover`；行操作 Ghost 图标按钮（默认弱化，悬停提升）。

### 7.7 响应状态与反馈

按 §4 结果状态映射使用「文字 Token + 浅底 Token」成对状态样式（胶囊圆角 `radius-full`、状态胶囊使用 `status-*-subtle` 底色）；Toast、错误条和状态栏反馈使用 `bg-raised`、`border-strong`、`shadow-popover`；空状态 `text-secondary` + 简短说明，无装饰图。状态色只改变视觉，不改变状态判断。

> 2026-12-21 决策（D-013，详见 `06-notification-toast-design.md`）：操作反馈统一改为**右下角 Toast**，成功文字用 `status-success`、异常/错误文字用 `status-danger`，信息/警告用对应状态 Token；Toast 表面/边框/圆角/阴影使用本节的 `bg-raised`/`border-strong`/`radius-lg`/`shadow-popover`，正文 13/20、文字对比度 ≥4.5:1。旧的内联错误条/提示条/内联确认条在 M0-004 移除，不再作为反馈载体；本文件不新增或修改任何 Token 取值。

---

## 8. 明暗主题映射与切换

- 同名映射：两主题使用完全相同语义 Token 名；Token 名描述用途，不含 `light`/`dark`/具体色相；分别调校，不做数学反色；层级等价、对比度独立达标；组件不感知主题，只消费语义 Token。
- 差异：暗色画布最暗、抬升逐步变亮；明色画布浅灰、主表面白、抬升靠阴影；边框暗色比表面亮、明色比表面暗；暗色强调 `#8091F4`、明色 `#475DCF`；状态色分别提亮/压暗；暗色阴影高不透明度、明色低不透明度冷灰；原生控件 `color-scheme: dark|light`。
- 切换约束：只替换根节点已有主题属性/类名对应的 CSS 变量；不新增切换动画；不改变主题持久化与系统主题监听；切换中不得出现组件消失、文字不可读或焦点样式丢失。若当前项目无主题属性才由负责人确认机制，本规范不要求新增 JS 状态。

---

## 9. Token 命名、层级与实现约束

- 命名规则：统一前缀 `--apix-*`；分类固定 `color/font/space/size/radius/border/shadow/motion`；语义优先（如 `color-text-primary`，不写 `gray-100`）；状态后缀 `default/hover/active/focus/disabled/selected`；主题无感；禁止自引用 `--x: var(--x)`。
- 三层：Primitive（基础色阶/数值，业务组件禁止直接消费）→ Semantic（主题切换时替换取值）→ Component（按钮/输入/菜单/标签等组件层，组件优先消费本层）。组件 Token 只引用语义 Token，不写具体色值。
- 实施顺序：**主题入口 → 基础元素 → 通用组件 → 业务页面 → 视觉验收**；先在根建立共享/主题 Token，再替换裸值，最后补齐状态。
- 禁止在业务组件中散落裸 `#xxxxxx`、裸字号/行高、裸间距、裸控件高度、裸圆角、裸阴影、裸过渡时长；禁止同时维护两套冲突变量命名。

---

## 10. 新增/修改页面检查与验收

页面统一检查：Token（无裸色值/裸字号/裸圆角/裸阴影/任意间距）；表面（符合 Canvas→Panel→Surface→Raised）；文字（三级清楚，普通文字 ≥4.5:1）；控件（默认/悬停/聚焦/按下/禁用/选中完整）；焦点（明暗清晰、不被裁切）；浮层（统一表面/边框/圆角/阴影）；代码（URL/Headers/代码等宽 + code Token）；主题（暗/明截图同层级、无内容丢失）；密度（4px 网格、无额外卡片与装饰图）；边界（未改事件/状态/数据/接口/路由/业务）。

视觉验收清单：Token 全定义；裸值扫描通过；对比度达标；组件状态完整；明暗主题一致可读；功能/交互/数据/接口/流程回归未变。**验收必须有真实桌面明暗截图与实测，不得以静态预览或只改 CSS 未验证代替。**

---

## 11. 现有设计与实现冲突审计与同步清单

> 审计时间：2026-12-21（清单内行号以当前工作区文件为准）。M0-002/R1 已验收的实现继续受保护：视觉迁移不得改变其功能语义/交互行为，只替换视觉样式并重新做回归与截图。

### 11.1 本次已同步的基线文件

| 位置 | 处理 |
| --- | --- |
| `docs/governance/02-product-ui-baseline.md` §3 | 旧近似 token 基线（顶栏约 40px、侧栏约 240px、圆角 4–6px、旧语义变量示例）已废止，改为引用本文件与精确取值 |
| `docs/governance/05-visual-style-baseline.md`、`docs/governance/assets/APIX-UI-Style-Guide-Scheme01-v1.0.docx`、`docs/governance/assets/apix-style-v1.0-tokens.css` | 新增视觉唯一基线、源文档归档、规范 Token CSS 提取 |
| `docs/governance/README.md`、`docs/HANDOFF.md`、`docs/governance/04-roadmap-and-status.md`、`docs/prompts/M0-003-hardening-and-acceptance.md` | 纳入阅读顺序/交接/状态，登记 M0-003 补充约束与后续视觉迁移任务（M0-004 draft） |

### 11.2 设计系统/设计提示文档冲突（尚未改，必须同步，不得再作为实现依据）

| 位置 | 冲突点 | 同步要求 |
| --- | --- | --- |
| `docs/design-system/README.md` | 宣称唯一方向为 **Split Workbench 1.0**；配色 `#101720/#151e29/#17212b/#131d27`、主色 `#a5a8f5/#5d62b6` 与方案 01（`#111419/#14181e/#161a20`、`#8091f4/#475dcf`）完全冲突；侧栏 240（可调 180–360、折叠 48）vs 232/min 200；标签 40 vs 36；活动栏 44 vs 48；圆角 3/4/6/8 vs none/2/4/6/8/12/9999；允许 10px 微标签/控件 24..44/控制台 112/Inspector 等规范未定义的规格 | 退役或重写为仅引用 05 基线的索引；活动栏（48px，非旧 44px）与请求/响应分屏已由 2026-12-21 决策纳入 §11.4（活动栏按 05 新实现；分屏可保留但视觉须按 05 重塑）；Inspector、控制台（112/32 折叠）等其它旧结构未获确认，不得据此实现，不得冒充 05 内容 |
| `docs/design-system/tokens.css` | Token 命名与值全面冲突：`--apix-color-bg`/`--apix-color-surface*`/`--apix-color-accent` 等命名与 05 的 `--apix-color-bg-canvas`/`bg-panel`/`bg-surface`/`accent-default` 等不同；暗色 accent `#a5a8f5` vs `#8091f4`；radius-xs 3 vs 2；字体 `--apix-font-sans/mono` vs `family-ui/mono`；缺少 status subtle/method/code/component tokens | **不得被 `src/` 引用**；以 `docs/governance/assets/apix-style-v1.0-tokens.css` 替换（或标记废弃）；如迁移期保留文件，必须整体改为 05 取值并同步明暗/system 映射 |
| `docs/design-system/prompts/ai-development-prompt.md` | 强制“以 `docs/design-system/tokens.css` 为唯一新 UI 设计变量来源”，并硬编码 Split Workbench 配色、侧栏 240、标签 40、请求栏 44、圆角 3/4/6/8、控件 24..44 等 | 重写为指向 05 基线与规范 Token CSS；未改前禁止复用该提示词下发任务 |
| `docs/design-system/prompts/product-and-project-prompt.md` | 硬编码 Split Workbench 配色 `#101720/#a5a8f5/#5d62b6`、侧栏 240、标签 40、页面骨架含控制台 112/Inspector 等 | 同上：按 05 方案 01 重写或退役 |
| `design-demos/`（`apix-style-exploration.html`、`apix-style-preview*.html`、`apix-three-concepts-v2.html` 及 `production-*.png`/`rev*.png`/`qa-*.png` 等） | 多方案探索稿/不同色彩与布局截图，**不是方案 01 基线**；当前 README/旧文档也未声明其与 05 的关系 | 保持为非基线探索原型，禁止作为实现或验收依据；进入仓库主提交前仍需按 HANDOFF 边界排除；如对外展示需重做并标注对应基线 |
| `src/design-concepts/`、`src/design-main.tsx` | 另一会话的视觉原型源码，引用未纳入 05 的结构/样式 | 非基线、非任务文件；不修改、不删除、不混入提交；不得作为样式来源 |

### 11.3 现有生产实现冲突（`src/styles.css` / `src/App.tsx`，待视觉迁移任务同步）

| 位置 | 现状（冲突） | 目标（05 基线） |
| --- | --- | --- |
| `src/styles.css` L1–7 | `:root` 字体 `"Segoe UI", "Microsoft YaHei UI", system-ui`、13px；无 `--apix-*` Token、无 `color-scheme` | 根/`--apix-font-family-ui/mono`（Geist 优先）；`--apix-*` Token 全量接入；`color-scheme` 随主题 |
| `src/styles.css` L43–90 | `.app` 自定义变量 `--surface #151d27 / --surface-raised #1d2733 / --surface-muted #111923 / --border #33404e / --text #e5ecf2 / --muted #9caeba / --accent #6ba8e0 / --accent-background #183959 / --danger #e2857f / --good #67c5aa`；明色 `--accent #1d6eac / --danger #b83c36`；缺 hover/selected/disabled/overlay/status subtle/method/code 全部 Token | 替换为 `--apix-color-*` 与组件 Token（§4/§9）；保留 `.app[data-theme]` 机制与 `system` 媒体分支，仅替换注入变量与取值 |
| `src/styles.css` L27–41 | 全局 `:focus-visible { outline: 2px solid var(--accent); outline-offset: 2px }`；禁用用 `opacity: 0.65` | 焦点 = `border-focus` 1px + 2px `focus-ring`（`focus-danger` 用于错误态），输入/按钮按 §7.1/7.2；禁用使用 `bg-disabled`/`text-disabled`/`border-default`，不靠整体透明度 |
| `src/styles.css` L92–177（顶栏） | `.topbar` 42px、padding 0 16 0 12；`.brand` 15px/700；`.brand-mark` 22px/radius 5；`.brand small` 9px/600；`.local-pill` 10px；`.select-control select` radius 4、padding 3/5、max-width 88 | 顶栏 48px；标题 18/26 600；品牌标记/微标签遵守字号下限（11px 仅非关键）；控件 32px 高、radius 6、`--apix-button-*`/`--apix-input-*`、`bg-control`/`border-control` |
| `src/styles.css` L184–251（侧栏） | `.sidebar` 238px；`.sidebar-heading` 高 32、10.5px/700；`.collection-label` 10px；`.request-item` min-height 25px、radius 3、font 11；`.history-item` font 10；`.history-meta/.history-url` 9.5px；hover `--surface-hover`、selected `--accent-background` | 侧栏 232px（最小 200px）；列表行 32px；表头/元信息 12px/500；hover `bg-hover`、selected `bg-selected`、默认 `text-secondary`/悬停选中 `text-primary`；历史选中可用 2px accent 左线；radius-none 面板 |
| `src/styles.css` L278–284 / L493–500（方法） | `.method-tag` 9.5px、颜色统一 `--accent`；`.field-method select` 宽 80、radius 4、文字统一 accent | 方法标签固定宽度、按 GET/POST/PUT/DELETE 取 `--apix-color-method-*`，只用于方法名；方法选择器 32px 高、radius 6、当前方法色文字；菜单项 32px、菜单容器 `bg-raised`/`border-strong`/radius 8/`shadow-menu`（当前原生 `<select>` 无法定制选项，见 §11.4 决策） |
| `src/styles.css` L316–343（状态胶囊） | `.status-chip` font 9px、line-height 14、radius 3、padding 0 4、`bg-surface-muted`、仅边框着色；缺 4xx warning/3xx info/neutral/subtle 底色 | 胶囊 `radius-full`；结果映射 `文字 Token + subtle 底色`（§7.7）；加入 `status-warning/info/neutral`；成功/失败/取消等颜色不再只靠边框 |
| `src/styles.css` L354–367 / L868–881（图标按钮） | `.icon-button`/`.retry-button` 22×22/20×20、透明背景、radius 3、hover `surface-hover` | 图标尺寸 Token（16/20/24）；Ghost 状态 `text-secondary`→hover `text-primary` + `bg-hover`；可识别 focus ring |
| `src/styles.css` L377–400（标签页） | `.tab-strip` 30px；`.request-tab` font 12、min-width 120、顶部 2px accent、bg surface；`.tab-dot` 6px `--muted` | 标签 36px（`--apix-tab-height`）；文档标签默认 `bg-surface`/`text-muted` 无指示，激活 `bg-canvas`/`text-primary` + 顶 2px accent；未保存圆点用 accent 且不改变文字颜色 |
| `src/styles.css` L408–460（面板头/徽标） | `.pane-heading` min-height 46；说明 10px；`.dirty-badge` 10px/radius 3/padding 2 5；`.timeout-control` 10px、输入 24px 高/radius 3 | 12px/18px 元信息；控件 32px/radius 6；状态徽标用语义 Token（accent subtle / neutral）；4px 网格 |
| `src/styles.css` L461–556（请求栏/按钮/子标签） | `.request-bar` 40px；`.send-button` 88px 宽、`accent-background` 填充 + accent 边框 + `--text` 文字（不是 Primary 实心）；`.cancel-button` 仅边框 danger；`.outline-button` 10–11px/radius 4/`--surface-muted`；`.subtabs` 30px、11px | 请求栏 Method/URL/Send 同高 32px、radius 6、同一基线；发送 = 唯一 Primary（`accent-default` 背景 + `text-on-accent`，hover/active/disabled 按 §7.1）；取消/危险 = `danger-solid` + `text-on-danger`；保存/新建/刷新 = Secondary 或 Ghost；内容标签 36px 高，激活 600 字重 + 底 2px accent |
| `src/styles.css` L557–685（编辑区/输入） | `.editor-area` 背景 `surface-raised`；`.kv-key/.kv-value` 高 26、radius 3、`surface` 底、11px；`.kv-remove` 24×24/radius 3；`.body-kind-control select` 高 25/radius 3；`.body-textarea` radius 3、`surface` 底、11.5px/1.45、无独立 hover/error/readonly 态 | 输入统一 `bg-control`/`border-control`/radius 6/32px 高（多行 textarea 按控件 token），状态按 §7.2（含 hover/focus/error/disabled/readonly）；代码/JSON 区使用 `bg-code`/`code-*`、12–13px 等宽、1.6–1.75 行高；表格键列 `text-primary` 等宽、值列 `text-secondary` 等宽、行分隔 `border-subtle` |
| `src/styles.css` L686–724（提示/错误条） | `.notice` 10.5px、radius 3、`bg-surface-muted`、max-height 72；字段错误 10px | 错误条/Toast：`bg-raised`、`border-strong`、`shadow-popover`（radius-lg），正文 ≥12px；错误文字 `status-danger`，信息/警告用对应 Token 与浅底成对；不靠 `opacity` 表现状态 |
| `src/styles.css` L725–844（响应区/代码/状态栏） | `.response-heading` 34px；`.response-summary` 10px；空态 11px/12px；`.response-body` 11.5px/1.45、无代码底色；`.header-key` 用 accent；`.statusbar` 28px、10px；`.response-symbol` 22px accent | 响应标签按 §7.4；摘要元信息 12px、数字等宽 + tabular-nums；正文代码区 `bg-code` + `code-text`、12–13px/1.6–1.75；Header 表键列 `text-primary` 等宽、值列 `text-secondary` 等宽、行分隔 `border-subtle`；状态栏 26px、11–12px；空态文字 `text-secondary`，不放大号装饰符号 |
| `src/styles.css` L855–921（健康 LED / 媒体查询） | `.status-led` 6px 圆点（好/坏用 `--good`/`--danger`）；`@media (max-width:900px)` 隐藏品牌小字/标签/本地 pill、侧栏宽 195px | LED 映射 `status-success`/`status-danger`；≤900 断点下侧栏 195px 低于 `--apix-size-sidebar-min` 200px，需按 min 200 或映射为折叠策略；800×600 不得裁切/重叠（沿用 M0-001/R1 验收） |
| `src/App.tsx` L750 | 根 `<div className="app" data-theme={theme}>` | 保留 `data-theme` 机制；增加到 `.apix-app` 或等效 token 挂载类；不改主题切换/状态 |
| `src/App.tsx` L867、L1142 | 状态 chip 类 `status-${item.status}` / `status-${summary.phaseClass}`；现有状态仅 success/completed、httpError、transportFailed/failed、running/cancelling、cancelled；所有非 2xx 同一种红色故障样式 | 视觉映射需支持 3xx=`info`、4xx=`warning`、5xx=`danger`、超时=`danger`、已取消=`neutral` + 各自 subtle 底（可从 `httpStatus`/错误码派生 CSS 类，仅视觉分类，不改状态判定/存储/事件）；历史与响应一致 |
| `src/App.tsx` L899–905 | 请求标签 `.tab-dot` 静态渲染、始终 `--muted` 色，未与 Dirty 关联 | 未保存时圆点使用 accent（`--apix-color-accent-default`）且不改变标签文字；保存后回归中性点/隐藏规则由现有语义决定；只改视觉态绑定，不改 Dirty 逻辑 |
| `src/App.tsx` L943–1038（请求栏/冲突确认） | 方法/URL/发送按钮结构沿用旧类名；冲突确认块为内联 `.notice.warn-banner.conflict-confirm`（M0-003 正补键盘焦点/Escape） | 视觉按 §7.1/7.2/7.3；冲突确认若保留内联条则用 `bg-raised`/`border-strong`/radius-lg，若采用对话框则用 `radius-xl`/`shadow-modal`/`bg-overlay`，与 M0-003 的键盘与 `role="alertdialog"` 行为兼容，不改变交互语义 |
| `src/App.tsx` L1128–1200（响应区） | 响应正文 `<pre className="response-body">` 纯文本；未使用语法高亮 | 正文视觉使用 `bg-code` + `code-text`；未来 JSON 高亮必须用 `code-key/string/number/boolean/comment/line-number/selection` Token，不混用状态色 |
| `src/styles.css` 全局统计 | 33 处裸 hex；字号 9px×2、9.5px×3、10px×10、10.5px×5、11px×7、11.5px×2（低于规范可读下限/未按层级）；圆角仅 3px×13、4px×6、5px×1；缺少 hover/active/focus-ring/disabled token 状态 | 迁移后无裸色/裸字号/裸圆角/裸阴影；全部经 `--apix-*` 消费；裸值扫描作为验收项（§10） |
| `docs/reviews/evidence/M0-002-R1-smoke-compact.json`、`M0-002-R1-compact-800x600-dark-{zh,en}-failed.png` 等 `docs/reviews/evidence/M0-00*` | 断言/截图记录的是旧配色（失败 chip `#e2857f` on `#111923`，对比度 6.65:1），旧截图全部为旧视觉 | 旧证据保留为 M0-00x 历史记录，不覆盖；视觉迁移完成后按新 Token 重新生成 `M0-004-*` 证据并重算对比度（如 `status-danger` on `status-danger-subtle` 等），同时重跑 800×600 中英文与明暗主题断言 |
| `docs/development.md`、评审截图步骤 | 仍以旧样式截图/旧对比度断言作为当前基线描述 | 视觉迁移任务同步更新文档与 smoke 复现步骤，注明旧截图仅历史证据 |
| `src/App.tsx` / `src/styles.css` 内联提示（`.notice`/`.error-banner`/`.info-banner`/`.warn-banner`/`.field-error-banner`/`.conflict-confirm`/侧栏错误文字） | 请求区/响应区/侧栏内联横幅与内联确认条 | 按 `06-notification-toast-design.md`（D-013）全部改为右下角 Toast（成功绿色文字、错误红色文字），删除内联提示渲染/状态与死样式；页面不再显示提示横幅或弹窗 |

### 11.4 落地缺口与决策结论（2026-12-21 永哥决策）

> 2026-12-21 晚用户对下列 3 项落地缺口作出决策，记录如下；后续任务不得再以“未决”为由搁置，也不得超出决策范围扩围。决策仅约束 **M0-004** 视觉迁移范围，不改变 M0-003 正在进行的收口任务。

1. **48px 活动栏（rail）——决定：引入。** M0-004 实现真实 48px 活动栏（`--apix-size-rail`；不沿用旧设计系统的 44px 规格），作为模块级导航；**只允许承载当前已真实存在的模块**（请求工作区、历史），不得放置禁用/占位/“即将上线”入口，不得借机新增功能页。视觉：默认 `text-muted`；悬停 `bg-hover` + `text-primary`；当前模块 `bg-selected` + `text-primary` + 2px accent 指示（左右边按实现统一）；每项 48×48 命中区、图标 20px（`--apix-size-icon-lg`）、必须有中英文可访问名称、键盘可达且 focus ring 不被裁切。位置：最左列，侧栏（232px）在其右侧；800×600 不得裁切/重叠。不定义折叠/隐藏态（规范未定义）；若 800×600 放不下须在 M0-004 证据中如实报告，不得擅自删除入口。历史从侧栏迁出或保留双入口由 M0-004 按最小改动实现，但迁移后历史必须仍可完整访问（既有查询/分页/选中/错误语义不变）。
2. **方法下拉菜单——决定：保留原生 `<select>`。** 不实现自定义菜单。触发器按 §7.3 触发器规则与 §7.2 尺寸 Token；原生弹出选项层由浏览器/OS 绘制，**登记为受控偏差**：仅该原生弹出层不要求逐项 Token 化，其余（高度 32、radius 6、`bg-control`/`border-control`、方法色文字、focus ring、禁用态、`color-scheme` 与 option 可读兜底）必须按 05 实现。仍须满足键盘操作、可访问名称与中英文标签；不得以“原生控件”为由保留旧配色/旧圆角。§7.3 菜单容器规范保留给未来自建浮层，不适用于该原生弹出层。
3. **请求/响应分屏——决定：可以保留。** 旧设计系统的分屏布局（请求/响应并列、宽屏比例、分隔条）允许作为产品结构保留或采用，但属 05 之外的受控扩展，**不得把旧 Split Workbench 的配色/尺寸/圆角写进实现**；分隔线用 `border-default` 1px，拖拽命中区不小于现状，面板表面/间距/字体按 05。M0-004 不强制把现有上下结构改为 45/55 双栏；若采用/保留并列分屏，仅做视觉 Token 化，新增可拖拽分隔等交互变更须单独评审，不得以视觉名义夹带。**未获确认**：旧文档中的 Inspector、控制台（112px 可折叠至 32px）及其它断点（961–1100px 等）仍不得据此实现或宣称 05 要求；如需引入另立产品/架构任务。
4. **全量视觉迁移时机（未变）**：M0-003 正在进行功能收口，不扩围做全量样式重构，也**不实现**活动栏/分屏/自定义菜单；M0-003 只要求新增/改动的可见样式遵循 05 Token（不得新增裸值），并在总结列出待迁移项。全量迁移与上述 1–3 项落地均归 **M0-004（已 accepted，复核 `docs/reviews/M0-004-review.md`）**。

### 11.5 建议迁移顺序

1. 接入规范 Token CSS（`docs/governance/assets/apix-style-v1.0-tokens.css`）到根（`.apix-app`/`.app[data-theme]` 映射，含 `system` 媒体分支与 `color-scheme`），移除/替换旧 `--surface` 等变量。
2. 迁移基础元素：字体族/字号层级/字重、焦点环与禁用态、输入/按钮/标签页/列表行/表格 Token。
3. 迁移应用外壳尺寸与表面层级：顶栏 48、活动栏 48（按 §11.4 第 1 条实现真实“请求/历史”入口）、侧栏 232/min 200、标签 36、状态栏 26、行高 32；分屏按 §11.4 第 3 条只做 Token 化；800×600 回归。
4. 迁移组件状态与语义映射：Primary/Secondary/Ghost/Danger 按钮、方法色、方法选择器（保留原生 `<select>`，仅触发器 Token 化，弹出层为受控偏差）、状态胶囊（3xx/4xx/5xx/取消/超时 + subtle 底色）、未保存圆点、代码区 Token、浮层/对话框；按 `06-notification-toast-design.md` 接入统一右下角 Toast 并移除内联提示条/内联确认条。
5. 双主题 + 双尺寸（1080×740、800×600 中英文）真实桌面验收、对比度实测、裸值扫描、更新证据与文档；旧设计资料（`docs/design-system/`、`design-demos/`、`src/design-*`）为未跟踪/非任务文件，保持原状不修改不删除，由治理层声明退役、生产代码不得引用。

---

## 附：与源文档的关系

本文件忠于源 docx v1.0 的规则与取值；任何 token 取值以 `docs/governance/assets/apix-style-v1.0-tokens.css` 与归档 docx 为准。若本文件摘要与源文档表述冲突，以归档 docx 原文为准并修正本文件；若需要调整规范本身（新增页面/组件、调整 token），必须走全局视觉基线变更（说明影响页面、迁移方式、双主题截图与回归范围），不得在单个需求中悄悄修改。

---

## 12. v1.1 视觉增补（2026-12-22，角色 B 合规审查落地）

> 依据：`docs/reviews/APIX-视觉诊断与样式提案.md`（Kimi，角色 A）经角色 B 设计系统合规审查后落地。
> 本节是 v1.0 冻结基线的**受控增补**：v1.0 §1–§11 的取值与规则除本节明确列出者外保持不变；
> 新增/修订令牌已同步 `src/tokens.css` 与 `src/styles.guard.test.ts`。源归档
> `docs/governance/assets/apix-style-v1.0-tokens.css` 与 docx 保持 v1.0 原样，不改写。
> 审查全文见 `docs/reviews/APIX-视觉提案合规审查与落地报告.md`。

### 12.1 新增令牌（先列清单后使用；hex 与现有文件格式一致，避免 oklch() 的 WebView 版本风险）

| 令牌 | Dark | Light | 用途 | 对比度（实测计算） |
| --- | --- | --- | --- | --- |
| `--apix-color-method-patch` | `#c79bf2` | `#7a3dbb` | PATCH 方法名 | control 上 7.41 / 6.54；所有表面 ≥4.5 |
| `--apix-color-method-head` | `#8eb8c7` | `#37697b` | HEAD 方法名 | control 上 7.75 / 6.05 |
| `--apix-color-method-options` | `#a8b0bf` | `#5b6575` | OPTIONS 方法名 | control 上 7.59 / 5.89 |
| `--apix-color-code-null` | `#9aa6b8` | `#647184` | JSON null | bg-code 上 7.37 / 4.74 |
| `--apix-color-code-punctuation` | `var(--apix-color-text-muted)` | 同左 | JSON 括号/冒号/逗号降权 | bg-code 上 5.69 / 4.98 |
| `--apix-size-control-xs` | `24px` | `24px` | 分段控件紧凑档（24+2×2 padding+2×1 border≈30px） | — |

Kimi 原提案以 OKLCH 给出方法色/null 色；角色 B 按 OKLCH→sRGB 换算为等值 hex 落地（数值一致，
对比度经 WCAG 公式复核），保持令牌文件单一格式与 WebView2/WKWebView 兼容。方法名文字始终渲染，
语义不只靠颜色（§4）。三处主题块（dark / light / system-light media）已同步。

### 12.2 修订的 v1.0 冻结取值（明确登记，非静默修改）

| 令牌 | v1.0 | v1.1 | 理由 |
| --- | --- | --- | --- |
| `--apix-color-code-boolean` | 与 number 同值（`#e2b76d`/`#8a5a00`） | 与 PATCH 同紫（`#c79bf2`/`#7a3dbb`） | JSON 布尔与数字需可区分；紫在 bg-code 上 8.13 / 6.25 ≥4.5 |
| `--apix-font-family-ui` | `"Geist","Segoe UI","Microsoft YaHei",sans-serif` | Geist 后插入 `-apple-system` | macOS 回退到 SF 而非 Helvetica；Windows 命中顺序不变 |
| `--apix-font-family-mono` | `"Geist Mono","Cascadia Code",Consolas,monospace` | Cascadia Code 后插入 `"SF Mono",Menlo` | macOS 等宽回退稳定；Windows 不变 |

不打包 Geist WOFF2（避免新增字体资产与许可评估）；保留 Geist 优先的品牌意图（§5）。

### 12.3 行为-视觉调整（用户本轮明确指示的可读性/密度改进；登记影响与回归）

| 编号 | 调整 | 影响面 | 边界保护 |
| --- | --- | --- | --- |
| V-01 | `.response-body` 改 `white-space:pre` + `min-width:max-content`，13px/22px（行高 1.69，落在 §5 代码 1.6–1.75 带内），由 `.response-scroll` 横滚 | 响应正文（执行+历史） | 面板内横滚，`overscroll-behavior:contain`；工作台整体不横滚（`.apix-app overflow:hidden`）；不改事件/状态机 |
| V-02 | formatted 视图接入 JSON 语义高亮（`jsonSegments` 无损分段→React span，`useMemo` 缓存） | 响应正文 formatted 视图 | 仅已校验 JSON；raw 保持纯文本；textContent 逐字不变；预览有界 64KB；无 dangerouslySetInnerHTML |
| V-03 | 终态空正文显示明确空态（completed→「请求完成，响应正文为空」；failed/cancelled→「该执行没有正文」） | 响应正文空态 | 保留状态码/耗时摘要；不改 history 路径；§4 空响应映射 |
| V-04 | `.request-pane .editor-area > .kv-editor .kv-rows{flex:0 1 auto}` | params/headers 键值表 | 收窄选择器，表单正文 fieldset 与环境面板不回归；多行仍收缩滚动 |
| V-05 | ≤900px 隐藏 `.preferences` 可见标签、顶栏 select 28px | 窄窗顶栏 | 两 select 保留 aria-label；control-sm 档位（§3） |
| V-08 | small-button 28px/12px；原文/格式化统一分段容器 | 次级按钮、响应视图切换 | 选中段保留 accent 边框（≥3:1，WCAG 1.4.11）；focus ring 不裁切 |
| V-10 | 交互控件 120ms 仅色彩过渡；Toast 160ms 淡入+4px 位移 | hover/选中/Toast | 无布局属性过渡；Toast 淡入由 06 §动效已允许；reduce-motion 全局禁用 |
| V-14 | `.toast-region` 视口 max-height + 内部滚动；≤720px 单条正文 96px | Toast 栈 | pointer-events 保持 none（空隙穿透，06 §3.1）；confirm 置顶（orderToasts）；不遮状态栏/标题栏 |
| V-08b | 状态码字段按 `toneForHttpStatus` 着 HTTP 语义色 | 响应摘要 | 与 chip 同源映射；耗时/大小保持 muted；整段着色保持文本查询兼容 |

### 12.4 驳回 / 缓议（不纳入 v1.1）

- **驳回** `--apix-button-secondary-border` 降级为 border-default：控件边界对比度仅 ~1.3:1，违反 §4「控件边界 ≥3:1」；保留 border-control。
- **驳回** `--apix-color-http-2xx/3xx/4xx/5xx` 别名：现有 `toneForHttpStatus` + status 令牌已足够，避免冗余语义层。
- **缓议（需产品决策 + 明暗截图对照）** V-07 活动标签表面反转（默认 canvas/激活 surface）与深色 surface 提亮：与 §7.4 冻结规则（默认 surface/激活 canvas）及冻结 surface 取值冲突，本轮不改。
- **缓议** 浅色 `text-disabled` 提亮：禁用态豁免 AA，收益低，不改冻结值。
- **转交互任务** V-11 Tabs roving tabindex/方向键：属焦点顺序/事件绑定变更，超出视觉基线硬边界（§1），不得以视觉名义夹带。
- **保持现状** V-12 原生标题栏（不启用 decorations:false/拖拽层）、V-13 请求/响应 52/48 上下分栏（§11.4 第 3 条）。

### 12.5 回归范围与验收状态

- 影响页面/组件：响应区（正文/摘要/视图切换/空态）、请求编辑区（params/headers 密度）、顶栏（窄窗）、侧栏/历史方法色、Toast 栈、全局 hover 动效。
- 明暗主题：dark / light / system-light 三处令牌同步；新增色对比度经 WCAG 公式计算达标（见 12.1）。
- 本轮验证：`vitest` 97 通过（含 5 项 jsonSegments 无损/分类新测试）；`biome lint` 0 错误；`vite build` 成功；契约 `--check` 通过。
- **待补**：真实桌面明暗截图重截（800×600 / 1080×740，125% / 150% DPI，中英文）与 macOS WebKit 验收——本轮为代码级+单测验证，桌面视觉 QA 沿用 Kimi §6  caveats，列为下一步。
- 并发说明：落地期间工作区另有 V0.1-003（auth）进程写入 App.tsx/Toasts.tsx/workbench.ts/i18n.ts/styles.css，引入 CRLF 行尾与 App.test.tsx authRef 夹具漂移；本增补为外科手术式插入，未覆盖该进程改动。format:check 的 CRLF 漂移与 typecheck 的 authRef 残留属并发工作，待其收口后统一 `biome format --write` 与夹具补齐。

---

## 13. v2.0 Dracula 深色 re-baseline（2026-12-22，历史版本，已被 §14 取代）

> 决策：用户在角色 B 合规复审（报告 §9）后**明确选择「启动 Dracula 正式 re-baseline」**，授权将深色主题由
> Scheme 01 Graphite 整体迁移到 Dracula。本节为深色视觉的**新权威基线**，取代 §2/§4 中深色（Dark）取值与
> 「低饱和靛蓝」风格描述；§12 v1.1 的深色方法/代码取值同时被取代（浅色取值保留）。v1.0 归档资产保持原样。
> 提案来源：`docs/reviews/APIX-视觉诊断与样式提案.md` §3/示例 A（Dracula 版）。

### 13.1 风格方向（深色）

深色改为 **Dracula**：紫灰背景（canvas `#21222c` / surface `#282a36`）、前景 `#f8f8f2`、Purple `#bd93f9`
为唯一主要交互色，语义色 Green `#50fa7b` / Orange `#ffb86c` / Cyan `#8ce9fd` / 提亮 Red `#ff7a7a`，
JSON 语法 Purple/Pink `#ff79c6`/Yellow `#f1fa8c`/Cyan。高饱和色仅用于文字与小面积状态，背景为同色系低亮度扩展。
§2「不采用高饱和霓虹」对深色不再适用；浅色仍守 Graphite 克制原则。

### 13.2 深色令牌取值（hex/rgba，等值于提案 OKLCH；已落 `src/tokens.css` §9.4）

| 组 | 令牌 → 取值 |
| --- | --- |
| 背景 | canvas `#21222c` / panel `#242630` / surface `#282a36` / raised `#313341` / control `#2c2e3c` / code `#22232e` / hover `#343747` / selected `#44475a` / disabled `#282a36` / overlay `rgba(33,34,44,.72)` |
| 文字 | primary `#f8f8f2` / secondary `#d6d7de` / muted `#a8b0cc` / disabled `#6272a4` / inverse `#21222c` / accent `#bd93f9` / on-accent `#21222c` |
| 边框 | subtle `#323545` / default `#3d4154` / strong `#545975` / control `#8291bd` / control-hover `#a8b0cc` / focus `#bd93f9` |
| 强调 | default `#bd93f9` / hover `#cfb0fa` / active `#a77de8` / subtle `rgba(189,147,249,.14)` / focus-ring `rgba(189,147,249,.28)` / focus-danger `rgba(255,122,122,.28)` |
| 状态 | success `#50fa7b` / warning `#ffb86c` / danger `#ff7a7a` / danger-solid `#c93f50` / on-danger `#ffffff` / info `#8ce9fd` / neutral `#a8b0cc` / neutral-subtle `#313341`；各 subtle 为对应色 `.12` alpha |
| 方法 | get=success / post=warning / put=info / delete=danger / patch `#bd93f9` / head `#f1fa8c` / options `#a8b0cc` |
| 代码 | text `#f8f8f2` / key `#8ce9fd` / string `#f1fa8c` / number `#bd93f9` / boolean `#ff79c6` / null `#a8b0cc` / comment `#8f9bc2` / line-number `#6272a4` / selection `#44475a` |
| 阴影 | 保持中性黑（menu/popover/modal 不变） |

格式决策：以 **hex/rgba** 落地（非 oklch()），与令牌文件既有格式一致并规避 WebView 运行时版本风险；
数值经 OKLCH→sRGB 换算与提案一致。`styles.guard.test.ts` 深色 canonical 断言已重写为本表取值。

### 13.3 浅色与主题映射（受控偏差登记）

浅色 §9.5 与 system-light media **保持 Graphite v1.0 不变**（提案明确「Light 保持现有」）；浅色方法/代码新令牌
沿用 §12 v1.1 浅色值（patch `#7a3dbb` / head `#37697b` / options `#5b6575` / boolean `#7a3dbb` / null `#647184`）。
**受控偏差**：Dracula 深色 + Graphite 浅色为两套视觉语言，§8「明暗同一设计语言/层级等价」对深色不再严格成立；
经产品负责人授权接受。语义令牌名与明暗映射机制（data-theme + prefers-color-scheme）不变；后续如需浅色同步
Dracula 另立变更。

### 13.4 对比度验收（WCAG 公式实测，Dracula 新表面）

accent/control 5.57、danger/control 5.32、method-head/control 12.02、text-muted/canvas 7.33、
text-secondary/surface 9.92、border-control/control 4.31（≥3）、白字/danger-solid 4.87、主按钮文字 canvas/accent 6.55、
code-key/code 11.27、code-string/code 13.94、code-number/code 6.46、code-boolean/code 6.53、code-comment/code 5.66、
method-get/panel 10.97、method-options/panel 6.99。普通文字与控件边界均达标；分段选中 selected/control 1.47<3，
**仍保留 accent 边框**保证状态可辨（WCAG 1.4.11）。

### 13.5 迁移与回归

- 已改：`src/tokens.css` §9.4 三块 + 头部；`src/styles.guard.test.ts` 深色断言。`styles.css`/组件无需改值（全部经
  `var(--apix-*)` 消费，Dracula 自动生效）；v1.1 的布局/密度/高亮/动效/Toast 改动保留。
- 门禁实测：vitest 104 通过（含并发 V0.1-003 auth 用例与 jsonSegments/守护）；biome lint 0 错误；tsc 0 错误；
  vite build 成功；契约 --check 通过。
- **待补**：Dracula 深色真实桌面截图重截（800×600/1080×740、125%/150% DPI、中英文）+ 浅色对照 + macOS WebKit；
  桌面视觉 QA 沿用 §10 要求，本轮为代码级+单测验证。
- 并发：V0.1-003 auth 进程同期写入 App.tsx/Toasts.tsx/styles.css/i18n.ts；本 re-baseline 仅改 tokens/guard/治理文档，
  未触碰其代码；其 authRef 夹具漂移已自行收口（tsc 现 0 错误）。

---

## 14. v3.0 Route A「精密工业极客风」re-baseline（2026-12-22，当前唯一生效标准）

> **效力**：本节取代 §1–§13 中与本节冲突的全部配色、圆角、阴影、布局密度、品牌呈现与组件样式定义；§1–§13 的品牌/历史记录仅作归档。产品负责人（永哥）2026-12-22 确认：后续所有 UI 一律按本节标准与 `src/tokens.css` 执行。令牌实现值以 `src/tokens.css` 为准，静态守护规则在 `src/styles.guard.test.ts`。

### 14.1 风格方向

- **路线 A「精密工业极客风」**：冷炭黑曜石中性底色 + 钛银冷白文字 + 电光青（Electric Cyan）唯一主强调色 + 精密微倒角（2/4/6px）+ 1px 微光装配线。
- 对标 Linear / Zed / Cursor 的工程美学：高信息密度、硬朗面板装配感、无营销大标题、无网页表单式大圆角、无柔光模糊阴影。
- **彻底去紫化**：深色主题禁止任何紫色/靛蓝主色（旧 Dracula `#bd93f9`/`#a77de8`/`#cfb0fa` 与旧 Graphite 靛蓝不再使用；浅色主题主强调色同步迁移为深青色 `#0e7490`）。
- **彻底去胶囊**：全项目取消 `9999px` 胶囊圆角与 `--apix-radius-full`；除状态小圆点/圆形图标使用 `--apix-radius-circle: 50%` 外，所有圆角收敛到 `2px / 4px / 6px` 三档，任何非圆形组件圆角不得大于 6px。
- **放弃模糊阴影**：层与层之间用 1px 微光分割线（`--border-subtle: rgba(255,255,255,.08)` / `--border-medium: rgba(255,255,255,.14)`）区分；菜单/浮层/模态阴影统一为 1px 硬边描边（`0 0 0 1px ...`），禁止大范围 blur 投影。
- 与品牌 Logo（对撞折切 X）深度绑定：左翼钛银冷白 + 右翼银色（同色 45% 透明度），电光青用于主操作、聚焦、激活指示与状态光点。

### 14.2 Design Tokens（实现真相源 `src/tokens.css`）

#### 14.2.1 Route A 原始变量（深色 / 浅色）

| 变量 | 深色（默认 / `[data-theme="dark"]`） | 浅色（`[data-theme="light"]` 与 `system` 浅色） | 用途 |
| --- | --- | --- | --- |
| `--bg-app` | `#0d0e11` | `#f4f5f7` | 最底层背景、顶栏底色 |
| `--bg-sidebar` | `#131418` | `#eef0f4` | 活动栏、侧栏、响应面板标题栏、表格表头 |
| `--bg-surface` | `#18191e` | `#ffffff` | 工作台主面板/卡片底色 |
| `--bg-elevated` | `#202228` | `#ffffff` | 输入框、下拉、弹出面板、模态 |
| `--bg-hover` | `rgba(255, 255, 255, 0.05)` | `rgba(17, 24, 39, 0.04)` | 行/控件悬停底色 |
| `--border-subtle` | `rgba(255, 255, 255, 0.08)` | `rgba(17, 24, 39, 0.08)` | 1px 分割线/微光装配线 |
| `--border-medium` | `rgba(255, 255, 255, 0.14)` | `rgba(17, 24, 39, 0.14)` | 控件与次级边界 |
| `--border-focus` | `rgba(6, 182, 212, 0.45)` | `rgba(8, 145, 178, 0.45)` | 输入框/控件聚焦边框 |
| `--brand-accent` | `#06b6d4` | `#0e7490` | 主强调色（发送按钮、Checkbox、激活强调） |
| `--brand-accent-hover` | `#0891b2` | `#155e75` | 主强调悬停 |
| `--brand-accent-subtle` | `rgba(6, 182, 212, 0.12)` | `rgba(6, 182, 212, 0.12)` | 选中行/品牌徽章浅底 |
| `--brand-accent-glow` | `#22d3ee` | `#0e7490` | 电光青高亮/品牌徽章文字/激活指示色 |
| `--brand-accent-border` | `rgba(6, 182, 212, 0.25)` | `rgba(6, 182, 212, 0.25)` | 电光青微徽章描边 |
| `--text-primary` | `#f4f4f5` | `#111827` | 钛银冷白/核心文本、字标 |
| `--text-secondary` | `#a1a1aa` | `#4b5563` | 标签名、说明文案 |
| `--text-muted` | `#52525b` | `#6b7280` | 占位符、次要辅助线、表头小字 |
| `--color-method-get` | `#10b981` | `#047857` | GET 翠绿 |
| `--color-method-post` | `#f59e0b` | `#b45309` | POST 琥珀橙 |
| `--color-method-delete` | `#ef4444` | `#b91c1c` | DELETE 警示红 |
| `--color-status-ok` | `#10b981` | `#047857` | 成功/2xx 状态 |

#### 14.2.2 语义/组件 Token 映射（仍统一经 `--apix-*` 消费）

| 组 | 深色关键取值 | 浅色关键取值 |
| --- | --- | --- |
| 背景 | `bg-canvas/bg-app`、`bg-panel/bg-sidebar`、`bg-surface`、`bg-raised/bg-control = bg-elevated`、`bg-code = #0d0e11`、`bg-selected = brand-accent-subtle`、`bg-disabled = #18191e`、`bg-overlay = rgba(13,14,17,.72)` | `bg-canvas #f4f5f7`、`bg-panel #eef0f4`、`bg-surface/bg-raised/bg-control #ffffff`、`bg-code #f6f7f9`、`bg-disabled #eef0f4`、`bg-overlay rgba(17,24,39,.45)` |
| 文字 | `primary #f4f4f5`、`secondary #a1a1aa`、`muted #52525b`、`disabled #3f3f46`、`accent/text-accent = brand-accent-glow #22d3ee`、`on-accent #09090b`、`on-danger #ffffff` | `primary #111827`、`secondary #4b5563`、`muted #6b7280`、`disabled #9ca3af`、`accent #0e7490`、`on-accent #ffffff` |
| 边框 | `subtle .08`、`default = border-medium .14`、`strong rgba(255,255,255,.24)`、`control = border-medium`、`control-hover .28`、`focus = border-focus rgba(6,182,212,.45)` | `subtle .08`、`default .14`、`strong .24`、`control .24`、`control-hover .36`、`focus rgba(8,145,178,.45)` |
| 强调/焦点 | `accent-default = brand-accent #06b6d4`、`hover #0891b2`、`active #0e7490`、`subtle rgba(6,182,212,.12)`、`focus-ring rgba(6,182,212,.28)`、`focus-danger rgba(239,68,68,.28)` | `accent-default #0e7490`、`hover #155e75`、`active #164e63`、`focus-ring rgba(6,182,212,.22)`、`focus-danger rgba(185,28,28,.22)` |
| 状态 | `success #10b981`、`warning #f59e0b`、`danger #ef4444`、`danger-solid #dc2626`、`info #22d3ee`、`neutral #a1a1aa`、`neutral-subtle #202228`；subtle 均为对应色 `.12` alpha | `success #047857`、`warning #b45309`、`danger #b91c1c`、`danger-solid #b91c1c`、`info #0369a1`、`neutral #4b5563`、`neutral-subtle #eef0f4` |
| 方法 | GET `#10b981`、POST `#f59e0b`、PUT `#38bdf8`、DELETE `#ef4444`、PATCH `#f472b6`、HEAD `#facc15`、OPTIONS `#71717a` | GET `#047857`、POST `#b45309`、PUT `#0369a1`、DELETE `#b91c1c`、PATCH `#be185d`、HEAD `#a16207`、OPTIONS `#4b5563` |
| 代码高亮 | `text #f4f4f5`、`key #22d3ee`、`string #fcd34d`、`number #60a5fa`、`boolean #34d399`、`null #a1a1aa`、`comment #71717a`、`line-number #3f3f46`、`selection rgba(6,182,212,.16)`、`punctuation = text-muted` | `text #111827`、`key #0e7490`、`string #a16207`、`number #1d4ed8`、`boolean #047857`、`null #6b7280`、`comment #6b7280`、`line-number #9ca3af`、`selection rgba(6,182,212,.16)` |
| 阴影 | 仅 1px 微光描边，无模糊：`menu/popover = 0 0 0 1px rgba(255,255,255,.14)`、`modal = 0 0 0 1px rgba(255,255,255,.24)` | `menu/popover = 0 0 0 1px rgba(17,24,39,.12)`、`modal = 0 0 0 1px rgba(17,24,39,.2)` |

- 旧 `--apix-radius-full` 已删除；圆角 Token 仅保留 `none 0 / xs 2px / sm 4px / md 6px / lg = md / xl = md` 与 `circle 50%`（状态圆点专用）。
- 组件 Token：`--apix-button-radius = --apix-radius-sm (4px)`、`--apix-input-radius = --apix-radius-sm (4px)`、`--apix-menu-radius = --apix-radius-md (6px)`、`--apix-input-border = --apix-color-border-subtle`、`--apix-tab-indicator = --apix-color-text-accent`。
- 主题机制保持 `.app.apix-app[data-theme="dark"|"light"|"system"]` + `prefers-color-scheme: light`；Dark 为默认，Light/System-Light 同步使用深青强调色与同一微倒角体系。

### 14.3 字体、尺寸与布局规范

| 项目 | 规范 |
| --- | --- |
| 字体 | UI：`"Geist", -apple-system, "Segoe UI", "Microsoft YaHei", sans-serif`；等宽：`"Geist Mono", "Cascadia Code", "SF Mono", Menlo, Consolas, monospace` |
| 字号 | 默认 13/20；元信息/表格 12/18；微标签与表头 11/16；品牌字标 `--apix-font-size-250: 15px` / `font-weight: 700` / `letter-spacing: -0.02em` / `color: var(--text-primary)` |
| 顶栏 | 48px，底色 `--bg-app`，底部 1px `--border-subtle`，无阴影 |
| 活动栏/侧栏 | 48px / 232px（最小 200px），底色 `--bg-sidebar`，边界 1px `--border-subtle` |
| 文档标签条 | 36px；标签显示 `METHOD + URL` 身份，含关闭 `×` 与 `+` 新建；激活项仅底部 2px 电光青下划线，无额外背景色 |
| 请求编辑区 | 删除“请求工作台”大标题与副标题；顶部直接进入一体化地址栏；二级 Tab 行高 32px，Tab `padding: 0 12px`，右侧放超时属性 |
| 响应面板标题栏 | 36px，底色 `--bg-sidebar`，底部 1px `--border-subtle`；左侧 `响应正文｜响应头｜实时吞吐 (TPS)｜Cookies`；右侧状态胶囊 + 状态码圆点（`● 200 OK`，2xx 绿/3xx 青/4xx 橙/5xx 红）+ 耗时（`xx ms`）+ 大小（B/KB/MB），数值等宽 |
| 分割条 | 请求区与响应区之间 6px 水平可拖拽分割条（`--apix-size-splitter`）；底色 `--bg-app`，中间 1px `border-top: 1px solid var(--apix-color-border-subtle)`；悬停/聚焦整线变 `--apix-color-accent-default`（电光青 `#06b6d4`），`cursor: row-resize`；支持鼠标拖拽与键盘方向键，比例持久化 `localStorage["apix.workbench.splitRatio"]`（默认 0.48，范围 22%–68%） |
| 侧栏列表 | 请求/历史项 28–32px 紧凑行高；激活项不使用整行底色，左侧显示 2px 电光青指示条（`inset 2px 0 0 var(--apix-color-text-accent)`）；活动栏当前项图标同为电光青 |
| 控件高度 | 标准按钮/输入框/下拉 32px；小按钮/紧凑控件 28px；Toast 区域/状态栏 26px |
| 最小窗口 | 800×600 可用；已验证 1280×800 首屏响应区占窗口高度 ≥35%（初始 42.3%），960×600 面板自适应且分割条可拖拽、无页面溢出 |

### 14.4 品牌与 Header 规范

- **Brand Logo**：无底框纯矢量内联 SVG，`22×22`、`viewBox="0 0 24 24"`；左翼主发射箭头 `fill="var(--text-primary, #F4F4F5)"`；右翼折切翼与左翼同色 + `opacity="0.45"`（深色呈现银色；不固定为青色）。品牌标记不使用位图、不使用圆形/圆角黑底框。
- **字标**：`APIX`，15px / 700 / `-0.02em` / `--text-primary`；布局横向居中 `gap: 8px`。
- **删除副标题**：不显示 `LOCAL WORKBENCH` 等冗余副标题。
- **本地模式徽章**（`.local-pill`，取代椭圆胶囊）：`background: var(--brand-accent-subtle)`；`color: var(--brand-accent-glow)`；`border: 1px solid var(--brand-accent-border)`（`rgba(6,182,212,0.25)`）；`border-radius: var(--radius-xs)`（2px）；`font-size: 11px`；`padding: 2px 6px`；不使用 `9999px` 胶囊。

### 14.5 关键组件规范

| 组件 | 规范 |
| --- | --- |
| 主按钮（发送） | 背景 `var(--brand-accent)`（`#06b6d4`）、文字 `#09090b`、`font-weight: 600`、悬停 `var(--brand-accent-hover)`、圆角 `var(--radius-sm)`（4px）；取消按钮使用 `danger-solid #dc2626` + 白字 |
| 次级/幽灵按钮 | 保存按钮为 Ghost：无边框无底色仅图标 + 文本；已保存/禁用时 muted 透明，未保存时高亮为电光青文字 + `--brand-accent-subtle` 微底；普通次级按钮使用 `bg-elevated` + 1px 边框 + 4px 圆角 |
| 一体化 Omnibar | 外层统一 `1px solid var(--border-subtle)`、4px 圆角、底色 `--bg-elevated`；`GET ▾` 与 URL 输入之间 1px 垂直细线 `--border-subtle`；方法文字按方法色（GET 绿 `#10b981`）粗体、背景透明；URL 输入无额外边框；聚焦 `border-color: var(--border-focus)` + 2px 青色 focus ring |
| URL 栏状态 | `已保存`：无边框/无背景/无 padding，12px `var(--text-muted)` 微文字；`未保存`：6px 电光青圆点 + 次级文字；不得呈现为输入框样式的边框容器 |
| 输入框/地址栏 | 高度 32px，底色 `var(--bg-elevated)`，1px `var(--border-subtle)`，圆角 4px；悬停/聚焦按组件 Token；所有输入/选择/文本域统一 4px 圆角 |
| Checkbox | 自绘 16×16、2px 微倒角；选中背景 `var(--apix-color-accent-default)`（`#06b6d4`），对勾使用高对比 `--apix-color-text-on-accent`（暗 `#09090b` / 浅 `#ffffff`）；未选中为 `bg-elevated` + 1px 控件边框 |
| 数据网格（参数/请求头/表单字段） | 行高 32px；单元格无边框/透明背景/等宽 13px；整行底部 1px `--border-subtle`；表头高 26px、底色 `--bg-sidebar`、11px 大写 `text-muted`、字距 0.05em；表头首列为与 Checkbox 等宽的 16px 占位，`请求头名称`/`请求头值` 分别与下方输入框文本严格左对齐；行悬停/聚焦 `--bg-hover`，聚焦左侧 2px 电光青内指示条；删除按钮仅在行悬停/聚焦时淡入；底部整行 `+ 添加…` 占位行带虚线底边；支持 Tab 单元格跳转与 Enter 追加新行并聚焦 |
| 状态胶囊/徽标 | 圆角 `var(--radius-xs)`（2px），取消椭圆胶囊；状态颜色用语义 `status-*` + subtle 底，成功/警告/危险/信息/中性成对；状态圆点允许 `var(--apix-radius-circle)` |
| 状态栏/Toast | Toast 仍遵循 `06-notification-toast-design.md` 的交互与位置，视觉取值按 §14（`bg-elevated`、1px 边、6px 圆角、1px 微光阴影、成功 `#10b981` / 错误 `#ef4444`、`radius-sm` 按钮） |

### 14.6 对比度与自检门禁

- WCAG 对比度实测：深色主按钮 `#09090b` on `#06b6d4` = **8.19:1**，悬停 `#09090b` on `#0891b2` = **5.40:1**；浅色主按钮 `#ffffff` on `#0e7490` = **5.36:1**；均满足 AA。
- 静态守护 `src/styles.guard.test.ts`（5 项）必须保持通过：校验 Route A 深/浅/system Token 取值、1px 非模糊阴影、`styles.css` 无裸色/裸字号/裸行高/裸圆角/裸阴影、无 `9999px`/`--apix-radius-full`/`>6px` 非圆形圆角、无旧紫色 Hex 残留（`#a78bfa/#8b5cf6/#7c3aed/#bd93f9/#a77de8/#cfb0fa/#f97316` 与对应 rgb）、所有样式仍消费 `--apix-*` Token。
- 后续 UI 任务验收必须包含：明暗主题真实桌面截图、800×600/960×600 与 1280×800 视口检查（1280×800 首屏响应区高度 ≥35%）、分割条拖拽与持久化、数据网格键盘操作、旧紫色/大圆角/模糊阴影零残留。
