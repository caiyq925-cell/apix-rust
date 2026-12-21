# M0-001-R1 开发总结：格式检查范围与最小桌面窗口复验

- **任务编号**：M0-001-R1；执行日期：2026-12-21；项目目录：`D:\Users\AI\apix-rust`。
- **基线与范围**：按 `M0-001-review.md`、`M0-001-summary.md` 和交付治理处理 P1-001、P2-001，登记 P2-002。只修改检查配置、忽略规则、开发注意事项及本轮证据；**没有实现工作区、HTTP、SQLite、历史或 M0-002**。未提交、未推送。此目录仍非 Git 仓库，`git status --short --branch` exit 128，不能提供 Git diff 或 HEAD 审计；变更按本轮编辑记录、文件回读和证据核对。
- **自我结论**：P1-001 与 P2-001 的本轮技术自验通过；P2-002 仅登记、未提前重构。**此结论不等于总监 `accepted`**；到此停止，等待总监复核，M0-002 未解锁。

## 1. P1-001：格式检查范围

原样复现修复前 `pnpm format:check` exit 1：Biome 报 `.box-agent/artifact-metadata/files/` 两个宿主 JSON 格式错误，而非业务源码。只在 `biome.json` 的 `files.includes` 中排除 `.box-agent`、`.box-agent-scratch`，保留 `"**"`、`src/`、项目 JSON、TS/TSX、CSS、HTML 与配置的 Biome 格式/lint 检查；既有生成文件/依赖/构建产物的排除保持不变。`package.json` 脚本、formatter、linter 规则未关闭，未排除全部 JSON 或 `src/`。

运行中出现同时在项目根目录生成的无关 `design-demos/` 和 `output/` 原型/可视化文件：它们不属于本次 M0-001-R1 工程源码；第一次 `pnpm lint` 误扫其内 HTML，exit 1（当时报告 9 errors，随后完整 JSON 诊断检出多个 `useIterableCallbackReturn`，文件均在这些目录）。为避免改动或删除他人原型，**仅将这两个无关产物目录也列入 Biome 排除**；此排除是质量检查边界声明，非声称那些原型已通过 lint。复跑 `pnpm exec biome lint --verbose .` 列出 `src/App.tsx`、`src/App.test.tsx`、`src/styles.css`、`src/contract/client.ts`、`src/i18n.ts`、`index.html`、`biome.json`、`package.json`、`tsconfig.json`、`src-tauri/*.json` 等 14 个实际处理文件。Biome 没有 Markdown/Rust/TOML 的格式处理器：`docs/` 的 `.md` 会被扫描但标示 `files/missingHandler`，Rust 另由 `cargo fmt`/Clippy 覆盖；不把这些未支持语言宣称为 Biome 已格式化。

`.gitignore` 追加**根路径** `/.box-agent/`、`/.box-agent-scratch/`，未忽略 `docs/reviews/evidence/`，审核证据继续保留。最终配置与新 JSON 日志均符合格式规则后，`pnpm format:check` **连续两次 exit 0**（均 `Checked 14 files`），随后 `pnpm lint` **exit 0**（`Checked 15 files`；lint 支持 HTML 多于 format）。本轮没有格式化、删除或手动写入 `.box-agent/`；使用 SHA-256 清单检查发现其 7 个运行时文件数量不变、其中 **两份 `task-registry/tasks/*.json` 哈希在本轮自动变化**。因此“我们未修改 `.box-agent/`”指未执行任何修改该目录的操作，**不能声称宿主运行时文件字节完全未变**；元数据由宿主会话管理，未用作消除格式错误。治理基线未由本任务编辑；`00`–`03` 与既有 M0-001 总结中的 SHA-256 一致；`04-roadmap-and-status.md` 当前哈希与旧总结不同（旧总结写于后续 R1 任务登记之前），其现存内容为 R1 待返工状态，本轮未改动。

## 2. P2-001：800×600 真正原生窗口

