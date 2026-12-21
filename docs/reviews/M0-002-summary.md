# M0-002 开发总结

## 1. 任务与依赖

- **M0-001 评审状态**：M0-001-R1 已由总监复核通过，M0-001 `accepted`，M0-002 于 2026-12-21 解锁（`docs/reviews/M0-001-R1-review.md`）。
- **执行时间与代码基线**：2026-12-21；项目根目录 `D:\Users\AI\apix-rust`；开始时 HEAD `f660c88 feat: establish accepted M0-001 desktop foundation`（Git 仓库），工作区已有未跟踪的他人/并发原型目录 `design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx` 与任务提示 `docs/prompts/M0-002-walking-skeleton.md`。本任务**未提交、未推送、未回退 M0-001 的 fmt/clippy/test/build 门禁、Tauri 最小权限或 800×600 最小窗口布局**。
- **现有实现核对结果**：
  - 已阅读全部 `docs/governance/`、M0-001 总结/评审与 R1 总结/复核、`docs/development.md`、现有 Rust/TS/Tauri 源码与配置。
  - 未发现 M0-001 实现与架构/治理基线冲突：`apix-core` 无 Tauri 依赖、React 只有 `src/contract/client.ts` 一个 IPC 入口、`health_check` 薄适配、主窗口仅最小权限、`biome.json` 已限定宿主/原型排除范围。
  - 发现并处理的环境并发变化：会话期间另一个工作进程修改了 `vite.config.ts`（加入 `design-demos/index.html` 构建入口）并在 `src/design-concepts/`、`src/design-main.tsx` 写入未完成、未跟踪的设计原型（其 TS/格式/lint 不完整）；本任务**未修改或覆盖这些文件**，只把这两个未跟踪原型路径加入 `biome.json` 与 `tsconfig.json` 的扫描排除范围，并在第 4、5 节给出连续复验与覆盖证明。
  - M0-001 遗留的 P2-002 四项契约草案已按总监冻结规则全部修正（见 B10 与第 4 节）。
- **范围声明**：本任务只完成 M0-002 Walking Skeleton；未实现 v0.1 其余功能，未进行 Git 提交/推送。

## 2. 验收逐项结果（B1–B10）

### B1. 新建请求保存为 YAML，重启后一致；删除 SQLite 后仍可加载

- **状态：通过**
- **实现**：
  - `FileWorkspaceRepository`（`crates/apix-adapters/src/workspace.rs`）在默认工作区首次打开时原子创建 `apix.yaml`、`collections/col-default/collection.yaml` 与一个示例请求 YAML；每个请求 YAML 带 `formatVersion: 1`、稳定字符串 `id`（`req-<uuid32>`）、每次保存变化的 `revision`（`rev-<uuid32>`），字段覆盖 method/url/有序 query/有序 headers（含重复与禁用）/bodyKind/body/预置禁用脚本/timeoutMs。
  - 文件写入使用同目录临时文件 + `write_all` + `sync_all` + 原子 `rename`；加载校验 `formatVersion`、文件内 id 与文件名/collection 索引一致、id 安全字符（禁止路径穿越）。
  - 工作区主数据只读 YAML；SQLite 只位于 `.apix/apix.sqlite3`，Blob 只位于 `.apix/blobs`；删除 SQLite 不清除/不改写集合与请求。
  - 迁移方案：已采用逐请求布局（非单文件快照），字段演进按 `formatVersion` 迁移，详见 `docs/workspace-format.md` 第 6 节。
- **操作与证据**：
  - Rust：`workspace.rs::creates_workspace_with_collection_and_request_and_reopens_identically`、`yaml_roundtrip_preserves_duplicates_disabled_rows_order_body_and_hooks`、`unsupported_format_version_and_missing_request_fail_clearly`；`tests/integration.rs::workspace_save_reload_and_sqlite_deletion_do_not_lose_primary_data` 通过 Application 保存后删除 `.apix/apix.sqlite3*`，重新 `compose` 后 `workspace_open`/`request_load` 与保存前一致。
  - 真实桌面：app 首次启动通过 UI“新建”创建 POST `/echo?token=smoke-secret`、JSON Body、Authorization Header 并点击保存；YAML 落盘快照见 `docs/reviews/evidence/M0-002-workspace-yaml-snapshot.txt`（含 `formatVersion: 1`、`req-…`、`rev-…`）。终止进程并重启 app（`M0-002-tauri-dev-2.log`）后，重新加载请求方法/Header/Body 完全一致（`M0-002-smoke-verify.json` reloaded-request，截图 `M0-002-verify-reloaded-1080x740-zh.png`）。
  - 真实桌面删除 SQLite：停止 app，仅删除 `.apix/apix.sqlite3`、`-wal`、`-shm`（保留 YAML 与 blobs）后重启（`M0-002-tauri-dev-3.log`），请求列表仍为 2 条、历史显示“暂无历史”、点击保存请求成功加载 POST/URL/Authorization Header（`M0-002-smoke-sqlite-deleted.json`，截图 `M0-002-sqlite-deleted-reload-zh.png`）。

### B2. 过期 baseRevision 被拒绝并显示冲突，原文件不被覆盖；正常保存原子完成

- **状态：通过（自动化后端与前端状态测试；真实桌面并发冲突未单独操作，登记于第 6/8 节）**
- **实现**：
  - Domain `validate_save_draft`：已有请求必须提供 `baseRevision`；新请求必须为空。Repository 在进程内互斥锁内读取当前 revision，与 `baseRevision` 不等即返回 `SAVE_CONFLICT`（`details.currentRevision` 为当前值），**不写任何字节**；保存成功时生成新 revision 并原子替换。
  - UI 保存失败保留 Dirty、显示冲突横幅与“重新加载最新版本”按钮；只有保存成功才清除 Dirty 并刷新工作区列表。
- **证据**：
  - `workspace.rs::stale_base_revision_is_rejected_without_overwriting_file` 断言冲突前后目标文件字节完全相同、`details.currentRevision` 正确；`concurrent_saves_with_same_base_revision_allow_exactly_one_winner`（多线程 runtime 并发）恰好 1 成功 1 `SAVE_CONFLICT` 且无 `.tmp` 残留；`application_save_enforces_validation_and_base_revision_conflicts` 走完整应用层。
  - 前端 `src/App.test.tsx::keeps the draft dirty and shows a conflict with reload on stale baseRevision` 验证冲突横幅、Dirty 保留、草稿未被覆盖、点击重新加载重新调用 `request_load`。
  - 正常保存原子完成：桌面保存流程（`M0-002-smoke-save.json`）与上述并发/往返测试均通过。

### B3. GET/POST 经统一应用层执行，React/Tauri Command 中没有重复业务实现

- **状态：通过**
- **实现**：
  - 统一用例位于 `crates/apix-core/src/application.rs::Application`：`workspace_open`、`request_load`、`request_save`、`request_execute`、`request_cancel`、`execution_read_body`、`history_list`；校验/快照在 `execution.rs::prepare_snapshot`；管线阶段、禁用 Hook、取消与流式持久化都在应用层/内核中。
  - `crates/apix-core` 依赖中无 `tauri`、无 `reqwest`、无 SQLite；`apix-core` 只使用 domain/ports。`crates/apix-adapters` 实现 FileWorkspace/SQLite/Blob/reqwest/UUID/SystemClock。
  - `src-tauri` 的 8 个 Command 仅做 DTO→domain、调用 Application、domain→DTO/错误映射与 ChannelSink 转发；`src-tauri/src/lib.rs` 无变量解析、存储或 HTTP 逻辑。React 只经 `src/contract/client.ts` 的 typed `invoke`/`Channel`，无直接文件/数据库/网络请求。
