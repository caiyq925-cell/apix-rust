# APIX 视觉诊断与样式提案

## 诊断范围

本次基于当前工作区代码和已有截图，不是仅凭审美推测：

- 实际技术栈：**Tauri v2 + React 19 + TypeScript + 原生 CSS**。
- **没有 Tailwind、shadcn/ui**，不建议为了本次视觉优化额外引入。
- 主题策略：默认深色，支持浅色和跟随系统。
- 桌面外壳：当前保留系统原生窗口装饰，`.topbar` 是应用工具栏，不是完整的自定义窗口标题栏。
- 已检查 `src/App.tsx`、`src/styles.css`、`src/tokens.css`、`src/Toasts.tsx`、`src/responseFormat.ts`、Tauri 配置和现有视觉证据。
- 截图覆盖 800×600、1080×740，现有 1080 截图为 125% DPI；**150% DPI、macOS 和本轮实时重截尚未验证**。

---

## 1. 结论摘要

1. **基础设计系统是好的，不需要推倒重来。** 生产样式基本没有绕过令牌写颜色，正文对比度也较好：深色辅助文字约 5.58:1、浅色约 5.21:1；深色方法色抽查最低约 6.51:1。
2. **响应区是当前最弱的一环。** JSON 高亮令牌已经定义但完全未消费；长行被 `overflow-wrap:anywhere` 任意折断；HEAD、204 等空正文完成后会直接显示一片空白。
3. **密度分配不均。** 键值编辑区只有一行时，“添加请求头”被推到面板底部，形成大片无意义空白；800px 顶栏却仍保留“主题、语言”等可见标签，挤压工作区名称。
4. **部分视觉语义尚未闭合。** PATCH/HEAD/OPTIONS 分别复用 PUT/GET/POST 色；活动文档标签与工作区表面没有衔接；Geist 字体没有打包，跨平台实际依赖字体回退。
5. **不建议第一轮就自定义窗口标题栏或改三栏结构。** 先修代码阅读、布局密度和组件变体，收益更大、风险更低。当前未发现必须按 P0 处理的视觉阻断问题。

---

## 2. 问题清单表

