# APIX IPC 契约与执行事件（M0-002）

- 契约唯一来源：`crates/apix-core/src/contract.rs`
- 生成文件：`src/contract/generated.ts`（`pnpm contract:generate` 生成，`pnpm typecheck` 字节级 `--check` 防漂移）
- IPC 契约版本：`IPC_CONTRACT_VERSION = "2"`（M0-002 冻结修正后由 `1` 递增）
- 工作区文件格式版本：`WORKSPACE_FORMAT_VERSION = 1`（与 IPC 版本独立）
- 前端唯一 IPC 入口：`src/contract/client.ts`（不暴露 SQL、任意路径、任意文件读写或通用网络代理）

## 1. 线格式冻结规则

| 规则 | 实现 | 测试 |
| --- | --- | --- |
| Rust `u64` 统一十进制字符串 | `contract::DecimalU64`：序列化为 `"18446744073709551615"`；反序列化只接受规范十进制字符串（仅 ASCII 数字、无正负号、无前导零，`"0"` 允许），`u64::MAX` 溢出拒绝；JSON 数字/浮点/null 拒绝 | `contract.rs::decimal_u64_*`、`src/workbench.test.ts`、桌面契约测试中 `sequence/durationMs/receivedBytes` 线格式断言 |
| 执行事件单一判别 tagged union | `contract::ExecutionEvent`：`#[serde(tag = "type")]` 的枚举；每个变体自带 `executionId/sequence/timestamp` envelope 与自身数据。已移除 `ExecutionEventType` 与 `ExecutionPayload.kind` 双判别，无 `payload`/`kind` 字段 | `contract.rs::execution_event_*`（往返、未知 tag、缺字段、错配 payload 拒绝）、生成 TS 仅含 `type` 联合 |
| 统一 UTC RFC 3339 时间 | 领域 `domain::Timestamp` 归一化为 UTC；契约 `contract::UtcTimestamp` 序列化为 `...Z`；反序列化用 `time` 的 RFC 3339 解析并在边界拒绝非法日期/缺时区/空串；API 输出前均经时间类型 | `domain.rs::timestamp_*`、`contract.rs::utc_timestamp_*` |
| Domain/DTO 显式转换 | `contract.rs` 中 `From<domain::*>` / `From<contract DTO>` 双向实现；领域模型不引入 serde/ts-rs/Tauri；Application 用例只接收/返回 domain 类型与端口；Tauri Command 仅做 DTO↔domain 映射与转发 | `contract.rs::explicit_contract_domain_conversions_*`、`domain_event_converts_to_wire_and_back`、桌面 Command 契约测试 |

`ApiError` 固定五字段：`code`、`message`、`retryable`、`fieldErrors[]`、`details`（无内容时为 `null`）；错误与详情默认不含密钥、正文或文件绝对路径。

## 2. Commands 映射（Rust 标识 snake_case ↔ JS 调用）

| 用例 | Rust Command | JS `invoke` 参数 | 返回 | 可预期错误码 |
| --- | --- | --- | --- | --- |
| 健康检查 | `health_check` | 无 | `HealthResponse` | — |
| 打开/初始化默认工作区 | `workspace_open` | 无 | `WorkspaceOpenResponse` | `STORAGE_ERROR`、`UNSUPPORTED_FORMAT` |
| 读取请求 | `request_load` | `{ params: { requestId } }` | `RequestDefinition` | `INVALID_INPUT`、`REQUEST_NOT_FOUND`、`UNSUPPORTED_FORMAT` |
| 保存请求（乐观并发） | `request_save` | `{ params: { draft } }` | `RequestDefinition` | `INVALID_INPUT`、`SAVE_CONFLICT`、`REQUEST_NOT_FOUND` |
| 执行请求（立即返回） | `request_execute` | `{ params: { draft }, onEvent: Channel<ExecutionEvent> }` | `ExecuteResponse { executionId }` | `INVALID_INPUT` |
| 取消执行 | `request_cancel` | `{ params: { executionId } }` | `CancelResponse` | `INVALID_INPUT`、`EXECUTION_NOT_FOUND` |
| 历史分页 | `history_list` | `{ params: { cursor, limit } }` | `HistoryPage` | `INVALID_INPUT`（游标或 limit 越界） |
| 读取正文区间 | `execution_read_body` | `{ params: { executionId, offset, length } }` | `BodySlice` | `INVALID_INPUT`、`EXECUTION_NOT_FOUND`、`BODY_NOT_AVAILABLE`、`RANGE_OUT_OF_BOUNDS` |

Tauri 参数键默认 camelCase（`on_event` → `onEvent`）。`request_cancel` 的 `outcome` 为 `requested` / `alreadyRequested` / `alreadyFinished`：运行中首次取消为 `requested`；已请求取消但尚未终态为 `alreadyRequested`；终态或已清理后为 `alreadyFinished`；未知 ID 返回 `EXECUTION_NOT_FOUND`。取消同时清理活动注册表条目。