- **证据**：
  - `src-tauri/src/lib.rs` 6 个契约测试覆盖所有 Command 的参数/返回/错误映射（含 `request_execute` 真实测试服务调用与事件流）。
  - 真实桌面 smoke 的所有动作均经 Tauri Command IPC（保存、读取、执行、取消、历史、正文读取、健康检查），响应来自 Rust 后端与本地 8787 测试服务；`M0-002-smoke-save/verify/compact/headers.json` 记录 `isTauri=true` 及实际结果。

### B4. 本地测试服务覆盖成功、非 2xx、慢响应、分块/无长度、大二进制或非法 UTF-8、超时、连接中/下载中取消

- **状态：通过**
- **实现**：新增 `crates/apix-test-server`（库 + 二进制，仅绑定 loopback，默认 `127.0.0.1:8787`），端点：`/ok`、`/echo`、`/status/<code>`、`/slow?ms=`、`/chunked`（`count/delayMs/size`）、`/no-length`、`/large?bytes=`、`/binary?bytes=`、`/hang-headers`、`/stall-body`、`/reset`；自动化集成测试在进程内用 `127.0.0.1:0`，桌面 smoke 使用 8787 二进制。
- **证据**（`crates/apix-adapters/tests/integration.rs`）：
  - 成功 GET/POST：`get_success_streams_preview_persists_blob_and_history_with_range_reads`、`post_json_and_raw_body_reach_server_with_ordered_headers_and_disabled_hooks`（验证 echo 中 method/body 原文、重复 Header 值顺序 `one,two`、禁用 Header 未发送、JSON 默认 Content-Type、脚本文本未执行）。
  - 非 2xx：`non_two_xx_is_completed_http_error_not_transport_failure`（404/500 均为 Completed + 历史 `httpError`，不是传输失败）。
  - 慢响应/慢流/分块/无长度/二进制：`chunked_close_delimited_and_invalid_utf8_binary_responses_stream_correctly`（`/chunked?count=4&delayMs=20` 慢分块、`/no-length` close-delimited、`/binary?bytes=512` 非法 UTF-8 且正文逐字节一致）。
  - 大正文：`large_response_has_bounded_preview_events_and_paged_blob_reads`（2 MiB `/large`）。
  - 超时：`timeout_before_headers_and_during_body_fail_with_timeout`（`/slow?ms=2000` + timeout 120ms；`/stall-body` 收到 200 头与部分正文后 250ms 超时，保留部分正文/Blob，历史 `transportFailed` + `http_status=200`）。
  - 取消：`cancel_interrupts_in_flight_connection_attempt_and_cleans_up`（注入 `PendingTransport` 挂起 send future 模拟连接中，取消立即终态）、`cancel_during_waiting_for_headers_terminates_and_repeat_is_deterministic`（真实 `/hang-headers`）、`cancel_during_download_stops_reading_keeps_partial_blob_and_records_cancelled`（`/stall-body` 下载中取消）。
  - 桌面 smoke 同样使用该本地服务执行成功/404/连接失败/大正文/下载中取消/超时。

### B5. 大响应只向 UI 提供有界预览，正文可按区间读取；内存和 IPC 不随完整正文无界增长

- **状态：通过**
- **实现与配置值**：
  - 预览上限 `PREVIEW_LIMIT_BYTES = 65536` 字节；单条预览事件文本上限 `PREVIEW_EVENT_MAX_BYTES = 16384` 字节；进度合并步长 `PROGRESS_STEP_BYTES = 32768` 字节 / 间隔 `PROGRESS_INTERVAL_MS = 100` ms；正文分页上限 `BODY_PAGE_MAX_BYTES = 65536` 字节；历史分页默认 20 / 最大 50；默认超时 30000ms / 范围 1..300000ms；URL 上限 8192 字节；Header 行上限 256。
  - 流式读取每个网络块直接写 `.apix/blobs/executions/<executionId>.bin`，不累积完整正文到内存或 SQLite；`PreviewState` 只保留最多 64KiB 预览原始字节并按 UTF-8 边界增量解码，超限置 `truncated`；进度事件合并且仅含累计十进制字节数字符串。
  - `execution_read_body(executionId, offset, length)` 用十进制字符串分页读取 Blob 原始字节，返回 `dataBase64`、`returnedBytes`、`totalBytes`、`eof`、`utf8Valid`；`length` 超过 65536 / 为 0 返回 `INVALID_INPUT`，`offset > total` 返回 `RANGE_OUT_OF_BOUNDS`。
  - React 侧 `workbench.ts::applyExecutionEvent` 防御性封顶预览长度并忽略重复/乱序 sequence。
- **证据**：
  - `large_response_has_bounded_preview_events_and_paged_blob_reads` 断言：2 MiB 响应预览总字节恰为 65536、每条 Preview 事件 ≤16384、预览事件 ≤8、进度事件数 `1..200`、终态 `previewTruncated=true`、`bodySizeBytes=2097152`；Blob 文件大小为 2097152；SQLite（db+wal+shm）总体积 < 正文一半；按页（65536）读取重建与期望字节完全一致，越界/超长/0 长度错误正确。
  - 桌面 `M0-002-smoke-verify.json`：大响应摘要 `2097152 字节`，响应正文预览长度 65536；点击历史条目后读取 Blob 首页显示“正文分页：已显示 65536/2097152 字节”（截图 `M0-002-verify-large-history-1080x740-zh.png`）。
  - 前端 `src/workbench.test.ts` 断言预览封顶 `PREVIEW_LIMIT_BYTES` 与 sequence 去重。

### B6. 取消产生真实终态并停止后续读取；重复取消、结束后取消行为确定

- **状态：通过**
- **实现**：
  - 每次执行在注册表登记 `watch` 取消标志；连接/等待响应头与下载正文均用 `tokio::select!`（biased 优先取消/超时）中断：丢起 in-flight `send` future 或响应 body stream；下载中取消立即停止读取，已有部分正文保留在 Blob，历史记 `cancelled` + `error_code=CANCELLED` + 部分字节；终态前写历史再发 `Cancelled` 事件；结束后移除注册表条目。
  - 取消结果确定：运行中首次 `requested`；已请求取消尚未终态 `alreadyRequested`；已终态/已清理后通过历史查询返回 `alreadyFinished`；不存在 ID 返回 `EXECUTION_NOT_FOUND`；非法 ID 返回 `INVALID_INPUT`。
  - UI 取消按钮在运行中替换发送按钮，取消中显示“取消中…”并禁用，收到 `cancelled` 事件后恢复发送并显示取消提示与已接收内容。
- **证据**：
  - `cancel_interrupts_in_flight_connection_attempt_and_cleans_up`、`cancel_during_waiting_for_headers_terminates_and_repeat_is_deterministic`（第一次 `requested`、重复在 `alreadyRequested|alreadyFinished`、终态后 `alreadyFinished`、未知 `EXECUTION_NOT_FOUND`、路径穿越 `INVALID_INPUT`）、`cancel_during_download_stops_reading_keeps_partial_blob_and_records_cancelled`（取消后无更多事件、sink 释放、Blob 14 字节、历史 `cancelled`、后续取消 `alreadyFinished`）。
  - 桌面 `M0-002-smoke-verify.json` cancelled：`partial-chunk` 保留、终态“已取消”、历史 Cancelled；截图 `M0-002-verify-cancelled-1080x740-zh.png`；800×600 英文流程同样取消并查看历史（`M0-002-smoke-compact.json`）。
  - 前端 `App.test.tsx::cancels a running execution and reflects the cancelled terminal state` 与 `workbench.test.ts` cancelling 状态保持。

