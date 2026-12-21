# APIX 工作区文件格式（M0-002 / M0-003）

- 格式版本：`formatVersion: 1`（与 IPC 契约版本独立）
- 真相源：工作区内的 YAML 文件。SQLite 与 Blob 只保存运行数据；删除 SQLite 不影响集合与请求主数据。
- 实现位置：`crates/apix-adapters/src/workspace.rs`（读写/校验/原子写/冲突/OS 锁/恢复记录/临时清理）、`crates/apix-adapters/src/sqlite.rs`（历史）、`crates/apix-adapters/src/blob.rs`（正文）、`crates/apix-adapters/src/cleanup.rs`（启动清理与实例锁）。

## 1. 目录布局

```text
<workspace_root>/
  apix.yaml
  collections/
    <collectionId>/
      collection.yaml
      requests/
        <requestId>.yaml
  .apix/                       # 本地运行状态，Git 忽略，可删除重建
    apix.sqlite3               # SQLite 历史元数据（WAL 模式，附带 -wal/-shm）
    workspace.lock             # 跨进程工作区写锁（OS 级文件锁，进程退出/崩溃自动释放）
    instance.lock              # app-data 级实例锁（非阻塞独占，进程生命周期持有）
    pending-tx.json            # 多文件写入的恢复记录（仅在事务进行中存在）
    blobs/
      executions/
        <executionId>.bin      # 每个执行一份响应正文原始字节
```

M0 采用“集合元数据文件 + 逐请求 YAML”布局，而非单文件集合快照。`apix.yaml` 只声明集合顺序；`collection.yaml` 保存集合身份与 `requestIds` 顺序；每个请求单独一个 YAML，因此保存单个请求只原子替换自己的文件。无目录迁移步骤遗留；未来字段演进见第 9 节。

## 2. `apix.yaml`

```yaml
formatVersion: 1
id: ws-2f5f4f0c4e7a4c0e9a0d5f0d3c6b7a11
name: Local Workspace
collections:
  - col-default
```

- `formatVersion` 必须为 `1`；其他值返回 `UNSUPPORTED_FORMAT`，不静默改写。
- `id` 为稳定字符串，首次初始化生成；`collections` 为集合 id 的有序列表。
- 首次打开不存在的工作区时自动创建 `col-default`、一个示例 GET 请求及上述文件。

## 3. `collections/<collectionId>/collection.yaml`

```yaml
formatVersion: 1
id: col-default
name: Default
requestIds:
  - req-4c6f0e7b2c2d4f6e9d8a1b2c3d4e5f60
```

- 目录名必须等于 `id`；新增请求时先把请求文件原子写入，再原子更新 `requestIds`（提交点，见第 6 节事务规则）。
- `requestIds` 只保存稳定 ID，不保存路径或文件名作为对象身份。

## 4. `collections/<collectionId>/requests/<requestId>.yaml`

```yaml
formatVersion: 1
id: req-4c6f0e7b2c2d4f6e9d8a1b2c3d4e5f60
revision: rev-1b7d6f3a4c5e4b6a8d9c0e1f2a3b4c5d
method: POST
url: http://127.0.0.1:8787/echo?token=[REDACTED]
query:
  - key: q
    value: value
    enabled: true
  - key: q
    value: disabled
    enabled: false
headers:
  - key: X-Dup
    value: '1'
    enabled: true
  - key: X-Dup
    value: '2'
    enabled: true
  - key: X-Off
    value: disabled
    enabled: false
bodyKind: json
body: '{ "kept": true }'
preRequestScript: null
postResponseScript: null
timeoutMs: 30000
```

字段语义：