| 编号 | 优先级 | 问题描述 | 证据（文件/组件/类名/截图位置） | 影响 | 建议改法 | 涉及令牌/组件 | 验收标准 |
|---|---|---|---|---|---|---|---|
| V-01 | P1 | 响应长行被任意断词，URL、Header、JSON 字符串在中间换行 | `src/styles.css:1405` `.response-body` 使用 `pre-wrap + overflow-wrap:anywhere`；`V0.1-002-compact-800x600-*` 响应区 | 难以连续读取和核对协议内容 | 改为 `white-space:pre; overflow-wrap:normal; word-break:normal; min-width:max-content`，由 `.response-scroll` 横向滚动；正文字号升至 `font-size-300` | `.response-body`、`.response-scroll` | 长 URL 不在字符中间折行；响应区自身可横滚；页面整体无横向滚动 |
| V-02 | P1 | JSON 高亮令牌存在，但响应仍只有纯文本 | `src/tokens.css:156-161`；`src/App.tsx:1382、1408` 直接输出字符串；`responseFormat.ts` 仅 `JSON.stringify` | 键、字符串、数字、布尔值层级不明显 | 用安全的 React span 做轻量语法着色，不使用 `dangerouslySetInnerHTML`；类名采用 `.json-key/.json-string/.json-number/.json-boolean/.json-null` | `--apix-color-code-*` | 格式化 JSON 各语义清晰可辨；无效 JSON 回退不受影响；明暗主题均达到 AA |
| V-03 | P1 | 请求完成但正文为空时，响应区完全空白 | `src/App.tsx:1397-1415`：非等待且 `preview.length===0` 返回 `null`；`V0.1-001-method-head.png` | 用户无法区分“无正文”“未加载”“渲染异常” | 增加终态空正文视图，区分“尚未发送”和“请求完成，响应正文为空”；保留状态码和耗时 | `.response-empty`、`renderExecutionBody` | HEAD、204、空 200 都显示明确空态；不会误显示“尚未响应” |
| V-04 | P1 | 单行键值表被拉满整个编辑区，添加按钮沉底 | `src/styles.css:1144` `.kv-rows{flex:1}`；`1195` `.kv-actions`；1080 基础截图 | 上面控件拥挤、下面大片空白，视觉重心断裂 | 请求编辑器内改为 `.request-pane .kv-rows{flex:0 1 auto}`，让添加按钮跟随最后一行；多行时仍由列表滚动 | `.kv-editor`、`.kv-rows`、`.kv-actions` | 单行时添加按钮紧邻表格；20 行时仅表格滚动；环境变量面板不回归 |
| V-05 | P1 | 800px 顶栏信息竞争，工作区名称被挤没 | `src/styles.css:1786` 仅隐藏部分标签；截图仍显示“主题”“语言” | 品牌、环境、主题、语言同时争夺首屏空间 | 在 `max-width:900px` 下隐藏 `.preferences .select-control > span`，保留 `aria-label`；顶栏 Select 和小按钮统一 28px | `.topbar`、`.preferences`、`.small-button` | 800×600 中英文均无重叠；工作区名至少保留可读宽度；所有选择器仍有可访问名称 |
| V-06 | P1 | PATCH、HEAD、OPTIONS 没有独立方法语义色 | `src/styles.css:657-669` 分别复用 PUT、GET、POST | 方法扫读时容易混淆，尤其历史列表 | 新增三个方法令牌；PATCH 用紫色、HEAD 用低饱和青色、OPTIONS 用中性灰蓝 | `--apix-color-method-*` | 7 种方法在列表中可区分；文字对比度≥4.5:1；不能只依赖颜色传达方法名 |
| V-07 | P1 | 深色表面差异偏弱，活动标签与工作区表面衔接反向 | `tokens.css` 深色 canvas/panel/surface 的 OKLCH L 约为 `.190/.208/.216`；`styles.css:799-818` | 主区显得平坦，边框承担过多层级；活动标签像陷入背景 | 默认标签用 canvas，活动标签用 surface，与 `.content` 相接；必要时仅将深色 surface 提至约 `.230`，不要再增加表面层级 | `--apix-color-bg-*`、`.request-tab` | 活动标签与内容区连续；侧栏、标签栏、编辑区可辨；无需加粗所有边框 |
| V-08 | P2 | `small-button` 并不小，原文/格式化像两个独立按钮 | `styles.css:1097` 只改水平 padding；`1322-1360` | 控件变体语义不统一，响应工具栏视觉噪声偏高 | small 变体改为 28px/12px；原文切换改为 24px 高的分段控件，容器统一边框和底色 | `.small-button`、`.response-view-toggle`、`.view-toggle-button` | small 与默认按钮有明确尺寸差；切换器圆角、边框、选中态一致；focus ring 不被裁切 |
| V-09 | P2 | Geist 未打包，跨平台字体实际不确定 | `tokens.css:14-15`；项目中无 `@font-face` 或字体依赖 | Windows/macOS 字宽、字重和中文回退可能不同 | 桌面原生优先改为 Segoe UI Variable/SF 系统字体栈；等宽采用 Cascadia Code/SFMono/Consolas；若坚持 Geist 则本地打包 WOFF2 | `--apix-font-family-ui/mono` | Windows、macOS 无异常加粗；中英文基线稳定；OPTIONS 不挤压 Select 箭头 |
| V-10 | P2 | 动效令牌和 reduce-motion 已存在，但常规状态切换完全无过渡 | `tokens.css:84-86`；生产 CSS 仅在 `1832` 禁用动效 | hover、选中和视图切换较生硬；加载只依赖文字 | 只对颜色、背景、边框添加 120ms 过渡；执行中增加小型静态标识或 spinner；不要给布局尺寸加 transition | `--apix-duration-*`、`.send-button`、`.status-chip` | reduce-motion 下无动画；无持续闪烁；交互反馈不影响滚动性能 |
| V-11 | P1 | Tabs 的键盘模型不完整 | `App.tsx:1880、1991、2120`；无方向键处理、`tabpanel` 和 roving tabindex | Tab 键需要逐站经过所有标签，键盘体验不像桌面 IDE | 当前标签 `tabIndex=0`，其余 `-1`；支持 Left/Right/Home/End；关联 `aria-controls` 和 `role=tabpanel` | `.subtabs`、`.request-tab` | 一组标签只有一个 Tab 停留点；方向键切换；焦点环清晰可见 |
| V-12 | P2 | 应用工具栏与原生窗口标题栏尚未融合 | `src-tauri/tauri.conf.json` 未设置 `decorations:false`；无拖拽区或窗口控制实现 | 原生标题栏加 48px 工具栏会形成双层 chrome | **本轮建议保留原生标题栏**。若后续融合，必须同时完成拖拽区、Windows 控件、macOS 红绿灯留白及窗口权限，而非只隐藏系统标题栏 | `.topbar`、Tauri Window | 无双标题栏；最大化、全屏、拖拽、双击和平台控件均正常 |
| V-13 | P2 | 请求/响应固定上下 52%/48%，无拖拽或折叠 | `styles.css:837、1264`；与 `docs/design-system/README.md` 的宽屏左右 45/55 描述也不一致 | 长响应和大请求体无法按任务调整空间 | 第一轮保持现状；后续只增加 4px 分隔带，支持 35%–65% 和键盘调整。是否追齐文档的左右布局需产品确认 | `.request-pane`、`.response-pane` | 不破坏最小高度；键盘可调；800×600 下主操作始终可达 |
| V-14 | P2 | Toast 最多 4 条，但区域没有整体高度边界 | `toast.ts` `MAX_TOASTS=4`；`styles.css:1612`；单条正文还可高 180px | 多个持久错误在 600px 高度下可能覆盖大部分响应区 | 给 `.toast-region` 设置基于视口的 `max-height` 和内部滚动；空区域 `display:none`；紧凑高度降低单条正文最大高度 | `.toast-region`、`.toast-scroll` | 4 条持久错误不超出窗口；确认 Toast 始终可见；区域可滚动且不遮挡状态栏 |

