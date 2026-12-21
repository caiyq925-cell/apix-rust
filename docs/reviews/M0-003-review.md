# M0-003 总监复核

- 日期：2026-12-21（晚）
- 基线：`c694cd9`（位于 M0-002/R1 验收基线 `799f681` 之后，仅追加交接文档提交）；M0-003 变更未提交、未推送
- 对象：`docs/reviews/M0-003-summary.md`（386 行）、目标 A/B/C 源码与测试、`docs/reviews/evidence/M0-003-*` 证据、三份文档更新、独立门禁复跑、清理与边界核对
- 结论：**通过**
- 后续状态：M0-003 转 `accepted`；M0-004 已解锁但保持 `draft`，待总监另行设计下发提示词（须合并 05 视觉迁移、D-012 三项决策、D-013 统一 Toast 方案与本文非阻塞项）；M0-003 基线提交须等用户明确要求，按文件清单选择性提交（排除他人/原型/`.workbuddy/`，证据 `*.log` 需 `git add -f`）

---

## 1. 总评

M0-003 逐项完成了提示词目标 A（A1/A2）、B（B1–B4）与 C（C1 六项 + C2 全量门禁/独立构建/真实桌面证据/文档/总验收对照），且未破坏冻结契约与 M0-002/R1 已验收行为。核心实现质量较高：OS 级跨进程锁与超时注入、`pending-tx.json` 提交点/恢复规则、端口级与真实适配器存储故障注入、实例锁门控的启动清理、按错误源类型识别的 `TLS_ERROR` 与仅测试构造器 CA seam、以及冲突确认框键盘交互均有两层以上测试或真实桌面证据支撑。冻结面核对：IPC `"2"`、`formatVersion 1`、无新增 Command、DTO/事件形状未变，仅新增 `WORKSPACE_LOCKED`/`TLS_ERROR` 两个错误码常量，未改 `src/contract/generated.ts`、`src/contract/client.ts`、`src-tauri/capabilities`、`tauri.conf.json`、`package.json`、`biome.json`、`tsconfig*.json`、`vite.config.ts`、`src/styles.css`。

我在本机独立复跑了全部前端与 Rust 门禁、独立主应用构建、证据计数/脱敏扫描与清理核对，结果与总结一致（见第 3–4 节）。真实桌面 smoke 依据归档 JSON/截图/日志复核，未重跑（一次性脚本已按清理制度删除，符合预期）。

---

## 2. 目标 A/B/C 逐项判定

