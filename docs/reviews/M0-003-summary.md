# M0-003 开发总结

## 1. 任务与基线

- 任务：M0-003「M0 收口加固与总验收」（`docs/prompts/M0-003-hardening-and-acceptance.md`，含 2026-12-21 晚追加的「视觉基线约束」补充）。
- 前置验收状态与基线 commit：
  - M0-001（含 M0-001-R1）accepted，基线 `f660c88`。
  - M0-002 与 M0-002-R1 accepted（`docs/reviews/M0-002-R1-review.md`），验收基线 `799f681`（`feat: establish accepted M0-002 workspace and execution baseline`）。
  - 本任务开始时 HEAD 为 `c694cd9`（仅是在 `799f681` 之后追加 `64956fc`、`c694cd9` 两个交接文档记录提交，未 push）。
  - 工作区包含他人未提交改动（`docs/HANDOFF.md`、`docs/governance/02-product-ui-baseline.md`、`docs/governance/04-roadmap-and-status.md`、`docs/governance/README.md`、`docs/governance/05-visual-style-baseline.md`、`docs/governance/assets/`、`docs/prompts/M0-003-hardening-and-acceptance.md`、`vite.config.ts`、未跟踪的 `design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`.workbuddy/`），本任务一律未修改、未覆盖、未纳入自己的成果。未提交、未推送、未 rebase/reset/clean、未改 Git 配置。
- 执行时间：2026-12-21（Windows 11，证据时间戳 21:51–22:06 +08:00）。
- 与提示词的偏差/补充声明：
  1. **无功能性偏差**。冻结契约保持：IPC 版本 `"2"`、`formatVersion: 1`、不新增 Command、不改 DTO 字段形状与事件 tagged union；只新增 `WORKSPACE_LOCKED` / `TLS_ERROR` 两个错误码常量。
  2. `TLS_ERROR` 固定消息取 `TLS handshake failed`（提示词只约束不得泄露；契约测试逐项断言不包含证书链/内部错误串/URL query/Header/Cookie）。
  3. 新增 `crates/apix-test-server/testdata/` 仓库内**测试专用** TLS 夹具（CA/leaf/固定测试 key + README；`O=APIX TEST ONLY`、SAN `DNS:localhost, IP:127.0.0.1`、EKU `serverAuth`、有效期 100 年 2026-12-21 至 2126-11-27）。这是正式测试资源，不是临时脚本；生产信任库与运行时配置不引用它。
  4. **视觉基线补充**：本轮未改动 `src/styles.css`，未新增任何 CSS 规则、裸色值、裸字号、裸圆角或裸阴影。TLS 错误横幅、冲突确认框与焦点样式全部复用既有旧 CSS 类（`.notice`、`.error-banner`、`.warn-banner`、`.outline-button`、`.small-button` 与全局 `:focus-visible`），`conflict-*` 仅作行为/测试钩子类。因 `src/styles.css` 整体尚未接入 05 的 `--apix-*` Token（全量迁移归 M0-004），这些本轮触达的可见元素未 Token 化，**列为 M0-004 待迁移项**；本轮截图与布局断言沿用旧视觉口径，**待 M0-004 迁移后重摄并重算断言**。未引入 48px 活动栏、未改原生 `<select>`、未改请求/响应分屏结构。
  5. 真实桌面证据使用深色主题（默认）；浅色主题只由 jsdom 切换测试覆盖，未在 M0-003 重拍浅色桌面截图（第 9 节如实登记）。
  6. 观察到既有行为：冲突确认重载后字段与磁盘为新 URL，但左侧工作区请求列表摘要仍显示保存前 URL 文本（`conflict` smoke：字段已是 `http://127.0.0.1:8789/external`，列表项仍为 `GET http://127.0.0.1:8787/ok`）。这不是 M0-003 引入的行为，不在本轮扩围修复，登记为已知限制（第 9 节）。
  7. 为生成/整理门禁证据，交付前重建过 `.box-agent-scratch/m003/` 批处理脚本并在完成后再次删除；最终磁盘不存在 `.box-agent-scratch/`（第 10 节）。
  8. 本机全局 gitignore 忽略 `*.log`，因此 `docs/reviews/evidence/M0-003-*.log` 在磁盘存在但不出现在 `git status`；提交基线时需 `git add -f`（与 M0-002 证据一致）。`pnpm format:check`（`biome format .`）会检查证据 JSON，生成 smoke JSON 后需先 `pnpm exec biome format --write docs/reviews/evidence/M0-003-smoke-*.json`（仅排版），未新增任何 biome 排除项。

## 2. 验收逐项结果

### 目标 A（A1/A2）

#### A1 跨进程 OS 文件锁 — 完成

- 实现：
  - `.apix/workspace.lock`：`FileWorkspaceRepository::lock()` 先取进程内 `Mutex<()>`（同进程串行），再对锁文件执行 OS 级排他文件锁 `std::fs::File::try_lock()`；`LOCK_POLL_INTERVAL = 10ms` 轮询；`DEFAULT_LOCK_TIMEOUT = 2s`，`with_lock_timeout(Duration)` 可注入测试超时，`lock_timeout()` 可读回。
  - guard 为 `WorkspaceLockGuard<'a> { _process: MutexGuard<'a, ()>, _file: fs::File }`；drop 关闭句柄释放锁，进程正常退出、崩溃或被杀时由 OS 自动释放；不依赖 pid 文件，无陈旧锁判定逻辑。
  - `open`（含初始化与恢复）与 `save_request` 全流程在 `prepare_workspace()` 持锁下执行；只读 `load_request` 不加锁（依赖同目录原子替换保证读到完整旧/新文件），规则已写入 `docs/workspace-format.md` §5。
  - 超时返回 `AppError::workspace_locked()` → `WORKSPACE_LOCKED`（`retryable=true`，固定消息 `Workspace is locked by another process`，不携带路径或凭据），且不写任何文件。
  - `.apix/` 无法创建、锁文件无法打开或加锁出错返回 `STORAGE_ERROR`（固定消息 `Failed to create workspace state directory` / `Failed to open workspace lock file` / `Failed to lock workspace`），不降级为无锁写。
- 测试：
  - `crates/apix-adapters/tests/workspace_multiprocess.rs`（真实两个 OS 进程；`workspace_lock_helper_process` 是 `#[ignore]` 辅助入口，仅由测试用 `--ignored --exact` 在子进程调用）：
    - `default_lock_timeout_is_two_seconds_and_overridable`
    - `held_lock_in_another_os_process_blocks_save_without_touching_files`（进程 2 保存超时 `WORKSPACE_LOCKED`，请求文件/collection 字节不变、无新增文件/恢复记录；只读 `load_request` 仍成功）
    - `killed_lock_holder_releases_os_lock_automatically`（持有者正常退出与被强杀两种，锁均由 OS 释放，进程 2 可再次获取并保存）
    - `two_os_processes_saving_same_base_revision_yield_exactly_one_winner`（连续 3 轮，每轮恰好一个成功、另一个 `SAVE_CONFLICT`；最终文件为合法 YAML、等于胜者内容、`open` 正常、无 `.tmp`/恢复记录、旧 revision 重试仍冲突）
  - `crates/apix-adapters/src/workspace.rs`：`os_file_lock_conflict_returns_workspace_locked_without_writing`、`uncreatable_or_unlockable_state_directory_fails_without_unlocked_fallback`；既有 `concurrent_saves_with_same_base_revision_allow_exactly_one_winner` 保留。
- 证据：`docs/reviews/evidence/M0-003-rust-gates.log`（`workspace_multiprocess`: 4 passed; 0 failed; 1 ignored，ignored 为辅助入口而非跳过断言）；`docs/workspace-format.md` §5。

#### A2 多文件写入失败与中断恢复 — 完成

- 实现：
  - 恢复记录 `.apix/pending-tx.json`（`RECOVERY_RECORD_FILE`，`version: 1`，`kind: "createRequest" | "initWorkspace"`，camelCase 且 `deny_unknown_fields`；`requestId` 必须 `req-` 安全 ID；`createRequest` 必须且只能带 `collectionId`，`initWorkspace` 必须且只能带 `workspaceId`）。开始多文件写入前原子写入，提交或回滚成功后删除；仅在事务进行中存在。
  - `prepare_workspace()` 固定顺序（持锁）：`cleanup_workspace_temp_files()` → `recover_pending_transaction()` → `ensure_initialized()`。
  - 新建请求（`createRequest`）：写记录 → 写 `collections/<collectionId>/requests/<requestId>.yaml` → 更新 `collection.yaml` 的 `requestIds`（**提交点**）→ 删记录。请求写入失败或 collection 写入失败：返回 `STORAGE_ERROR`，尽力删本次请求文件并删记录（回滚成功，不留孤儿/悬空引用）；删除失败则保留记录，下次 `open` 确定性回滚。崩溃恢复：collection 已引用且请求有效 → 已提交，仅删记录；collection 已引用但请求缺失/损坏 → 从 `requestIds` 移除悬空引用并原子写回、清理请求文件与记录；collection 未引用 → 删孤儿请求（失败则 `STORAGE_ERROR` 并保留记录重试）；collection 缺失/不可读 → 尽力删本次请求并清记录，随后正常加载路径暴露底层错误。
  - 首次初始化（`initWorkspace`）：写记录 → 写 seed 请求 → 写 `collection.yaml` → 写 `apix.yaml`（**提交点**）→ 删记录。任一步失败：返回 `STORAGE_ERROR`，尽力回滚 seed 请求与 `collection.yaml`（清理空目录）；回滚成功删记录（下次 `open` 干净重建），回滚失败保留记录。崩溃恢复：`apix.yaml` 存在 → 初始化已提交，只删陈旧记录、不重写任何 YAML；`apix.yaml` 缺失 → 用记录中的 `requestId`/`workspaceId` 确定性完成初始化（有效 seed 复用，补写 collection 与 apix.yaml，删记录），任一步失败保留记录供下次重试。半完成初始化不会表现为引用缺失请求或加载失败。
  - 损坏/不可信恢复记录（坏 JSON、版本不符、未知字段、字段缺失/冲突、非法 ID）：返回 `STORAGE_ERROR`（固定消息 `Workspace recovery record is invalid`），不触碰任何 YAML、不删除记录，`open`/`save_request` 显式失败，不静默覆盖用户数据。
  - 陈旧临时文件：`is_app_temp_file_name` 严格匹配 `.<base>.<32 位小写十六进制>.tmp`（`base` 非空、长度 ≤255、仅 ASCII 字母数字与 `.` `-` `_`）；`cleanup_workspace_temp_files()` 持工作区锁递归清理工作区根下匹配文件，不跟随符号链接、不匹配目录、不删不匹配的用户文件（`notes.tmp`、`.hidden.tmp`、`.foo.tmp`、大写 hex、`.tmp.txt` 等永不删除）。`is_app_blob_file_name` 匹配 `exec-<安全 ID>.bin` 供 B2 使用。
