# M0-004 总监复核

- 任务：M0-004（视觉基线 v1.0 全量落地、48px 活动栏、统一右下角 Toast、R-015）
- 提示词：`docs/prompts/M0-004-visual-migration-and-toast.md`
- 开发总结：`docs/reviews/M0-004-summary.md`（239 行，12 节）
- 基线：`b12909e`（M0-003 验收基线）；HEAD `eb9b905`（治理层文档提交，非本任务）
- 复核时间：2026-12-21（GMT+8）
- 结论：**通过（accepted）**

## 1. 复核动作

- 逐段读完开发总结，逐项对照提示词目标 A/B/C 与 05 §11.3、06 §2。
- 通读改动源码：`src/tokens.css`、`src/styles.css`（1491 行）、`src/App.tsx`（1576 行）、`src/Toasts.tsx`、`src/toast.ts`、`src/presentation.ts`、`src/icons.tsx`、`src/i18n.ts`（diff）、`src/styles.guard.test.ts`、`tsconfig.m0.json`（diff）。
- 独立复跑门禁与构建（结果见 §3），与总结一致。
- 目视核对 8 张关键截图（明暗基座、保存成功/冲突确认/TLS Toast、历史 chip、800×600 英文浅色 Toast）。
- 核对 `git status`、冻结文件未改动、清理状态、脱敏扫描与测试名保留。

## 2. 逐项判定