- `formatVersion`：必须等于 `1`。
- `id`：稳定字符串 `req-<32 hex>`；文件名必须为 `<id>.yaml`。文件内 `id` 与文件名/`requestIds` 任一不一致都会拒绝加载。ID 只允许 ASCII 字母、数字、`-`、`_` 且必须以 `req-` 开头，防止路径穿越。
- `revision`：每次成功保存生成新的 `rev-<32 hex>`，用于乐观并发。请求内容更新后 revision 必变。
- `method`：M0 校验为 1–16 位大写 ASCII 字母（`GET`、`POST` 等）；UI 当前只提供 GET/POST。
- `url`：必须是带 host 的绝对 `http://` 或 `https://` URL，最长 8192 字节，不允许首尾空白。
- `query`、`headers`：有序数组，保留重复项、空值和 `enabled`。禁用的 header/query 行原样保存，但执行时不发送/不合并。启用 header 必须满足 HTTP token 名称与值校验（禁止 CR/LF/NUL）。
- `bodyKind`：`none` / `json` / `raw`。JSON 模式执行前校验 `body` 是合法 JSON，保留原始文本不重排；未显式提供首部 `Content-Type` 时执行快照补充 `Content-Type: application/json`。Raw 模式原样发送文本。
- `preRequestScript` / `postResponseScript`：为 Postman 脚本兼容保留的文本。M0 执行快照中有禁用的 Hook 槽位，不包含任何 JavaScript 引擎，脚本文本永不执行。
- `timeoutMs`：整数毫秒，范围 `1..=300000`，默认 `30000`。超时同时覆盖等待响应头与下载正文的总时长。
- URL Query 与独立 `query` 合并规则唯一：先保留 URL 解析出的查询对（顺序和重复不变），再按顺序追加启用的 `query` 行；禁用行忽略（`crates/apix-core/src/domain.rs::resolve_url` 有测试）。

## 5. 工作区 OS 锁与保存并发

锁模型（M0-003，`FileWorkspaceRepository`）：

- 每次 `open`、`save_request` 先取进程内互斥锁（同进程串行化），再取 OS 级排他文件锁 `<workspace_root>/.apix/workspace.lock`（`std::fs::File::try_lock`，10ms 轮询）。
- 默认等待超时 `DEFAULT_LOCK_TIMEOUT = 2s`，构造器提供测试注入 `with_lock_timeout(Duration)`。超时返回 `WORKSPACE_LOCKED`（`retryable=true`，消息固定 `Workspace is locked by another process`，不携带路径、凭据或其他内部信息），且**不写入任何文件**。
- `.apix/` 无法创建、锁文件无法打开或加锁出错时返回 `STORAGE_ERROR`（`Failed to create workspace state directory` / `Failed to open workspace lock file` / `Failed to lock workspace`），**绝不降级为无锁写**。
- 锁由 guard 持有的文件句柄维持；正常释放（drop）、进程正常退出、进程崩溃或被杀时由 OS 关闭句柄自动释放，不依赖 pid 文件，也没有“陈旧锁”判定逻辑。
- 只读路径 `load_request` 不加锁：YAML 通过同目录原子替换更新，读到的必然是完整的旧版本或新版本文件；`open` 与 `save_request` 必需持锁。

保存协议（`FileWorkspaceRepository::save_request`）：

1. 取锁后执行 `prepare_workspace()`：清理本应用命名模式的陈旧 `.tmp` → 按恢复记录恢复 → 必要时初始化工作区（见第 6 节）。
2. 已有请求（`id` 非空）：读取当前请求文件与当前 `revision`。`baseRevision` 必须存在且等于当前 `revision`，否则返回 `SAVE_CONFLICT`，`details.currentRevision` 带上当前值，**不写入任何字节**。缺失 `baseRevision` 同样按冲突拒绝。
3. 新请求（`id` 为空）：生成新的稳定 `req-*` ID 与 `rev-*` revision；`baseRevision` 必须为空。写入按第 6 节事务执行（请求文件 → 集合引用为提交点）。
4. 单文件原子写：写入同目录临时文件 `.<filename>.<32 位小写十六进制>.tmp`，`write_all` → `sync_all` → 原子 `rename` 覆盖目标；失败时尽力清理临时文件。Unix 额外尽力 fsync 父目录。
5. 返回带新 revision 的定义。UI 只在保存成功后清除 Dirty；冲突时保留草稿与 Dirty，点击“重新加载最新版本”须先经应用内确认（可“保留草稿”取消或明确“确认重新加载（丢弃草稿）”），确认前不读取/覆盖草稿、不修改文件。保存等待期间的新编辑不被旧响应覆盖（仅推进 id/baseRevision，保持 Dirty）。