- 测试（`crates/apix-adapters/src/workspace.rs`，18 项 = 既有 6 项全部保留 + 新增 12 项）：
  - 既有保留：`creates_workspace_with_collection_and_request_and_reopens_identically`、`yaml_roundtrip_preserves_duplicates_disabled_rows_order_body_and_hooks`、`stale_base_revision_is_rejected_without_overwriting_file`、`unsupported_format_version_and_missing_request_fail_clearly`、`save_rejects_missing_base_revision_and_path_traversal_ids`、`concurrent_saves_with_same_base_revision_allow_exactly_one_winner`。
  - 新增：`app_temp_and_blob_name_patterns_are_strict`、`stale_tmp_cleanup_only_removes_app_pattern_files`、`create_request_write_failures_roll_back_without_orphans_or_journal`、`interrupted_create_request_is_rolled_back_deterministically_on_open`、`committed_create_recovers_and_repairs_dangling_references`、`rollback_failure_keeps_recovery_record_and_retries_on_next_open`、`corrupt_or_untrusted_recovery_record_fails_explicitly_without_touching_yaml`、`initialization_failure_rolls_back_and_rebuilds_cleanly_at_each_step`、`interrupted_initialization_completes_deterministically_on_next_open`、`stale_init_record_with_committed_workspace_is_cleared_without_rewriting`（另 2 项见 A1）。
- 证据：`M0-003-rust-gates.log`（`apix-adapters` lib 23 passed）；`docs/workspace-format.md` §5、§6。

### 目标 B（B1/B2/B3/B4）

#### B1 Blob / 历史写入故障注入与不变量 — 完成

- 实现：
  - 端口新增 `BlobStore::remove(&self, blob_ref)`（`crates/apix-core/src/ports.rs`）；`FileBlobStore::remove` 做路径校验后删除文件，不存在视为成功。
  - `crates/apix-core/src/application.rs` 统一存储失败语义：Blob 创建/流中 `write_chunk`/`finish` 失败或取消、超时路径上 `finish` 失败 → 清理注册表引用与 writer、尽力 `blobs.remove` 本次半成品、唯一终态 `failed`（`code=STORAGE_ERROR`、`retryable=true`，固定消息），终态事件与结果 `body_size_bytes=0`、`blob_ref=None`；若历史写入成功，历史状态为失败、`blobRef=null`、`bodySizeBytes=0`，`execution_read_body` 返回 `BODY_NOT_AVAILABLE`；历史 `insert` 失败 → 终态 `failed`/`STORAGE_ERROR`（`body_size_bytes=0`），SQLite 无该记录，SQLite 已无记录故 `request_cancel`/`execution_read_body` 对未知执行返回 `EXECUTION_NOT_FOUND`，已写完 Blob 留作孤儿由 B2 回收；绝不产生 `completed`，绝不出现指向不存在/不可读 Blob 的非空引用。
  - 取消/超时路径保留“已接收部分 Blob”的既有语义不变，回归测试保持通过。
- 测试（`crates/apix-adapters/tests/failure_injection.rs`，6 项）：
  - `blob_create_failure_has_single_failed_terminal_and_no_blob_reference`
  - `blob_write_chunk_failure_discards_partial_blob_and_records_failed`
  - `blob_finish_failure_discards_blob_and_records_failed`
  - `history_insert_failure_reports_failed_leaves_orphan_blob_and_no_history_row`
  - `real_file_blob_store_create_failure_when_target_path_is_a_directory`（真实文件适配器：目标 Blob 路径被目录占用）
  - `real_sqlite_insert_failure_via_trigger_leaves_no_row_and_orphan_blob`（真实 SQLite：`BEFORE INSERT` 触发器注入失败，未绕过生产代码路径）
- 回归：`integration.rs` 既有 14 项（大正文、预览上限、取消/超时、Blob 分页、历史脱敏等）全部保留通过。
- 证据：`M0-003-rust-gates.log`（`failure_injection` 6 passed；`integration` 15 passed）；`docs/workspace-format.md` §8。

#### B2 启动清理与并发安全 — 完成

- 实现：
  - 新增 `crates/apix-adapters/src/cleanup.rs`：`InstanceLock::try_acquire(state_root)` 非阻塞独占 `.apix/instance.lock`；`InstanceLockState::{NotAttempted, Acquired, Busy, Error}`；`CleanupReport { instance_lock, scanned_roots, removed_temp_files, removed_orphan_blobs, errors }`；`BlobReferenceIndex` trait（`SqliteHistoryRepository` 实现 `referenced_blob_refs()`：`SELECT DISTINCT blob_ref FROM executions WHERE blob_ref IS NOT NULL`）；`run_startup_cleanup(workspace_root, references)`。
  - 触发点：`compose_with_report(workspace_root)`（`crates/apix-adapters/src/lib.rs`）在打开 SQLite/Blob 之后调用一次启动清理，返回 `ComposedApplication { application, startup_report }`；`compose()` 是丢弃报告的薄包装；`src-tauri/src/lib.rs` 的 `setup` 改用 `compose_with_report`，把 `startup_report.errors` 逐条以 `apix startup cleanup: <message>` 写到 stderr（仅固定文案与文件名，不含凭据），清理失败永不阻止启动。
  - 实例锁随 `ApplicationDeps.lifecycle_guard`（`Option<Arc<dyn LifecycleGuard>>`）存入 `Application`，随应用生命周期持有；进程退出/崩溃由 OS 释放。拿不到锁（`Busy`）说明已有活动实例 → 跳过本次全部破坏性清理（不删任何文件），只读与正常执行不受影响；锁目录/打开/加锁出错（`Error`）→ 跳过清理并记入 `errors`，不 panic。
  - 持锁时清理：① 扫描根为工作区根；若工作区目录名为 `workspace`（桌面布局 `<app-data>/workspace`），额外扫描其父目录（app-data 级）；递归删除匹配本应用 `.tmp` 模式的文件，其余保留。② 仅检查 `.apix/blobs/executions/` 下匹配 `exec-<安全 ID>.bin` 的普通文件（跳过符号链接与不匹配文件），删除不在 SQLite 历史引用集合中的孤儿 Blob；**引用读取失败时一个 Blob 也不删**并记录错误。
  - 幂等、可重复执行（第二次报告 `removed_*` 为空）；单文件删除失败逐条记入 `errors`、不中断启动。历史保留策略、按时间清理旧历史、清理 UI 不在本任务范围，登记为 v0.1 项（`docs/workspace-format.md` §7）。
- 测试（`crates/apix-adapters/tests/startup_cleanup.rs`，6 项）：
  - `startup_cleanup_removes_stale_temps_and_unreferenced_blobs_but_keeps_referenced_ones`
  - `busy_instance_lock_skips_destructive_cleanup_but_normal_work_continues`
  - `lock_directory_failure_is_reported_without_panicking_or_deleting`
  - `unavailable_history_references_leave_all_blobs_untouched`
  - `orphan_blobs_are_cleaned_after_sqlite_deleted_and_workspace_yaml_is_untouched`
  - `undeletable_stale_temp_is_reported_without_blocking_startup`（仅 Windows：`share_mode(0)` 阻止删除陈旧 `.tmp`，验证清理失败仅记录不阻断启动，下次启动补删成功）
- 证据：`M0-003-rust-gates.log`（`startup_cleanup` 6 passed）；`docs/workspace-format.md` §7。

#### B3 HTTPS/TLS 本地实测与证书错误体验 — 完成