| 项 | 结论 | 关键依据 |
| --- | --- | --- |
| A1 Token/主题 | 通过 | `src/tokens.css` 与规范 CSS 取值逐项一致；dark 默认 + `[data-theme="dark"]`、`[data-theme="light"]`、`@media (prefers-color-scheme: light) .apix-app[data-theme="system"]` 映射完整并设 `color-scheme`；根 `app apix-app` + `data-theme` 保留；旧 `.app` 变量/裸色删除；焦点 1px `border-focus`+2px `focus-ring`（错误 `focus-danger`）；禁用无整体 opacity；guard 4 项 + tokens.json 203 项 + layout.json |
| A2 外壳/活动栏/分屏 | 通过 | 实测 48 顶栏/48 活动栏/232 侧栏（min 200，删 195 收缩）/36 标签/26 状态栏/32 控件与行；48px 活动栏仅“请求工作区/历史”两个真实模块，48×48 命中、20px 内联 SVG、`aria-current`/`aria-label`/`title`/Tab+Enter/Space，切换只改 `activeModule` 不清状态、不加 IPC；分屏保持上下结构、分隔 `border-default`；800×600 content 520、无裁切/重叠 |
| A3 组件状态/语义 | 通过 | 发送唯一 Primary（`accent-default`+`text-on-accent`）、取消 Danger solid、Secondary/Ghost；输入/选择器全状态 Token、原生 `<select>` 触发器 Token 化 + `option` 兜底；方法色 `method-*` 仅方法名、固定宽度；状态胶囊 `presentation.ts` 纯函数 2xx/3xx/4xx/5xx/超时/TLS/取消/运行中映射、`radius-full` 文字+subtle 浅底、历史/实时同函数；`tab-dot`/`dirty-badge` 与 Dirty 绑定；guard 断言无裸 hex/font-size/line-height/radius/literal shadow |
| B1 Toast 机制 | 通过 | `toast.ts` 17 key、`MAX_TOASTS=4`、`upsertToast` 同 key 替换重置 nonce、溢出先驱逐 ephemeral 再 persistent 且 `confirm` 永不驱逐置顶；`Toasts.tsx` 常驻 `aria-live` 区、右下定位、`bg-raised`+`border-strong`+`radius-lg`+`shadow-popover`、成功绿/错误红/信息/警告 tone 色与图标+3px 状态条；`role="status"`/`role="alert"`；错误常驻、成功/信息/警告自动消失、悬停/聚焦暂停、非交互不抢焦点；结构化消息渲染时翻译（切语言已显示 Toast 即时重译）；交互确认 `role="alertdialog"`+`aria-modal`、初始焦点安全项、Tab 循环、Escape、焦点归还、无遮罩 |
| B2 消息映射/内联清理 | 通过 | 06 §2 全表逐项映射落地；删除 `.notice/.error-banner/.info-banner/.warn-banner/.field-error-banner/.field-errors/.conflict-confirm/.sidebar-note.error-text` 全部 JSX/状态/死样式；字段错误单条 `field`（标题+字段行，不叠加通用错误）；上下文按 `draftContextRef`/`loadSeqRef`/`workspaceSeqRef` 清除对应 key；guard 断言源码不含旧类名 |
| B3 R-015 | 通过 | `loadRequestById` 成功后在 `seq === loadSeqRef.current` 守卫内同步更新 `workspace.requests` 对应条目的 `method`/`url`/`revision`，其余字段不变、不破坏慢加载/过期守卫；jsdom 2 项 + 真实桌面 `reload-r015` 结构化日志 + 截图 |
| C1 门禁/构建/测试 | 通过 | 见 §3；前端 73/73（旧 37 保留，App 22→43 移除 0，新增文件 +15）；Rust 89 passed + 1 ignored 与基线一致；`build:m0` 仅 `index.html`+`assets/main-*` 无 design 入口，复核后已删 `dist-m0/` |
| C2 真实桌面证据 | 通过 | layout 314/tokens 203/chips 132/toast 122/compact 322 全部 fail=0；`consoleErrors=[]`、`failedRequests=[]`；明暗×1080×740/800×600×中英覆盖；对比度实测（成功暗 8.083/明 5.362、错误暗 6.434/明 5.697、历史失败明 5.697 等）全部 ≥4.5；生命周期实测（保存成功 3116ms 消失、取消信息 4537ms 消失、错误/确认 3500ms 后仍在） |
| C3 文档/旧资料 | 通过 | `docs/development.md` 更新（Token/system、裸值守护、Toast、fake timers、证据复现、限制）；未改 `docs/governance/*`、`HANDOFF`、`prompts`；`docs/design-system/`、`design-demos/`、`output/`、`src/design-*` 未触碰（mtime 未变、未跟踪原状） |
| 冻结契约 | 通过 | `crates/`、`src-tauri/`、`Cargo.*`、`src/workbench.ts`、`src/contract/*`、`src/main.tsx`、`package.json`、`pnpm-lock.yaml`、`vite.m0.config.ts` 相对 `b12909e` 零改动；无新 IPC/错误码/依赖；`vite.config.ts` 为任务前既有工作区改动（mtime 17:58，非本任务），未触碰 |
| 清理 | 通过 | `.box-agent-scratch/`、`dist-m0/`、隔离 app-data（`dev.apix.desktop.m004smoke`）均已删；1424/8787/9443/9336 无监听、无残留进程；用户 `dev.apix.desktop` 保留未读写；46 个 `M0-004-*` 证据中 7 个 `*.log` 需 `git add -f` 入库 |

## 3. 独立复跑（与我 23:0x 实测一致）

- 前端：`format:check`（45 files）、`lint`（46 files）、`typecheck`、`typecheck:m0`、`contract:check` 全 EXIT=0；`pnpm test` **73/73**（App 43 + workbench 9 + client 6 + presentation 5 + toast 6 + styles.guard 4）。
- 独立构建：`pnpm build:m0` 39 modules，产物仅 `index.html` + `assets/main-B749_wmI.css` + `assets/main-Dv3pUO8x.js`（无 design 入口）；复核后我已删除 `dist-m0/`。
- Rust：`cargo +stable-x86_64-pc-windows-msvc fmt --all --check`、`clippy --workspace --all-targets -- -D warnings`、`check --workspace`、`test --workspace`（23+6+15+6+4+4+25+6 = 89 passed，1 ignored 为 `workspace_multiprocess` 子进程辅助入口）均 EXIT=0。
- 测试名保留：`src/App.test.tsx` 基线 22 → 当前 43（移除 0）；Rust/契约/`workbench.ts` 相对 `b12909e` 零改动。
- 证据：5 份 JSON 全部 fail=0；`redaction` 检查通过；证据目录敏感模式扫描 0 命中（无 `Bearer <非REDACTED>`/`token=`/`api_key=`/`Authorization:` 字面量）；`structuredLog` 含 `confirm-escape-kept-draft`、`reload-r015`、`toast-tls-verified`、`toast-dedup` 等关键事件。
- 截图目视：明暗基座无裁切/重叠、无 9–10.5px 小字；保存成功绿字+对勾图标、TLS 错误红字+`(TLS_ERROR)` 且响应区仅 TLS chip、冲突确认无遮罩+双按钮+“确认重新加载”危险字、历史 chip 覆盖成功/重定向/4xx/5xx/取消/TLS 多种 tone、800×600 英文浅色成功 Toast 不遮挡保存/发送。