1. 在 Windows MSVC 环境调用 **`pnpm tauri dev`**，开发日志记录 Vite ready、Cargo `Finished dev` 和 `target/debug/apix-desktop.exe` 运行；仅在本次 smoke 会话通过 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` 绑定 loopback CDP。目标是该 exe 对应的 WebView2 页面（标题 `APIX · Foundation`，URL `http://127.0.0.1:1420/`），不是在浏览器中打开 Vite、设置模拟 viewport 或修改截图尺寸。
2. 通过 Win32 枚举可见 HWND，核对所属进程映像确为 `target/debug/apix-desktop.exe`；目标窗口 DPI=120（DPR=1.25）。调整**原生窗口**客户区至 1000×750 物理像素；再由其 WebView2 运行上下文核实 `innerWidth=800`、`innerHeight=600` CSS 像素与 `visualViewport` 一致。此为配置 `minWidth=800`、`minHeight=600` 对应的最小内容视口，未改 Tauri 配置。
3. 在同一 WebView2 先深色中文、后深色英文，读取布局矩形、文案、控件状态和滚动尺寸，检查顶栏/侧栏/请求区/响应区/状态栏、顶栏偏好设置、请求方法与 URL、发送/保存/重试。结构化日志 **86/86 检查通过**：两种语言 `html`、`body`、`.app` 页面横纵方向均无异常溢出，所测区域在视口内、区域间与关键请求控件无重叠；发送/保存/方法/URL 仍禁用且明确写“不开放 / unavailable”，未出现模拟响应，重试按钮与主题/语言入口可见。直接在**真实 WebView2** 调用 `window.__TAURI_INTERNALS__.invoke('health_check')` 得 `status=ready`、`contractVersion=1` 和 UTC 时间；失败请求和控制台错误均为 0。
4. 对原生 WebView2 使用 `Page.captureScreenshot` 保存深色中/英两张原始截图，每张 1000×750 **物理像素**（DPR 1.25；不是 1000×750 CSS）。逐张视觉核对：两张的顶栏、侧栏、请求区、响应区、状态栏均可见，中文无乱码；英文侧栏两处长文案换行但完整，不是裁切；发送/保存呈禁用态，无明显重叠、关键裁切或不可达控件。**没有发现需要修改 `src/` CSS/React 的真实布局缺陷**。日志 JSON 保存后按项目 Biome 规则格式化，回读比较 JSON 内容完全相同；截图用解码校验和尺寸校验。
5. smoke 完成后主动终止开发进程，`pnpm tauri dev` 属长驻命令，本轮记录为**已成功启动和执行原生 smoke，主动停止（后台 shell 状态 terminated/exit 1）**，不是伪称长驻命令自然 exit 0；两个本地调试/开发端口已关闭。

**本轮证据路径（相对项目根）**：

- `docs/reviews/evidence/M0-001-R1-tauri-dev.log`：本次 Tauri/Vite/Cargo 原生启动输出。
- `docs/reviews/evidence/M0-001-R1-800x600-smoke.json`：目标 WebView、两种语言的尺寸/矩形/溢出/控件/文案、86 条断言、IPC、失败请求和错误列表。
- `docs/reviews/evidence/M0-001-R1-800x600-dark-zh.png`、`M0-001-R1-800x600-dark-en.png`：原生 WebView2 两种语言深色截图。

## 3. P2-002：契约风险（只登记）

`docs/development.md` 的 **“M0-002 契约注意事项（P2-002，待评审冻结）”** 已逐条记录：长期 `sequence`/`durationMs` 范围及线格式须重新冻结；`ExecutionEventType` 与 `ExecutionPayload.kind` 要采用单一判别或保证双字段一致并测负例；时间字段需统一类型、UTC/RFC 3339 格式与校验；`domain`/`contract` 须在 M0-002 定清显式转换边界。现有 DTO、生成 TS 与 IPC 运行语义本轮未改，这些**均仍待 M0-002 评审/实现**。

## 4. 修改文件及用途

| 文件 | 本轮用途 |
| --- | --- |
| `biome.json` | 仅缩窄扫描边界，排除宿主运行时及无关原型/生成可视化目录；保留项目源码和配置检查。 |
| `.gitignore` | 忽略根目录宿主运行时，保留审核证据。 |
| `docs/development.md` | 登记 P2-002 四项 M0-002 契约冻结注意事项。 |
| `docs/reviews/evidence/M0-001-R1-tauri-dev.log` | 新增本次桌面启动证据。 |
| `docs/reviews/evidence/M0-001-R1-800x600-smoke.json` | 新增、格式化本次结构化桌面 smoke 证据。 |
| `docs/reviews/evidence/M0-001-R1-800x600-dark-zh.png`、`M0-001-R1-800x600-dark-en.png` | 新增两张原生截图。 |
| `docs/reviews/M0-001-R1-summary.md` | 本开发总结。 |