---

## 3. 设计令牌审计

### 当前做得好的部分

- `src/styles.css` 没有生产用的原始 Hex/RGBA 颜色，`styles.guard.test.ts` 已对此设防。
- 背景、文字、边框、状态、方法和代码色已有较完整语义。
- HTTP 状态映射合理：2xx 成功、3xx 信息、4xx 警告、5xx/传输失败危险。
- 深色不是纯黑，品牌色基本只用于发送、选中和焦点，没有滥用渐变或玻璃拟态。
- 阴影只用于浮层，生产界面没有 `backdrop-filter`，滚动性能方向正确。

### 建议新增或修改

Dark 采用 Dracula 的紫灰背景与紫、青、绿、黄、粉色语义体系；背景使用同色系低亮度扩展，高饱和色只用于文字和小面积状态。以下 OKLCH 值已经按对应深色控件底色/浅色表面做过对比度计算。

| 令牌 | 动作 | 用途 | Dark 建议 | Light 建议 |
|---|---|---|---|---|
| `--apix-color-bg-canvas/panel/raised/control/code` | 修改 | Dracula 紫灰工作区与浮层、控件、代码背景 | 依次为 `oklch(0.255 0.019 280.5)`、`oklch(0.271 0.019 276.2)`、`oklch(0.325 0.025 278.5)`、`oklch(0.305 0.025 278.4)`、`oklch(0.260 0.021 280.8)` | 保持现有 |
| `--apix-color-bg-surface` | 修改 | Dracula 主工作区表面 | `oklch(0.288 0.022 277.5)` | 保持当前白色 |
| `--apix-color-bg-hover/selected` | 修改 | 低饱和悬停与选中态 | `oklch(0.341 0.028 276.5)`、`oklch(0.403 0.032 277.8)` | 保持现有 |
| `--apix-color-text-primary/secondary/muted/disabled` | 修改 | Dracula 前景与分层辅助文字 | 依次为 `oklch(0.977 0.008 106.5)`、`oklch(0.880 0.010 279.7)`、`oklch(0.760 0.041 272.8)`、`oklch(0.560 0.080 270.1)` | 保持现有 |
| `--apix-color-border-subtle/default/strong/control/control-hover` | 修改 | 紫灰边框和可交互控件边界 | 依次为 `oklch(0.333 0.029 276.5)`、`oklch(0.379 0.033 275.5)`、`oklch(0.471 0.046 276.6)`、`oklch(0.661 0.068 269.9)`、`oklch(0.760 0.041 272.8)` | 保持现有 |
| `--apix-color-accent-default/hover/active` | 修改 | Dracula Purple 品牌强调 | 依次为 `oklch(0.742 0.149 301.9)`、`oklch(0.810 0.107 303.3)`、`oklch(0.675 0.157 300.4)`；默认色在控件底上约 5.57:1 | 保持现有 |
| `--apix-color-status-success/warning/info/danger` | 修改 | Dracula Green、Orange、Cyan 与提亮 Red | 依次为 `oklch(0.871 0.220 148.0)`、`oklch(0.834 0.124 66.6)`、`oklch(0.883 0.093 212.8)`、`oklch(0.735 0.163 21.9)`；危险色在控件底上约 5.32:1 | 保持现有 |
| `--apix-color-method-get/post/put/delete` | 修改 | 基础 HTTP 方法色 | 依次引用 success、warning、info、danger；Delete 使用提亮后的 Dracula Red | 保持现有 |
| `--apix-color-method-patch` | 新增 | PATCH | `oklch(0.742 0.149 301.9)`，约 5.57:1 | `oklch(0.502 0.189 302.2)`，约 6.54:1 |
| `--apix-color-method-head` | 新增 | HEAD | `oklch(0.955 0.134 112.8)`，约 12.02:1 | `oklch(0.493 0.061 223.7)`，约 6.05:1 |
| `--apix-color-method-options` | 新增 | OPTIONS | `oklch(0.760 0.041 272.8)`，约 6.24:1 | `oklch(0.504 0.028 259.8)`，约 5.89:1 |
| `--apix-color-code-text/key/string/number/comment` | 修改 | Dracula JSON 基础高亮 | 依次为 `oklch(0.977 0.008 106.5)`、`oklch(0.883 0.093 212.8)`、`oklch(0.955 0.134 112.8)`、`oklch(0.742 0.149 301.9)`、`oklch(0.694 0.059 271.5)` | 保持现有 |
| `--apix-color-code-boolean` | 修改 | 与数字紫色区分，使用 Dracula Pink | `oklch(0.755 0.183 346.8)` | `oklch(0.502 0.189 302.2)` |
| `--apix-color-code-null` | 新增 | JSON null、undefined 类占位 | `oklch(0.760 0.041 272.8)` | `oklch(0.545 0.034 257.8)` |
| `--apix-color-code-punctuation` | 新增 | 括号、冒号、逗号，降低视觉权重 | `var(--apix-color-text-muted)` | 同左 |
| `--apix-color-http-2xx/3xx/4xx/5xx` | 新增别名 | 状态码数字直接着色，避免重新映射 | 分别引用 success/info/warning/danger | 同左 |
| `--apix-button-secondary-border` | 新增组件令牌 | 降低次级按钮静止态噪声 | `var(--apix-color-border-default)` | 同左 |
| `--apix-size-control-xs` | 新增 | 分段控件、紧凑工具按钮 | `24px` | `24px` |
| `--apix-color-text-disabled` | 可选修改 | 提高浅色禁用文字可读性 | 使用 Dracula Comment `oklch(0.560 0.080 270.1)` | 建议 `oklch(0.545 0.034 257.8)`；禁用组件虽豁免对比度，仍更易读 |
| 字体令牌 | 修改 | 避免未安装 Geist 导致随机回退 | 系统 UI + 本地等宽字体栈 | 同左 |