所有新增有参 Command 均有 Rust 桌面端调用测试（参数、返回值结构、错误字段）和前端 `client.test.ts` 的参数键/返回值/错误透传测试，不仅依赖 `invoke<T>` 编译断言。权限位于 `src-tauri/permissions/health.toml` 与 `workspace.toml`，`capabilities/main.json` 只授予 `main` 窗口，不启用 fs/http/sql/shell 插件。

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
| `failed` | `error: ApiError`，`durationMs`，`bodySizeBytes`，`httpStatus: number \| null`，`previewTruncated`，`previewInvalidUtf8` | 传输前/中失败：`CONNECT_FAILED`、`TRANSPORT_ERROR`、`TIMEOUT`、`STORAGE_ERROR` |
| `cancelled` | `durationMs`，`bodySizeBytes`，`httpStatus: number \| null`，`previewTruncated`，`previewInvalidUtf8` | 用户取消产生的真实终态；保留已接收部分正文与元数据 |

终态与历史状态：

- `completed` + 2xx → 历史 `success`；`completed` + 非 2xx → 历史 `httpError`（`httpStatus` 记录状态码）。
- `failed` → 历史 `transportFailed`（`errorCode` 如 `TIMEOUT`/`CONNECT_FAILED`）。
- `cancelled` → 历史 `cancelled`（`errorCode: CANCELLED`）。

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

## 6. UI 断连/重连行为

- 执行在 Rust 后端任务中运行；`Channel` 发送失败（WebView 刷新/窗口断连）被忽略，**不会取消后台执行**，终态仍写入 SQLite 历史与 Blob。
- UI 重新加载后重新调用 `workspace_open` 与 `history_list`，可从历史读取已结束执行的元数据，并通过 `execution_read_body` 分页查看已持久化正文（含取消产生的部分正文）。
- M0 尚未实现事件重放或对“仍在运行中”的执行重新附着实时 Channel：断连期间丢失的中间事件不会补发，运行中的执行在重连后只能等其结束从历史查看（已知限制，测试 `disconnected_ui_sink_does_not_cancel_execution_or_lose_history` 验证执行不丢状态）。

## 7. 安全与错误

- 前端无任意 SQL、任意路径读写、任意网络 API；HTTP 只通过 `request_execute` 的受校验草稿经统一应用层发出，仅允许 `http/https` 绝对 URL。
- 历史摘要脱敏：URL 去掉 userinfo，敏感查询参数值替换为 `[REDACTED]`；敏感请求头（Authorization/Cookie/Set-Cookie/api-key/token/password/secret 等）值替换为 `[REDACTED]`；请求正文不进入历史或 SQLite。
- 响应正文只写入 `.apix/blobs/executions/<executionId>.bin`，SQLite 只存 `blob_ref` 与大小/状态/耗时/脱敏摘要；大正文测试确认 SQLite 体积不随正文增长。
- 传输错误只保存固定脱敏消息与错误码，不保存原始 URL 凭据或底层错误字符串。

## 8. UI 启动握手与事件归属契约（M0-002-R1）

`request_execute` 立即返回 `{ executionId }`，同时事件可能先于 Promise resolve 到达；前端冻结以下契约（`src/workbench.ts` + `src/App.tsx`）：

- **单活动上下文**：每个 Channel 回调绑定本地 `runId`，只作用于同一 `runId` 上下文；旧执行回调/迟到事件被忽略。新 Send 仅在上一上下文进入终态且 `request_execute` Promise 已 settle 后接受。
- **身份绑定**：`Starting` 阶段 `executionId = null`；首条到达的事件或 execute 返回值绑定 `executionId`；之后 `event.executionId` 不等于当前 ID 的事件忽略，重复/小于等于 `lastSequence` 的事件忽略，终态后事件忽略。
- **时序**：`Started` 先到 → 绑定 ID、`starting→running`，handshake 仍 pending；`execute` 后到 → 只置 handshake settled。`execute` 先到 → 绑定 ID、`starting→running`、settled；`Started` 后到保持 running。终态先到 → 直接终态，`execute` 后到不覆盖终态，只置 settled 后解锁下一次 Send。
- **取消**：点击取消只记录 `cancelRequested`，不改变 phase；ID 未知时排队，ID 到达（Started 或 execute 返回）后发送一次 `request_cancel`；重复点击在 intent/in-flight/终态下均被忽略。仅真实 `requested`/`alreadyRequested` 触发 `running→cancelling`；`alreadyFinished` 不伪造取消态，等待终态事件；`cancelled` 只由真实终态事件产生。`/hang-headers`（等待响应头）阶段取消同样走该路径。
- **异步保存/加载**（同属 UI 状态契约）：保存响应按 `draftContextRef` + `draftContentVersionRef` 决定是否覆盖草稿（新编辑只接受 id/baseRevision，保留内容与 Dirty）；`request_load` 响应按 `loadSeqRef` 丢弃过期选择；`workspace_open` 刷新按 `workspace_seq` 丢弃过期列表。
- 上述规则由 `src/workbench.test.ts`、`src/contract/client.test.ts`、`src/App.test.tsx` 与真实桌面 `/hang-headers`、`/stall-body` smoke 验证。