多进程保存测试（`crates/apix-adapters/tests/workspace_multiprocess.rs`，使用 `--ignored --exact` 辅助入口在真实子进程里操作）：

- 进程 1 持锁期间，进程 2 的 `save_request` 以注入的短超时返回 `WORKSPACE_LOCKED`，请求文件与 `collection.yaml` 字节不变、无新增文件/恢复记录；只读 `load_request` 仍成功。
- 进程 1 正常退出（stdin EOF）后，进程 2 保存成功并推进 revision。
- 进程 1 被强杀（模拟崩溃）后，OS 自动释放锁，进程 2 保存成功。
- 两个真实子进程以同一 `baseRevision` 并发保存同一请求（连续 3 轮），每轮恰好一个成功、另一个返回 `SAVE_CONFLICT`；最终文件是合法 YAML、内容等于胜者、`open` 正常、无 `.tmp`/恢复记录残留；旧 `baseRevision` 重试仍冲突。

## 6. 多文件事务、崩溃恢复与遗留临时文件清理

恢复记录：`.apix/pending-tx.json`，在开始多文件写入前原子写入，成功提交或回滚后删除。JSON 字段固定为 camelCase 且 `deny_unknown_fields`：

```json
{
  "version": 1,
  "kind": "createRequest",
  "requestId": "req-4c6f0e7b2c2d4f6e9d8a1b2c3d4e5f60",
  "collectionId": "col-default"
}
```

- `version` 必须为 `1`；`kind` 为 `createRequest` 或 `initWorkspace`；`requestId` 必须匹配 `req-` 安全 ID；`createRequest` 必须且只能带 `collectionId`（安全 ID），`initWorkspace` 必须且只能带 `workspaceId`（`ws-` 安全 ID）。
- 记录损坏、版本不符、未知字段、字段缺失/冲突或 ID 非法时：返回 `STORAGE_ERROR`，消息固定 `Workspace recovery record is invalid`；**不触碰任何 YAML、不删除该记录**，保留现场等待人工检查；`open`/`save_request` 显式失败而不是静默覆盖用户数据。
- 恢复在 `open`/`save_request` 持锁后的 `prepare_workspace()` 中执行（顺序：清理 `.tmp` → 恢复记录 → `ensure_initialized`）。

### 6.1 新建请求（`createRequest`）

写入顺序：写恢复记录 → 写 `requests/<requestId>.yaml` → 更新 `collection.yaml` 的 `requestIds`（**提交点**）→ 删除恢复记录。

- 同步失败（请求文件写入失败或 collection 写入失败）：返回 `STORAGE_ERROR`；尽力删除本次请求文件，成功后删除恢复记录（回到操作前状态）；删除失败则保留恢复记录，由下次 `open` 继续确定性回滚。不会留下 collection 引用的缺失请求或本次孤儿请求文件。
- 崩溃后恢复（记录存在时）：
  - collection 已引用该请求且请求文件有效 → 操作已提交：仅删除恢复记录。
  - collection 已引用该请求但请求文件缺失/损坏（异常中间态）→ 从 `requestIds` 移除该悬空引用并原子写回 collection，再删除请求文件并删除记录，修复为一致状态。
  - collection 未引用该请求 → 未提交：删除孤儿请求文件（失败则返回 `STORAGE_ERROR` 并保留记录供下次重试），成功后删除记录，回到操作前状态。
  - collection 缺失/不可读 → 尽力删除本次请求文件并清记录，随后由正常加载路径暴露 collection 的底层错误。
- 恢复完成后 YAML 往返读写与 `baseRevision` 冲突语义与正常路径一致（有测试覆盖）。

### 6.2 首次初始化（`initWorkspace`）

写入顺序：写恢复记录 → 写 seed 请求 → 写 `collection.yaml` → 写 `apix.yaml`（**提交点**）→ 删除恢复记录。