> Hex 改 OKLCH 本身不会自动变美。建议只在新增令牌或调整表面层级时迁移，不做无收益的全量格式改写。令牌值变化还需同步治理文档和 `styles.guard.test.ts`。

---

## 4. 组件修改清单

### ① 先令牌

1. 增加 PATCH、HEAD、OPTIONS 方法色。
2. 补 JSON null、标点令牌，区分 boolean 与 number。
3. 增加次级按钮边框和 24px 控件尺寸。
4. 深色 surface 调整单独做截图对照，不与大批组件修改混在一次验收中。
5. 同步 `src/tokens.css`、治理基线和样式守护测试。

### ② 再布局

1. 修正 `.kv-rows` 的 flex 策略，让添加按钮跟随内容。
2. 响应正文改由自身横向滚动，不再任意断词。
3. 补完成后的空正文状态。
4. 800px 下隐藏顶栏可见偏好标签，保留可访问名称。
5. 暂不改请求/响应整体方向，不引入复杂 Resizable 架构。

### ③ 再组件

1. 统一文档标签的活动表面。
2. 落实真正的 `small-button`。
3. 将原文/格式化改为分段控件。
4. 状态码数字使用 HTTP 语义色，耗时和大小继续保持 muted。
5. 统一系统字体和等宽字体；现有 SVG 图标的 1.75 描边和尺寸体系可以保留。