### B7. SQLite WAL/迁移/分页有效，历史与 Blob 引用一致；成功、HTTP 错误状态、传输失败、取消可区分

- **状态：通过**
- **实现**：
  - `SqliteHistoryRepository`（`crates/apix-adapters/src/sqlite.rs`）：`PRAGMA journal_mode=WAL`（校验返回值）、`busy_timeout=5000ms`、`synchronous=NORMAL`、`user_version` + `schema_migrations` 版本化迁移（v1 创建表/索引并记录），高于当前版本返回 `UNSUPPORTED_FORMAT`。
  - `executions` 表只在 SQLite 存元数据：id/requestId、脱敏 method/url/请求头摘要 JSON、status（`success|httpError|transportFailed|cancelled` CHECK）、http_status、error_code/message、started_at/finished_at（UTC RFC3339）、duration_ms/body_size_bytes（TEXT 十进制字符串）、blob_ref、preview_truncated；**无正文列**。
  - `history_list` 使用稳定 `(started_at DESC, id DESC)` 游标分页，limit+1 判断是否还有下一页，游标 base64url 不透明串；非法游标/limit 返回 `INVALID_INPUT`。
  - 失败/取消/成功区分：`completed`+2xx→success；`completed`+非2xx→httpError；`failed`（连接/传输/超时/存储）→transportFailed；`cancelled`→cancelled。
- **证据**：
  - `sqlite.rs` 单测：WAL/busy_timeout/user_version/迁移幂等/未来版本拒绝；12 条记录 3 页游标分页与四类状态存取；无 body 列且 `body_size_bytes` 保存 `"9007199254740993"`。
  - 集成测试验证四类历史状态、Blob 文件存在且大小等于 `body_size_bytes`、取消前无头时 `blob_ref=None`、取消下载后部分 Blob 一致、脱敏摘要/原始 DB 不含测试密钥；`history_pagination_validation_and_redaction_hold_end_to_end` 覆盖分页与错误。
  - 桌面历史面板真实显示成功/HTTP 错误/传输失败/取消四类条目（截图 `M0-002-verify-history-1080x740-zh.png`，`M0-002-smoke-verify.json` timeout 步骤列出 7 条含四类状态）；SQLite 删除后重启历史为空、请求不丢（`M0-002-smoke-sqlite-deleted.json`）。

### B8. 桌面端真实完成保存→重载→执行→取消→历史流程；1080×740 与 800×600 中英文验证，不回退 M0-001 布局

- **状态：通过（Windows 11 + WebView2，原生桌面进程 + CDP 驱动真实 UI；其他平台未验证）**
- **实际流程**：通过 `pnpm tauri dev` 启动真实 `target/debug/apix-desktop.exe`（窗口标题 `APIX · Workbench`），以 `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9333` 附着该 exe 的 WebView2 页面（非浏览器预览），用 CDP 操作真实 DOM/按钮/输入并截图。由于另一个并发会话的 Vite 占用 `127.0.0.1:1420`，本次 smoke 使用临时 CLI 配置 `.box-agent-scratch/tauri.smoke.conf.json` 将 `devUrl` 设为 `http://127.0.0.1:1421`（并同步 `devCsp` 端口），由本任务自行启动 Vite 1421；**仓库内 `tauri.conf.json` 仍保持 1420 与原始 CSP，未修改**。这是 smoke 环境偏差，详见第 4 节。
- **步骤与结果摘要**（每步预期/实际/证据见第 6 节表）：
  1. 1080×740 深色中文：首次打开工作区 → 新建 POST 请求（Authorization 头、JSON Body、URL）→ Dirty → Save 落盘（79 项检查 PASS）。
  2. 终止进程并重启：重新加载已保存请求，方法/Header/Body/URL 一致；执行成功 200、HTTP 404、连接失败、2 MiB 大响应/预览截断、点击历史读取 Blob 首页、下载中取消、超时；全流程 55 项检查 PASS，历史含 7 条四类状态记录。
  3. 原生 Win32 窗口客户区从 1350×925 物理像素调整为 1000×750（DPR 1.25 → CSS 视口 800×600），`M0-002-native-resize-800x600.txt` 记录 DPI/尺寸。
  4. 800×600 中文布局与历史/失败状态截图（147 项检查中的 zh 部分通过）；切英文后保存（Dirty→Saved）、POST 成功、取消、点击历史查看部分正文，无溢出/关键裁切/重叠（`M0-002-smoke-compact.json` 147 项检查 PASS）。
  5. 删除 SQLite 重启验证与响应 Headers 标签页真实点击验证（`M0-002-smoke-sqlite-deleted.json`、`M0-002-smoke-headers.json`：Headers 显示 content-type/application-json/content-length/connection）。
- **无关键错误**：所有 smoke JSON 记录 `consoleErrors=[]`、`failedRequests=[]`；Tauri dev 日志无 panic/错误（`M0-002-tauri-dev-1..4.log`）。
- **布局**：800×600 保持顶栏、侧栏（集合/历史分区滚动）、请求区、响应区、状态栏；原生尺寸复验通过，未回退 M0-001 的 800×600 结论；1080×740 与 800×600 均无页面横纵溢出。视觉检查了 `M0-002-verify-success-1080x740-zh.png`、`M0-002-verify-large-history-1080x740-zh.png`、`M0-002-compact-800x600-dark-zh.png`、`M0-002-compact-800x600-dark-en.png`、`M0-002-desktop-headers-1080x740-zh.png`。

### B9. 所有自动化与桌面验证有真实记录，未覆盖平台与场景明确登记

- **状态：通过**
- **记录**：`docs/reviews/evidence/M0-002-rust-gates.log`、`M0-002-frontend-gates.log`、`M0-002-contract-drift.log`、`M0-002-smoke-{save,verify,compact,headers,sqlite-deleted}.json`、`M0-002-native-resize-800x600.txt`、`M0-002-workspace-yaml-snapshot.txt`、`M0-002-tauri-dev-1..4.log`、`M0-002-vite-1421.log`、`M0-002-test-server.log` 及 11 张 PNG 截图；全部命令退出码与测试计数见第 5 节。
- **未覆盖/未验证**：macOS/Linux 构建运行、MSI/NSIS 安装包、自动更新、HTTPS/TLS 实际握手与证书校验（仅配置 rustls，未用公网/HTTPS 测试）、真实桌面上的过期 revision 冲突交互（后端并发/冲突与前端状态测试已覆盖，但桌面未人为制造冲突）、桌面响应压缩、多进程同时写同一工作区、进程崩溃中断执行恢复、历史正文翻页按钮（后端区间读取完整测试，UI 仅读第一页）、完整 i18n（字段错误消息仍为英文）、主题持久化/浅色 M0-002 桌面（M0-001 已验证浅色）、除 DPI 1.25 外的缩放。已登记于第 8 节。

### B10. 四项契约冻结全部落地；新增有参 Command 有契约测试

- **状态：通过**
- **实际实现与测试位置**：