| 项 | 判定 | 复核依据 |
| --- | --- | --- |
| **A1 跨进程 OS 锁** | **通过** | `workspace.rs`：进程内 `Mutex` + `File::try_lock()` 排他锁 `.apix/workspace.lock`，`DEFAULT_LOCK_TIMEOUT=2s`、10ms 轮询、`with_lock_timeout` 可注入；`open`/`save_request` 经 `prepare_workspace` 全程持锁；只读 `load_request` 不锁且已文档化；超时 `WORKSPACE_LOCKED` 固定消息、不写任何文件；`.apix` 不可用返回 `STORAGE_ERROR` 且无无锁降级。真实两 OS 进程测试（`workspace_multiprocess.rs` 4 passed + 1 ignored 子进程辅助入口）覆盖：持有期间另一进程保存超时且请求/collection 字节不变、正常退出与强杀后 OS 自动释放、连续 3 轮同 baseRevision 并发恰好一胜者且文件合法无残留。 |
| **A2 多文件事务/中断恢复/临时文件** | **通过** | `PendingTransaction`（`.apix/pending-tx.json`，camelCase、`deny_unknown_fields`、ID 前缀与安全校验）写于多文件写入前；`prepare_workspace` 固定顺序 `cleanup tmp → recover → ensure_initialized`；新建以 collection 引用为提交点、初始化以 `apix.yaml` 为提交点；请求写入/collection 写入失败同步回滚、回滚失败保留记录下次确定性处理；损坏/不可信记录固定 `STORAGE_ERROR` 且不触碰 YAML、不删记录；`.tmp` 模式严格 `.<base>.<32 位小写 hex>.tmp`、递归不跟随符号链接、不删用户文件。`workspace.rs` 18 项测试（6 旧保留 + 12 新）覆盖请求写失败、collection 写失败、两写间中断恢复、已提交修复悬空引用、回滚失败重试、初始化各步失败与中断、陈旧记录清理、`.tmp` 清理不误删。 |
| **B1 Blob/历史故障注入不变量** | **通过** | `BlobStore::remove` 端口与 `FileBlobStore` 实现；`application.rs` 在 blob 创建/`write_chunk`/`finish` 失败（含取消/超时路径 `finish` 失败）统一清注册表引用、删半成品 Blob、唯一终态 `failed`/`STORAGE_ERROR`、`body_size_bytes=0`、历史 `transportFailed`+`errorCode=STORAGE_ERROR`+`blobRef=null`+`bodySizeBytes=0`、`execution_read_body` 返回 `BODY_NOT_AVAILABLE`；历史 `insert` 失败时终态 `failed`/`STORAGE_ERROR`（`body_size_bytes=0`）、SQLite 无记录、孤儿 Blob 留待 B2。`failure_injection.rs` 6 项覆盖端口注入、真实文件目标被目录占用、真实 SQLite `BEFORE INSERT` 触发器注入，且断言不产生 `completed`/不出现悬空 Blob 引用；取消/超时保留部分 Blob 的既有 `integration` 回归保留通过。 |
| **B2 启动清理与实例锁** | **通过** | `cleanup.rs`：`InstanceLock::try_acquire` 非阻塞独占 `.apix/instance.lock`，`Busy` 跳过全部破坏性清理且不影响正常读写，`Error` 记入报告不 panic；锁随 `ApplicationDeps.lifecycle_guard` 存活至服务生命周期；`run_startup_cleanup` 由 `compose_with_report` 在打开 SQLite/Blob 后调用一次，桌面宿主把 `errors` 以固定文案写 stderr、永不阻止启动；仅持锁时清理工作区根（目录名 `workspace` 时含 app-data 父目录）严格 `.tmp` 与 `.apix/blobs/executions/` 中未被 SQLite 引用的 `exec-<安全 ID>.bin`；引用读取失败一个 Blob 也不删；幂等。`startup_cleanup.rs` 6 项覆盖陈旧 `.tmp`+孤儿/被引用 Blob、Busy 跳过、锁目录失败、引用不可读、SQLite 删除后回收且 YAML 不动、Windows 独占导致删除失败仅记录不阻断并在下次补删。 |
| **B3 TLS 本地实测与证书错误** | **通过** | 测试服务 `bind_tls` 仅接受 loopback 字面地址（非 loopback 拒绝有测试）、`--tls 9443`；`crates/apix-test-server/testdata/` 测试夹具 `O=APIX TEST ONLY`、SAN `localhost/127.0.0.1`、固定非真实 key 并附 README。`http.rs` `map_error` 顺序 timeout → TLS（`contains_tls_error` 仅按类型递归查 `rustls::Error`，深度上限 32）→ connect → transport；`TLS_ERROR` 固定消息 `TLS handshake failed`、`retryable=false`；生产 `ReqwestTransport::new()` 默认信任库，仅 `with_test_root_certificate_der` 测试构造器 seam，无环境变量/CLI/UI/配置开关。`tls_transport.rs` 4 项：非 loopback 拒绝、自签证书 `TLS_ERROR` 且消息/事件/历史无泄露、测试根 CA 下 HTTPS 流式+分页成功、普通拒绝仍 `CONNECT_FAILED`/超时仍 `TIMEOUT`。UI 中英文 `tlsFailed`/`tlsFailedShort`/`workspaceLocked`、响应摘要 chip 与历史 chip、失败历史详情；`App.test.tsx` 2 项新回归通过。真实桌面 `tls` 24/24 PASS（截图目视：横幅 TLS 文案+`(TLS_ERROR)`、摘要/历史 chip "TLS 错误"、无正文/预览、`0 字节`、非通用网络失败）。 |
| **B4 UI 断连语义** | **通过** | `ChannelSink` 发送失败被忽略不取消后台执行；新增 `mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob`（首事件后断开、大正文完成、历史 success/200000 字节、Blob 分页可读），旧 `disconnected_ui_sink_does_not_cancel_execution_or_lose_history` 保留；`ipc-events.md` §6 写明重载后执行继续、事件不重放、终态以历史为权威、不自动重附着、不做运行中状态查询与 sleep/轮询伪装重连，未新增 IPC/事件缓冲。 |
| **C1-1 取证不含敏感参数** | **通过** | 新 smoke 全部使用无敏感参数 URL（`/ok`、`/external`、`https://127.0.0.1:9443/ok`）；三份 JSON 主检查 24/45/196 项 0 失败，`redaction.appliedBeforeWrite=true`、`redaction.checks` 8/10/9 全部通过；我独立扫描新证据与历史 JSON 敏感模式 0 命中；9 张历史 PNG 已像素级脱敏，目视抽查 `M0-002-verify-success`（`Bearer [REDACTED]`、`echo[REDACTED]`）与 `M0-002-R1-hang-headers`（`echo[REDACTED]`）确实遮罩合成字面量，其余内容与尺寸正常。 |
| **C1-2 冲突确认框键盘可访问** | **通过** | `App.tsx`：`role="alertdialog"`、`aria-modal="true"`、`aria-label`；打开聚焦"保留草稿（取消重新加载）"；Tab/Shift+Tab 在两个按钮间循环且 `preventDefault`；Escape（对话框与 document 监听）等同保留草稿；关闭后焦点回"重新加载最新版本"按钮；确认前不调用 `request_load`、不丢草稿/磁盘不变。jsdom 回归 `opens the conflict confirmation on the safe option, traps focus, and restores focus on close` 通过；真实桌面 `conflict` 45/45 PASS：真实 CDP `Input.dispatchKeyEvent` Escape、Tab/Shift+Tab 轨迹 `keep→confirm→keep→confirm→keep` 且 `inDialog` 恒 true、焦点回到 `conflict-reload-button`、草稿与磁盘字节不变、确认后才加载 `/external`。4 张截图与 `structuredLog`（`save-rejected`/`conflict-escape-kept-draft`/`confirmed-reload`/`smoke-complete`）吻合。 |
| **C1-3 过期保存失败过滤** | **通过** | `handleSave` 捕获 `draftContextRef` 起始值，catch 首行上下文不匹配直接 return，`finally` 仍释放 saving；`does not surface a stale save failure on a request selected while the save was pending` 测试断言旧错误/字段错误不显示到 B 且保存锁释放；旧测试全部保留。 |
| **C1-4 `cancelling` 瞬态披露** | **通过** | 保持 `running→cancelling` 仅由真实 `requested/alreadyRequested` 驱动、终态可直达、`alreadyFinished` 不伪造；无伪造帧/无 sleep；`workbench.test.ts` 9 项与 `App.test.tsx` 相关项保留通过；`ipc-events.md` §9 与 `development.md` 仍如实注明高速取消可能观察不到中间帧。 |
| **C1-5 过期工作区刷新守卫** | **通过** | `loadInitialWorkspace` 在 `workspaceOpen` 后、`loadHistory` 后、请求加载前均按 `workspaceSeqRef` 检查；`catch` 与 `finally` 均仅在序号匹配时改状态，过期刷新不提前清 loading/不覆盖结果；`ignores a stale workspace refresh result and keeps loading until the latest refresh settles` 通过。 |
| **C1-6 临时脚本清理** | **通过** | `.box-agent-scratch/` 整目录已删除（含 M0-001/002/R1 遗留与本轮脚本/配置/pid/日志/裁剪产物/resize 脚本）；`dist-m0/`、隔离 app-data 目录不存在；仓库根无新增 `.bat/.ps1/.pid`/临时脚本；端口 1420–1423/8787–8789/9334–9335/9443 均无监听；无 `apix-desktop`/`apix-test-server` 残留。 |
| **C2 门禁/独立构建/桌面/文档/总验收** | **通过** | 见第 3 节独立复跑；`build:m0` 产物仅 `index.html` + 两个 `assets/main-*`（哈希与开发证据一致），我复核后已删除 `dist-m0/`；真实桌面三模式 24/45/196 项 PASS、`consoleErrors=[]`、`failedRequests=[]`、`structuredLog` 3/4/1 条、原生 800×600（1000×750 物理/Dpr1.25）记录与 11 张截图；`workspace-format.md` §5–§8、`ipc-events.md` §6/§7/§9、`development.md` 更新完整；总结 §3 逐条对照 00 §5 五点与 02 §7 六点并如实登记未验证项。 |
| **契约/范围/安全** | **通过** | 仅新增 `WORKSPACE_LOCKED`/`TLS_ERROR` 常量与固定消息；`contract.rs` 新契约测试断言五字段 `ApiError` 形状、retryable、details 空及 `generated.ts` 不含错误码字符串；未新增 Command/权限/CSP；启动清理/引用查询/删除均在 Rust 适配器内；无跳过 TLS 校验/任意 CA 入口；诊断日志仅固定文案与文件名。 |