- 同步失败（任一步）：返回 `STORAGE_ERROR`；尽力回滚删除本次 seed 请求与 `collection.yaml`（并清理空目录），回滚成功后删除恢复记录（下次 `open` 可干净重建）；回滚失败则保留恢复记录，由下次 `open` 用记录中的 ID 完成确定性初始化。
- 崩溃后恢复（记录存在时）：
  - `apix.yaml` 存在 → 初始化已提交：只删除陈旧记录，不重写任何 YAML。
  - `apix.yaml` 缺失 → 用记录中的 `requestId`/`workspaceId` **确定性地完成初始化**：补写缺失的 seed 请求（已有则复用）、写 `collection.yaml`、写 `apix.yaml`、删除记录。任一步失败返回 `STORAGE_ERROR` 并保留记录供下次重试；因此半完成初始化不会以“引用缺失请求”或加载失败的形式出现。

### 6.3 陈旧临时文件

- 本应用临时文件命名严格匹配 `.<base>.<32 位小写十六进制>.tmp`：`base` 非空、长度 ≤255、仅 ASCII 字母数字与 `.` `-` `_`，整体必须是单个文件名。不匹配的用户文件（如 `notes.tmp`、`.hidden.tmp`、`.foo.tmp`、大写 hex、`.tmp.txt`、无前导点等）永不删除。
- `open`/`save_request` 在持工作区锁时递归清理工作区根下匹配的残留 `.tmp`（不跟随符号链接、不匹配目录）。
- 清理只按文件名模式匹配，不解析/不覆盖任何用户 YAML；与恢复记录的交互顺序为先清理临时文件、再恢复事务。

## 7. 启动清理：app-data 实例锁与孤儿 Blob 回收

触发点：`compose_with_report(workspace_root)`（桌面宿主 `src-tauri/src/lib.rs` 的 `setup` 与所有测试组合入口都会经过；`compose()` 是丢弃报告的薄包装）。组合流程在打开 SQLite/Blob 后调用 `run_startup_cleanup(workspace_root, history)`，结果通过 `ComposedApplication.startup_report` 暴露给调用方/测试；桌面宿主把 `startup_report.errors` 逐条以 `apix startup cleanup: <message>` 写到 stderr（消息仅含固定文案与文件名，不含路径），**清理失败永不阻止应用启动**。

实例锁与并发安全：

- `.apix/instance.lock` 在启动清理时以非阻塞独占方式获取（`InstanceLock::try_acquire`），成功获取后随 `ApplicationDeps.lifecycle_guard` 存活到应用服务整个生命周期；进程退出/崩溃由 OS 自动释放。
- 获取不到（`WouldBlock` → `InstanceLockState::Busy`）说明已有活动实例：跳过本次全部破坏性启动清理（不删任何文件），只记录 `instance_lock=Busy`；只读与正常执行不受影响（`compose_with_report` 仍返回可用应用，`lifecycle_guard=None`）。
- 实例锁文件无法打开/加锁（如 `.apix` 不是目录）→ `instance_lock=Error`，跳过清理并把原因记入 `CleanupReport.errors`，不 panic、不崩溃。
- 清理内容（仅在成功持有实例锁后执行）：
  1. 扫描根 = 工作区根；若工作区目录名为 `workspace`（桌面布局 `<app_data>/workspace`），额外扫描其父目录（app-data 级）。删除两处递归匹配本应用 `.tmp` 模式的文件；其余文件一律保留。
  2. 孤儿 Blob：先读取 SQLite 中 `SELECT DISTINCT blob_ref FROM executions WHERE blob_ref IS NOT NULL` 的引用集合；**读取失败则一个 Blob 也不删**并记录错误。随后仅检查 `.apix/blobs/executions/` 下匹配 `exec-<安全 ID>.bin` 的普通文件（跳过符号链接与不匹配文件），删除不在引用集合中的文件。