## 4. 对开发声明的处理

| 声明 | 结论 |
| --- | --- |
| 两处 05 落地缺陷修正（URL `type="text"`、`:where()` 降优先级） | 接受；属真实桌面发现的样式落地修正，未改行为/契约，guard 与 layout 实测覆盖 |
| 原生 `<select>` 弹出层受控偏差 | 接受（D-012 决策 2）；触发器/选项兜底/focus/禁用/方法色已 Token 化 |
| 800×600 隐藏 `brand small`/`topbar-label`/`local-pill` 与状态栏次要项 | 接受为受控偏差；不删入口、不遮操作，compact 305 项实测无裁切 |
| 11px 仅 `brand small`/`local-pill`/`sidebar-footnote` | 接受；其余 ≥12px，desktop survey 全页扫描无更小字号 |
| 活动栏键盘、Toast 4 条上限/悬停暂停、历史列表查询失败等由 jsdom 覆盖 | 接受为已披露边界；行为断言均有 jsdom 覆盖，未伪造真实桌面证据 |
| macOS/Linux、安装包未验证；`system` 经 CDP 模拟 | 接受为已登记未验证项 |
| `M0-004-*.log` 需 `git add -f` | 已知环境事实；提交基线时按既有做法 `git add -f` |

## 5. 非阻塞观察（不挡验收，登记后续处理）

1. `.status-led` 的 `6px` 与 `.toast-scroll` 的 `max-height: 180px` 为裸尺寸（不在 05 明令扫描的颜色/字号/圆角/阴影四类内，属可解释布局值）；如需极致 Token 化，后续可为 6px 圆点/滚动上限补尺寸 Token 或文档登记。
2. `src/styles.css` 中 `input[aria-invalid]` 相关规则当前无对应 `aria-invalid` 绑定（字段校验已迁 Toast），属预留/死样式；可后续移除或保留为将来表单校验视觉预留。
3. `response-empty` 保留 13px 中性 `{ }` 符号（summary 已列受控偏差），后续若统一空态风格可再收敛。
4. R-014 视觉冲突风险、R-015 列表摘要缺陷均随本任务关闭（见路线图更新）。

## 6. 结论与下一步

**M0-004 通过，转 `accepted`。** 目标 A/B/C 全部实现并有自动化测试与真实桌面证据支撑；冻结契约与禁止文件未触碰；无新增依赖、无 Rust 改动；临时脚本/进程/隔离目录/`dist-m0/` 已清理。M0（Walking Skeleton）四个里程碑全部 accepted，v0.1 规划待永哥决策。

下一步（等永哥决定，不自动执行）：

1. **提交 M0-004 基线**：永哥明确要求后，选择性暂存 M0-004 所属文件（`src/` 前端新/改文件、`tsconfig.m0.json`、`docs/development.md`、`docs/reviews/M0-004-summary.md` 与本评审、`docs/reviews/evidence/M0-004-*`），排除 `vite.config.ts`、`design-demos/`、`output/`、`src/design-*`、`docs/design-system/`、`.workbuddy/`；证据 `M0-004-*.log` 用 `git add -f`。
2. **v0.1 规划**：M0 已全部 accepted，是否开始 v0.1（变量/环境/认证/多工作区/导入导出等，见 roadmap §2）由永哥决策后由总监另行设计下发。