---

## 3. 独立复跑（2026-12-21 22:10 起，本机）

| 命令 | 退出 | 结果 |
| --- | --- | --- |
| `pnpm format:check` | 0 | Checked 32 files，No fixes |
| `pnpm lint` | 0 | Checked 33 files，No fixes |
| `pnpm typecheck` | 0 | 契约 current + tsc 通过 |
| `pnpm typecheck:m0` | 0 | 独立主应用 tsc 通过 |
| `pnpm contract:check` | 0 | Contract current |
| `pnpm test` | 0 | 3 文件 37/37（client 6、workbench 9、App 22）；旧 32 项保留 + 新增 5 |
| `pnpm build:m0` | 0 | 35 modules；仅 `dist-m0/index.html`、`assets/main-CBZbaBIN.css`、`assets/main-B75ja-ch.js`（与开发日志哈希一致，无 design 入口）；复核后已由总监删除 `dist-m0/` |
| `cargo +stable-x86_64-pc-windows-msvc fmt --all --check` | 0 | 无差异 |
| `cargo +stable-x86_64-pc-windows-msvc clippy --workspace --all-targets -- -D warnings` | 0 | 零告警 |
| `cargo +stable-x86_64-pc-windows-msvc test --workspace` | 0 | **89 passed, 0 failed, 1 ignored**：adapters lib 23、failure_injection 6、integration 15、startup_cleanup 6、tls_transport 4、workspace_multiprocess 4 passed + 1 ignored 辅助入口、apix-core 25、apix-desktop 6 |