- 幂等：清理可重复执行，第二次不删除任何文件（报告中的 `removed_*` 为空）。
- 清理失败（单文件无法删除、引用不可读等）逐条记录在 `CleanupReport.errors`，不抛出、不中断启动；测试覆盖 Windows 下临时文件被独占打开导致删除失败的场景（启动仍成功，下一次启动补删成功）。
- 删除 `.apix/apix.sqlite3*` 只丢历史：SQLite 被删除后新库引用集合为空，启动清理会回收原 `.apix/blobs/executions/` 中的孤儿 Blob，工作区 YAML 字节不变并仍可读写。
- 历史保留策略、按时间清理旧历史与清理 UI 不在 M0 范围，登记为 v0.1 项。

并发边界（明确声明）：

- 工作区级 `.tmp` 清理在 `open` 持 `workspace.lock` 时执行（A2），与实例锁相互独立：即使另一实例持有 `instance.lock`，新实例 `open` 仍只会在工作区写锁保护下删除工作区内严格匹配模式的陈旧 `.tmp`；app-data 父目录扫描与孤儿 Blob 删除则完全受实例锁门控。
- 孤儿 Blob 删除依赖“没有其他实例正在执行请求”这一前提（执行中的请求不持有 `workspace.lock`），这正是启动清理需要实例锁的原因。
- M0 以单活动桌面实例为产品假设；多实例同时共享同一 app-data 的 SQLite/历史写入不属于 M0 支持场景（启动清理并发已由实例锁保护），登记为风险。

## 8. 故障注入与持久化不变量（B1）

- `BlobStore` 增加 `remove` 端口（删除不存在 Blob 视为成功）；应用服务在执行存储阶段失败时尽力删除半成品文件。
- 冻结不变量：任一存储阶段（Blob 创建、流中 `write_chunk`、`finish`、历史 `insert`）失败都只产生唯一终态 `failed`（`code=STORAGE_ERROR`、`retryable=true`，消息为固定文案），绝不产生 `completed`/`cancelled` 成功态。
- Blob 创建/写入/finish 失败：清理注册表引用（`blobRef=null`）、删除本次半成品 Blob；历史行状态为 `transportFailed`、`errorCode=STORAGE_ERROR`、`blobRef=null`、`bodySizeBytes=0`；`execution_read_body` 返回 `BODY_NOT_AVAILABLE`；终态事件 `body_size_bytes=0`。若 `finish()` 在取消/超时路径上失败，同样转为 `failed`/`STORAGE_ERROR`（不会带着不可读 Blob 报告 `cancelled`）。
- 历史 `insert` 失败：终态 `failed`/`STORAGE_ERROR`（`body_size_bytes=0`，不声称正文可读），SQLite 无该记录，`request_cancel`/`execution_read_body` 对未知执行返回 `EXECUTION_NOT_FOUND`；已写完的 Blob 保留为孤儿，由第 7 节启动清理回收。
- 取消/超时路径保留已接收部分 Blob 的既有语义不变。
- 测试：`crates/apix-adapters/tests/failure_injection.rs`（端口级故障注入 + 真实文件适配器目标路径被目录占用 + 真实 SQLite 触发器注入插入失败）。

## 9. 未来迁移方案

- **字段/结构版本演进**：`formatVersion` 每次不兼容变更递增。加载器先读版本，低于当前版本走显式迁移（读入旧结构 → 校验 → 写临时文件 → 原子替换，并保留备份），高于当前版本返回 `UNSUPPORTED_FORMAT` 拒绝写入。当前只存在版本 `1`。
- **逐请求布局已落地**：后续引入文件夹/多集合/拖拽排序时，继续以 `requestId` 为对象身份；`collection.yaml` 可扩展节点顺序或引入文件夹节点，但请求文件与 revision 语义不变，不需要把请求合并成单文件快照。
- **`.apix/` 状态目录**：SQLite schema 由 `PRAGMA user_version` 版本化迁移（当前 `1`），Blob 以 `executionId` 文件引用；历史可按 `blob_ref` 重建索引或清理，删除 `.apix/apix.sqlite3*` 只丢失历史，不丢请求。`workspace.lock`/`instance.lock`/`pending-tx.json` 均为可重建的运行状态文件。