### ④ 再桌面外壳

1. 第一阶段保留原生窗口装饰。
2. 缩小顶栏信息竞争，而不是立即隐藏系统标题栏。
3. 自定义标题栏另列任务，同时覆盖 Windows/macOS 控件、拖拽、最大化、全屏和权限。

### ⑤ 最后动效

1. hover/active 只做 120ms 色彩过渡。
2. 执行中增加轻量加载标识，取消中保持禁用与文字说明。
3. Toast 可增加 120–160ms 淡入/轻微位移，不做大幅滑入。
4. 保留现有 `prefers-reduced-motion`，并验证 spinner 有静态替代。

---

## 5. 可直接落地的样式片段

### 示例 A：Dracula Dark、HTTP 方法与 JSON 语义令牌

```css
/* src/tokens.css */

.apix-app {
  --apix-button-secondary-border: var(--apix-color-border-default);
  --apix-color-code-punctuation: var(--apix-color-text-muted);
  --apix-size-control-xs: 24px;
}

/* Dracula Dark：替换现有 §9.4 对应令牌 */
.apix-app,
.apix-app[data-theme="dark"] {
  color-scheme: dark;
  --apix-color-bg-canvas: oklch(0.255 0.019 280.5);
  --apix-color-bg-panel: oklch(0.271 0.019 276.2);
  --apix-color-bg-surface: oklch(0.288 0.022 277.5);
  --apix-color-bg-raised: oklch(0.325 0.025 278.5);
  --apix-color-bg-control: oklch(0.305 0.025 278.4);
  --apix-color-bg-code: oklch(0.260 0.021 280.8);
  --apix-color-bg-hover: oklch(0.341 0.028 276.5);
  --apix-color-bg-selected: oklch(0.403 0.032 277.8);
  --apix-color-bg-disabled: oklch(0.288 0.022 277.5);
  --apix-color-bg-overlay: oklch(0.255 0.019 280.5 / 0.72);
  --apix-color-text-primary: oklch(0.977 0.008 106.5);
  --apix-color-text-secondary: oklch(0.880 0.010 279.7);
  --apix-color-text-muted: oklch(0.760 0.041 272.8);
  --apix-color-text-disabled: oklch(0.560 0.080 270.1);
  --apix-color-text-inverse: oklch(0.255 0.019 280.5);
  --apix-color-text-accent: oklch(0.742 0.149 301.9);
  --apix-color-text-on-accent: oklch(0.255 0.019 280.5);
  --apix-color-border-subtle: oklch(0.333 0.029 276.5);
  --apix-color-border-default: oklch(0.379 0.033 275.5);
  --apix-color-border-strong: oklch(0.471 0.046 276.6);
  --apix-color-border-control: oklch(0.661 0.068 269.9);
  --apix-color-border-control-hover: oklch(0.760 0.041 272.8);
  --apix-color-border-focus: oklch(0.742 0.149 301.9);
  --apix-color-accent-default: oklch(0.742 0.149 301.9);
  --apix-color-accent-hover: oklch(0.810 0.107 303.3);
  --apix-color-accent-active: oklch(0.675 0.157 300.4);
  --apix-color-accent-subtle: oklch(0.742 0.149 301.9 / 0.14);
  --apix-color-focus-ring: oklch(0.742 0.149 301.9 / 0.28);
  --apix-color-focus-danger: oklch(0.735 0.163 21.9 / 0.28);
  --apix-color-status-success: oklch(0.871 0.220 148.0);
  --apix-color-status-success-subtle: oklch(0.871 0.220 148.0 / 0.12);
  --apix-color-status-warning: oklch(0.834 0.124 66.6);
  --apix-color-status-warning-subtle: oklch(0.834 0.124 66.6 / 0.12);
  --apix-color-status-danger: oklch(0.735 0.163 21.9);
  --apix-color-status-danger-subtle: oklch(0.735 0.163 21.9 / 0.12);
  --apix-color-status-danger-solid: oklch(0.571 0.174 17.7);
  --apix-color-text-on-danger: oklch(1 0 0);
  --apix-color-status-info: oklch(0.883 0.093 212.8);
  --apix-color-status-info-subtle: oklch(0.883 0.093 212.8 / 0.12);
  --apix-color-status-neutral: oklch(0.760 0.041 272.8);
  --apix-color-status-neutral-subtle: oklch(0.325 0.025 278.5);
  --apix-color-method-get: oklch(0.871 0.220 148.0);
  --apix-color-method-post: oklch(0.834 0.124 66.6);
  --apix-color-method-put: oklch(0.883 0.093 212.8);
  --apix-color-method-delete: oklch(0.735 0.163 21.9);
  --apix-color-method-patch: oklch(0.742 0.149 301.9);
  --apix-color-method-head: oklch(0.955 0.134 112.8);
  --apix-color-method-options: oklch(0.760 0.041 272.8);
  --apix-color-code-text: oklch(0.977 0.008 106.5);
  --apix-color-code-key: oklch(0.883 0.093 212.8);
  --apix-color-code-string: oklch(0.955 0.134 112.8);
  --apix-color-code-number: oklch(0.742 0.149 301.9);
  --apix-color-code-boolean: oklch(0.755 0.183 346.8);
  --apix-color-code-null: oklch(0.760 0.041 272.8);
  --apix-color-code-comment: oklch(0.694 0.059 271.5);
  --apix-color-code-line-number: oklch(0.560 0.080 270.1);
  --apix-color-code-selection: oklch(0.403 0.032 277.8);
}

/* 放入 Light §9.5；相同覆盖也加入现有 system-light media */
.apix-app[data-theme="light"] {
  --apix-color-method-patch: oklch(0.502 0.189 302.2);
  --apix-color-method-head: oklch(0.493 0.061 223.7);
  --apix-color-method-options: oklch(0.504 0.028 259.8);
  --apix-color-code-boolean: oklch(0.502 0.189 302.2);
  --apix-color-code-null: oklch(0.545 0.034 257.8);
}

@media (prefers-color-scheme: light) {
  .apix-app[data-theme="system"] {
    --apix-color-method-patch: oklch(0.502 0.189 302.2);
    --apix-color-method-head: oklch(0.493 0.061 223.7);
    --apix-color-method-options: oklch(0.504 0.028 259.8);
    --apix-color-code-boolean: oklch(0.502 0.189 302.2);
    --apix-color-code-null: oklch(0.545 0.034 257.8);
  }
}

.apix-app .method-patch {
  color: var(--apix-color-method-patch);
}

.apix-app .method-head {
  color: var(--apix-color-method-head);
}

.apix-app .method-options {
  color: var(--apix-color-method-options);
}
```