测试数与旧测试保留核对：前端 32→37（+5）、Rust 55→89（+34）；按 HEAD `c694cd9` 与工作区比对 `workspace.rs`、`integration.rs`、`contract.rs`、`App.test.tsx` 的测试函数名，旧名称零移除；`workbench.test.ts`、`client.test.ts` 未改动。`Cargo.lock` 仅 4 行依赖关系（rustls/tokio-rustls/log），无新包版本。

证据核对（我独立统计）：三份 JSON 主 `checks` 24/45/196、`pass:false` 为 0；`redaction.checks` 8/10/9 全过；`structuredLog` 3/4/1；`consoleErrors=[]`、`failedRequests=[]`；安全模式扫描新证据/历史 JSON 0 命中。截图目视检查：`M0-003-tls-failure-zh.png`、`M0-003-tls-history-detail-en.png`、`M0-003-conflict-dialog-zh.png`、`M0-003-conflict-reloaded-zh.png`、`M0-003-compact-800x600-zh-tls.png`、`M0-003-compact-800x600-en.png` 均无裁切/重叠，TLS 文案、chip、冲突确认与焦点状态与 JSON 描述一致；800×600 英文布局正常（副标题按既有 CSS 省略，不属 M0-003 缺陷）。

---

## 4. 代码与安全复核要点