- 实现：
  - 测试服务：`apix-test-server` 新增 `bind_tls`（仅接受 loopback 字面地址，非 loopback 被拒绝并有测试）与 `main.rs` 的 `--tls` 开关（仍绑定 `127.0.0.1:<port>`）；TLS 夹具位于 `crates/apix-test-server/testdata/`（`test-only-ca.{pem,der}`、`test-only-server.{pem,der}`、`test-only-server-key.pk8`、`README.md`），标注 `O=APIX TEST ONLY`，SAN 覆盖 `DNS:localhost, IP:127.0.0.1`，有效期 100 年，固定测试 key，非任何真实密钥。
  - 传输适配器（`crates/apix-adapters/src/http.rs`）：`ReqwestTransport::new()` 使用生产默认 webpki 信任库、`no_proxy()`、限 5 次重定向；仅测试构造器 seam `ReqwestTransport::with_test_root_certificate_der(der)` 通过 `add_root_certificate` 追加测试根 CA，生产代码只调用 `new()`，无环境变量/CLI/UI/配置可关闭校验或指定任意 CA。
  - 错误分类顺序由 `map_error` 固定：`is_timeout()` → `TIMEOUT`；`contains_tls_error()` → `TLS_ERROR`（固定消息 `TLS handshake failed`、`retryable=false`）；`is_connect()` → `CONNECT_FAILED`；其余 → `TRANSPORT_ERROR`。`contains_tls_error` 递归（深度上限 32）检查 `get_ref()`/`source()` 链中的 `rustls::Error`（含被 `std::io::Error` 包裹的 tokio-rustls 错误），只看类型不读取/暴露错误文本。
  - UI：`src/i18n.ts` 新增 `tlsFailed`（中：“TLS 证书校验失败，未建立安全连接。”／英：“TLS certificate verification failed; no secure connection was established.”）、`tlsFailedShort`（“TLS 错误”/“TLS error”）、`workspaceLocked`（中：“工作区被其他进程占用，请稍后重试。”／英：“Workspace is locked by another process; try again shortly.”）。`src/App.tsx` 中 `errorText` 将 `TLS_ERROR` 映射为 `tlsFailed`、`WORKSPACE_LOCKED` 映射为 `workspaceLocked`，不再落入通用“网络传输失败”；执行失败横幅显示 TLS 原因与 `(TLS_ERROR)`；响应摘要 chip 与历史列表 chip 在 `errorCode=TLS_ERROR` 时显示 `tlsFailedShort`；打开无正文的失败历史记录时展示错误原因横幅（`({errorCode})`）与空正文提示，不显示为成功。
- 测试：
  - `crates/apix-adapters/tests/tls_transport.rs`（4 项，全部只访问 loopback，无公网）：`tls_server_rejects_non_loopback_bind_addresses`、`untrusted_tls_certificate_fails_with_sanitized_tls_error`（默认客户端请求自签 TLS 服务 → `TLS_ERROR`、消息/事件/历史无证书细节/内部串/query 凭据；预览与正文为空；历史 `failed` 且 `errorCode=TLS_ERROR`）、`test_root_ca_seam_enables_https_streaming_and_paged_body_reads`（注入测试根 CA 对同一本地 TLS 服务完成 HTTPS 请求，流式持久化正文、分页可读、历史正常）、`https_connection_refused_and_timeout_are_not_tls_errors`（回归：普通拒绝仍 `CONNECT_FAILED`、超时仍 `TIMEOUT`）。
  - 前端 `src/App.test.tsx`：`shows a distinguishable TLS failure message and TLS chips instead of a generic network failure`（中英文 TLS 文案/TLS_ERROR 标识/摘要 chip/历史 chip/无正文历史详情，不显示通用网络失败或成功）、`shows a localized workspace-locked save failure`（`WORKSPACE_LOCKED` 中英文文案）。
  - 真实桌面：`tls` smoke 24 项检查 PASS（第 7 节）。
- 证据：`M0-003-rust-gates.log`（`tls_transport` 4 passed）；`M0-003-frontend-gates.log`（37 passed）；`M0-003-smoke-tls.json`；`M0-003-tls-failure-zh.png`、`M0-003-tls-history-detail-zh.png`、`M0-003-tls-history-detail-en.png`。

#### B4 UI 断连语义 — 完成

- 实现/确认：`ChannelSink` 发送失败被忽略，不取消后台任务；不新增 IPC、事件缓冲、sleep 或轮询重连。
- 测试：
  - `crates/apix-adapters/tests/integration.rs::disconnected_ui_sink_does_not_cancel_execution_or_lose_history`（既有保留：全程 sink 断开仍成功落历史与 Blob）。
  - 新增 `crates/apix-adapters/tests/integration.rs::mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob`（首个事件后 UI 通道断开，大正文继续执行完成：历史 `success`、`bodySizeBytes = 200000`、Blob 可按区间读取）。
- 文档：`docs/ipc-events.md` §6 冻结语义——执行在 Rust 后端运行，`Channel` 发送失败不会取消执行；WebView 重载后执行继续运行、事件不重放、终态以 SQLite 历史为唯一权威、正文经 `execution_read_body` 分页读取；运行中不自动重新附着、不查询“运行中执行”状态，该执行结束后历史与正文才出现；恢复实时重连/运行中状态查询登记为后续（v0.1）风险。
- 证据：`M0-003-rust-gates.log`（`integration` 15 passed）；`docs/ipc-events.md` §6。

### 目标 C（C1 第 1–6 项逐条；C2）

#### C1-1 取证不含敏感参数 — 完成

- 新 smoke 的种子 URL、外部改写 URL、TLS URL 均无敏感参数：`http://127.0.0.1:8787/ok`、`http://127.0.0.1:8789/ok` → `http://127.0.0.1:8789/external`、`https://127.0.0.1:9443/ok`；不使用任何 `token=`/`key=`/`secret=`/Authorization 字面量。
- smoke 脚本写证据前强制脱敏断言：每张截图写入前断言 `document.body.innerText`，写 JSON 前断言整个序列化文本；命中“敏感 query 非 `[REDACTED]` 值”、“`Bearer <非 [REDACTED]>`”、“`Authorization:` 字面量”即判失败（允许 `[REDACTED]`）；每条断言标签与结果记入 `redaction.checks`。最终三份 JSON：`tls` 8 条、`conflict` 10 条、`compact` 9 条脱敏检查全部通过，校验脚本扫描 `patternHits=[]`。
- 历史 M0-002/R1 证据：9 张仍可见合成测试字面量的截图已**原地像素级脱敏**（仅用同背景色覆盖敏感子串并绘制 `[REDACTED]`，其余像素与全部检查项不变；含 `?token=smoke-secret` 后缀、`Bearer smoke-secret` 请求头值与预览文本）：`M0-002-save-saved-1080x740-zh.png`、`M0-002-verify-reloaded-1080x740-zh.png`、`M0-002-verify-success-1080x740-zh.png`、`M0-002-verify-cancelled-1080x740-zh.png`、`M0-002-verify-history-1080x740-zh.png`、`M0-002-verify-large-history-1080x740-zh.png`、`M0-002-sqlite-deleted-reload-zh.png`、`M0-002-R1-hang-headers-cancelled-1080x740-zh.png`、`M0-002-R1-stall-body-cancelled-1080x740-zh.png`。对应 8 份历史 JSON 早已为 `[REDACTED]`，重新扫描敏感模式 0 命中。
- 历史/日志脱敏仍由独立 Rust 测试 `integration.rs::history_pagination_validation_and_redaction_hold_end_to_end` 持续证明。
- 证据：`M0-003-smoke-{tls,conflict,compact}.json` 的 `redaction` 字段；新 `.log`/`.txt` 敏感模式扫描 0 命中；`docs/development.md`「证据脱敏与 smoke 隔离（R1）」C1-1 收口条目。

#### C1-2 冲突确认框键盘可访问 — 完成

- 实现（`src/App.tsx`）：确认框 `role="alertdialog"`、`aria-modal="true"`、`aria-label={t('conflictConfirmPrompt')}`；打开时 `useEffect` 聚焦安全选项“保留草稿（取消重新加载）”按钮；`handleConflictDialogKeyDown` 对 `Tab`/`Shift+Tab` 在“保留草稿”与“确认重新加载（丢弃草稿）”两个按钮间循环（`preventDefault`，焦点不逃出对话框）；`Escape`（对话框 `onKeyDown` 与 `document` keydown 监听）等同保留草稿并关闭；关闭（保留草稿或确认重载）后焦点回到“重新加载最新版本”触发按钮；未改变“确认前不调用 `request_load`、不丢草稿、不改磁盘”的既有行为。
- 测试：
  - jsdom：`src/App.test.tsx::opens the conflict confirmation on the safe option, traps focus, and restores focus on close`。
  - 真实桌面：`conflict` smoke（45 项 PASS）——外部改写磁盘 YAML 制造 `SAVE_CONFLICT` 后，断言初始焦点在 `.conflict-keep-button`、`aria-modal="true"` 与中文标签正确；通过 CDP `Input.dispatchKeyEvent` 发送真实 `Escape`，断言对话框关闭、焦点回到 `.conflict-reload-button`、草稿 URL 保留、仍 Dirty、保存冲突横幅保留、磁盘字节不变；再次打开后真实 Tab/Shift+Tab 焦点轨迹 `keep → confirm → keep → Shift+Tab confirm → Shift+Tab keep` 且 `inDialog` 恒 true；点击确认重载后字段变为磁盘的 `/external`、横幅消失、磁盘不变。结构化日志 `save-rejected`、`conflict-escape-kept-draft`、`confirmed-reload`、`smoke-complete` 记入 JSON。
- 证据：`M0-003-smoke-conflict.json`；`M0-003-conflict-rejected-zh.png`、`M0-003-conflict-dialog-zh.png`、`M0-003-conflict-kept-zh.png`、`M0-003-conflict-reloaded-zh.png`。

#### C1-3 过期保存错误按上下文过滤 — 完成

- 实现（`src/App.tsx` `handleSave`）：捕获 `contextAtStart = draftContextRef.current`；`catch` 首行 `if (draftContextRef.current !== contextAtStart) return;`——保存 A 期间切到 B 后 A 失败不显示错误横幅/字段错误到 B（`finally` 仍复位 `savingRef`/`saving`）。
- 测试：`src/App.test.tsx::does not surface a stale save failure on a request selected while the save was pending`。
- 证据：`M0-003-frontend-gates.log`（`App.test.tsx` 22 passed）。