### 示例 B：键值区密度、响应排版与窄窗口顶栏

```css
/* src/styles.css */

/* 让添加按钮跟随最后一行；内容增多时仍可以收缩并滚动 */
.request-pane .kv-rows {
  flex: 0 1 auto;
}

.response-body {
  min-width: max-content;
  white-space: pre;
  overflow-wrap: normal;
  word-break: normal;
  tab-size: 2;
  font-size: var(--apix-font-size-300);
  line-height: var(--apix-line-height-300);
}

.response-scroll {
  overscroll-behavior: contain;
}

.json-key {
  color: var(--apix-color-code-key);
}

.json-string {
  color: var(--apix-color-code-string);
}

.json-number {
  color: var(--apix-color-code-number);
}

.json-boolean {
  color: var(--apix-color-code-boolean);
}

.json-null {
  color: var(--apix-color-code-null);
}

.json-punctuation {
  color: var(--apix-color-code-punctuation);
}

/* 活动文档标签与主工作区连接 */
.request-tab {
  background: var(--apix-color-bg-canvas);
}

.request-tab.is-active {
  background: var(--apix-color-bg-surface);
}

@media (max-width: 900px) {
  .preferences .select-control > span {
    display: none;
  }

  .topbar .select-control select {
    height: var(--apix-size-control-sm);
  }
}
```

### 示例 C：按钮变体、分段控件和克制动效