- **锁与恢复**：锁 guard 同时持有进程内 `MutexGuard` 与 OS 文件句柄，drop/崩溃自动释放；无 PID 陈旧判定；`.apix` 不可创建/不可锁定时返回固定 `STORAGE_ERROR`，不降级。恢复规则以 `collection.yaml` 引用/`apix.yaml` 存在为提交点，损坏记录不静默覆盖，回滚失败保留记录。`cleanup_workspace_temp_files` 与 `collect_app_temp_files` 不跟随符号链接、不匹配用户常见 `.tmp` 名称。`gitignore` 已含 `.apix/`。
- **存储失败不变量**：`finish()` 在取消/超时路径失败也转 `failed`/`STORAGE_ERROR` 并删半成品 Blob；历史写入失败时终态 `body_size_bytes=0`、SQLite 无行、孤儿 Blob 由启动清理回收；注册表终态后移除，无悬空引用。
- **启动清理并发**：实例锁随 `ApplicationDeps.lifecycle_guard` 保留至应用生命周期（不是函数局部变量）；`Busy`/`Error` 均跳过破坏性清理且正常服务可用；引用读取失败不删任何 Blob；错误只含固定文案/文件名。多实例共享 app-data 的并发 SQLite 写入已声明不在 M0 支持范围（风险登记），不属于本轮缺陷。
- **TLS 分类与信任模型**：`contains_tls_error` 只按 `rustls::Error` 类型检查错误源链（含 `io::Error` 包裹），不读错误文本；`map_error` TLS 判断先于 `is_connect()`；生产无任何关闭校验/注入 CA 入口；测试夹具非真实密钥且 README 标注 TEST ONLY；`apix-core` 未新增依赖。
- **UI 变更**：仅 `App.tsx`（TLS/锁文案映射、TLS chip/详情、冲突确认键盘与焦点、过期保存过滤、工作区序号守卫）与 `i18n.ts`（3 对文案）；未改状态机/契约/客户端；`src/styles.css` 未改（旧类复用，见第 5 节）。

---

## 5. 偏差与声明接受情况

| 声明 | 处理 |
| --- | --- |
| `TLS_ERROR` 固定消息取 `TLS handshake failed` | **接受**。满足不泄露约束；UI 以 `tlsFailed` 中英文文案本地化显示，历史存储固定消息，契约测试断言无证书/内部串/凭据。 |
| 历史行 `status` 使用既有枚举 `transportFailed`（`errorCode=STORAGE_ERROR`/`TLS_ERROR`） | **接受**。契约冻结无新增/改名状态枚举；语义为失败并由 `errorCode` 区分，UI 以 "TLS 错误" chip/失败详情呈现，非混入成功。 |
| 视觉补充：未改 `src/styles.css`，TLS 横幅与冲突框复用旧 `.notice`/`.error-banner` 类、未 Token 化 | **接受为当前状态**。符合"不扩围迁移"；按 D-013 与 05，这些内联提示将在 **M0-004 全部改为右下角 Toast + 05 Token**，届时重拍 `M0-003-*` 旧截图相关证据（以 `M0-004-*`）并改写呈现断言，旧证据保留为历史。 |
| 浅色主题未在真实桌面截图（仅 jsdom） | **接受为已登记未验证项**；由 M0-004 双主题真实桌面证据补齐。 |
| 9 张历史 PNG 原地像素级脱敏（M0-002/R1 证据） | **接受**。属于 C1-1 安全收口；目视抽查为局部遮罩（合成 `smoke-secret` → `[REDACTED]`），尺寸/内容其余不变；提交 M0-003 基线时需在提交说明注明这些是历史证据脱敏修订。 |
| `crates/apix-test-server/testdata/` 为正式 TLS 测试夹具 | **接受**。仅测试使用、非真实密钥、生产不引用；`tls_transport.rs` 与真实桌面 TLS 证据共用。 |
| `*.log` 被全局 gitignore 忽略 | 已知环境事实；提交基线时对 M0-003 证据日志显式 `git add -f`（与 M0-002 一致）。 |
| 冲突重载后左侧请求列表摘要仍显示旧 URL（字段/磁盘已新） | **接受为已知缺陷**，非 M0-003 目标引入；已登记为 R-015，归 M0-004 修复并补回归测试（见第 6 节）。 |

---

## 6. 非阻塞观察与后续项（不挡验收，交 M0-004 / 后续处理）