| 冻结项 | 实现位置 | 测试位置与覆盖 |
| --- | --- | --- |
| 1. `sequence`/`durationMs`/字节数等 u64 统一十进制字符串 | `crates/apix-core/src/contract.rs`：`DecimalU64` 自定义 Serialize/Deserialize/`parse_decimal_u64`；`ExecutionEvent`、`RequestDraft/Definition.timeoutMs`、`HistoryItem.durationMs/bodySizeBytes`、`ReadBodyParams.offset/length`、`BodySlice.*` 全使用；生成 TS `DecimalU64=string` | `contract.rs::decimal_u64_roundtrips_above_js_safe_integer_and_max`（含 `9007199254740993`、`u64::MAX`）、`decimal_u64_rejects_overflow_signs_floats_leading_zero_and_numbers`（含 `"18446744073709551616"` 溢出、负数、前导零、JSON 数字/浮点/null）；`execution_event_uses_single_tag_and_decimal_string_u64_fields`；桌面契约测试与 `client.test.ts`/`App.test.tsx` 验证字符串线格式 |
| 2. 单一判别 tagged union，移除双判别 | `contract.rs::ExecutionEvent`（`#[serde(tag="type")]`，每变体内联 `ExecutionEventEnvelope`）；TS 生成单一 `type` 联合；`ExecutionEventType`/`ExecutionPayload` 已删除 | `execution_event_tag_is_the_only_discriminant_and_mismatch_fails`（未知 tag、缺字段、错配 payload、缺 envelope 字段均拒绝）、`failed_event_carries_five_field_api_error_without_dual_discriminant`、`generated_contract_has_single_tag_union_and_command_constants`（断言生成文件无 `ExecutionEventType`/`ExecutionPayload`/`"kind"`） |
| 3. 统一时间类型 UTC RFC 3339，非法输入边界失败 | `domain.rs::Timestamp`（UTC 归一化/`parse_rfc3339`/`to_rfc3339`）；`contract.rs::UtcTimestamp` 自定义 serde；`HealthResponse.timestamp`、事件 `timestamp`、历史 `startedAt/finishedAt` 全使用；SQLite 读回也经 `Timestamp::parse_rfc3339` 校验 | `domain.rs::timestamp_parses_offsets_to_utc_and_rejects_invalid`、`contract.rs::utc_timestamp_normalizes_and_rejects_invalid_strings`（时区归一化为 Z、非法日期/缺时区/空串拒绝）、桌面 `health_command_returns_kernel_response_with_valid_timestamp` |
| 4. Domain/Contract 显式转换，Domain 不依赖 DTO，Application 不混用模型 | `contract.rs` 中 `From<domain::*>/From<DTO>` 双向转换（Draft/Definition/KeyValue/BodyKind/错误/状态/历史/BodySlice/事件）；`domain.rs` 无 `contract`/serde/ts-rs/Tauri 引用；`application.rs` 仅使用 domain/ports，返回 domain 结果；桌面端做 DTO↔domain 映射 | `explicit_contract_domain_conversions_preserve_order_duplicates_and_hooks`、`domain_event_converts_to_wire_and_back`、`errors_have_five_required_non_secret_fields`、`body_slice_encodes_exact_bytes_base64`；Cargo 依赖检查（`apix-core` 无 tauri/reqwest/rusqlite） |
| 5. 有参 Command 参数/返回/错误契约测试（不仅 `invoke<T>`） | 8 个 Command 映射与 `src-tauri/src/lib.rs` inner 函数；`src/contract/client.ts`；权限/白名单更新 | Rust desktop 6 个测试覆盖 `workspace_open`、`request_load`、`request_save`（校验/冲突/成功线格式）、`request_execute`（真实事件流+校验错误）、`request_cancel`、`history_list`、`execution_read_body` 的参数、返回与 ApiError（含 fieldErrors/currentRevision）；`src/contract/client.test.ts` 5 个测试验证每个 Command 的 JS 参数键（`params` 内字段、`onEvent` Channel）、返回透传、ApiError 拒绝透传；真实桌面 smoke 通过全部 8 个 Command IPC 调用 |

## 3. 文件变更

| 文件 | 变更 | 原因 |
| --- | --- | --- |
| `Cargo.toml`, `Cargo.lock` | 修改 | 增加 `apix-adapters`、`apix-test-server` workspace 成员与依赖锁定（url/async-trait/tokio/futures-util/base64/time parsing/serde_yaml_ng/rusqlite/reqwest/uuid/tempfile） |
| `crates/apix-core/Cargo.toml`, `src/lib.rs`, `src/domain.rs`, `src/contract.rs`, `src/execution.rs`, `src/ports.rs`, `src/application.rs`, `src/adapters.rs` | 重写/扩展 | 纯领域模型、校验/脱敏/URL 合并/时间、u64/UTC/单 tag 契约与显式转换、不可变快照/禁用 Hook/有界 PreviewState、端口与 Application 用例（保存/执行/取消/历史/正文读取）、SystemClock |
| `crates/apix-adapters/Cargo.toml`, `src/lib.rs`, `src/workspace.rs`, `src/sqlite.rs`, `src/blob.rs`, `src/http.rs`, `src/ids.rs`, `tests/integration.rs` | 新增 | YAML 原子工作区/冲突、SQLite WAL/迁移/游标分页、Blob 流式/区间读取、reqwest 流式 HTTP、UUID ID、应用组装；14 个集成测试覆盖闭环与异常路径 |
| `crates/apix-test-server/Cargo.toml`, `src/lib.rs`, `src/main.rs` | 新增 | 本地可控 HTTP 测试服务（成功/非2xx/慢/分块/无长度/大正文/二进制/超时/取消端点） |
| `src-tauri/Cargo.toml`, `build.rs`, `src/lib.rs`, `permissions/workspace.toml`, `capabilities/main.json`, `tauri.conf.json` | 修改/新增 | 8 个薄 Command、ChannelSink、AppState、命令白名单与最小权限；窗口标题 `APIX · Workbench`（尺寸/最小尺寸/CSP 未变）；桌面契约测试 |
| `src/contract/generated.ts`, `src/contract/client.ts`, `src/contract/client.test.ts` | 更新/新增 | 重新生成 TS 契约与命令/上限常量；typed client 增加 7 个有参命令与 Channel；参数/返回/错误契约测试 |
| `src/workbench.ts`, `src/workbench.test.ts`, `src/App.tsx`, `src/App.test.tsx`, `src/i18n.ts`, `src/styles.css` | 新增/重写 | 最小 React 工作台（草稿编辑/Dirty/保存冲突/发送取消/有界预览/Headers/History/Blob 首页读取/空态/错误/截断/非法 UTF-8）、事件 reducer 与测试、中英文案、紧凑 IDE 样式（保持 800×600 布局） |
| `biome.json`, `tsconfig.json` | 修改 | 仅排除并发会话写入的未跟踪原型 `src/design-concepts` 与 `src/design-main.tsx`；未关闭规则/严格选项，原因与覆盖证明见第 4、5 节 |
| `docs/development.md` | 重写更新 | M0-002 架构/依赖/契约/测试服务/门禁/限制/权限说明 |
| `docs/workspace-format.md`, `docs/ipc-events.md` | 新增 | 文件格式/原子写/冲突/迁移方案；IPC 线格式/事件/Command/正文分页/断连语义/上限 |
| `docs/reviews/M0-002-summary.md` | 新增 | 本总结 |
| `docs/reviews/evidence/M0-002-*` | 新增 | 门禁日志、契约漂移负例、桌面 smoke JSON/日志/截图、YAML 快照、原生窗口调整日志 |
| `vite.config.ts` | **未由本任务修改（并发会话改动）** | 已出现 `design-demos/index.html` 构建入口；本任务未触碰、未回退 |
| `design-demos/`, `output/`, `src/design-concepts/`, `src/design-main.tsx` | **未修改（并发/已有工作）** | 未覆盖；仅将后两者排除出本任务检查范围 |

说明：`node_modules/`、`dist/`、`target/`、`src-tauri/gen/`、`src-tauri/permissions/autogenerated/` 为依赖/构建产物，按 `.gitignore` 排除；`.box-agent-scratch/` 中保存一次性 smoke 脚本/临时 Tauri smoke 配置，不纳入项目源码。未提交或推送任何 Git 变更。

## 4. 架构与契约