#### C1-4 `cancelling` 瞬态如实披露 — 完成

- 保持既有规则：仅 `request_cancel` 真实返回 `requested`/`alreadyRequested` 才 `running → cancelling`；终态事件可直接把 `running`（或 `cancelling`）置为 `cancelled`；不伪造 `cancelling` 帧、不加 sleep；`alreadyFinished` 不伪造取消态。
- 测试：`src/workbench.test.ts`（9 项，全部保留）——`keeps cancelling phase on late preview events and reaches cancelled terminal`、`preserves a terminal reached before execute resolves and gates new sends until settled`、`records cancel intent without changing phase and only real cancel results move state`、`handles execute response before Started and Started before execute response` 等；`src/App.test.tsx`——`cancels a running execution and reflects the cancelled terminal state`、`queues a cancel requested before execute resolves and only transitions on real outcomes`、`keeps running on alreadyFinished cancel and follows the terminal event`。
- 文档：`docs/ipc-events.md` §9 与 `docs/development.md`「未关闭限制」继续注明真实桌面高速取消下可能观察不到 `cancelling` 中间帧（终态先到直接 `running → cancelled`）。
- 证据：`M0-003-frontend-gates.log`（`workbench.test.ts` 9 passed、`App.test.tsx` 22 passed）。

#### C1-5 过期工作区刷新守卫 — 完成

- 实现（`src/App.tsx` `loadInitialWorkspace`）：递增并记录 `seq = ++workspaceSeqRef.current`；`workspaceOpen()` 后、`await loadHistory(null, false)` 后、请求加载前均检查 `if (seq !== workspaceSeqRef.current) return;`；`catch` 仅在序号匹配时 `setWorkspaceError`；`finally` 中 `if (seq === workspaceSeqRef.current) setWorkspaceLoading(false)`——过期刷新不会提前清除新请求的 loading，也不会覆盖结果。`handleSave` 成功后的 `workspace_open` 列表刷新继续使用 `workspaceSeqRef` 序号守卫。
- 测试：`src/App.test.tsx::ignores a stale workspace refresh result and keeps loading until the latest refresh settles`。
- 证据：`M0-003-frontend-gates.log`（`App.test.tsx` 22 passed）；`docs/ipc-events.md` §9。

#### C1-6 临时脚本清理 — 完成

- 已删除 `.box-agent-scratch/` 全部 M0-002 旧会话遗留与 M0-003 新建临时产物，并删除目录本身；清单与核对见第 10 节。

#### C2 全量门禁、独立构建与真实桌面证据 — 完成

- C2-1 全量门禁：全部 EXIT=0，明细与旧测试保留证明见第 6 节；`docs/reviews/evidence/M0-003-frontend-gates.log`、`M0-003-rust-gates.log`、`M0-003-isolated-m0-build.log`。
- C2-1 `pnpm build:m0`：EXIT=0；`dist-m0/` 产物仅 `index.html`（767 B）、`assets/main-CBZbaBIN.css`（13 784 B）、`assets/main-B75ja-ch.js`（229 360 B），无 design 入口（`ONLY_EXPECTED_ARTIFACTS=True`、`EXTRA_UNEXPECTED_COUNT=0`）；复核后已删除 `dist-m0/`（日志记录 `DIST_M0_REMOVED_AFTER_VERIFICATION=True`）。
- C2-2 真实桌面：三种模式均 PASS（tls 24 项、conflict 45 项、compact 196 项），结构化日志/脱敏截图/JSON 见第 7 节；全部存档于 `docs/reviews/evidence/M0-003-*`。
- C2-3 文档更新：`docs/workspace-format.md`（目录布局 `.apix/`、§5 OS 锁/保存并发、§6 事务与恢复/临时文件、§7 启动清理与并发边界、§8 故障注入不变量）；`docs/ipc-events.md`（§6 断连/重连冻结语义、§7 安全与错误、§9 M0-003 错误码/启动清理/TLS 文案/冲突框键盘/过期守卫/cancelling 披露）；`docs/development.md`（测试布局与当前限制、已关闭的 M0-002 限制、未关闭限制、证据脱敏 C1-1 收口、M0-003 测试入口与真实桌面 smoke 复现/证据/清理说明、视觉基线提示）。
- C2-4 M0 总验收对照：见第 3 节；未验证项与限制见第 9 节。

## 3. M0 总验收对照

### `docs/governance/00-project-charter.md` §5 M0 成功标准逐条

1. **新环境可按文档启动桌面开发模式** — 满足（Windows 11 实测，文档：`docs/development.md`）。
   - 本机实际启动 `pnpm tauri dev --config <临时隔离配置>` 生成并运行真实 `target/debug/apix-desktop.exe`（日志 `M0-003-tauri-dev.log`），完成三模式真实 WebView2 smoke；`pnpm format:check`/`lint`/`typecheck`/`typecheck:m0`/`test`/`build:m0` 与 Rust 四门禁全绿。
   - 局限：仅 Windows 11 + WebView2 实测；macOS/Linux 未验证（见第 9 节）。本机 shell 的 `INCLUDE`/`LIB` 为空，需按 `docs/development.md` 注入 MSVC/SDK 路径；Node 当前为 v22.23.4（满足 `engines`，与 M0-002 记录环境不同，已注明）。
2. **工作区文件是集合与请求的权威来源，重启后数据不丢失** — 满足。
   - 既有测试保留：`workspace_save_reload_and_sqlite_deletion_do_not_lose_primary_data`、`yaml_roundtrip_preserves_duplicates_disabled_rows_order_body_and_hooks`、`creates_workspace_with_collection_and_request_and_reopens_identically`。
   - M0-003 新增证明：OS 锁不写半成品、`pending-tx.json` 崩溃恢复（`interrupted_create_request_is_rolled_back_deterministically_on_open`、`committed_create_recovers_and_repairs_dangling_references`、`interrupted_initialization_completes_deterministically_on_next_open`、`stale_init_record_with_committed_workspace_is_cleared_without_rewriting`）、启动清理不触碰 YAML（`orphan_blobs_are_cleaned_after_sqlite_deleted_and_workspace_yaml_is_untouched`）。
3. **Rust 内核不依赖 Tauri，React 不直接访问数据库或网络** — 满足。
   - `crates/apix-core` 无 Tauri/reqwest/rusqlite 依赖（本任务未向其新增依赖；新增的 `rustls`/`tokio-rustls` 只在 `apix-adapters` 与 `apix-test-server`）；依赖方向仍为 `React UI → src/contract/client.ts → src-tauri Commands → apix_core::application::Application → domain + execution + ports → apix_adapters`。
   - 前端仅经 typed client 调用既有 7 个 Command，未新增 Command/权限/CSP 变更；jsdom 测试 `marks browser-only preview as non-desktop and never invokes IPC` 保留；`cargo check --workspace` 与 `clippy -D warnings` 通过。
4. **请求可执行、可取消，响应正文不通过无界 IPC 全量推送** — 满足。
   - 既有 `large_response_has_bounded_preview_events_and_paged_blob_reads`（2 MiB 正文、预览总量恰 65536 字节、单事件 ≤16384、分页重建一致、SQLite 体积不随正文增长）保留通过；取消/超时相关测试全部保留通过；B1 故障注入证明存储失败不产生 `completed`/不产生不可读 Blob 引用；B3 证明 HTTPS 流式持久化与分页读取；IPC 事件仍只含 `text_delta` 有界预览、进度合并与终态。
5. **测试、类型检查、构建和桌面端 smoke test 有真实记录** — 满足。
   - 门禁命令、退出码与测试计数见第 6 节及三份门禁日志；真实桌面步骤、预期/实际、截图/JSON/日志路径见第 7 节（`M0-003-*` 21 个证据文件 + 本总结）。

### `docs/governance/02-product-ui-baseline.md` §7 UI 验收证据逐条

1. **页面不是空白，无控制台关键错误** — 满足。真实桌面 smoke 在重载后断言 `isTauri===true`、标题/关键区域存在并可交互；三份 JSON 记录 `consoleErrors=[]`、`failedRequests=[]`，截图显示完整工作台（非空白）。
2. **核心流程真实可操作，不是截图摆拍或静态 Mock** — 满足。通过 CDP 驱动真实 Tauri WebView2 页面：填写 URL、点击发送（真实请求本地 TLS 服务 9443）、外部改写磁盘 YAML 触发真实 `SAVE_CONFLICT`、用真实键盘事件操作确认框、点击“新建请求”等；断言磁盘 YAML 字节（冲突拒绝/保留草稿时不变、确认重载后为外部内容）与历史/SQLite 状态一致；`target.nativeTauriWebView=true`、`target.url=http://127.0.0.1:1423/`。
3. **按钮、输入、标签、状态与内核数据一致** — 满足。`tls`：执行 phase `failed`、摘要 chip/横幅/历史 chip/历史详情均 `TLS_ERROR` 文案、大小 `0 字节`、无预览与正文；`conflict`：保存拒绝后横幅为 `保存冲突`、草稿 URL 保留、`未保存`、无字段错误、无对话框；确认后字段等于磁盘 `/external`、`已保存`、横幅消失；`compact`：请求/历史数量与页面状态读取自真实 DOM/状态。
4. **关键窗口尺寸下无裁切、重叠、不可达操作** — 满足（旧视觉口径，待 M0-004 重摄/重算）。默认窗口尺寸（1080×740 CSS，DPR 1.25）下 tls/conflict 截图正常；原生调整真实窗口客户区至 800×600 CSS（物理 1000×750，`M0-003-native-resize-800x600.txt`）后 `compact` smoke 196 项检查通过：中英文（`请求工作台`/`Request workbench`、TLS 历史详情、空白新请求）各区域均在视口内、可见且有尺寸、无溢出（`overflow` 全 false）、无元素被裁切（`clipped={}`）、关键区域互不重叠且操作区位于标题区内。
5. **深浅主题如在范围内，分别检查** — 部分验证。M0 保留主题切换功能并已由 jsdom 测试 `switches language and theme without breaking controls` 覆盖；M0-003 真实桌面证据全部在深色主题（默认）下采集，**未在真实桌面重拍浅色主题截图**，如实登记为未验证项（将在 M0-004 双主题证据重拍时补齐）。
6. **保存后重启、取消、失败等本轮相关状态有实际结果** — 满足。本轮相关状态：TLS 证书失败（执行失败 + 历史失败详情，中英文）；保存冲突（拒绝、确认框、Escape 保留草稿、确认重载）；800×600 中英文布局回归；M0-002/R1 已留证的保存/重启/取消/超时/大正文证据继续保留（本轮未回退相关功能与测试）。

