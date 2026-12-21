# APIX 工作区文件格式（M0-002）

- 格式版本：`formatVersion: 1`（与 IPC 契约版本独立）
- 真相源：工作区内的 YAML 文件。SQLite 与 Blob 只保存运行数据；删除 SQLite 不影响集合与请求主数据。
- 实现位置：`crates/apix-adapters/src/workspace.rs`（读写/校验/原子写/冲突）、`crates/apix-adapters/src/sqlite.rs`（历史）、`crates/apix-adapters/src/blob.rs`（正文）。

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
    blobs/
      executions/
        <executionId>.bin      # 每个执行一份响应正文原始字节
```

M0 采用“集合元数据文件 + 逐请求 YAML”布局，而非单文件集合快照。`apix.yaml` 只声明集合顺序；`collection.yaml` 保存集合身份与 `requestIds` 顺序；每个请求单独一个 YAML，因此保存单个请求只原子替换自己的文件。无目录迁移步骤遗留；未来字段演进见第 6 节。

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

- 目录名必须等于 `id`；新增请求时先把请求文件原子写入，再原子更新 `requestIds`。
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

## 5. 原子写与并发冲突

保存协议（`FileWorkspaceRepository::save_request`）：

1. 进程内互斥锁串行化保存；读取当前请求文件并取得当前 `revision`。
2. 已有请求（`id` 非空）：`baseRevision` 必须存在且等于文件当前 `revision`，否则返回 `SAVE_CONFLICT`，`details.currentRevision` 带上当前值，**不写入任何字节**。缺失 `baseRevision` 同样按冲突拒绝。
3. 新请求（`id` 为空）：生成新的稳定 `req-*` ID 与 `rev-*` revision；`baseRevision` 必须为空。
4. 写入同目录临时文件 `.<filename>.<uuid>.tmp`，`write_all` → `sync_all` → 原子 `rename` 覆盖目标；失败时尽力清理临时文件。Unix 额外尽力 fsync 父目录。
5. 返回带新 revision 的定义。UI 只在保存成功后清除 Dirty；冲突时保留草稿与 Dirty，点击“重新加载最新版本”须先经应用内确认（可“保留草稿”取消或明确“确认重新加载（丢弃草稿）”），确认前不读取/覆盖草稿、不修改文件。保存等待期间的新编辑不被旧响应覆盖（仅推进 id/baseRevision，保持 Dirty）。

并发测试：两个任务以同一 `baseRevision` 并发保存同一请求，恰好一个成功、一个 `SAVE_CONFLICT`，且不残留 `.tmp` 文件（`workspace.rs` 单测与 `tests/integration.rs`）。多进程同时写同一工作区不在 M0 保证范围内（仅进程内锁），已登记为风险；未来需要 OS 文件锁或单实例约束。

## 6. 未来迁移方案

- **字段/结构版本演进**：`formatVersion` 每次不兼容变更递增。加载器先读版本，低于当前版本走显式迁移（读入旧结构 → 校验 → 写临时文件 → 原子替换，并保留备份），高于当前版本返回 `UNSUPPORTED_FORMAT` 拒绝写入。当前只存在版本 `1`。
- **逐请求布局已落地**：后续引入文件夹/多集合/拖拽排序时，继续以 `requestId` 为对象身份；`collection.yaml` 可扩展节点顺序或引入文件夹节点，但请求文件与 revision 语义不变，不需要把请求合并成单文件快照。
- **`.apix/` 状态目录**：SQLite schema 由 `PRAGMA user_version` 版本化迁移（当前 `1`），Blob 以 `executionId` 文件引用；历史可按 `blob_ref` 重建索引或清理，删除 `.apix/apix.sqlite3*` 只丢失历史，不丢请求。
