# APIX IPC 契约与执行事件（M0-002 / M0-003）

- 契约唯一来源：`crates/apix-core/src/contract.rs`
- 生成文件：`src/contract/generated.ts`（`pnpm contract:generate` 生成，`pnpm typecheck` 字节级 `--check` 防漂移）
- IPC 契约版本：`IPC_CONTRACT_VERSION = "2"`（M0-002 冻结修正后由 `1` 递增；M0-003 保持不变，不新增 Command）
- 工作区文件格式版本：`WORKSPACE_FORMAT_VERSION = 1`（与 IPC 版本独立，M0-003 保持不变）
- 前端唯一 IPC 入口：`src/contract/client.ts`（不暴露 SQL、任意路径、任意文件读写或通用网络代理）

## 1. 线格式冻结规则

| 规则 | 实现 | 测试 |
| --- | --- | --- |
| Rust `u64` 统一十进制字符串 | `contract::DecimalU64`：序列化为 `"18446744073709551615"`；反序列化只接受规范十进制字符串（仅 ASCII 数字、无正负号、无前导零，`"0"` 允许），`u64::MAX` 溢出拒绝；JSON 数字/浮点/null 拒绝 | `contract.rs::decimal_u64_*`、`src/workbench.test.ts`、桌面契约测试中 `sequence/durationMs/receivedBytes` 线格式断言 |
| 执行事件单一判别 tagged union | `contract::ExecutionEvent`：`#[serde(tag = "type")]` 的枚举；每个变体自带 `executionId/sequence/timestamp` envelope 与自身数据。已移除 `ExecutionEventType` 与 `ExecutionPayload.kind` 双判别，无 `payload`/`kind` 字段 | `contract.rs::execution_event_*`（往返、未知 tag、缺字段、错配 payload 拒绝）、生成 TS 仅含 `type` 联合 |
| 统一 UTC RFC 3339 时间 | 领域 `domain::Timestamp` 归一化为 UTC；契约 `contract::UtcTimestamp` 序列化为 `...Z`；反序列化用 `time` 的 RFC 3339 解析并在边界拒绝非法日期/缺时区/空串；API 输出前均经时间类型 | `domain.rs::timestamp_*`、`contract.rs::utc_timestamp_*` |
| Domain/DTO 显式转换 | `contract.rs` 中 `From<domain::*>` / `From<contract DTO>` 双向实现；领域模型不引入 serde/ts-rs/Tauri；Application 用例只接收/返回 domain 类型与端口；Tauri Command 仅做 DTO↔domain 映射与转发 | `contract.rs::explicit_contract_domain_conversions_*`、`domain_event_converts_to_wire_and_back`、桌面 Command 契约测试 |

`ApiError` 固定五字段：`code`、`message`、`retryable`、`fieldErrors[]`、`details`（无内容时为 `null`）；错误与详情默认不含密钥、正文或文件绝对路径。

M0-003 在 `domain::error_codes` 与 `contract` 常量中新增两个错误码（不改 `ApiError` 形状，不改事件 tagged union，`generated.ts` 不含错误码常量因而无漂移）：

| 错误码 | `retryable` | 固定 `message` | 出现位置 | 脱敏约束 |
| --- | --- | --- | --- | --- |
| `WORKSPACE_LOCKED` | `true` | `Workspace is locked by another process` | `workspace_open`、`request_save`（等待 OS 工作区锁超时，默认 2 秒） | 不携带路径、凭据或其他内部信息；超时时不写任何文件 |
| `TLS_ERROR` | `false` | `TLS handshake failed` | `request_execute` 的 `failed` 终态事件与历史 `errorMessage` | 不泄露证书链、底层错误串、URL query/凭据、Header、Cookie；任何运行时开关/环境变量/UI 均不可关闭证书校验 |

契约测试：`contract.rs::workspace_locked_and_tls_error_codes_keep_frozen_api_error_shape` 固定上述五字段形状、消息、`retryable` 与版本常量，并断言生成 TS 不含错误码常量。

## 2. Commands 映射（Rust 标识 snake_case ↔ JS 调用）