- **工作区 YAML 示例与 formatVersion**：`formatVersion: 1`；`apix.yaml`（工作区 id/name/collections）→ `collections/col-default/collection.yaml`（id/name/requestIds）→ `collections/col-default/requests/<requestId>.yaml`（formatVersion/id/revision/method/url/query/headers/bodyKind/body/preRequestScript/postResponseScript/timeoutMs）。完整示例与规则见 `docs/workspace-format.md`；桌面实际落盘快照见 `docs/reviews/evidence/M0-002-workspace-yaml-snapshot.txt`。
- **真相源和原子写/冲突策略**：集合/请求唯一权威来源 YAML；SQLite 只存历史/可重建状态；Blob 只存正文。逐请求独立文件满足“逐请求布局”，无需单文件快照迁移；未来字段迁移通过 `formatVersion` 显式读取/写回（方案见 `docs/workspace-format.md` 第 6 节）。保存使用进程内互斥 + 同目录临时文件 `write_all → sync_all → rename`（Unix 尽力 fsync 目录），过期/缺失 `baseRevision` 返回 `SAVE_CONFLICT` 且不写文件；新请求先写请求文件再更新 `collection.yaml`（两文件各自原子，若第二步失败可能残留未被索引的请求文件，已登记风险）。
- **Application/Transport/Tauri 依赖方向**：`React → src/contract/client.ts → src-tauri Commands → apix_core::application::Application → domain/execution/ports → apix_adapters`；`apix-core` 不依赖 Tauri/React/SQLite/reqwest；Domain 不依赖 DTO；Application 不混用 DTO；`ChannelSink` 只在 Tauri 适配器把 domain 事件转 contract DTO 并忽略发送失败。
- **执行快照和事件序列**：`prepare_snapshot` 校验后构建私有字段的 `ExecutionSnapshot`（方法/最终 URL/启用 Headers + JSON 默认 Content-Type/body/超时/requestId/创建时间/禁用 pre/post Hook），执行任务不可修改；事件序列从 `"1"` 单调递增，`started → responseMetadata → [progress/preview…] → completed|failed|cancelled`；`type` 是唯一 tag；终态前先写 SQLite 历史再发终态事件再清理注册表（确保 UI 收到终态后可按 executionId 读历史/正文）。
- **Blob 与 SQLite 结构**：Blob `executions/<executionId>.bin`，引用校验仅允许 `executions/exec-*.bin`；SQLite `executions` 15 列（无正文列），`PRAGMA journal_mode=WAL`、`busy_timeout=5000`、`user_version=1` + `schema_migrations`；历史摘要 URL 去 userinfo/敏感 query 值、敏感 Header 值写 `[REDACTED]`，正文不入库。
- **预览、分页、超时、取消限制**：见第 2 节 B5/B6 与 `docs/ipc-events.md`；配置常量位于 `crates/apix-core/src/domain.rs::limits` 并生成到 TS：`PREVIEW_LIMIT_BYTES=65536`、`PREVIEW_EVENT_MAX_BYTES=16384`、`BODY_PAGE_MAX_BYTES=65536`、`PROGRESS_STEP_BYTES=32768`、`PROGRESS_INTERVAL_MS=100`、历史默认 20/最大 50、超时默认 30000/1..300000ms、URL 8192 字节、Header 256 行。预览/分页/IPC 上界测试证据见 B5；超时同时覆盖连接/响应头/正文；取消可在连接尝试（注入挂起 transport）、等待响应头与下载中中断并保留部分正文；UI 断连事件发送失败不影响后台执行与历史落库（`disconnected_ui_sink_does_not_cancel_execution_or_lose_history`），但 M0 无事件重放/运行中重新附着（风险登记）。
- **四项契约冻结实现与测试位置**：见 B10 表格；IPC 契约版本从 `1` 递增为 `2`，工作区 `formatVersion` 保持 `1` 独立管理；生成文件 `src/contract/generated.ts` 已更新，漂移检查正例 exit 0、负例 exit 1（`M0-002-contract-drift.log`）。
- **新增依赖及理由/平台影响**：
  - `url 2.5.9`（URL 校验/唯一 query 合并）、`async-trait 0.1.92`/`tokio 1.55.0`/`futures-util 0.3.34`（异步端口/取消/流式/超时）、`base64 0.22.1`（区间原始字节/游标）、`time` 增加 `parsing` 特性（RFC3339 校验）→ 纯 Rust，跨平台一致。
  - `serde_yaml_ng 0.10.0`（维护中的 YAML 实现，unsafe-libyaml）、`uuid 1.29.3` v4（OS 随机源稳定 ID）、`reqwest 0.12.28`（`default-features=false` + `stream` + `rustls-tls`，ring/webpki-roots，不依赖 OpenSSL/系统证书库，`.no_proxy()`，未启用自动解压；取消/超时由应用层 select 驱动；Windows MSVC 实测编译运行，macOS/Linux 未实测握手）、`rusqlite 0.32.1` `bundled`（随构建编译 SQLite，不依赖系统库；需 C 编译器/MSVC 已验证，增加编译时间与体积）。
  - `apix-test-server`（`serde_json`、tokio net/io-util/time）仅测试/开发；`tempfile` 仅 dev。**未新增 npm 依赖**（Channel 来自已有 `@tauri-apps/api 2.13.0`）。
- **是否调整质量门禁扫描范围**：**是，有两处最小排除**，原因与证明如下：
  1. `biome.json` 额外排除 `!src/design-concepts`、`!src/design-main.tsx`。原因：会话期间另一个进程写入的未跟踪设计原型（非 M0-002 源码）包含 `!important`、`noArrayIndexKey`、`aria-label` 角色不匹配等 lint 错误与未格式化代码，导致 `pnpm lint`/`format:check` 失败；遵循 R1 先例不改他人文件、不关闭规则，只排除这两个具体路径。复验：`pnpm format:check` 连续两次 exit 0（各 Checked 22 files），`pnpm lint` 连续两次 exit 0（各 Checked 23 files）；`pnpm exec biome lint --verbose .` 与 `biome format --verbose .` 均 exit 0，verbose 清单明确包含 `src/App.tsx`、`src/App.test.tsx`、`src/contract/client.ts`、`src/contract/client.test.ts`、`src/i18n.ts`、`src/styles.css`、`src/workbench.ts`、`src/main.tsx`、`src-tauri/capabilities/main.json`、`src-tauri/tauri.conf.json`、`biome.json`、`package.json`、`tsconfig.json`、`index.html`、`vite.config.ts` 等（完整日志 `docs/reviews/evidence/M0-002-frontend-gates.log`）。
  2. `tsconfig.json` 的 `exclude` 加入 `src/design-concepts`、`src/design-main.tsx`。原因：`tsc --noEmit` 因该未跟踪原型的 `QuietConsole.tsx` 缺少必填 `demo` 属性而失败（并发他人工作，未修改）；严格 TS 选项与 include 范围未变，只排除这两个原型路径。证明：`pnpm typecheck` exit 0；`tsc --noEmit --listFiles` exit 0，项目文件子集列出 `src/contract/generated.ts`、`src/contract/client.ts`、`src/i18n.ts`、`src/workbench.ts`、`src/App.tsx`、`src/App.test.tsx`、`src/main.tsx`、`src/test-setup.ts`、`src/workbench.test.ts`、`src/contract/client.test.ts`、`vite.config.ts`（日志同上）。
  3. 附带影响：`vite.config.ts` 的并发修改使 `pnpm build` 额外打包 `design-demos/index.html`（输出 `dist/assets/design-*`），M0-002 的 `index.html`/`main-*` 正常构建；本任务未改该文件。