### 如实登记的未验证项

macOS/Linux 实机（未编译/未运行/未留证）；安装包与自动更新；运行中事件重放/运行中状态查询；历史保留策略与按时间清理、清理 UI；多标签、变量、环境、认证、Keychain、Import/Export；OpenAPI、Mock、断言、Runner、脚本执行、MCP、Agent、云同步；浅色主题真实桌面截图；多实例共享同一 app-data 的并发 SQLite/历史写入；Unix 平台的 OS 文件锁与启动清理行为（实现使用 `std` 跨平台 API，但仅在 Windows 11 实机验证，`undeletable_stale_temp_is_reported_without_blocking_startup` 为 Windows 专用用例）。

## 4. 文件变更

| 文件 | 变更 | 原因 |
| --- | --- | --- |
| `Cargo.toml` | 修改：workspace 依赖新增 `rustls = "=0.23.49"`（`default-features=false`，`ring`/`std`/`tls12`/`logging`）、`tokio-rustls = "=0.26.6"`（`ring`/`tls12`/`logging`） | 错误链中按类型识别 `rustls::Error`，以及测试服务 TLS |
| `Cargo.lock` | 修改（仅 4 行依赖关系行：`apix-adapters` +`rustls`、`apix-test-server` +`rustls`/`tokio-rustls`、`rustls 0.23.49` +`log`） | 锁定依赖；未新增下载的包版本（原已作为 reqwest 传递依赖存在） |
| `crates/apix-adapters/Cargo.toml` | 修改：+`rustls.workspace` | `http.rs` 类型匹配 `rustls::Error` |
| `crates/apix-test-server/Cargo.toml` | 修改：+`rustls.workspace`、`tokio-rustls.workspace` | 本地 loopback TLS 测试服务 |
| `crates/apix-core/src/domain.rs` | 修改：`error_codes::WORKSPACE_LOCKED`/`TLS_ERROR` + `AppError::workspace_locked()`/`tls_failed()`（固定消息，`retryable=true/false`） | 冻结契约允许的两个新错误码 |
| `crates/apix-core/src/contract.rs` | 修改：`WORKSPACE_LOCKED_ERROR_CODE`/`TLS_ERROR_CODE` 常量 + 契约测试 `workspace_locked_and_tls_error_codes_keep_frozen_api_error_shape` | 契约同步与防漂移（`generated.ts` 不含错误码常量，无需重新生成） |
| `crates/apix-core/src/ports.rs` | 修改：`BlobStore::remove`；`LifecycleGuard` trait；`ApplicationDeps.lifecycle_guard: Option<Arc<dyn LifecycleGuard>>` | B1 半成品清理；B2 实例锁存活到应用生命周期 |
| `crates/apix-core/src/application.rs` | 修改：存储阶段失败不变量（唯一 `failed`/`STORAGE_ERROR`、清理注册表与半成品 Blob、`finish` 在取消/超时路径失败转 `failed`、历史 `insert` 失败语义与孤儿 Blob、`body_size_bytes=0`） | B1 |
| `crates/apix-adapters/src/workspace.rs` | 修改（+1087/-…）：OS 锁与超时注入、`pending-tx.json` 恢复、初始化回滚/补全、严格 `.tmp` 清理、临时/Blob 文件名模式、18 项单测 | A1、A2 |
| `crates/apix-adapters/src/sqlite.rs` | 修改：`referenced_blob_refs()` 与 `BlobReferenceIndex` 实现 | B2 孤儿判定 |
| `crates/apix-adapters/src/blob.rs` | 修改：`BlobStore::remove` 实现（不存在视为成功、路径校验） | B1 |
| `crates/apix-adapters/src/http.rs` | 修改：`contains_tls_error`/`map_error` 顺序与固定 `TLS_ERROR` 消息；`with_test_root_certificate_der` 测试构造器 seam | B3 |
| `crates/apix-adapters/src/cleanup.rs` | 新增：`InstanceLock`、`InstanceLockState`、`CleanupReport`、`BlobReferenceIndex`、`run_startup_cleanup` | B2 |
| `crates/apix-adapters/src/lib.rs` | 修改：`pub mod cleanup`；`compose_with_report`、`ComposedApplication`、`compose` 包装；测试改用 `compose` | B2 组装与诊断报告 |
| `crates/apix-adapters/tests/failure_injection.rs` | 新增：6 项故障注入与不变量测试（含真实文件与 SQLite 触发器） | B1 |
| `crates/apix-adapters/tests/startup_cleanup.rs` | 新增：6 项启动清理/实例锁/幂等/失败不阻断测试 | B2 |
| `crates/apix-adapters/tests/tls_transport.rs` | 新增：4 项本地 TLS 分类/脱敏/测试根 CA/普通拒绝与超时回归 | B3 |
| `crates/apix-adapters/tests/workspace_multiprocess.rs` | 新增：4 项 + 1 个 `#[ignore]` 辅助入口（真实两 OS 进程锁竞争/超时/崩溃释放/同 revision 并发） | A1 |
| `crates/apix-adapters/tests/integration.rs` | 修改：15 项（既有 14 项保留，构造处补 `lifecycle_guard: None`；新增 `mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob`） | B4 |
| `crates/apix-test-server/src/lib.rs` | 修改：`bind_tls`（仅 loopback 字面地址）与内嵌测试夹具的 TLS 服务；`bind` 保留 | B3 |
| `crates/apix-test-server/src/main.rs` | 修改：`--tls` 开关 | B3 真实桌面 TLS 证据 |
| `crates/apix-test-server/testdata/*` | 新增 6 文件：`README.md`、`test-only-ca.{pem,der}`、`test-only-server.{pem,der}`、`test-only-server-key.pk8` | 正式测试专用 TLS 夹具（非真实密钥、非临时脚本） |
| `src-tauri/src/lib.rs` | 修改：`setup` 使用 `compose_with_report`，`startup_report.errors` 逐条 `eprintln!("apix startup cleanup: {error}")`；测试 `temp_app` 改用 `compose` | B2 触发点与失败只记录不阻断 |
| `src/App.tsx` | 修改：TLS/`WORKSPACE_LOCKED` 文案映射；响应摘要/历史 chip 与失败历史详情横幅；冲突确认框 `role="alertdialog"`/初始焦点/焦点陷阱/Escape/焦点归还；`handleSave` 过期失败按 `draftContextRef` 过滤；`loadInitialWorkspace` 对 `workspaceSeqRef` 守卫 `finally`/后续步骤 | B3 UI、C1-2、C1-3、C1-5 |
| `src/i18n.ts` | 修改：新增 `tlsFailed`、`tlsFailedShort`、`workspaceLocked`（中/英） | B3 UI 文案 |
| `src/App.test.tsx` | 修改：17 → 22 项（新增 5 项：冲突框键盘、过期保存失败、过期工作区刷新、TLS 文案/TLS chip、`WORKSPACE_LOCKED` 文案） | C1-2/3/5、B3 |
| `docs/workspace-format.md` | 修改：`.apix/` 布局、§5 OS 锁与并发、§6 事务恢复与 `.tmp`、§7 启动清理与并发边界、§8 B1 不变量 | C2-3 |
| `docs/ipc-events.md` | 修改：§6 断连/重连冻结语义、§7 安全与错误、§9 M0-003 契约与 UI 行为；修正一处笔误（保存后的 `workspace_open` 刷新守卫） | C2-3 |
| `docs/development.md` | 修改：测试布局/当前限制、已关闭与未关闭限制、C1-1 脱敏收口、M0-003 测试入口与真实桌面 smoke 复现/证据/清理说明 | C2-3 |
| `docs/reviews/evidence/M0-002*.png`（9 张） | 修改：原地像素级脱敏合成测试字面量 | C1-1 |
| `docs/reviews/evidence/M0-003-*`（21 个） | 新增：4 份 compact PNG、4 份 conflict PNG、3 份 tls PNG、1 份 native-resize TXT、3 份 smoke JSON、3 份门禁日志、3 份运行日志（`.log` 被全局 gitignore 忽略，需 `git add -f`；其中 `M0-003-isolated-m0-build.log`、`M0-003-rust-gates.log`、`M0-003-frontend-gates.log` 为门禁日志） | C2 证据 |
| `docs/reviews/M0-003-summary.md` | 新增：本总结 | 交付物 |