| 用例 | Rust Command | JS `invoke` 参数 | 返回 | 可预期错误码 |
| --- | --- | --- | --- | --- |
| 健康检查 | `health_check` | 无 | `HealthResponse` | — |
| 打开/初始化默认工作区 | `workspace_open` | 无 | `WorkspaceOpenResponse` | `WORKSPACE_LOCKED`、`STORAGE_ERROR`、`UNSUPPORTED_FORMAT` |
| 读取请求 | `request_load` | `{ params: { requestId } }` | `RequestDefinition` | `INVALID_INPUT`、`REQUEST_NOT_FOUND`、`UNSUPPORTED_FORMAT`（只读路径不加工作区锁） |
| 保存请求（乐观并发） | `request_save` | `{ params: { draft } }` | `RequestDefinition` | `INVALID_INPUT`、`SAVE_CONFLICT`、`REQUEST_NOT_FOUND`、`WORKSPACE_LOCKED`、`STORAGE_ERROR` |
| 执行请求（立即返回） | `request_execute` | `{ params: { draft }, onEvent: Channel<ExecutionEvent> }` | `ExecuteResponse { executionId }` | `INVALID_INPUT` |
| 取消执行 | `request_cancel` | `{ params: { executionId } }` | `CancelResponse` | `INVALID_INPUT`、`EXECUTION_NOT_FOUND` |
| 历史分页 | `history_list` | `{ params: { cursor, limit } }` | `HistoryPage` | `INVALID_INPUT`（游标或 limit 越界） |
| 读取正文区间 | `execution_read_body` | `{ params: { executionId, offset, length } }` | `BodySlice` | `INVALID_INPUT`、`EXECUTION_NOT_FOUND`、`BODY_NOT_AVAILABLE`、`RANGE_OUT_OF_BOUNDS` |

Tauri 参数键默认 camelCase（`on_event` → `onEvent`）。`request_cancel` 的 `outcome` 为 `requested` / `alreadyRequested` / `alreadyFinished`：运行中首次取消为 `requested`；已请求取消但尚未终态为 `alreadyRequested`；终态或已清理后为 `alreadyFinished`；未知 ID 返回 `EXECUTION_NOT_FOUND`。取消同时清理活动注册表条目。

所有新增有参 Command 均有 Rust 桌面端调用测试（参数、返回值结构、错误字段）和前端 `client.test.ts` 的参数键/返回值/错误透传测试，不仅依赖 `invoke<T>` 编译断言。权限位于 `src-tauri/permissions/health.toml` 与 `workspace.toml`，`capabilities/main.json` 只授予 `main` 窗口，不启用 fs/http/sql/shell 插件。

M0-003 启动清理与实例锁：桌面宿主 `setup` 通过 `compose_with_report(workspace_root)` 组合应用，组合期间调用一次 `run_startup_cleanup`（触发点、实例锁 `.apix/instance.lock` 与失败处理见 `docs/workspace-format.md` 第 7 节）。清理不新增任何 IPC Command/DTO；`CleanupReport` 不通过 IPC 暴露，桌面宿主把 `startup_report.errors` 逐条以 `apix startup cleanup: <message>` 写入 stderr，清理失败不阻止启动。运行中事件重放/重连查询未实现（见第 6 节）。

## 3. ExecutionEvent 事件流

统一管线：`Validate → Resolve → Policy → Snapshot → PreHook(disabled) → Transport → Stream/Persist → PostHook(disabled) → Result`。

`execute` 命令完成校验/快照/取消注册后立即返回 `executionId`，后续事件通过 Tauri `Channel` 推送。所有事件共享 envelope：

```json
{
  "executionId": "exec-...",
  "sequence": "1",
  "timestamp": "2026-12-21T00:00:00Z",
  "type": "started"
}
```

`sequence` 从 `"1"` 开始，每个事件严格 +1，十进制字符串；`timestamp` 为 UTC RFC 3339。`type` 是唯一判别字段：