- **与基线/M0-001 的偏差**：
  - 无架构基线偏差申请；保持模块化单体/端口适配器与依赖方向，但新增了 `apix-adapters` 与 `apix-test-server` 物理 crate（职责实质、非空 crate），映射已写入 `docs/development.md`。
  - M0 有界简化（已写入开发文档）：单默认工作区/集合、UI 仅 GET/POST 与 none/json/raw Body、进程内取消注册表、同步 rusqlite 调用置于 `Mutex` 后（可能短暂阻塞 tokio worker）、历史仅在终态写库（进程崩溃丢该次记录）、UI 历史正文只读首页且无事件重放/运行中重连、新请求保存非跨文件事务（见上）、多进程写未加 OS 文件锁、HTTP 客户端自动跟随最多 5 次重定向且不解压响应体、时间/主题不持久化。
  - 桌面 smoke 使用临时 `--config` 覆盖开发端口为 1421（CSP devCsp 同步 1421）以避开并发会话占用的 1420；仓库内 `src-tauri/tauri.conf.json` 未改（仍 1420、1080×740、min 800×600、原 CSP）。证据日志中可见该临时配置路径。
  - IPC 契约版本 `"2"` 是按冻结修正递增的结果，不是基线偏差。

## 5. 自动化验证

| 命令/测试 | 退出状态/结果 | 覆盖场景与证据 |
| --- | --- | --- |
| `pnpm format:check`（连续两次，#1/#2） | 0 / 0（各 Checked 22 files） | `docs/reviews/evidence/M0-002-frontend-gates.log`；biome 排除调整后的连续复验 |
| `pnpm lint`（连续两次，#1/#2） | 0 / 0（各 Checked 23 files） | 同上；无 fixes |
| `pnpm exec biome lint --verbose .` / `biome format --verbose .` | 0 / 0（Checked 23 / 22 files） | 同上；verbose 文件清单证明 `src/` 与 `src-tauri` 配置仍被检查 |
| `pnpm typecheck` | 0 | Rust→TS 契约 `--check` 字节一致 + `tsc --noEmit`；`M0-002-frontend-gates.log` |
| `pnpm test` | 0；3 文件 **21/21** 通过 | `App.test.tsx` 12（加载/新建保存/冲突/校验错误/流式预览/取消/失败与非2xx/历史正文/语言主题/重试/非桌面/契约不符）、`client.test.ts` 5（全部 Command 参数键/返回值/ApiError 透传/Channel）、`workbench.test.ts` 4（事件 reducer/预览封顶/cancelling/工具） |
| `pnpm build` | 0；Vite built | 内含再次 typecheck；生产前端构建成功（并发 vite.config 额外产出 design 入口，见第 4 节） |
| `tsc --noEmit --listFiles` | 0 | `M0-002-frontend-gates.log` 末尾列出被检查的 M0-002 项目源文件 |
| `cargo fmt --check`（MSVC） | 0 | `docs/reviews/evidence/M0-002-rust-gates.log` |
| `cargo clippy --workspace --all-targets -- -D warnings`（MSVC） | 0 | 同上，零警告 |
| `cargo test --workspace`（MSVC） | 0；**55/55** 通过 | 同上：apix-core 24、apix-adapters lib 11 + integration 14（共 25）、apix-desktop 6；apix-test-server/doc tests 0。覆盖：契约 u64 溢出/时间/单 tag/转换/生成 TS、domain 校验/URL 合并/脱敏/预览有界 UTF-8、YAML 往返/格式拒绝/过期与并发冲突/原子写、SQLite WAL/迁移/分页/四状态/无正文列、Blob 区间/路径拒绝、HTTP 成功/POST/有序重复 Header/非2xx/传输失败/超时/分块慢流/无长度/二进制非法 UTF-8/2MiB 大正文/取消连接中与下载中/重复取消/脱敏/断连不丢历史、桌面 Command 契约测试 |
| `cargo check --workspace`（MSVC） | 0 | 同上 |
| 契约漂移负例 `target/debug/generate-contract.exe --check .box-agent-scratch/generated-drift.ts`（把 `PREVIEW_LIMIT_BYTES` 改为 123） | 1（预期） | 输出 `Rust/TS contract drift`；正例对仓库文件 exit 0；`docs/reviews/evidence/M0-002-contract-drift.log` |
| `pnpm tauri dev --config .box-agent-scratch/tauri.smoke.conf.json` | 长驻进程，smoke 后主动停止 | 真实 `target/debug/apix-desktop.exe` 启动日志 `M0-002-tauri-dev-1..4.log`；本地测试服务 `M0-002-test-server.log`；Vite 1421 `M0-002-vite-1421.log` |
| 桌面 smoke `m0-002-smoke.mjs save/verify/compact`（临时脚本，不在项目源码） | PASS：save 79 项、verify 55 项、compact 147 项；consoleErrors=[]、failedRequests=[] | `M0-002-smoke-save.json`、`M0-002-smoke-verify.json`、`M0-002-smoke-compact.json` 与配套截图 |
| 桌面 SQLite 删除后重启验证 / Headers 标签验证 | PASS / PASS；consoleErrors=[]、failedRequests=[] | `M0-002-smoke-sqlite-deleted.json`、`M0-002-smoke-headers.json` 及截图 |

开发过程中如实记录的失败与修复：早期 `cargo clippy` 发现 `map_or` 可简化、测试中 bool `assert_eq!`、`manual_range_contains`，已修复并复跑通过；一次 `cargo test --workspace` 因 `yaml_roundtrip...` 测试用 `read_dir` 首文件（顺序不稳定）失败，已改为按 `saved.id` 精确路径并复跑 55/55 通过；桌面 smoke 初版脚本有偏好选择器写错、echo JSON 转义字符串断言过严、保存等待误检查响应区 `.error-banner` 的问题，均只修正测试脚本后从对应阶段重跑，最终 PASS 记录覆盖最终脚本与最终应用；前端 `format:check`/`tsc` 初次失败源于并发未跟踪原型文件，按第 4 节排除后连续复验通过。未修改任何合理预期来迁就错误实现。

## 6. 桌面端实际验证

环境：Windows 11 + WebView2，MSVC 构建；真实 `target/debug/apix-desktop.exe`（`pnpm tauri dev` + 临时 CLI 配置将开发 URL 指向本任务启动的 `http://127.0.0.1:1421`，仓库配置仍为 1420）；本地测试服务 `127.0.0.1:8787`。驱动方式：CDP 附着该 WebView2 页面操作真实 DOM（不是浏览器视口模拟）。