```css
.small-button {
  height: var(--apix-size-control-sm);
  padding: 0 var(--apix-space-200);
  font-size: var(--apix-font-size-200);
}

.outline-button {
  border-color: var(--apix-button-secondary-border);
}

.response-view-toggle {
  gap: 0;
  padding: var(--apix-space-050);
  background: var(--apix-color-bg-control);
  border: var(--apix-border-width-default) solid var(--apix-color-border-default);
  border-radius: var(--apix-radius-md);
}

.view-toggle-button {
  height: var(--apix-size-control-xs);
  border: 0;
  border-radius: var(--apix-radius-sm);
}

.view-toggle-button[aria-pressed="true"] {
  background: var(--apix-color-bg-raised);
  color: var(--apix-color-text-primary);
}

.send-button,
.outline-button,
.icon-button,
.subtab,
.view-toggle-button,
.request-item,
.history-item {
  transition:
    color var(--apix-duration-fast) var(--apix-easing-standard),
    background-color var(--apix-duration-fast) var(--apix-easing-standard),
    border-color var(--apix-duration-fast) var(--apix-easing-standard);
}
```

### 示例 D：可选的自定义标题栏拖拽层

**不要直接对当前版本启用。** 仅当已经决定 `decorations:false`，并完成平台窗口按钮及权限后使用。

```tsx
<header className="topbar">
  <div
    className="titlebar-drag"
    data-tauri-drag-region
    aria-hidden="true"
  />
  {/* 现有品牌、工作区、环境和偏好控件 */}
</header>
```

```css
.topbar {
  position: relative;
}

.titlebar-drag {
  position: absolute;
  inset: 0;
  user-select: none;
}

/* 交互内容位于拖拽层上方 */
.topbar > :not(.titlebar-drag) {
  position: relative;
}

/* 只有自定义 macOS 标题栏时需要，为红绿灯保留空间 */
.apix-app[data-platform="macos"] .topbar {
  padding-left: var(--apix-size-macos-titlebar-inset);
}
```

其中 `--apix-size-macos-titlebar-inset` 建议先定义为 `80px`，再按实际窗口控件验收；Windows 与 macOS 不应共用一套窗口按钮布局。

---

## 6. 不确定、需要代码或运行确认的点

1. **截图与当前工作区可能存在时点差。** 最新证据生成于 12:08 和 14:00，本轮没有重新启动应用截图。
2. **150% DPI 没有现成证据。** 现有 1350×925 对应 1080×740 的 125% DPI；还需验证 150% 下顶栏、Select 箭头和键值行。
3. **macOS 尚未验收。** 当前证据主要是 Windows 原生窗口；字体回退、滚动条、Select 和窗口控制必须在 WebKit 上另测。
4. **是否追齐文档中的宽屏左右 45/55 布局属于产品决定。** 当前代码始终上下分栏，本次不建议擅自改变。
5. **JSON 高亮只应处理当前有界预览。** 大响应的 tokenize 性能尚未实测，不建议直接引入重型编辑器。
6. **`src/design-concepts/` 有大量独立演示色值，但不走当前 `index.html → src/main.tsx` 生产入口。** 本报告未将这些演示样式算作生产硬编码问题。
7. **复制成功反馈当前没有对应功能实现，无法评价其一致性。** 后续增加复制动作时，应复用现有 Toast，而不是新增另一套通知样式。
8. 本轮是只读视觉审计，未修改文件，也未重新执行测试或桌面视觉 QA。

---

## 7. 如果只改 5 件事

1. **修响应正文排版：** 取消任意断词，使用横向滚动，代码字号提升至 13px。
2. **补响应完整性：** 接入 JSON 语义高亮，并为 HEAD/204/空正文增加明确空态。
3. **修键值编辑区密度：** 让“添加请求头”紧跟最后一行，不再沉到底部。
4. **收敛工具栏和按钮：** 800px 隐藏偏好文字标签，落实 28px small 按钮和分段视图切换。
5. **统一视觉语义：** 增加 PATCH/HEAD/OPTIONS 方法色，修正活动标签表面，必要时轻微提升深色 surface 层级。

建议第一轮仅落地这五组改动，再用同一组长 URL、JSON、HEAD 和多条 Toast，在 Dark/Light/System、800×600/1080×740、125%/150% DPI 下重截对比。