| `type` | 附加数据 | 含义 |
| --- | --- | --- |
| `started` | — | 执行已进入管线并开始等待传输 |
| `responseMetadata` | `statusCode: number`，`headers: KeyValue[]` | 已收到响应头（含重复响应头，顺序为底层迭代顺序）；正文随后写 Blob |
| `progress` | `receivedBytes: string` | 合并后的累计已接收正文原始字节数 |
| `preview` | `text: string`，`truncated: boolean`，`invalidUtf8: boolean` | 有界预览文本增量；文本 UTF-8 字节数 ≤ `PREVIEW_EVENT_MAX_BYTES`；`truncated`/`invalidUtf8` 为当前已观察到的粘性状态 |
| `completed` | `statusCode`，`durationMs: string`，`bodySizeBytes: string`，`previewTruncated`，`previewInvalidUtf8` | HTTP 响应已完整读取（**包含 4xx/5xx**；非 2xx 不是传输失败） |
| `failed` | `error: ApiError`，`durationMs`，`bodySizeBytes`，`httpStatus: number \| null`，`previewTruncated`，`previewInvalidUtf8` | 传输前/中失败：`CONNECT_FAILED`、`TLS_ERROR`、`TRANSPORT_ERROR`、`TIMEOUT`、`STORAGE_ERROR` |
| `cancelled` | `durationMs`，`bodySizeBytes`，`httpStatus: number \| null`，`previewTruncated`，`previewInvalidUtf8` | 用户取消产生的真实终态；保留已接收部分正文与元数据 |

终态与历史状态：

- `completed` + 2xx → 历史 `success`；`completed` + 非 2xx → 历史 `httpError`（`httpStatus` 记录状态码）。
- `failed` → 历史 `transportFailed`（`errorCode` 如 `TIMEOUT`/`CONNECT_FAILED`/`TLS_ERROR`/`STORAGE_ERROR`）。
- `cancelled` → 历史 `cancelled`（`errorCode: CANCELLED`）。

TLS 失败（B3）与普通网络失败区分：

- 默认客户端（系统/webpki 信任库）对 HTTPS 服务执行证书校验；不可信/自签/过期/主机名不匹配等 TLS 握手或证书校验失败产生唯一终态 `failed`，`error.code = TLS_ERROR`、`retryable = false`、`message = "TLS handshake failed"`，`body_size_bytes = 0`；不产生 `responseMetadata`/`preview`/`completed`（仅 `started` + `failed` 两个事件）。
- 历史记录为 `transportFailed`、`errorCode = TLS_ERROR`、`blobRef = null`、`bodySizeBytes = 0`，`execution_read_body` 返回 `BODY_NOT_AVAILABLE`；不创建 Blob 文件。
- 事件、历史与错误消息不得包含证书细节、底层错误串（如 `UnknownIssuer`/`Unknown CA`）、URL query 值、Authorization/Cookie/Header 凭据（有本地 TLS 测试逐项断言）。
- 普通连接被拒/无法建立连接仍为 `CONNECT_FAILED`；请求超时（等待响应头或正文）仍为 `TIMEOUT`；其他传输错误仍为 `TRANSPORT_ERROR`。
- 仅通过测试/构造器 seam `ReqwestTransport::with_test_root_certificate_der` 注入测试根 CA 以访问本地自签 TLS 测试服务；生产 `ReqwestTransport::new()` 不改变默认信任库，不提供任何关闭证书校验的运行开关、环境变量或 UI 选项。测试服务 `apix-test-server` 的 TLS 模式只允许绑定 loopback 地址，使用 `crates/apix-test-server/testdata/` 中明确标注 `O=APIX TEST ONLY` 的测试证书夹具（非真实密钥）。

存储阶段失败不变量（B1）：

- Blob 创建失败、流中 `write_chunk` 失败、`finish` 失败（含取消/超时路径上的 `finish` 失败）或历史 `insert` 失败，均只产生唯一终态 `failed`（`code = STORAGE_ERROR`、`retryable = true`，固定脱敏消息），绝不产生 `completed`/`cancelled` 成功态；不存在指向缺失/不可读 Blob 的非空引用。
- Blob 阶段失败：清理活动注册表 `blobRef` 并尽力删除本次半成品 Blob；若历史写入成功，历史为 `transportFailed`、`errorCode = STORAGE_ERROR`、`blobRef = null`、`bodySizeBytes = 0`，`execution_read_body` 返回 `BODY_NOT_AVAILABLE`（消息 `Failed to persist response body`）。
- 历史 `insert` 失败：终态 `failed`（`STORAGE_ERROR`，`body_size_bytes = 0`，消息 `Failed to persist execution metadata`），SQLite 无该记录，`request_cancel`/`execution_read_body` 对未知执行返回 `EXECUTION_NOT_FOUND`；已完成的 Blob 保留为孤儿，由下次启动清理回收；UI/历史不会显示为成功。
- 取消/超时路径保留已接收部分 Blob 的既有语义不变（成功 `finish` 时照常记录 `cancelled` 与部分正文）。