未修改（他人未提交/既有，禁止触碰）：`docs/HANDOFF.md`、`docs/governance/02-product-ui-baseline.md`、`docs/governance/04-roadmap-and-status.md`、`docs/governance/README.md`、`docs/governance/05-visual-style-baseline.md`、`docs/governance/06-notification-toast-design.md`（本任务期间由他人新增的未跟踪文档）、`docs/governance/assets/`、`docs/prompts/M0-003-hardening-and-acceptance.md`、`vite.config.ts`、`design-demos/`、`output/`、`src/design-concepts/`、`src/design-main.tsx`、`docs/design-system/`、`.workbuddy/`；未修改 `src/styles.css`、`src/workbench.ts`、`src/contract/client.ts`、`src/contract/generated.ts`、`src-tauri/tauri.conf.json`、`src-tauri/capabilities/`、`src-tauri/permissions/`、`biome.json`、`tsconfig*.json`、`package.json`、`vite.m0.config.ts`；未触碰用户 `dev.apix.desktop` 工作区与 1420 端口。

## 5. 架构与契约

### 锁 / 恢复 / 清理规则与文件布局

```text
<workspace_root>/
  apix.yaml
  collections/<collectionId>/collection.yaml
  collections/<collectionId>/requests/<requestId>.yaml
  .apix/
    apix.sqlite3 (+ -wal/-shm)
    workspace.lock        # 跨进程写锁：进程内 Mutex + OS File::try_lock；2s 超时；崩溃由 OS 释放
    instance.lock         # app-data 级实例锁：非阻塞独占；随 Application 生命周期持有
    pending-tx.json       # {version:1, kind:"createRequest"|"initWorkspace", requestId, collectionId?|workspaceId?}
    blobs/executions/<executionId>.bin
```

- 锁：`open`/`save_request` 持锁；只读 `load_request` 不锁；`.apix/` 不可用返回 `STORAGE_ERROR` 不降级；超时返回 `WORKSPACE_LOCKED` 且不写文件。
- 恢复：`prepare_workspace()` 顺序 `cleanup_workspace_temp_files` → `recover_pending_transaction` → `ensure_initialized`。新建请求以 `collection.yaml` 引用为提交点；初始化以 `apix.yaml` 存在为提交点；损坏记录固定 `STORAGE_ERROR` 且不触碰 YAML、不删记录。详细规则见 `docs/workspace-format.md` §6。
- 临时文件：严格 `.<base>.<32 位小写 hex>.tmp`，`open` 持锁递归清理不跟随符号链接；启动清理（仅成功持有实例锁时）扫描工作区根（目录名 `workspace` 时含父目录）的陈旧 `.tmp`，并删除 `.apix/blobs/executions/` 下未被 SQLite 历史引用且匹配 `exec-<安全 ID>.bin` 的普通文件；引用不可读时不删任何 Blob；失败逐条记入 `CleanupReport.errors`，桌面宿主写 stderr，不阻断启动；幂等。
- 并发边界：实例锁忙 → 跳过全部破坏性启动清理；工作区级 `.tmp` 清理只受工作区写锁保护；孤儿 Blob 删除依赖单活动实例假设（多实例共享 app-data 的并发 SQLite 写不属于 M0 支持场景，已登记风险）。

### 新错误码与契约测试

- `WORKSPACE_LOCKED`：`retryable=true`，固定消息 `Workspace is locked by another process`，`details` 为空，不携带路径/凭据。
- `TLS_ERROR`：`retryable=false`，固定消息 `TLS handshake failed`，不泄露证书链、内部错误串、URL query、Header 或 Cookie。
- 常量位置：`domain::error_codes::{WORKSPACE_LOCKED, TLS_ERROR}`、`contract::{WORKSPACE_LOCKED_ERROR_CODE, TLS_ERROR_CODE}`；`contract.rs::workspace_locked_and_tls_error_codes_keep_frozen_api_error_shape` 断言五字段 `ApiError` 形状、code、message、retryable、details 为空，并断言 `generated.ts` 不含这两个错误码字符串（`generated.ts` 不承载错误码常量，未重新生成，`pnpm contract:check` EXIT=0）。
- 冻结面复核：`IPC_CONTRACT_VERSION="2"`、`WORKSPACE_FORMAT_VERSION=1`、Command 数量不变、DTO 字段与 ExecutionEvent tagged union 不变；前端 `src/contract/generated.ts`、`src/contract/client.ts` 未改动。

### 依赖新增与平台影响

- 新增：根 `Cargo.toml` 的 `rustls = "=0.23.49"`（`ring`/`std`/`tls12`/`logging`）、`tokio-rustls = "=0.26.6"`（`ring`/`tls12`/`logging`）；`apix-adapters` 用 `rustls`（只做类型识别），`apix-test-server` 用 `rustls`+`tokio-rustls`（TLS 服务）。`Cargo.lock` 仅依赖列表行变化，无新增包版本。
- 未新增 crate 实现文件锁：使用 Rust 1.96.1 标准库 `std::fs::File::try_lock()`（平台原语；Windows 已验证，Unix 未实机验证）。
- `apix-core` 依赖未变（不依赖 Tauri/reqwest/rusqlite/rustls 运行时）；Tauri 权限、Cargo 特性、CSP、窗口配置未变。测试 TLS 夹具是 loopback 之外的唯一新增静态测试资源。

### TLS 信任模型与测试 seam

- 生产：`ReqwestTransport::new()` 使用 reqwest `rustls-tls` 默认 webpki 信任库 + `no_proxy()` + 限 5 次重定向；证书校验始终开启，无任何环境变量、CLI、配置或 UI 可关闭校验或注入 CA。
- 测试：`ReqwestTransport::with_test_root_certificate_der(der)` 仅额外 `add_root_certificate` 追加一张 DER 测试根 CA（供 `tls_transport.rs` 成功路径使用）；`apix-test-server --tls` 仅 loopback 字面地址，读取 `testdata/` 中 `O=APIX TEST ONLY` 自签链；测试全程不访问公网。
- 错误分类：`map_error` 顺序固定 timeout → TLS（`contains_tls_error` 只按类型递归检查错误源链中的 `rustls::Error`，不读文本）→ connect → transport；`TLS_ERROR` 消息与历史/事件均为固定文案。
- UI 行为：`TLS_ERROR` 的中英文横幅/摘要 chip/历史 chip/历史失败详情（含 `(TLS_ERROR)` 标识与“该执行没有正文”）与普通网络失败可区分，不显示为成功；`WORKSPACE_LOCKED` 有中英文保存失败文案。

### 断连 / 重连语义

- `Channel` 发送失败或 UI 断开不取消后台执行；终态与正文仍写入历史与 Blob（`disconnected_ui_sink_does_not_cancel_execution_or_lose_history`、`mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob`）。
- M0 明确不实现运行中事件重放/事件缓冲/重连：WebView 重载后执行继续、事件不重放、终态以 SQLite 历史为权威、正文经 `execution_read_body` 分页读取；运行中重连与状态查询登记为 v0.1 风险。未新增 IPC Command、未用 sleep/轮询伪装重连。

## 6. 自动化验证

环境：Windows 11（DPI 120，DPR 1.25）；cargo 1.96.1 / rustc 1.96.1（`stable-x86_64-pc-windows-msvc`）；Node v22.23.4；pnpm 10.34.7；MSVC 14.44.35207 + Windows SDK 10.0.26100.0（本机 shell 的 `INCLUDE`/`LIB` 为空，门禁脚本按 `docs/development.md` 注入）。执行时间 2026-12-21 21:58–22:01 +08:00。

| 命令/测试 | 退出状态/结果 | 覆盖场景与证据 |
| --- | --- | --- |
| `pnpm format:check` | EXIT 0（`Checked 32 files. No fixes applied.`） | 格式门禁；`M0-003-frontend-gates.log` |
| `pnpm lint` | EXIT 0（`Checked 33 files. No fixes applied.`） | lint 门禁；同上 |
| `pnpm typecheck` | EXIT 0 | 前端严格 TS；同上 |
| `pnpm typecheck:m0` | EXIT 0 | 独立 M0 typecheck（含 `generate-contract --check`）；同上 |
| `pnpm contract:check` | EXIT 0 | 契约生成物无漂移；同上 |
| `pnpm test` | EXIT 0，3 files / 37 passed（`contract/client.test.ts` 6、`workbench.test.ts` 9、`App.test.tsx` 22，用时 5.07s） | 前端状态机、TLS/锁文案、冲突框键盘、过期保存/刷新守卫、cancelling 直接终态与中间态；`M0-003-frontend-gates.log` |
| `pnpm build:m0` | EXIT 0；`ONLY_EXPECTED_ARTIFACTS=True`，3 文件（`index.html` 767 B、`assets/main-CBZbaBIN.css` 13 784 B、`assets/main-B75ja-ch.js` 229 360 B），无 design 入口；复核后 `dist-m0/` 已删除 | 独立构建；`M0-003-isolated-m0-build.log` |
| `cargo +stable-x86_64-pc-windows-msvc fmt --all --check` | EXIT 0 | Rust 格式；`M0-003-rust-gates.log` |
| `cargo +… check --workspace` | EXIT 0（28.71s） | 编译检查；同上 |
| `cargo +… clippy --workspace --all-targets -- -D warnings` | EXIT 0（5.76s） | lint（零警告）；同上 |
| `cargo +… test --workspace` | EXIT 0（编译 34.62s）；**89 passed, 0 failed, 1 ignored** | 明细见下表与 `M0-003-rust-gates.log` |

Rust 测试明细（当前，总计 89 passed + 1 ignored）：

