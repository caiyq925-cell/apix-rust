# APIX 视觉提案合规审查与工程落地报告（角色 B）

- 日期：2026-12-22
- 审查对象：`docs/reviews/APIX-视觉诊断与样式提案.md`（Kimi，角色 A）
- 角色：设计系统合规审查 + 工程落地（不重新发明视觉风格）
- 治理依据：`docs/governance/05-visual-style-baseline.md`（v1.0 冻结 + 本轮 §12 v1.1 增补）、`06-notification-toast-design.md`
- 实测技术栈：Tauri v2 + React 19 + TypeScript + **原生 CSS**（无 Tailwind/shadcn，与 Kimi 诊断一致）；主题深色优先，支持 light/system；**保留系统原生窗口装饰**（`tauri.conf.json` 无 `decorations:false`）

> 关键事实校正：`src/tokens.css` 实际为 **HEX** 取值且头部声明「未经治理基线(05)更新不得改值」。Kimi 提案以 OKLCH 表述新色，本轮按等值 hex 落地并走 §12 基线增补流程，而非静默改冻结值。

---

## 1. 逐条判定表

| Kimi编号 | 方案摘要 | 判定 | 合规问题 | 最小改动方案 | 涉及文件/令牌/组件 | 风险 | 验收标准 |
|---|---|---|---|---|---|---|---|
| V-01 | 响应长行取消任意断词，改横滚，字号升 13px | **需调整→已落地** | 13px+20px 行高=1.54 低于 05 §5 代码 1.6–1.75 下限；新增面板内横滚属滚动行为变化，须登记 | `white-space:pre`+`min-width:max-content`+`overflow-wrap/word-break:normal`+`tab-size:2`；字号 300/**行高 400**(13/22=1.69)；`.response-scroll` 加 `overscroll-behavior:contain` | styles.css `.response-body`/`.response-scroll` | 超长行需横滚看全（Apifox 同款）；raw 视图同样生效 | 长 URL 不断词；响应区自身横滚；工作台无横滚；行高≥1.6 |
| V-02 | JSON 语义高亮（React span） | **可直接采用→已落地** | 05 §11.3 明确预期 code-* 高亮，合规；boolean 与 number 同值需分离（改冻结值→登记） | `jsonSegments` 无损分段纯函数→span，`useMemo` 缓存；仅 formatted 视图；新增 code-null/punctuation，boolean 改紫 | responseFormat.ts/App.tsx/tokens.css `.json-*` | 64KB 密集 JSON→数万 span（已 memo+有界） | 键/串/数/布尔/null/标点分色；无效 JSON 回退不受影响；textContent 逐字不变；明暗 AA |
| V-03 | 终态空正文空态 | **可直接采用→已落地** | 05 §4 已定义空响应映射，合规；须区分 completed 与 failed/cancelled | completed→新 key「请求完成，响应正文为空」；failed/cancelled→复用「该执行没有正文」；摘要不动 | App.tsx `renderExecutionBody`/i18n.ts | 无（不改 history 路径，精确 textContent 断言不受影响） | HEAD/204/空 200 明确空态；不误显「尚未响应」；保留状态码/耗时 |
| V-04 | kv 添加按钮跟随最后一行 | **需调整→已落地** | Kimi `.request-pane .kv-rows` 会波及表单正文 fieldset，造成带边框容器内空洞 | 收窄为 `.request-pane .editor-area > .kv-editor .kv-rows{flex:0 1 auto}`，仅命中 params/headers | styles.css `.kv-rows` | 多行需仍收缩滚动（min-height:0+overflow:auto 已在） | 单行按钮紧邻末行；20 行仅表格滚动；表单正文/环境面板不回归 |
| V-05 | ≤900px 隐藏偏好标签、顶栏控件 28px | **可直接采用→已落地** | 两 select 已有 aria-label，隐藏可见 span 不丢可访问名；28px 属 control-sm 档位 | media 内隐藏 `.preferences .select-control > span`；`.topbar .select-control select` 高 28 | styles.css media/App.tsx(已有 aria-label) | 无 | 800×600 中英文无重叠；工作区名可读；选择器仍有可访问名 |
| V-06 | PATCH/HEAD/OPTIONS 独立方法色 | **可直接采用→已落地** | 新增令牌须登记；OKLCH→hex 换算保持格式一致+WebView 兼容 | 3 新令牌（dark/light/system 三处）；`.method-patch/head/options` 改消费新令牌 | tokens.css/styles.css/guard | OPTIONS 灰蓝接近 secondary 文字，但方法名文字始终在 | 7 方法可区分；control 上≥4.5（实测 7.41/7.75/7.59 与 6.54/6.05/5.89）；不只靠颜色 |
| V-07 | 活动标签表面反转 + 深色 surface 提亮 | **不建议本轮采用** | 与 05 §7.4 冻结规则（默认 surface/激活 canvas）**方向相反**；surface 提亮改冻结值，Kimi 自标「需截图评审」 | 本轮不改；列后续治理决策（明暗截图对照+产品确认） | tokens.css `bg-surface`/`.request-tab` | 静默反转会破坏冻结基线 | 需基线变更流程+截图评审后再定 |
| V-08 | small-button 28px + 分段控件 | **需调整→已落地** | Kimi 选中态 bg-raised 与容器对比仅 1.01:1（dark）/1.21（light），违反 WCAG 1.4.11 状态≥3:1；次级边框降级违反控件边界≥3:1 | small 28px/12px；分段容器 bg-control+border-default+radius-md+2px padding；按钮 24px(xs)；**选中段保留 accent 边框**(5.73/5.62:1)+bg-selected | styles.css `.small-button`/`.response-view-toggle`/`.view-toggle-button` | 24px 为新档位（已登记 xs） | small 与默认尺寸差明确；切换器统一；选中明暗可辨≥3:1；focus ring 不裁切 |
| V-08b | 状态码数字 HTTP 语义色 | **需调整→已落地** | 嵌套 span 会拆散文本节点，破坏 getByText 直接文本查询（4 项测试） | 整段「状态码 N」着 tone 色（`toneForHttpStatus` 与 chip 同源）；耗时/大小保持 muted | App.tsx 摘要/styles.css `.http-status-value` | 标签随数字着色（可接受） | 状态码语义色与 chip 一致；文本查询兼容 |
| V-09 | 字体系统优先/打包 Geist | **需调整→已落地** | 改冻结字体令牌须登记；打包字体引入新资产+许可评估 | 仅补平台回退：UI 栈 Geist 后插 `-apple-system`；mono 栈插 `"SF Mono",Menlo`；不打包、不改 Geist 优先 | tokens.css 字体令牌 | macOS 需 WebKit 实测（本轮无法验证） | Windows 渲染不变；macOS 回退稳定 |
| V-10 | 120ms 色彩过渡 + 加载标识 | **需调整→已落地（部分）** | 05 §6「不新增动画」→色彩过渡登记 §12；Toast 淡入 06 §动效已允许；spinner 持续动画冲突 | 8 类控件仅 color/bg/border 120ms 过渡；Toast 160ms 淡入+4px；reduce-motion 全局禁用已在；**spinner 缓议**（已有 accent chip+文字+取消） | styles.css 动效段/`.toast` | 无布局过渡；无 backdrop-filter | hover/选中 120ms；reduce-motion 无动画；滚动性能不受影响 |
| V-11 | Tabs roving tabindex+方向键 | **不建议本轮采用** | 属焦点顺序/事件绑定变更，超 05 §1 视觉硬边界；§11.4 第 3 条禁止以视觉名义夹带交互变更 | 转独立交互任务；现 role=tab/aria-selected/tabIndex=0 已 Tab 可达 | App.tsx tabs | 无功能阻断 | 另立交互评审 |
| V-12 | 保留原生标题栏 | **可直接采用（即现状）** | 与 Kimi 一致；自定义标题栏示例 D 不启用 | 本轮不动 Tauri 配置 | tauri.conf.json | 无 | 无双标题栏；平台控件正常 |
| V-13 | 请求/响应保持上下分栏 | **可直接采用（即现状）** | 05 §11.4 第 3 条允许保留；改左右/拖拽须产品确认；design-system README 已退役非基线 | 本轮不动 52/48 | styles.css `.request-pane`/`.response-pane` | 无 | 最小高度保住；800×600 主操作可达 |
| V-14 | Toast 区域高度边界 | **需调整→已落地** | 06 §3.1 不遮主操作/状态栏；§68 confirm 置顶；aria-live 容器须常驻 | region 视口 max-height+overflow-y+overscroll:contain；**pointer-events 保持 none**（空隙穿透）；≤720px 单条正文 96px；**不做 :empty display:none**（保 live 区域） | styles.css `.toast-region`/`.toast-scroll` | 区域滚动条因 pointer-events:none 不可拖，但滚轮在卡片上可滚 | 4 条持久错误不超窗；confirm 置顶可见；不遮状态栏；空隙穿透 |

---

## 2. 设计令牌合规审查

- **硬编码**：新增色值全部以 hex 进入 `tokens.css`；`styles.css` 仅消费 `var(--apix-*)`。守护测试正则（无裸 hex/rgba、字号/行高/圆角/阴影白名单）全部通过。
- **未定义间距/圆角/阴影**：无新增裸值；分段容器用 space-050/radius-md/radius-sm；Toast 紧凑高度用 `calc(var(--apix-space-900)*2)`；过渡用 duration-fast/normal+easing-standard。
- **绕过语义令牌**：无。JSON 高亮仅用 code-*（05 §11.3 要求不混状态色）；状态码用 status-* 经 toneForHttpStatus；方法色用 method-*。
- **明暗成立**：dark/light/system-light media 三处同步；新色对比度经 WCAG 公式复核（见 §12.1），所有表面≥4.5:1。
- **HTTP 方法色/状态码色/JSON 高亮统一**：7 方法独立令牌；状态码与 chip 同源 tone 映射；JSON 用 code-key/string/number/boolean/null/punctuation，boolean 与 number 分离。
- **驳回的令牌提案**：`--apix-button-secondary-border`（控件边界<3:1）、`--apix-color-http-*` 别名（冗余）、`bg-surface` 提亮与 `text-disabled` 改值（冻结值，缓议）。

## 3. 组件一致性审查

- **按钮**：Primary(send)/Secondary(outline)/Ghost(icon)/Danger(cancel) 四类统一；small 变体真正 28px；分段控件统一容器；选中态保留 accent 边框可辨。
- **输入/Select**：32px/radius-md/border-control 统一；窄窗顶栏 28px 为登记例外。
- **Tabs**：文档/内容/响应标签体系不动（V-11 键盘转交互任务）。
- **Dialog/Tooltip**：本轮无变更（confirm toast 即 alertdialog，06 治理）。
- **Table**：kv/header 表格已 token 化，本轮仅密度修正。
- **Resizable**：无（V-13 保持）。
- **图标**：1.75 描边 + 12/16/20/24 尺寸体系保留，未新增图标风格。
- **每页自创样式**：无新增；`src/design-concepts/` 非生产入口不动。

## 4. Tauri 桌面约束审查

- **标题栏/拖拽/窗口按钮**：保留原生装饰，无拖拽区/窗口控制变更（V-12）。
- **系统主题跟随**：data-theme=system + prefers-color-scheme media，新令牌三处同步。
- **毛玻璃**：无 backdrop-filter；阴影仅浮层（toast/panel），克制。
- **全屏/最大化/高 DPI/缩放**：纯 CSS px 令牌，无 JS 测量；flex+min-height:0 链路完整，kv-rows 改 flex 后仍 min-height:0。125% 有历史证据，**150% 未验证**（列回归）。
- **滚动性能**：过渡仅色彩（合成器友好），无 layout transition；JSON span 有界 64KB+memo；Toast 区域 overscroll:contain 防链式滚动。

## 5. 实施顺序与回归清单

实施顺序（已执行）：**令牌 → 布局 → 组件 → 桌面外壳（本轮无）→ 动效**。

回归检查矩阵（下一步桌面 QA 执行）：

| 场景 | 页面/组件 | 主题 | DPI/尺寸 |
|---|---|---|---|
| 长 URL/长 JSON 行横滚 | 响应正文 raw+formatted | dark/light/system | 800×600、1080×740、125%、150% |
| JSON 高亮+无效回退 | 响应 formatted/raw 切换 | 三主题 | 同上 |
| HEAD/204/空 200 空态 | 响应空态 | 三主题 | 同上 |
| 单行/20 行键值密度 | params/headers/表单正文/环境面板 | 三主题 | 800×600 重点 |
| 7 方法色扫读 | 侧栏/历史/方法选择器 | 三主题 | 中英文 |
| 窄顶栏无重叠 | 顶栏偏好/环境/工作区名 | 三主题 | 800×600 中英文 |
| 分段切换选中可辨 | 响应视图切换 | 三主题 | focus ring 不裁切 |
| 4 条持久错误+confirm 置顶 | Toast 栈 | 三主题 | 600px 高 |
| hover/选中过渡+reduce-motion | 全局控件 | 三主题 | 开启/关闭 reduce-motion |
| macOS WebKit 字体回退/滚动条 | 全局 | 三主题 | macOS（本轮未验证） |

## 6. 最终实现方案

### 6.1 文件级修改清单（本轮已落地）

| 文件 | 改动 |
|---|---|
| `src/tokens.css` | +3 方法色、+code-null/punctuation、boolean 改紫、+size-control-xs、字体平台回退（dark/light/system 三处） |
| `src/styles.css` | 方法类消费新令牌；`.response-body` 排版+横滚；`.json-*`；kv 密度收窄选择器；small-button 28px；分段容器+24px 按钮；`.http-status-value`；窄顶栏 media；8 类控件色彩过渡；Toast region 边界+淡入+紧凑正文 |
| `src/responseFormat.ts` | +`jsonSegments` 无损分段纯函数（+类型） |
| `src/App.tsx` | useMemo 高亮渲染（字符偏移稳定 key）；终态空正文分支；状态码整段 tone 着色；导入 useMemo/ReactNode/toneForHttpStatus/jsonSegments |
| `src/i18n.ts` | +`responseEmptyCompleted`（zh/en） |
| `src/styles.guard.test.ts` | 守护扩展：新令牌取值+消费断言（不削弱原有） |
| `src/responseFormat.test.ts` | +5 项 jsonSegments 无损/分类/转义/空白用例 |
| `docs/governance/05-visual-style-baseline.md` | +§12 v1.1 增补（新令牌/修订/行为调整/驳回缓议/回归范围） |

### 6.2 关键 patch 思路

- **无损高亮**：`jsonSegments` 用单遍正则 `"(?:\\.|[^"\\])*"|\b(?:true|false|null)\b|-?\d+(?:\.\d+)?(?:[eE][+-]?\d+)?|[{}[\],:]` 切词，间隙补 plain；拼接===原文，故 textContent/选择/复制语义不变；键判定看后随冒号（O(1) 游标，避免 O(n²) slice）。仅 formatted 视图渲染 span，raw 纯文本。
- **密度收窄**：`.request-pane .editor-area > .kv-editor .kv-rows` 只命中 params/headers 直接子编辑器，表单 fieldset 与环境面板（topbar）不受影响。
- **选中可辨**：分段按钮默认 `border:1px solid transparent`，选中 `border-color:accent-default`，无布局跳动且≥3:1。
- **Toast 边界**：`max-height:calc(100vh - titlebar - statusbar - space-300)` 顶边恰在标题栏下；pointer-events:none 保空隙穿透；confirm 由 orderToasts 置顶。

### 6.3 不能直接改的文件 / 明确指令

- `docs/governance/assets/apix-style-v1.0-tokens.css` 与归档 docx：**保持 v1.0 原样**，增补只写在 05 §12 与 src/tokens.css。
- `src/design-concepts/`、`design-demos/`、`docs/design-system/`：退役/非基线，**不改不删不引用**。
- `src-tauri/tauri.conf.json`：本轮**不动**（保留原生装饰）。
- V-07/V-11/V-13：见 §12.4，需产品/交互单独评审，不在本轮视觉范围。

### 6.4 性能与兼容性风险

- JSON 高亮：64KB 上界 + useMemo，仅 formatted 计算；密集 JSON 数万 span 的首帧成本待桌面实测。
- 字体：macOS WebKit 回退需实测；hex 令牌规避 oklch() 版本风险。
- 横滚：超长行需横滚（标准代码查看器行为）；面板内 containment 不影响工作台。
- 动效：仅色彩过渡+Toast 淡入，reduce-motion 全禁用；无重阴影/backdrop-filter。

### 6.5 如果只改 5 件事（最终优先级）

1. **响应区完整性**（V-01+V-02+V-03）：排版横滚 + JSON 高亮 + 空正文终态——最高频阅读面。
2. **键值密度**（V-04）：添加按钮跟随末行。
3. **方法语义色**（V-06）：7 方法独立可辨。
4. **顶栏收敛 + 按钮变体**（V-05+V-08）：窄窗隐藏偏好标签、28px small、分段切换。
5. **Toast 边界 + 克制动效**（V-14+V-10）：栈不超窗、120ms 色彩过渡。

（V-07 标签表面 / V-11 键盘 / V-13 分栏本轮不动。）

---

## 7. 回归检查结果（本轮实测）

| 门禁 | 结果 | 说明 |
|---|---|---|
| `vitest run` | **97 通过 / 7 文件** | 基线 92 + 新增 5 项 jsonSegments；含响应格式化/空态/方法色/Toast 既有断言全绿 |
| `biome lint src` | **0 错误** | noArrayIndexKey 已用字符偏移 key 解决；正则冗余转义已修 |
| `vite build` | **成功**（4.58s，53 模块） | main CSS 55.30kB；视觉改动正常打包 |
| `generate-contract --check` | **通过** | 契约一致 |
| `tsc --noEmit` | **1 项残留（非本轮）** | `App.test.tsx(2263)` authRef 夹具缺失——并发 V0.1-003 漂移；本轮改动文件 0 类型错误 |
| `biome format src` | **12 项 CRLF 漂移（非本轮）** | App.tsx/Toasts.tsx/workbench.ts/styles.css/i18n.ts/App.test.tsx 被并发进程转为 CRLF；本轮 tokens.css/responseFormat.ts 保持 LF |

### 并发工作区重要说明

落地期间检测到**另一进程正在同一工作区实施 V0.1-003（auth）**：App.tsx 2217→2934 行、Toasts.tsx 309→386 行、workbench.ts/App.test.tsx/i18n.ts/styles.css 均有其新增内容，并将其写入文件转为 CRLF。本轮视觉改动为**外科手术式插入**，经终检全部存活（tokens 16 标记/styles 9 处 §12 注释/App 10 标记/i18n 2 处/responseFormat 6/guard 10/rf.test 9），未覆盖并发进程改动。

- typecheck 的 authRef 残留与 format 的 CRLF 漂移**归属并发 V0.1-003 工作**，非视觉改动引入；该进程已自行修复 workbench.ts/client.test.ts 夹具，App.test.tsx 待其收口。
- 建议：待 V0.1-003 收口后统一执行一次 `biome format --write .` 消除 CRLF 漂移，并补齐 App.test.tsx authRef 夹具，再复跑全门禁。

## 8. 未解决问题与下一步

1. **桌面视觉 QA 未做**：本轮为代码级+单测验证；需按 §5 矩阵重截真实桌面明暗截图（800×600/1080×740，125%/150% DPI，中英文）+ macOS WebKit 验收（05 §10 要求真实截图）。
2. **V-07 活动标签表面**：与冻结 §7.4 冲突，需产品决策+截图对照后另立基线变更。
3. **V-11 Tabs 键盘模型**：转交互任务单独评审。
4. **并发收口**：CRLF 行尾统一 + App.test.tsx authRef 夹具补齐（属 V0.1-003）。
5. **spinner**：执行中加载标识本轮缓议（已有 accent chip+文字+取消，可达性完整）；如需静态标识另议。

---

## 9. Dracula 增补复审（2026-12-22，提案更新后）

> 提案更新：仅将 §3 Dark 令牌方案与示例 A 改为 **Dracula** 配色；浅色主题、其余诊断、示例 B–D 不变；危险文字色提亮（`#ff5555`→`#ff7a7a`）；未改项目源码。

### 9.1 技术核验（OKLCH→hex + WCAG 复核）

Dracula 取值换算后与标准 Dracula 一致：surface `#282a36`、canvas `#21222c`、前景 `#f8f8f2`、Purple `#bd93f9`、Green `#50fa7b`、Pink `#ff79c6`、Cyan `#8ce9fd`、Orange `#ffb86c`、Yellow `#f1fa8c`、Comment `#6272a4`、selected `#44475a`。

| 校验项 | 实测 | 结论 |
|---|---|---|
| accent / control | 5.57 | 与提案一致 ✓ |
| danger / control | 5.32 | 与提案一致 ✓（提亮红） |
| method-head / control | 12.02 | 与提案一致 ✓ |
| text-muted / canvas | 7.33 | 普通文字 AA ✓（muted 已提亮至 `#a8b0cc`，优于标准 Comment） |
| border-control / control | 4.31 | 控件边界 ≥3 ✓ |
| 白字 / danger-solid `#c93f50` | 4.87 | 危险按钮 AA ✓ |
| 主按钮文字 canvas / accent | 6.55 | Primary AA ✓ |
| code-comment / code | 5.66 | 注释 AA ✓ |
| 分段选中 selected / control | 1.47 | <3，**仍需 accent 边框**（与 §1 V-08 裁决一致） |

**结论：Dracula 方案内部对比度成立、构造严谨，技术质量不是问题。**

### 9.2 合规判定：不建议直接采用（整体视觉方向变更）

Dracula 深色换肤与**唯一冻结视觉基线 05「石墨工作台 Graphite Professional」**根本冲突：

1. **风格定义冲突（05 §2）**：基线明确「冷中性深色、低饱和靛蓝为唯一主要交互色」「不采用高饱和霓虹」。Dracula 是高饱和紫/粉/青/绿体系（accent `#bd93f9` vs 冻结 `#8091f4`；canvas `#21222c` 紫灰 vs 冻结 `#111419` 冷中性近黑），直接违反风格定义。
2. **冻结取值全量替换（05 §4）**：示例 A 替换约 50+ 深色语义令牌（背景/文字/边框/强调/状态/方法/代码全部），属「重新设计整体风格」，与本轮任务约束「不要重新设计整体风格」「不破坏现有设计系统」相悖。
3. **主题等价破坏（05 §8）**：提案保留浅色 Graphite 不变 → Dracula 深色 + Graphite 浅色成为两套不一致的视觉语言，违反「明暗层级/状态一致、同一设计语言」。
4. **守护测试须拆除**：`styles.guard.test.ts` 以冻结值设防（`#111419`/`#8091f4`/`#68c995`/`#eb858b`…）。Dracula 会击穿全部 canonical 断言，采用即等于移除基线保护，须重写守护。
5. **提案自相矛盾**：§1 仍结论「基础设计系统是好的，不需要推倒重来」，§3 却提议整套换肤。
6. **格式/兼容**：提案用 `oklch()` 含 `/ alpha` 语法；现令牌为 hex/rgba，守护断言 rgba。oklch 需 Chromium 111+/Safari 15.4+，存在 WebView 运行时版本风险（v1.1 已刻意用 hex 规避）。

### 9.3 对已落地 v1.1 的影响

本轮已落地的 v1.1（Graphite 兼容的方法色 `#c79bf2`/`#8eb8c7`/`#a8b0bf`、boolean 紫、code-null 等）仍**符合冻结基线**且经 §12 登记、测试全绿。Dracula 提案的方法/代码色（PATCH `#bd93f9`、HEAD `#f1fa8c`、boolean `#ff79c6`、key 青、string 黄绿）与之不同；采纳即属 re-baseline，而非对 v1.1 的微调。**未经正式基线变更，不擅自把生产深色令牌换成 Dracula。**

### 9.4 若决定采纳 Dracula，所需完整动作（重大变更，非本轮最小改动）

1. 治理：05 升级 v2.0，重写 §2 风格定义/§4 取值/§8 主题映射；产品负责人签核；决定浅色是否同步 Dracula（否则接受明暗不一致并登记受控偏差）。
2. 令牌：约 50+ 深色令牌迁移（建议 hex 化规避 oklch 版本风险），三处主题块同步。
3. 守护：重写 `styles.guard.test.ts` canonical 断言为新基线值。
4. 组件：状态/方法/代码/焦点/选中全量复核；分段选中仍需 accent 边框（selected/control 1.47）。
5. 验收：双主题真实桌面截图重截 + 对比度实测 + 800×600/1080×740/125%/150% 全回归。

### 9.5 裁决

**Dracula 深色整体换肤 = 不建议本轮直接采用**；属全局视觉方向变更，须先经产品决策与正式 re-baseline。已落地 v1.1 维持不变（合规）。是否启动 Dracula re-baseline 由用户定夺。

---

## 10. Dracula re-baseline 执行记录（2026-12-22，用户授权后）

> 用户在 §9 复审后选择「启动 Dracula 正式 re-baseline」。本节记录已执行动作；§9 的「不建议直接采用」裁决
> 因用户正式授权而转为「经治理流程落地」，治理登记见 05 §13（v2.0）。

### 10.1 已执行

| 文件 | 动作 |
|---|---|
| `src/tokens.css` | §9.4 深色三块整体迁移到 Dracula（hex/rgba，等值于提案 OKLCH）；头部登记 v2.0；阴影保持中性黑；浅色 §9.5/system-light 不动 |
| `src/styles.guard.test.ts` | 深色 canonical 断言重写为 Dracula 取值（canvas `#21222c`/surface `#282a36`/accent `#bd93f9`/success `#50fa7b`/danger `#ff7a7a`/danger-solid `#c93f50`/method-patch `#bd93f9`/head `#f1fa8c`/options `#a8b0cc`/code-key `#8ce9fd`/string `#f1fa8c`/number `#bd93f9`/boolean `#ff79c6`/null `#a8b0cc` 等）；浅色/system 断言保持 Graphite |
| `docs/governance/05-visual-style-baseline.md` | +§13 v2.0 Dracula 深色 re-baseline（风格方向/取值表/浅色受控偏差/对比度/迁移回归） |

- **无需改 `styles.css`/组件**：所有颜色经 `var(--apix-*)` 消费，Dracula 令牌自动生效；v1.1 的响应排版/JSON 高亮/kv 密度/按钮变体/动效/Toast 边界全部保留。
- **格式**：hex/rgba 落地（非 oklch），规避 WebView 版本风险，与文件既有格式一致。
- **浅色**：按提案保持 Graphite；Dracula 深 + Graphite 浅的视觉语言差异登记为受控偏差（05 §13.3），语义令牌名与主题切换机制不变。

### 10.2 门禁实测（re-baseline 后）

| 门禁 | 结果 |
|---|---|
| vitest | **104 通过 / 7 文件**（含并发 V0.1-003 auth 用例 + jsonSegments + Dracula 守护断言） |
| biome lint | **0 错误** |
| tsc --noEmit | **0 错误**（并发 authRef 漂移已由 V0.1-003 自行收口） |
| vite build | **成功**（main CSS 55.28kB） |
| 契约 --check | **通过** |

### 10.3 对比度（Dracula 新表面，WCAG 实测）

accent/control 5.57、danger/control 5.32、HEAD/control 12.02、muted/canvas 7.33、border-control/control 4.31、
白字/danger-solid 4.87、主按钮文字 6.55、code-key/string/number/boolean/comment 于 code 底 11.27/13.94/6.46/6.53/5.66。
普通文字与控件边界达标；分段选中 selected/control 1.47<3 → 保留 accent 边框（与 V-08 裁决一致）。

### 10.4 剩余与下一步

1. **桌面视觉 QA**：Dracula 深色真实截图重截（800×600/1080×740、125%/150% DPI、中英文）+ 浅色对照 + macOS WebKit（05 §10/§13.5）。
2. **浅色是否同步 Dracula**：当前按提案保持 Graphite（受控偏差）；如需统一视觉语言另立变更。
3. **V-07/V-11/V-13**：仍按 §1 裁决（标签表面/键盘/分栏不在本轮）。
4. 并发 V0.1-003 已收口（tsc 0 错误）；CRLF 行尾漂移建议统一 `biome format --write .`（属工作区 hygiene，非视觉）。

---

## 11. 真实桌面视觉验收（2026-12-22，WebView2 实测 PASS）

> 用户指示「你来验收吧」。经沙箱外启动真实 Tauri 桌面（WebView2）+ 本地测试服务 + CDP 驱动，**11/11 检查通过**，
> 证据 `docs/reviews/evidence/DRACULA-smoke.json`（status=PASS，consoleErrors=[]）与 8 张 `DRACULA-*.png`。

### 11.1 验收方法（克服本机环境阻断）

- 沙箱内 WebView2 渲染崩溃、loopback 被阻断（仓库文档已记载）→ 经授权在**沙箱外**执行。
- 重建路线受阻：GNU 工具链缺 `windres`、MSVC `cl.exe` 因 Windows SDK INCLUDE/LIB 探测失败编译报错 → 改用**并发进程已构建的隔离 exe**（identifier `dev.apix.desktop.v01003smoke`，devUrl 1429，**不污染用户工作区**）。
- exe 烘焙 CSP 的 script-src 无 `unsafe-inline`，阻断 vite dev 内联 HMR 脚本致白屏 → 改用 **`vite preview` 提供生产构建**（单一 'self' bundle），React 正常挂载。
- CDP（端口 9339）驱动真实页面：`Page.navigate` 强制加载、计算值断言、`Page.captureScreenshot` 截图；测试服务 `apix-test-server.exe 8795` 提供 `/ok`（JSON）与 HEAD。结束清理进程与隔离 app-data。

### 11.2 实测结果（11/11 PASS）

| 检查 | 结果 |
|---|---|
| 深色 canvas Dracula `#21222c` | ✓ 计算值 canvas `#21222c`/surface `#282a36`/accent `#bd93f9`/text `#f8f8f2`/success `#50fa7b`/danger `#ff7a7a`/patch `#bd93f9`/head `#f1fa8c`/boolean `#ff79c6` |
| 深色 accent `#bd93f9` / success `#50fa7b` | ✓ |
| GET /ok 完成 | ✓ |
| formatted JSON 高亮键 | ✓ 2 键/1 串/1 布尔；键色 `rgb(140,233,253)`=`#8ce9fd` 青 |
| JSON textContent 逐字保留 | ✓ `{\n  "ok": true,\n  "service": "apix-test-server"\n}` |
| HEAD 空正文终态 | ✓ 显示「请求完成，响应正文为空」 |
| 浅色保持 Graphite `#f4f6f9` | ✓ |
| 800×600 工作台无横溢 | ✓ |
| 无控制台错误 | ✓ `[]` |

### 11.3 截图视觉确认

- `DRACULA-base-1080x740-dark-zh.png`：Dracula 紫灰表面层级清晰，紫色发送按钮，浅色前景；「添加请求头」紧跟单行（V-04 ✓）。
- `DRACULA-json-formatted-1080x740-dark-zh.png`：键青/串黄绿/布尔粉，状态码 200 绿色语义（V-08b ✓），长行完整。
- `DRACULA-head-empty-1080x740-dark-zh.png`：HEAD 空态文案明确（V-03 ✓），状态码/耗时保留。
- `DRACULA-base-1080x740-light-zh.png`：浅色 Graphite 中性白底 + 靛蓝强调（非 Dracula）✓。
- `DRACULA-compact-800x600-dark-zh.png`：顶栏无重叠、工作区名可读、偏好可见标签已隐藏（V-05 ✓）、无裁切。
- 另含 compact-light-zh、compact-dark-en、methods-options 共 8 张。

### 11.4 剩余与说明

- **未覆盖**：150% DPI（本机当前 96 DPI）、macOS WebKit、system 主题跟随的桌面实测——仍待补。
- `DRACULA-diagnostic.png` 为调试期 about:blank 空白帧（无效），建议删除；有效证据为其余 8 张与 JSON。
- 验收 harness 位于 `.box-agent-scratch/dracula/`（gitignored 临时目录），按仓库惯例交付前可清理。
- 结论：**Dracula 深色 re-baseline 在真实 Windows WebView2 桌面渲染正确，视觉验收通过**；浅色 Graphite 保持；v1.1 各项改进（横滚/高亮/空态/密度/窄顶栏/方法色/状态码语义色）实测生效。