预览与字节语义：

- 预览只保留正文**前 `PREVIEW_LIMIT_BYTES = 65536` 个原始字节**；超过后 `truncated=true`，不把完整正文放入事件或 React 状态。
- 预览增量按 UTF-8 字符边界增量解码，多字节字符跨网络分块时不会误报非法；非法 UTF-8 序列替换为 `U+FFFD` 并置 `invalidUtf8=true` / 终态 `previewInvalidUtf8=true`。
- 取消会停止后续读取并丢弃预览尾部未完成的多字节残片；已写 Blob 的部分保留。
- `durationMs` 为单调时钟毫秒；`bodySizeBytes` / `receivedBytes` 均为原始字节数（下载中取消/超时则为已持久化的部分字节数）；`httpStatus` 为 `null` 表示响应头尚未到达。
- 进度合并：累计新增 ≥ `PROGRESS_STEP_BYTES = 32768` 或距上次进度 ≥ `PROGRESS_INTERVAL_MS = 100ms` 时才发出 `progress`；小响应可能没有独立 progress 事件，终态仍带最终大小。

## 4. 正文区间读取

```ts
executionReadBody({ executionId, offset: "0", length: "65536" })
// -> { executionId, offset, returnedBytes, totalBytes, eof, utf8Valid, dataBase64 }
```

- `offset`/`length`/`returnedBytes`/`totalBytes` 均为十进制字符串（`DecimalU64`）。
- `length` 必须为 `1..=65536`（`BODY_PAGE_MAX_BYTES`），否则 `INVALID_INPUT`。
- `offset > totalBytes` 返回 `RANGE_OUT_OF_BOUNDS`；`offset == totalBytes` 返回空数据、`eof: true`。
- `dataBase64` 是所请求区间的**原始字节**（标准 Base64），不包含截断外的任何数据；`eof` 表示 `offset + returnedBytes >= totalBytes`。
- `utf8Valid` 只描述本次返回切片本身是否为合法 UTF-8：若分页边界恰好切开多字节字符，该页可能为 `false`，客户端按字节拼接后整体仍有效。预览文本/二进制提示使用各自的 `invalidUtf8` 标记。
- 读取只能通过 `executionId` 定位数据库/注册表中的 `blob_ref`；Blob 适配器校验 ref 必须是 `executions/exec-*.bin` 且无路径穿越。

## 5. 配置常量与上限

| 配置 | 值 | 位置 |
| --- | ---: | --- |
| 预览上限 | 65536 字节 | `domain::limits::PREVIEW_LIMIT_BYTES` / 生成 TS `PREVIEW_LIMIT_BYTES` |
| 单条预览事件文本上限 | 16384 字节 | `PREVIEW_EVENT_MAX_BYTES` |
| 正文分页上限 | 65536 字节 | `BODY_PAGE_MAX_BYTES` |
| 进度合并步长/间隔 | 32768 字节 / 100 ms | `PROGRESS_STEP_BYTES` / `PROGRESS_INTERVAL_MS` |
| 历史分页 | 默认 20，最大 50 | `DEFAULT_HISTORY_PAGE_SIZE` / `MAX_HISTORY_PAGE_SIZE` |
| 超时 | 默认 30000 ms，范围 1..300000 ms | `DEFAULT_TIMEOUT_MS` / `MIN_TIMEOUT_MS` / `MAX_TIMEOUT_MS` |
| URL / Header 行上限 | 8192 字节 / 256 行 | `MAX_URL_BYTES` / `MAX_HEADERS` |

测试证据：`crates/apix-adapters/tests/integration.rs::large_response_has_bounded_preview_events_and_paged_blob_reads` 断言预览总量恰为 65536、单事件 ≤16384、事件数有界、progress 数量有界、2 MiB 正文分页重建一致、SQLite 体积远小于正文；`chunked_close_delimited_and_invalid_utf8_binary_responses_stream_correctly` 覆盖二进制/非法 UTF-8 与分块/无长度响应。

## 6. UI 断连/重连行为（M0-003 冻结语义）