| 操作 | 预期 | 实际 | 截图/日志 |
| --- | --- | --- | --- |
| 启动并打开默认工作区（1080×740 深色中文） | 显示集合/请求/空响应/已连接 | 侧栏 1 请求（示例 GET `/ok`）、历史空、状态“已连接/契约版本 2”、viewport 1080×740、无溢出 | `M0-002-save-initial-1080x740-zh.png`；`M0-002-smoke-save.json` initial |
| 新建请求：POST、URL `/echo?token=smoke-secret`、JSON Body `{"smoke":"save"}`、Header `Authorization: Bearer smoke-secret`、点击保存 | Dirty→Saved；请求出现在侧栏；YAML 写入 | 编辑器回显 POST/URL/JSON/Header；列表新增 POST 请求，Dirty=已保存；YAML 文件含 `formatVersion: 1`、id/revision/authorization/bodyKind json | `M0-002-save-saved-1080x740-zh.png`；`M0-002-workspace-yaml-snapshot.txt`；`M0-002-smoke-save.json`（79 检查 PASS） |
| 终止进程并重启 app，重新加载已保存请求 | 请求内容/方法/Header/Body 一致 | 重启后列表含 2 请求；点击保存请求加载 POST、Authorization、JSON Body 一致；无控制台/网络错误 | `M0-002-verify-reloaded-1080x740-zh.png`；`M0-002-tauri-dev-2.log`；`M0-002-smoke-verify.json` |
| 发送已保存 POST `/echo` | HTTP 200，显示状态码/耗时/大小/预览/Headers，历史成功 | 显示“已完成 状态码 200 耗时 19ms 大小 233 字节”；预览为 echo JSON（method POST、body 原文、authorization/content-type 回显）；历史新增成功记录 | `M0-002-verify-success-1080x740-zh.png`；`M0-002-smoke-verify.json` success |
| 切换响应 Headers 标签（另次独立启动验证 GET `/ok`） | 显示响应头列表 | 显示 `content-type: application/json`、`content-length: 40`、`connection: close`；摘要 200/52ms/40 字节；console/网络错误为空 | `M0-002-desktop-headers-1080x740-zh.png`；`M0-002-smoke-headers.json` |
| 修改 URL 为 `/status/404` 发送 | 已收到 HTTP 响应（非传输失败）并记为 HTTP 错误 | 响应“已完成 状态码 404 耗时 5ms 大小 10 字节”，预览 `status 404`；历史新增 `HTTP 错误` 条目 | `M0-002-smoke-verify.json` http-404（步骤详情含摘要） |
| 修改 URL 为 `http://127.0.0.1:1/closed` 发送 | 传输失败，历史 `transportFailed` | 响应失败并显示“网络传输失败 (CONNECT_FAILED)”；历史新增传输失败 2026ms/0 字节 | `M0-002-smoke-verify.json` transport-failure |
| 修改 URL 为 `/large?bytes=2097152` 发送并点击历史查看 | 预览封顶 65536 并提示截断；历史可分页读取正文 | 摘要“已完成 200 耗时 85ms 大小 2097152 字节”，预览长度 65536、截断提示；点击最新历史条目后显示“正文分页：已显示 65536/2097152 字节”，正文长度 65536 | `M0-002-verify-large-history-1080x740-zh.png`；`M0-002-smoke-verify.json` large-response/large-history |
| 修改 URL 为 `/stall-body` 发送，待出现部分正文后点击取消 | 下载中取消，保留部分预览，终态已取消 | 取消前显示 `partial-chunk`；取消后摘要“已取消 HTTP 200 耗时 44ms 大小 14 字节”，提示“执行已取消，保留已接收的部分”，历史新增 `已取消` | `M0-002-verify-cancelled-1080x740-zh.png`；`M0-002-smoke-verify.json` cancelled-download |
| 超时设置 150ms + URL `/slow?ms=2000` 发送 | 超时失败，历史传输失败 | 响应“失败 耗时 165ms 大小 0 字节”，错误“请求超时 (TIMEOUT)”；历史新增传输失败；随后恢复超时 30000 | `M0-002-smoke-verify.json` timeout（历史列表含 7 条四类状态） |
| 历史列表整体查看 | 四类终态可区分且可点击查看 | 7 条历史含成功/HTTP 错误/传输失败/取消，终态标签文本与颜色/边框语义共同区分 | `M0-002-verify-history-1080x740-zh.png`；`M0-002-smoke-verify.json` |
| 原生窗口调整到 800×600（Win32 客户区 1000×750 物理像素，DPR1.25）后中文布局检查 | 视口 800×600；无页面溢出/关键裁切/重叠；中文继续可用 | `innerWidth=800/innerHeight=600`；布局 147 项检查通过（含所有区域 within、顶栏/侧栏/内容/状态栏分离、请求/响应分离、请求控件不重叠、按钮/输入/偏好可见）；截图显示顶栏/侧栏（集合+历史滚动）/请求/响应/状态栏完整 | `M0-002-native-resize-800x600.txt`；`M0-002-compact-800x600-dark-zh.png`；`M0-002-smoke-compact.json` |
| 800×600 切换英文，保存（Dirty→Saved）、POST `/echo?compact=1` 成功、取消 `/stall-body`、点击历史查看部分正文 | 英文文案/流程正常、状态真实联动、布局无溢出 | 英文 `Saved`、`Completed Status 200`、echo body 正确、`Cancelled` 保留 `partial-chunk`、历史详情显示 `Cancelled` + `partial-chunk`；布局检查通过；无控制台/失败请求 | `M0-002-compact-800x600-dark-en.png`；`M0-002-smoke-compact.json`（147 检查 PASS） |
| 停止 app，仅删除 `.apix/apix.sqlite3*` 后重启 | 请求仍可加载；历史为空 | 2 条请求仍在；历史区域显示“暂无历史”；点击 POST 请求仍加载 URL/方法/Authorization Header | `M0-002-smoke-sqlite-deleted.json`；`M0-002-sqlite-deleted-reload-zh.png`；`M0-002-tauri-dev-3.log` |
| 终止 app/测试服务/Vite 并确认端口释放 | 不残留本任务进程 | `8787/1421/9333` 无 LISTEN，无 `apix-desktop`/`apix-test-server` 进程；未触碰并发会话的 1420 Vite | 命令输出记录（会话内），各日志已保存 |

注：桌面 smoke 在 `%APPDATA%\dev.apix.desktop\workspace` 留下了测试工作区（示例请求与被删除历史后的 2 个请求，其中含测试字面量 `Bearer smoke-secret`，仅用于本地测试，不是真实密钥）；证据文件已保存在仓库，测试工作区目录可安全删除。`M0-002-tauri-dev-4.log` 中曾等待 Cargo 构建锁（并发会话的 GNU cargo 进程），随后正常启动；非项目错误。

## 7. 数据与安全检查

- **SQLite 删除后的结果**：真实桌面删除 `.apix/apix.sqlite3*` 并重启后，YAML 请求主数据完整可读，历史为空（B1/第 6 节）；自动化测试同样通过 Application 层验证。删除的仅是 `.apix` 下 SQLite 文件，Blob 与 YAML 未触碰。
- **大正文是否进入 SQLite/无界 IPC**：SQLite `executions` 表无正文列；2 MiB 测试中断言 `db+wal+shm` 总体积 `< 1 MiB`、Blob 文件 2097152 字节且分页读取重建一致；IPC 只发送 ≤16384 字节的 Preview 事件（总预览 ≤65536 字节）与小型 Progress/元数据事件，终态只含大小/耗时/标志；React 预览状态封顶 65536；桌面大响应预览/历史首页均为 65536。请求草稿/请求体目前作为编辑器字符串在内存中存在（M0 未做请求体流式上传），响应侧满足有界流式。
- **日志与历史脱敏**：历史摘要 URL 去 userinfo、敏感 query 值替换 `[REDACTED]`，敏感 Header（Authorization/Cookie/Set-Cookie/api-key/token/password/secret 等）值替换 `[REDACTED]`；集成测试直接读取 SQLite 文件/WAL 字节确认不含 `top-secret-value`/`secret-token`/`secret-cookie`；传输错误只保存固定脱敏消息/错误码；桌面日志未打印请求/响应正文或密钥。**注意**：工作区 YAML 作为用户主数据按原样保存请求 Header/URL（测试工作区含字面量测试 Header），Keychain/SecretRef 不在 M0 范围；历史与日志不保存该明文值。
- **任意文件/网络访问风险**：
  - 前端只有 8 个固定命名 Command；无 SQL、无任意路径、无通用文件读写、无 fs/http/sql/shell 插件权限；工作区根固定在 app-data/workspace；请求/执行/历史 ID 均校验安全字符并以此构造路径或参数化 SQL；Blob ref 校验 `executions/exec-*.bin` 禁止路径穿越（有单测）。
  - HTTP 执行是产品设计能力，只能由 `request_execute` 携带经 domain 校验的 http/https 绝对 URL 草稿触发，经统一策略/快照进入 reqwest；M0 未屏蔽 loopback/私网地址（API 调试器需测试本地服务，测试服务的 127.0.0.1 即为此用途），这是已登记的预期能力边界；无代理配置、无任意方法绕过 UI 限制（模型允许合法大写方法，UI 仅 GET/POST）。
  - 事件/错误不含密钥；`ChannelSink` 发送失败忽略不泄露错误。CSP 仍限制本地源/IPC/开发 HMR；临时 smoke 配置只改开发端口并用于 `.box-agent-scratch`，不改变发布配置。
  - 风险登记：如果将来暴露到不可信内容（如导入集合的脚本/变量），需在 v0.3 沙箱/权限门禁前处理；当前脚本仅保留文本且 Hook 禁用。