一次性原生窗口调节、CDP 断言脚本位于会话 `.box-agent-scratch/`，非项目源码/长期交付；真实结果保存在上述证据文件。没有修改 `src/`、Rust DTO、Tauri 权限/配置、治理基线或 `.box-agent/` 的业务内容。首次门禁之后才出现新证据 JSON，因此本轮对该 JSON 格式问题做修复并再连续复跑格式检查，未以旧结果顶替。

## 5. 本轮命令与退出状态

| 命令 | 本轮真实状态 | 关键观察 |
| --- | --- | --- |
| `pnpm format:check`（修复前） | exit 1 | `.box-agent/artifact-metadata/files/` 两个宿主 JSON 被误扫。 |
| `pnpm format:check`（初次配置修复后连续两次） | 0 / 0 | 各检查 13 文件，源码/配置未报错。 |
| `pnpm lint`（初次配置修复后） | exit 1 | 新出现的无关 `design-demos/` HTML 原型 lint 错误；未改这些文件，随后明确排除原型目录。 |
| `pnpm format:check`（明确排除无关目录后连续两次） | 0 / 0 | 各检查 13 文件。 |
| `pnpm lint`（上述配置后） | 0 | 检查 14 文件；verbose 清单证实 `src/` 与项目配置仍在范围内。 |
| `pnpm typecheck`（MSVC 环境） | 0 | 生成契约字节检查 current；`tsc --noEmit` 通过。 |
| `pnpm test` | 0 | Vitest 1 文件、6/6 通过。 |
| `pnpm build`（MSVC 环境） | 0 | 内含再一次 typecheck；Vite 34 modules 构建成功。 |
| `cargo fmt --check`（`RUSTUP_TOOLCHAIN=stable-x86_64-pc-windows-msvc`） | 0 | 无格式差异。 |
| `cargo clippy --all-targets -- -D warnings`（VS `vcvars64.bat`、MSVC Rust） | 0 | 零警告完成。 |
| `cargo test --workspace`（同上） | 0 | apix-core 7、desktop 2，共 9/9。 |
| `cargo check --workspace`（同上） | 0 | 两个 crate 检查完成。 |
| `pnpm tauri dev`（VS/MSVC 环境） | 成功启动并 smoke，随后主动停止；后台 shell terminated/exit 1 | 运行真实 `apix-desktop.exe`、WebView2 最小尺寸和健康 IPC 通过，参见上述四份证据。 |
| `pnpm format:check && pnpm lint`（新日志生成后首次复核） | format exit 1，故 lint 未执行 | 新 smoke JSON 数组排版不符合 Biome；只格式化该新证据 JSON，语义回读相同。 |
| `pnpm format:check`（**最终配置与证据**，连续两次） | **0 / 0** | 各检查 14 文件，无改动；包括新 JSON 日志、源码/配置。 |
| `pnpm lint`（最终配置与证据） | **0** | 检查 15 文件，无改动；包括新日志和项目源码/配置。 |

命令进程结束码依本轮实际调用记录；前端/Rust 回归均发生在本轮，而非复用 M0-001 旧总结。`pnpm tauri dev` 是长驻开发服务，不以人为停止后的进程状态误判启动失败。后续新建总结 Markdown 不属于 Biome 可格式化语言。

## 6. 未完成项、风险与交接

- M0-002 的 DTO 重新冻结、工作区/HTTP/SQLite/历史功能均未实施；需在总监复核通过并解锁之后处理。
- macOS/Linux、正式安装包未验证，本轮不要求；Windows 以外平台状态仍未知。
- 本目录不是 Git 仓库，不能提供提交记录/严格 Git 范围审计；本轮未初始化 Git，也未提交/推送。
- 无关原型目录 `design-demos/`、`output/` 的 lint 不在本次任务质量声明内；它们的规则错误没有被改动，若后续纳入项目源码需由其所属任务清理并调整边界。
- `.box-agent/` 7 个运行时文件中两份 task-registry 元数据在会话内哈希变化；未被我用于消除格式失败、未手动修改或删除。审核证据目录仍保留且未被忽略。

**结论：开发自检通过，等待总监复核；不得将本报告视作 `accepted`，不开始 M0-002。**