- 执行在 Rust 后端任务中运行；`Channel` 发送失败（WebView 刷新/重载、窗口关闭或 UI 事件 sink 断开）被忽略，**不会取消后台执行**，执行继续读取/写入 Blob，终态仍写入 SQLite 历史与 Blob。`request_execute` 返回的 `executionId` 与已发事件不依赖 UI 接收。
- 测试证据：`crates/apix-adapters/tests/integration.rs::disconnected_ui_sink_does_not_cancel_execution_or_lose_history`（全程 sink 断开仍成功落历史与 Blob）与 `mid_stream_ui_disconnect_keeps_executing_and_persists_terminal_history_and_blob`（首个事件后 UI 通道断开，大正文继续执行完成，历史 `success`、`bodySizeBytes = 200000`、Blob 可按区间读取）。
- WebView 重载后的确定性行为：后端执行继续运行；**M0 明确不实现运行中事件重放或事件缓冲**——重载前的事件不会补发，重载后的 UI 通过 `workspace_open` + `history_list` 重新加载；已结束执行的终态以 SQLite 历史为唯一权威，正文通过 `execution_read_body` 分页读取（含取消产生的部分正文）。
- WebView 重载时若执行仍在运行：UI 不会自动重新附着实时事件流，也不会查询“运行中执行”状态；该执行完成后其历史记录与正文才会出现在历史中。恢复实时重连/运行中状态查询登记为后续风险（v0.1），不在本轮新增 IPC Command、事件缓冲或任何以 sleep/轮询伪装重连的机制。

## 7. 安全与错误

- 前端无任意 SQL、任意路径读写、任意网络 API；HTTP 只通过 `request_execute` 的受校验草稿经统一应用层发出，仅允许 `http/https` 绝对 URL。
- 历史摘要脱敏：URL 去掉 userinfo，敏感查询参数值替换为 `[REDACTED]`；敏感请求头（Authorization/Cookie/Set-Cookie/api-key/token/password/secret 等）值替换为 `[REDACTED]`；请求正文不进入历史或 SQLite。
- 响应正文只写入 `.apix/blobs/executions/<executionId>.bin`，SQLite 只存 `blob_ref` 与大小/状态/耗时/脱敏摘要；大正文测试确认 SQLite 体积不随正文增长。
- 传输错误只保存固定脱敏消息与错误码，不保存原始 URL 凭据或底层错误字符串。
- TLS 证书校验始终启用（生产默认信任库）；测试根证书只经 Rust 构造器 seam 注入，前端/环境变量/配置均无法关闭校验或指定任意 CA。
- `WORKSPACE_LOCKED` 与所有锁/存储错误消息均为固定文案（不含工作区绝对路径、sqlite 路径或锁文件内容）；`TLS_ERROR` 消息固定 `TLS handshake failed`，不包含证书、TLS 内部错误、URL query 或 Header 值。
- 启动清理只删除严格匹配本应用模式（`.<base>.<32 lowercase hex>.tmp`、`exec-<safe id>.bin`）且未被历史引用的文件；引用读取失败时不删除任何 Blob；符号链接与不匹配的用户文件永不被清理。

## 8. UI 启动握手与事件归属契约（M0-002-R1）

`request_execute` 立即返回 `{ executionId }`，同时事件可能先于 Promise resolve 到达；前端冻结以下契约（`src/workbench.ts` + `src/App.tsx`）：