1. **R-015（P2）请求列表摘要不随 `request_load`/冲突重载刷新**：`loadRequestById` 更新了编辑器草稿与 `activeRequestId`，但 `workspace.requests` 摘要仍保留旧 URL，直到 `workspace_open` 重新加载；`M0-003-conflict-reloaded-zh.png` 可复现（字段 `/external`，侧栏仍 `8787/ok`）。建议 M0-004 在加载/重载成功后同步更新该摘要（或重新拉取工作区列表）并加回归测试；若决定延期须在路线图明确登记。
2. **内联提示迁移 Toast**：TLS 错误横幅、冲突确认条、字段错误、历史错误等仍是旧内联样式；按 D-013/06 在 M0-004 统一替换为右下角 Toast（成功绿色/错误红色，错误常驻），删除 `.notice`/`.conflict-confirm` 等展示逻辑与死 CSS，重拍冲突/TLS/紧凑证据为 `M0-004-*`。
3. **双主题桌面证据**：M0-003 仅深色真实桌面；M0-004 需在明/暗两主题下补 1080×740、800×600 中英文截图与对比度实测（含 Toast 成功/错误文字对比度）。
4. **启动清理失败仅 stderr**：已文档化、不阻断启动；是否在 UI 以非阻断方式暴露为后续可选增强（不要求 M0-004）。
5. **`workspace_multiprocess` 的 1 个 ignored 项**是子进程辅助入口（由测试显式 `--ignored --exact` 调用），不是被跳过的断言；后续门禁说明保持注明，避免误读为遗漏测试。
6. **视觉与状态细节**：M0-004 全量迁移时顺带核对 800×600 英文副标题省略与旧截图口径，统一使用 05 Token 后的断言。

---

## 7. 清理与边界核对

- `.box-agent-scratch/`、`dist-m0/`、隔离 app-data（`dev.apix.desktop.m003smoke` Roaming/Local）均不存在；1420/1421/1422/1423/8787/8788/8789/9334/9335/9443 无监听；无 `apix-desktop`/`apix-test-server` 残留进程。
- 仓库根与 `src/`、`docs/` 无新增临时 `.bat/.ps1/.py/.mjs/.pid`；`crates/apix-test-server/testdata/` 为正式测试夹具（README 说明）；`docs/reviews/evidence/M0-003-*` 21 个文件为验收证据；`M0-003-summary.md` 为交付总结。
- 工作区他人/未定文件：`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`vite.config.ts` 的 design 入口未被 M0-003 修改；`.workbuddy/` 未动。`docs/HANDOFF.md`、`docs/governance/{02,04,README,05,06}`、`docs/governance/assets/`、`docs/prompts/M0-003-hardening-and-acceptance.md` 的当前工作区修改属于总监侧视觉/通知治理与本复核更新，不是 M0-003 开发内容；后续提交须按归属分开选择。
- M0-003 证据 JSON 未格式化问题已由开发按 `biome format` 处理，独立 `format:check` 32 files 通过，未新增 biome 排除项。

---

## 8. 结论与下一步

**M0-003 通过，转 `accepted`。** 目标 A/B/C 全部关闭，冻结契约与既有验收行为未被破坏，证据/门禁/清理均可复核。

下一步（等用户决定，不自动执行）：

1. **提交 M0-003 基线**：用户明确要求后选择性暂存 M0-003 所属文件（Rust 源码/测试、`src/App.tsx`、`src/i18n.ts`、`src/App.test.tsx`、`Cargo.*`、`crates/apix-test-server/testdata`、文档、证据、总结与评审），排除原型/`design-demos`/`vite.config.ts`/`.workbuddy/`；总监治理文档（05/06/HANDOFF/roadmap/README/02/prompts）与 9 张历史 PNG 脱敏修订需明确是否同批；证据 `*.log` 用 `git add -f` 纳入。
2. **M0-004 设计下发**：按 05 全量视觉迁移 + D-012 三项决策 + D-013 统一 Toast（06）+ 本文第 6 节非阻塞项（R-015、双主题证据、Toast 断言替换）合成提示词，写完后才能转交开发 AI。
3. 不进入 v0.1 / 其它新功能；不 push。