| 测试目标 | 数量 | 说明 |
| --- | ---: | --- |
| `apix-adapters` lib | 23 | `workspace::tests` 18（6 旧 + 12 新）、`sqlite::tests` 3、`blob::tests` 1（均既有）、`tests::compose…` 1（既有） |
| `apix-adapters` `tests/failure_injection.rs` | 6 | B1（新增） |
| `apix-adapters` `tests/integration.rs` | 15 | 既有 14 + B4 新增 1 |
| `apix-adapters` `tests/startup_cleanup.rs` | 6 | B2（新增） |
| `apix-adapters` `tests/tls_transport.rs` | 4 | B3（新增） |
| `apix-adapters` `tests/workspace_multiprocess.rs` | 4 passed + 1 ignored | A1（新增）；ignored 为 `#[ignore]` 子进程辅助入口 `workspace_lock_helper_process`，由测试以 `--ignored --exact` 调用，不是被跳过的断言 |
| `apix-core` lib | 25 | `contract.rs` 13（12 旧 + 1 新契约测试）、`domain.rs` 6、`execution.rs` 5、`application.rs` 1（均既有） |
| `apix-desktop` lib | 6 | 既有全部保留（Command 映射/参数校验） |
| `generate_contract`、`apix-desktop` main、`apix-test-server` lib/main、doc tests | 0 | 无测试用例 |

旧测试保留证明：

- 对 `workspace.rs`、`integration.rs`、`contract.rs`、`domain.rs`、`execution.rs`、`application.rs`、`src-tauri/src/lib.rs` 逐个比较 `git show HEAD:<file>`（`c694cd9`）与工作区的测试函数名：**移除数均为 0**；`workspace.rs` 测试属性 6 → 18，`integration.rs` 14 → 15，`contract.rs` 12 → 13；`domain.rs`/`execution.rs`/`application.rs`/`src-tauri/src/lib.rs` 数量不变。
- 前端：`App.test.tsx` 17 → 22（移除 0），`workbench.test.ts` 保持 9、`contract/client.test.ts` 保持 6（两文件未修改）。
- 汇总：Rust 旧 55 passed → 89 passed（+34：workspace +12、integration +1、contract +1、failure_injection +6、startup_cleanup +6、tls_transport +4、workspace_multiprocess +4；另 +1 ignored 辅助入口）；前端旧 32 → 37（+5）。
- 既有 `integration.rs` 测试仅做配合新端口字段的构造更新（`lifecycle_guard: None`），未删除或放宽任何断言；未为通过测试修改断言预期。

## 7. 真实桌面验证

隔离与环境：真实 `target/debug/apix-desktop.exe`（Tauri dev，临时配置仅覆盖 `identifier=dev.apix.desktop.m003smoke`、`devUrl=http://127.0.0.1:1423`、`devCsp`；仓库 `tauri.conf.json` 未改）；Vite `127.0.0.1:1423`（`--strictPort`，不使用 1420/1421/1422）；WebView2 附加 `--remote-debugging-port=9335`；TLS 服务 `target/debug/apix-test-server.exe --tls 9443`（loopback）；隔离工作区 `%APPDATA%\dev.apix.desktop.m003smoke\workspace`（全新初始化，seed `GET http://127.0.0.1:8787/ok`，无历史）；不读写用户 `dev.apix.desktop`。三模式依次在**同一干净隔离工作区**重跑并在结束后停止全部进程、删除隔离 app-data 目录。

| 操作 | 预期 | 实际 | 截图/日志 |
| --- | --- | --- | --- |
| 启动隔离桌面并重载页面 | 真实 WebView2 加载 `http://127.0.0.1:1423/`，非浏览器预览 | `target.nativeTauriWebView=true`、标题 `APIX · Workbench`、CDP 目标 `http://127.0.0.1:1423/`；三份 JSON `consoleErrors=[]`、`failedRequests=[]` | `M0-003-tauri-dev.log`（含 `Finished dev`/`Running apix-desktop.exe`）、`M0-003-vite-1423.log`、`M0-003-test-server-tls.log` |
| `tls` 模式：发送 `GET https://127.0.0.1:9443/ok`（默认客户端不信任测试 CA） | 终态 `failed`、`error.code=TLS_ERROR`；摘要 chip/横幅/历史均为 TLS 错误而非通用网络失败或成功；无预览/正文；中英文历史详情显示 TLS 原因 | 24 项检查 PASS：phase `failed`、摘要 chip `TLS 错误`（`status-failed`）、横幅含 `TLS 证书校验失败，未建立安全连接。` 与 `(TLS_ERROR)` 且不含 `网络传输失败`；无 `.response-body`、`bodyText=""`、`0 字节`；历史 chip `TLS 错误`（无 `成功`）；历史详情中/英文均显示 TLS 文案与空正文提示（英文横幅 `TLS certificate verification failed; no secure connection was established.`） | 截图 `M0-003-tls-failure-zh.png`、`M0-003-tls-history-detail-zh.png`、`M0-003-tls-history-detail-en.png`；JSON `M0-003-smoke-tls.json`（`structuredLog`: `execution-terminal`、`history-detail-zh`、`smoke-complete`） |
| `conflict` 模式：改草稿 URL 后外部改写磁盘 YAML 再保存；随后立即焦点/键盘/焦点陷阱；最后确认重载 | 保存失败显示冲突且不丢草稿；确认框初始焦点在“保留草稿”；Escape 保留草稿并归还焦点；Tab 循环不逃出；确认前磁盘不变，确认后加载最新版本 | 45 项检查 PASS：外部改 `revision`/`url` 后保存出现 `保存失败: 保存冲突…` 横幅 + 重载按钮，无字段错误、草稿保留 `http://127.0.0.1:8789/ok`、`未保存`、无对话框、磁盘字节不变；重载按钮打开 `role="alertdialog"`、`aria-modal="true"`、初始焦点 `conflict-keep-button`；真实 `Escape` 后对话框关闭、焦点回 `conflict-reload-button`、草稿与横幅保留、磁盘不变；再次打开后真实 Tab/Shift+Tab 轨迹 `keep→confirm→keep→confirm→keep` 且 `inDialog` 恒 true；确认后 URL 变为磁盘的 `/external`、`已保存`、横幅消失、单请求列表、磁盘不变 | 截图 `M0-003-conflict-rejected-zh.png`、`M0-003-conflict-dialog-zh.png`、`M0-003-conflict-kept-zh.png`、`M0-003-conflict-reloaded-zh.png`；JSON `M0-003-smoke-conflict.json`（`structuredLog`: `save-rejected`、`conflict-escape-kept-draft`、`confirmed-reload`、`smoke-complete`） |
| 原生调整窗口客户区至 800×600 CSS px | 物理客户区 1000×750（DPI 120、DPR 1.25） | hwnd 1052646、pid 1552、`beforeClientPhysical [1350,925]` → `afterClientPhysical [1000,750]`、`targetCss [800,600]` | `M0-003-native-resize-800x600.txt` |
| `compact` 模式：800×600 下中文工作台、中文 TLS 历史详情、英文 TLS 历史详情、英文新建空白请求 | 无溢出/裁切/重叠，关键操作可达，TLS 横幅与历史详情可读 | 196 项检查 PASS：`viewport [800,600]`、`isTauri=true`、`theme=dark`；各区域均在视口内可见有尺寸；`overflow` 全 false、`clipped={}`；区域互不重叠且操作区位于标题区内；中文标题 `请求工作台`、英文 `Request workbench`；TLS 历史详情横幅可见并含 TLS 文案 | 截图 `M0-003-compact-800x600-zh.png`、`M0-003-compact-800x600-zh-tls.png`、`M0-003-compact-800x600-en-tls.png`、`M0-003-compact-800x600-en.png`；JSON `M0-003-smoke-compact.json`（`structuredLog`: `smoke-complete`） |

证据脱敏结构：三份 JSON 均含 `redaction { appliedBeforeWrite, rule, patterns, checks[] }`，`redaction.checks` 分别为 8/10/9 条（含种子 URL 可见文本检查、每张截图写入前 `document.body.innerText` 断言与写入记录、序列化 JSON 断言），全部通过；校验脚本对三份 JSON 与新日志/文本扫描无敏感模式命中。

## 8. 安全与脱敏核查

- **证据无明文凭据/敏感 query**：新 smoke 仅使用无敏感参数的 loopback URL；每张截图写入前断言页面可见文本、写 JSON 前断言序列化文本，命中 `token/key/secret/password/auth/signature` 非 `[REDACTED]` 值、`Bearer` 非 `[REDACTED]` 或 `Authorization:` 字面量即失败；三份 JSON `patternHits=[]`、`redactionFailed=[]`；历史 8 份 JSON 扫描 0 命中，9 张历史 PNG 已原地像素级脱敏；新 `.log`/`.txt` 扫描 0 命中；启动清理错误日志仅固定文案与文件名。
- **TLS 无跳过校验/任意 CA 入口**：生产客户端仅 `ReqwestTransport::new()`（默认信任库）；测试根证书仅 `with_test_root_certificate_der` 构造器 seam（文档注明 TEST-ONLY，无环境变量/CLI/配置/UI 可达）；无 `danger_accept_invalid_certs` 等分支；`TLS_ERROR` 固定消息且测试断言消息/事件/历史不含证书细节、内部错误串、URL query、Header/Cookie；测试夹具 `O=APIX TEST ONLY`、固定非真实 key、附 README，生产配置不引用。
- **无任意路径/SQL/网络暴露给前端**：未新增 Tauri Command/权限/CSP 变更；前端只经 typed client 调既有 Command；启动清理、SQL 引用查询、文件删除均在 Rust 适配器内；无新增前端可调用的 FS/SQL/网络入口。
- **隔离**：真实桌面使用隔离标识符 `dev.apix.desktop.m003smoke`、临时配置、Vite 1423、CDP 9335、TLS 9443；未读写用户 `dev.apix.desktop`（清理后 `Test-Path C:\Users\baozi\AppData\Roaming\dev.apix.desktop` 仍为 True）；结束后确认 1420–1423、8787–8789、9334–9335、9443 无监听，无 `apix-desktop`/`apix-test-server`/相关 `node`/`msedgewebview2` 进程，隔离 app-data 目录已删除。
- **契约与边界**：IPC `"2"`、`formatVersion 1`、无新 Command/DTO/事件形状变化；仅新增两个错误码常量并有不泄露断言；未新增任何质量门禁排除项（`biome.json`/`tsconfig*.json` 未改）。