- **单活动上下文**：每个 Channel 回调绑定本地 `runId`，只作用于同一 `runId` 上下文；旧执行回调/迟到事件被忽略。新 Send 仅在上一上下文进入终态且 `request_execute` Promise 已 settle 后接受。
- **身份绑定**：`Starting` 阶段 `executionId = null`；首条到达的事件或 execute 返回值绑定 `executionId`；之后 `event.executionId` 不等于当前 ID 的事件忽略，重复/小于等于 `lastSequence` 的事件忽略，终态后事件忽略。
- **时序**：`Started` 先到 → 绑定 ID、`starting→running`，handshake 仍 pending；`execute` 后到 → 只置 handshake settled。`execute` 先到 → 绑定 ID、`starting→running`、settled；`Started` 后到保持 running。终态先到 → 直接终态，`execute` 后到不覆盖终态，只置 settled 后解锁下一次 Send。
- **取消**：点击取消只记录 `cancelRequested`，不改变 phase；ID 未知时排队，ID 到达（Started 或 execute 返回）后发送一次 `request_cancel`；重复点击在 intent/in-flight/终态下均被忽略。仅真实 `requested`/`alreadyRequested` 触发 `running→cancelling`；`alreadyFinished` 不伪造取消态，等待终态事件；`cancelled` 只由真实终态事件产生。`/hang-headers`（等待响应头）阶段取消同样走该路径。
- **异步保存/加载**（同属 UI 状态契约）：保存响应按 `draftContextRef` + `draftContentVersionRef` 决定是否覆盖草稿（新编辑只接受 id/baseRevision，保留内容与 Dirty）；`request_load` 响应按 `loadSeqRef` 丢弃过期选择；`workspace_open` 刷新按 `workspace_seq` 丢弃过期列表。
- 上述规则由 `src/workbench.test.ts`、`src/contract/client.test.ts`、`src/App.test.tsx` 与真实桌面 `/hang-headers`、`/stall-body` smoke 验证。

## 9. M0-003 加固契约与 UI 行为

- **错误码与契约**：仅新增 `WORKSPACE_LOCKED`（`retryable=true`，`Workspace is locked by another process`）与 `TLS_ERROR`（`retryable=false`，`TLS handshake failed`）；IPC 版本仍为 `"2"`、`formatVersion` 仍为 `1`、Command 数量不变、DTO 字段与事件 tagged union 不变。
- **工作区 OS 锁 / 事务恢复 / 临时文件清理**：见 `docs/workspace-format.md` 第 5、6 节（`.apix/workspace.lock`、`.apix/pending-tx.json`、恢复规则与严格 `.tmp` 模式）。
- **启动清理**：见 `docs/workspace-format.md` 第 7 节（`.apix/instance.lock` 非阻塞独占；锁被占用时跳过破坏性清理且不删除任何文件；清理失败记入 `CleanupReport.errors` 并由桌面宿主写 stderr，不阻止启动）。
- **UI TLS 文案与状态区分**：`errorText` 将 `TLS_ERROR` 映射为 `i18n.ts::tlsFailed`（中文“TLS 证书校验失败，未建立安全连接。”／英文 “TLS certificate verification failed; no secure connection was established.”），不再落入通用“网络传输失败”；`WORKSPACE_LOCKED` 映射为 `workspaceLocked`（中英文）。执行失败横幅显示 TLS 原因与 `(TLS_ERROR)`；响应摘要 chip 与历史列表 chip 在 `errorCode=TLS_ERROR` 时显示 `tlsFailedShort`（“TLS 错误”/“TLS error”，红色 failed 样式）；打开无正文的失败历史记录时展示其错误原因（不再只显示“没有正文”），不会显示为成功。
- **冲突确认框键盘可访问性**：`role="alertdialog"` 且 `aria-modal="true"`；打开时初始焦点落在安全选项“保留草稿（取消重新加载）”；`Escape` 等同保留草稿并关闭；`Tab`/`Shift+Tab` 在两个选项间循环、焦点不逃出对话框；关闭（保留草稿/确认重新加载）后焦点回到“重新加载最新版本”触发按钮；确认前不重载、不丢草稿的既有语义不变。
- **过期异步结果守卫**：`handleSave` 失败分支按 `draftContextRef` 过滤——保存 A 期间切到 B 后 A 的失败不会把错误横幅/字段错误显示到 B；`loadInitialWorkspace` 对 `workspaceSeqRef` 守卫 `finally` 的 loading 清理与 `loadHistory` 之后的步骤——过期刷新不会提前清除新请求的 loading，也不会覆盖新结果。`handleSave` 保存成功后的 `workspace_open` 列表刷新也继续使用 `workspaceSeqRef` 序号守卫。
- **`cancelling` 瞬态披露**：保持既有语义——`requested`/`alreadyRequested` 才进入 `cancelling`；终态事件可直接把 `running`（或 `cancelling`）置为 `cancelled`，不伪造 `cancelling` 帧、不加 sleep。`workbench.test.ts` 同时覆盖直接 `running→cancelled`（含 execute promise 尚未 settle 的终态先到场景）与 `cancelling` 路径（晚到 preview 保持 `cancelling`）。