## 8. 未完成项与风险

- **未完成（明确不在 M0-002 范围或未实现）**：
  - v0.1 其余功能：全部 Body 类型（urlencoded/multipart/二进制上传）、变量体系/环境、认证继承/Keychain、多工作区 UI、完整集合树/拖拽/搜索、所有 HTTP 方法 UI、代理/重定向/压缩配置、导入导出、OpenAPI、Mock、断言、Runner、脚本、MCP、Agent。
  - 平台/交付：macOS/Linux 构建运行与 IPC、MSI/NSIS 安装包、自动更新/签名、跨平台 TLS 实测（HTTPS 握手未验证）。
  - 桌面未单独操作：真实 UI 过期 revision 冲突（由 Rust 冲突/并发测试 + 前端 jsdom 冲突测试覆盖）；浅色主题 M0-002 桌面截图（M0-001 已验证，本轮沿用深/浅 token 未改，但未重截）；中文/英文之外的本地化。
- **临时实现**：
  - 默认工作区固定 `%APPDATA%/dev.apix.desktop/workspace`、单集合；示例请求指向本地 8787 `/ok`。
  - `apix-test-server` 与 `.box-agent-scratch` 中的 smoke 脚本/临时 Tauri 配置为测试基础设施，不属于产品功能；工作区 A 字母图标仍为 M0-001 临时图标。
  - i18n 覆盖 UI 标签，但后端字段校验消息为英文（UI 显示字段名+英文原因）。
  - UI 历史正文只读第一页 64KiB（后端支持任意 offset/length，桌面大响应历史提示已显示/总字节；没有“加载下一页”按钮）。
- **已知缺陷/风险（未发现阻断性缺陷）**：
  - 新请求保存先写请求文件再更新 `collection.yaml`；若第二步磁盘失败会留下未被 collection 索引的请求 YAML（文件本身有效，可手动恢复/后续清理）；无写入失败注入测试。
  - 历史 SQLite 在终态才插入；若历史插入失败，终态事件会被替换为 `STORAGE_ERROR` 失败事件且该次记录缺失（未做故障注入测试）。
  - 进程内取消注册表与保存互斥锁只在单进程有效；多进程同时打开/保存同一工作区没有 OS 文件锁，可能竞争（已由 R-003/R-可重建约束登记；未来需 file lock/单实例）。
  - UI 断连/重连：后台继续执行并最终落历史，但无事件重放、无运行中执行重新附着实时 Channel；断连期间的中间事件不可恢复，只能从历史看终态与正文（`docs/ipc-events.md` 第 6 节）。
  - reqwest 适配器同步模型：SQLite 调用在异步方法中持 `std::sync::Mutex<Connection>` 同步执行，文件 YAML 读写也同步执行，可能短暂阻塞 tokio worker；M0 小数据/短操作可接受，后续大数据量需 `spawn_blocking`/异步连接池。
  - HTTP 传输细节：自动跟随最多 5 次重定向；未启用 gzip/brotli 自动解压（按原始字节保存/预览，若服务返回压缩正文会存压缩字节）；未单独设置连接阶段超时（总超时覆盖）；HeaderMap 发送可能重排不同 Header 的相对线顺序（模型/YAML/快照顺序保留，重复 Header 值在本地测试中均保留且按追加顺序回显）；错误消息脱敏后不保留底层细节，排障需复现。
  - 文件加载只校验 formatVersion/id/结构与部分格式；手改 YAML 中不合法 URL/Header/JSON body 会在打开时加载、执行/保存时由 domain 校验拒绝（不会静默改写）。
  - 桌面 smoke 测试工作区遗留在 app-data 目录，且 `vite.config.ts`/未跟踪原型由并发会话产生；交付评审时请以 git diff/文件清单区分本任务变更（本任务未改 `vite.config.ts`、`src/design-concepts/`、`src/design-main.tsx`、`design-demos/`、`output/`）。
- **性能与跨平台未验证项**：
  - 仅测试本地 HTTP 127.0.0.1 最大 2 MiB 响应；未测 HTTPS/TLS 证书、DNS/慢 DNS、公网高延迟/带宽、代理、IPv6、超大（>2 MiB / 流式持续长时间）响应与并发多执行、多标签；未做内存占用基准或 tokio worker 阻塞测量。
  - 仅 Windows 11 + MSVC + WebView2 + DPI 1.25（1080×740/800×600 物理 1350×925/1000×750）实测；macOS/Linux、其他 DPI、系统深色/浅色跟随、安装包、签名/更新未验证。

## 9. 自我结论

**自我结论：通过（开发自检；最终以总监评审为准）**。

依据：

- B1–B7、B10 均有实现代码、聚焦自动化测试与运行证据：YAML 原子写/冲突/重载/SQLite 删除保留主数据；u64 字符串溢出负例、单 tag 事件、UTC 时间校验与 Domain/DTO 显式转换全部落地并有测试；统一应用层执行、流式有界预览与区间读取、真实取消与清理、SQLite WAL/迁移/分页/四类状态/Blob 一致/脱敏/大正文有界均有断言与日志；有参 Command 均有 Rust+前端契约测试。
- B8 通过真实 Tauri 桌面 WebView2 完成保存→重启重载→成功/非2xx/传输失败/大响应历史/取消/超时→历史与 Headers 查看，并在 1080×740 中文与原生 800×600 中文/英文复验布局（79+55+147 项 smoke 检查及额外 SQLite 删除/Headers 检查全 PASS，无关键控制台错误或失败请求）；未回退 M0-001 最小权限/门禁/800×600 布局结论。
- B9 全部命令真实退出状态、测试计数、桌面步骤、截图与日志已保存；未覆盖平台/场景在第 8 节明确登记。
- 已披露环境偏差：并发未跟踪原型导致对 `biome.json`/`tsconfig.json` 做出仅针对这两个原型路径的排除（未关闭规则、未排除应用源码，连续复验+verbose+`tsc --listFiles` 证明应用仍被检查）；桌面 smoke 使用临时 CLI 配置改开发端口至 1421 以避开并发会话占用的 1420，仓库配置未改。这两点不改变架构/权限/门禁范围，但请总监评审确认是否接受该环境处置。

## 10. 建议下一步

- 请总监按 B1–B10 与证据复核 M0-002；确认是否接受 `src/design-concepts`/`src/design-main.tsx` 的最小门禁排除与 smoke 端口临时覆盖，并在后续任务中由原型所属工作清理该未跟踪代码后移除排除。
- M0-003 建议聚焦：真实冲突桌面交互与写入失败/崩溃恢复测试、UI 历史正文分页、UI 断连重连事件补发/状态查询设计、多进程文件锁与单实例策略、HTTPS 实测与该机 macOS/Linux 构建验证；在进入 v0.1 前补齐跨平台与本机状态目录清理策略。

（任务结束，等待总监评审；未进入 M0-003 或 v0.1 新功能。）