## 9. 未完成项、已知限制与风险

- **未验证平台/场景**：
  - macOS 与 Linux：未编译、未运行、未留证；`std::fs::File::try_lock` 与启动清理虽用跨平台 API 编写，但只在 Windows 11 验证；平台相关行为不宣称已支持。
  - 安装包/自动更新、三平台 CI/签名/发布：未做（明确不做）。
  - 运行中事件重放、重连、运行中执行状态查询：M0 明确不实现（`docs/ipc-events.md` §6，登记 v0.1 风险）。
  - 历史保留策略、按时间清理旧历史、清理 UI：登记 v0.1（`docs/workspace-format.md` §7）。
  - 多标签、变量、环境、认证、Keychain、导入导出、历史正文翻页 UI；OpenAPI、Mock、断言、Runner、脚本执行、MCP、Agent、云同步（明确不做）。
  - 浅色主题真实桌面截图：本轮仅在深色下留证；浅色仅 jsdom 切换测试覆盖。待 M0-004 全量视觉迁移时重拍双主题并重算断言。
  - 多实例共享同一 app-data 的并发 SQLite/历史写入：不属于 M0 支持场景；实例锁只保护启动清理并发，已登记风险（`docs/workspace-format.md` §7）。
- **临时实现/已知限制**：
  - 视觉基线补充：本轮新增 UI（TLS 横幅、冲突确认框/焦点样式）复用旧 CSS 类，未使用 05 `--apix-*` Token（`src/styles.css` 整体未迁移）；**列为 M0-004 待迁移项**，迁移后须重摄 M0-003/历史证据并按新 Token 重算断言。
  - `request_load` 刷新外部修改后的请求后，左侧工作区请求列表摘要仍显示旧 URL 文本（字段与磁盘已是新 URL）——M0-002 既有行为，本轮未扩围修复，记录为已知缺陷/风险。
  - `cancelling` 中间帧在高速取消/真实桌面可能观察不到（终态先到直接 `running → cancelled`），不伪造帧不加 sleep，已文档化。
  - 启动清理失败只写 stderr 诊断（无 UI 提示）；孤儿 Blob 判定依赖单活动实例假设；扫描规则为工作区根 + 目录名为 `workspace` 时的父目录。
  - Windows 专用用例 `undeletable_stale_temp_is_reported_without_blocking_startup` 在其他平台不适用。
- **环境/流程注意**：Node 为 v22.23.4（M0-002 记录 24.14.0）；本机 shell `INCLUDE`/`LIB` 需手工注入；`*.log` 被全局 gitignore 忽略，评审/提交需检查磁盘并用 `git add -f`；证据 JSON 需 `biome format` 后再跑 `pnpm format:check`；`.box-agent-scratch/` 已清空删除。

## 10. 临时脚本与残留清理

- **创建（均为临时，非产品源码/非正式测试）**：
  - `.box-agent-scratch/m003/m0-003-smoke.mjs`（641 行 CDP 驱动真实 WebView2 的 tls/conflict/compact 三模式脚本，含截图前/序列化前脱敏断言）；
  - 临时 Tauri 配置 `tauri.m003.conf.json`（identifier `dev.apix.desktop.m003smoke`、devUrl 1423、临时 CSP）；
  - 启动/门禁批处理与脚本：`run-vite-1423.bat`、`run-test-server-tls.bat`、`run-tauri-m003.bat`、`run-frontend-gates.bat`、`run-frontend-gates.ps1`、`run-rust-gates.bat`、`run-m0-build.bat`；
  - 调试/图片分析/脱敏/校验脚本：`debug-cdp.mjs`、`debug-expr.js`、`calc.py`、`calc2.py`、`calc3.py`、`calc4.py`、`crop.py`、`crop_grid.py`、`scan_text.py`、`redact_evidence.py`、`verify_evidence.py`，以及中间产物 `m003/crops/`（18 张裁剪/网格 PNG）、`m003/redacted/`（9 张脱敏后待核对 PNG）；
  - `.box-agent-scratch/m003-tls/`（早期用 OpenSSL 为本地 TLS 探测生成的临时 CA/leaf 材料，未作为仓库夹具）；
  - 隔离测试目录 `%APPDATA%\dev.apix.desktop.m003smoke`（清理时已不存在）与 `%LOCALAPPDATA%\dev.apix.desktop.m003smoke`（WebView2 用户数据，已删除）；
  - 构建中间产物 `dist-m0/`（每次验证后删除）；
  - 实际启动过的临时进程：`apix-desktop.exe`、其 WebView2 子进程、`tauri dev` 链（cmd/pnpm/node）、Vite 1423、`apix-test-server.exe --tls 9443`。
- **已清理**：
  - 整个 `.box-agent-scratch/` 目录已删除（`Test-Path` = False），包含上述全部 M0-003 临时文件，以及 M0-002/更早会话遗留：
    - 8 个十六进制会话目录（其中 `476753079f3e469db5c3afb882eada01/m0-001-desktop-smoke.mjs`、`9c286f3971bd4d4da608efa3876f7aa8/{cdp-size.mjs, m0-001-r1-smoke.mjs, resize-apix-window.py}`，其余为空目录）；
    - 根目录遗留 `m0-002-smoke.mjs`、`run-tauri-smoke.bat`、`run-vite-1421.bat`、`tauri.smoke.conf.json`、`build.log`、`build-test-server.log`、`clippy.log`、`generated-drift.ts`、`tsc-listfiles.txt`、`tauri1.pid`–`tauri4.pid`、`test-server.pid`、`test-server2.pid`、`vite.pid`、`vite2.pid`；
    - R1 阶段遗留的窗口调整脚本 `resize-apix-window-800x600.py`（按 C1-6 与交付清理规则一并在本轮删除；`docs/development.md` 中相关复现命令已改为等价的 Win32 `SetWindowPos` 说明，不再依赖该脚本）。
  - 隔离 app-data 目录（`...\Local\dev.apix.desktop.m003smoke` 已删除；`...\Roaming\dev.apix.desktop.m003smoke` 清理时不存在）与 `dist-m0/` 已删除。
  - 本轮所有进程已停止：当前 1420/1421/1422/1423/8787/8788/8789/9334/9335/9443 无监听，无命令行匹配 `apix-rust`/`m003smoke`/`apix-test-server` 的 `apix-desktop.exe`、`apix-test-server.exe`、`msedgewebview2.exe`、`node.exe` 进程。
  - 仓库根目录检查：无 `.box-agent-scratch/`、无 `dist-m0/`、无新增 `*.pid`/`*.bat`/`*.ps1`（`node_modules`/`target` 之外零命中）；未触碰用户 `dev.apix.desktop` 工作区（仍存在）与 `.workbuddy/`。
- **保留及原因**：
  - `crates/apix-test-server/testdata/`（6 文件）：正式测试专用 TLS 夹具与 README，供 `tls_transport.rs` 与真实桌面 TLS 证据长期使用，不是临时脚本/密钥。
  - `docs/reviews/evidence/M0-003-*`（21 个）与 9 张已脱敏的 `M0-002*.png`：验收证据（截图/JSON/日志/原生调整记录）；其中 `*.log` 被全局 gitignore 忽略，磁盘保留、提交时需 `git add -f`。
  - `docs/reviews/M0-003-summary.md`：本总结。
  - 他人未提交文件与目录（`design-demos/`、`output/`、`src/design-*`、`docs/design-system/`、`docs/governance/05-visual-style-baseline.md`、`docs/governance/assets/`、`.workbuddy/` 等）：非本任务产物，未动。

## 11. 自我结论

**通过（待总监复核）**。依据：目标 A（A1/A2）、B（B1–B4）、C1（6 项全部关闭）、C2（全量门禁、独立构建、真实桌面三模式证据、三份文档与 M0 总验收对照）均完成并有仓库内自动化测试与真实桌面证据支撑；冻结契约无破坏（IPC `"2"`、`formatVersion 1`、无新 Command/DTO/事件变化，仅新增两个错误码常量）；全量门禁全部 EXIT=0（前端 37 passed，Rust 89 passed + 1 ignored 辅助入口，旧测试零移除且数量逐项证明）；真实桌面 `tls` 24、`conflict` 45、`compact` 196 项检查全部 PASS；证据脱敏核查通过；临时脚本/进程/目录已清理；未提交、未推送。第 1、3、9 节如实声明的未验证项（macOS/Linux、安装包、事件重放/状态查询、历史保留清理、浅色桌面截图、视觉 Token 迁移归 M0-004、既有列表摘要刷新行为等）不宣称已支持或已解决。完成后停止，不进入 M0-004 / v0.1，等待总监复核。
