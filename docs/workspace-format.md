# APIX 工作区文件格式（M0-002 / M0-003 / V0.1-002 / V0.1-003 / V0.1-005 / V0.1-006 / V0.1-007 / V0.1-008 / V0.1-009 / V0.1-010）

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
        <requestId>/
          examples/
            <exampleId>.yaml   # Saved Example 从属资产（V0.1-006）；目录与同名 `<requestId>.yaml` 文件并存
  environments/
    <environmentId>.yaml      # 环境名称与变量，逐环境一份 YAML（V0.1-002）
  authConfigs/
    <authId>.yaml             # 认证配置（仅 SecretRef，不含密钥明文）（V0.1-003）
  .apix/                       # 本地运行状态，Git 忽略，可删除重建
    apix.sqlite3               # SQLite 历史元数据（WAL 模式，附带 -wal/-shm）
    workspace.lock             # 跨进程工作区写锁（OS 级文件锁，进程退出/崩溃自动释放）
    instance.lock              # app-data 级实例锁（非阻塞独占，进程生命周期持有）
    pending-tx.json            # 多文件写入的恢复记录（仅在事务进行中存在）
    keychain-cleanup.json      # 删除认证/环境后密钥清理失败的遗留记录（仅前缀/账号，无密钥值，V0.1-003/V0.1-004）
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
environments:              # 可选（V0.1-002）；缺失表示旧工作区
  - env-default
activeEnvironment: env-default  # 可选；必须是 environments 成员或 null
authConfigs:               # 可选（V0.1-003）；缺失表示旧工作区（默认空）
  - auth-0123456789abcdef0123456789abcdef
```

- `formatVersion` 必须为 `1`；其他值返回 `UNSUPPORTED_FORMAT`，不静默改写。
- `id` 为稳定字符串，首次初始化生成；`collections` 为集合 id 的有序列表。
- `environments`（可选，V0.1-002）：环境 id 的有序列表，决定环境下拉顺序与删除后的回落顺序；id 必须为 `env-` 安全 ID 且不可重复。
- `activeEnvironment`（可选）：当前激活环境 id，必须属于 `environments` 或为 `null`；悬空引用在读取时返回 `STORAGE_ERROR`。
- `authConfigs`（可选，V0.1-003）：认证配置 id 的有序列表；id 必须为 `auth-` + 32 位小写十六进制且不可重复（否则 `STORAGE_ERROR`）。字段缺失时视为空列表且不会因环境/请求/认证的只读操作自动写回；首次创建或删除认证配置后写入该字段（显式空列表 `[]` 也保留）。
- 首次打开不存在的工作区时自动创建 `col-default`、一个示例 GET 请求、默认环境 `env-default`（名称 `Default`，空变量）及上述文件，且 `activeEnvironment: env-default`。
- **旧工作区兼容**：缺少 `environments` 字段的 `apix.yaml` 在首次 `open`/`save` 的 `prepare_workspace()` 中自动创建 `env-default` 并写入 `environments`/`activeEnvironment`，不修改既有 `id`/`name`/`collections` 与请求文件。若 `environments` 字段显式存在（包括 `[]`），视为用户已管理过环境，不再自动重建默认环境；因此删除最后一个环境后重启仍保持“无环境”。旧字段与文件字节内容以外的语义保持不变（详见第 10 节）。

## 3. `collections/<collectionId>/collection.yaml`

V0.1-005 起 `formatVersion` 仍为 `1`，集合树支持两种文件形状，读取时**恰好存在一个** `nodes` 或 `requestIds`：

新格式（树 + revision；`collection.yaml` 是集合内树形引用与顺序的唯一真相源）：

```yaml
formatVersion: 1
id: col-0123456789abcdef0123456789abcdef
name: My Collection
revision: rev-0123456789abcdef0123456789abcdef
nodes:
  - kind: request
    requestId: req-0123456789abcdef0123456789abcdef
  - kind: folder
    id: fld-0123456789abcdef0123456789abcdef
    name: Auth
    children: []
```

旧格式（M0 基线沿用；只读兼容）：

```yaml
formatVersion: 1
id: col-default
name: Default
requestIds:
  - req-4c6f0e7b2c2d4f6e9d8a1b2c3d4e5f60
```

- 目录名必须等于 `id`；`id` 为历史 `col-default` 或 `col-<32 位小写十六进制>`。
- **新树模型**：`CollectionNode` 为带 `kind` 判别字段的联合 `{kind: folder, id: fld-<32hex>, name, children: CollectionNode[]}` 或 `{kind: request, requestId: req-...}`。数组顺序就是显示顺序；不使用 `sortOrder` 数字字段。`requestIds` IPC 字段由 `nodes` 按 DFS 前序派生，旧响应消费者仍可读取。
- **新旧兼容与校验**：同时存在 `nodes` 与 `requestIds`、两者都缺失、旧格式携带 `revision`、新格式缺少/非法 `revision`、未知字段（`deny_unknown_fields`）、非法 ID、文件名与 `id` 不一致、重复文件夹 ID、重复请求 ID、请求引用不存在或请求文件不可读/损坏、非法名称、节点数超过 5000、文件夹嵌套深度超过 8 均返回 `STORAGE_ERROR`（`formatVersion != 1` 仍为 `UNSUPPORTED_FORMAT`），不静默修复。
- **旧文件只读不改写**：读取旧 `requestIds` 文件时映射为根层 request 节点，顺序严格等于原 `requestIds`，集合 `revision` 为 `null`；仅 `workspace_open`/读取不会重写既有字节。首次树变更（建/删文件夹、树移动、集合重命名、请求删除、新请求保存含 placement 等）或新建请求时原子升级为新格式并生成 `rev-<32hex>`；之后每次 `collection.yaml` 变更推进 revision。
- 目录/集合与请求文件的关系：请求内容与请求名称的唯一真相源仍是 `collections/<collectionId>/requests/<requestId>.yaml`；`collection.yaml` 只保存请求引用与顺序。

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
# formFields 仅在有表单字段时写入；旧文件缺少该字段或缺少 bodyKind 时默认 none/空数组
# formFields:
#   - key: field
#     value: value
#     enabled: true
# V0.1-007 扩展字段均可省略；缺失时默认 [] / [] / null / '' / null
# pathParams:
#   - key: id
#     value: '42'
#     enabled: true
# multipartFields:
#   - key: file
#     kind: file          # text | file
#     value: aGVsbG8=     # 文件内容为有界标准 Base64；text 为原文
#     fileName: hello.txt
#     contentType: text/plain
#     enabled: true
# bodyFileName: null
# graphqlVariables: '{}'
# graphqlOperationName: null
preRequestScript: null
postResponseScript: null
timeoutMs: 30000
```

字段语义：

- `formatVersion`：必须等于 `1`。
- `name`（可选，V0.1-005）：请求显示名，1..=128 字节（去除首尾空白后）、不得含控制字符；旧请求文件缺失即 `None`，重新保存未填 `name` 时保持省略（不写入 `name` 键）。缺名不阻塞旧请求加载或执行，侧栏回退显示 `METHOD + URL`。
- `id`：稳定字符串 `req-<32 hex>`；文件名必须为 `<id>.yaml`。文件内 `id` 与文件名/`requestIds` 任一不一致都会拒绝加载。ID 只允许 ASCII 字母、数字、`-`、`_` 且必须以 `req-` 开头，防止路径穿越。
- `revision`：每次成功保存生成新的 `rev-<32 hex>`，用于乐观并发。请求内容更新后 revision 必变。
- `method`：固定白名单 `GET` / `POST` / `PUT` / `DELETE` / `PATCH` / `HEAD` / `OPTIONS` 七种；校验大小写不敏感，保存、读取与执行快照统一归一化为大写（例如 `patch` → `PATCH`）。空方法或白名单外方法（如 `TRACE`、`CONNECT`、含空格）返回 `INVALID_INPUT`（字段 `method`）；UI 下拉同步提供七项。
- `url`：必须是带 host 的绝对 `http://` 或 `https://` URL，最长 8192 字节，不允许首尾空白。
- `query`、`headers`：有序数组，保留重复项、空值和 `enabled`。禁用的 header/query 行原样保存，但执行时不发送/不合并。启用 header 必须满足 HTTP token 名称与值校验（禁止 CR/LF/NUL）。
- `bodyKind`：`none` / `json` / `raw` / `formUrlEncoded` / `xml` / `binary` / `graphql` / `formData`（V0.1-007 新增后 4 种；UI 把 `raw` 显示为 **Text**）。JSON 模式执行前校验 `body` 是合法 JSON，保留原始文本不重排；未显式提供首部 `Content-Type` 时执行快照补充 `Content-Type: application/json`。Raw/Text 模式原样发送文本；XML 模式原样发送文本并在无启用 `Content-Type` 时补充 `application/xml; charset=utf-8`。`formUrlEncoded` 模式使用独立的 `formFields` 数组（`KeyValue` 语义：`key`/`value`/`enabled`），按 W3C `application/x-www-form-urlencoded` 编码（空格为 `+`，其他字节按 UTF-8 百分号编码；例如 `&`→`%26`、`=`→`%3D`、`+`→`%2B`、`%`→`%25`、中文按 UTF-8 百分号编码）；禁用行不参与编码，重复 key 按顺序保留，空表单（或无启用行）编码为空正文。`formFields` 在 YAML 中始终保留禁用行；字段为空时省略该键以保持旧文件简洁。旧文件缺少 `formFields` 或 `bodyKind` 时分别默认空数组 / `none`（向后兼容）。Binary/GraphQL/multipart 规则见 §14。
- `formUrlEncoded` 的 `Content-Type` 规则（保存校验与执行快照共用）：没有启用的 `Content-Type` 请求头时，执行快照自动补充 `Content-Type: application/x-www-form-urlencoded`；已有启用且媒体类型兼容（忽略大小写与 `; charset=...` 参数）的 `Content-Type` 时保留该头且不重复添加；已有启用但冲突的 `Content-Type`（如 `application/json`、`text/plain`）时返回 `INVALID_INPUT`（字段 `headers[i].value`），不静默覆盖；禁用的 `Content-Type` 行忽略。`body` 字段在 `formUrlEncoded` 模式下不参与执行，表单内容以 `formFields` 为准。
- `preRequestScript` / `postResponseScript`：为 Postman 脚本兼容保留的文本。M0 执行快照中有禁用的 Hook 槽位，不包含任何 JavaScript 引擎，脚本文本永不执行。
- `timeoutMs`：整数毫秒，范围 `1..=300000`，默认 `30000`。超时同时覆盖等待响应头与下载正文的总时长。
- `authRef`（可选，V0.1-003）：认证配置 id（`auth-<32hex>`）或省略/空字符串表示无认证；旧请求文件缺少该字段时默认无认证。保存/执行校验 `authRef` 语法与存在性（不存在返回 `AUTH_NOT_FOUND`），并在认证会注入的 Header 与手写启用 Header 同名（忽略大小写）时返回 `INVALID_INPUT`（字段 `headers[i].value`）；认证配置的 SecretRef 仅保存在 `authConfigs/<authId>.yaml`，请求文件不包含任何密钥值或 SecretRef 明文。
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

- `version` 必须为 `1`；`kind` 为 `createRequest`、`initWorkspace`、`createEnvironment`、`deleteEnvironment`（V0.1-002）、`createAuthConfig`/`deleteAuthConfig`（V0.1-003），以及 V0.1-005 追加的 `createCollection`、`deleteCollection`、`deleteRequest`；旧记录 JSON 形状保持兼容（未使用字段不序列化，读取时允许缺省）。
- `requestId` 必须匹配 `req-` 安全 ID；`createRequest` 必须且只能带 `collectionId`（安全 ID），`initWorkspace` 必须且只能带 `workspaceId`（`ws-` 安全 ID），`createEnvironment`/`deleteEnvironment` 必须且只能带 `environmentId`（`env-` 安全 ID）。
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

写入顺序：写恢复记录 → 写 seed 请求 → 写 `collection.yaml` → 写默认环境 `environments/env-default.yaml` → 写 `apix.yaml`（**提交点**，含 `environments: [env-default]` 与 `activeEnvironment: env-default`）→ 删除恢复记录。

- 同步失败（任一步）：返回 `STORAGE_ERROR`；尽力回滚删除本次 seed 请求、`collection.yaml` 与默认环境文件（并清理空目录），回滚成功后删除恢复记录（下次 `open` 可干净重建）；回滚失败则保留恢复记录，由下次 `open` 用记录中的 ID 完成确定性初始化。
- 崩溃后恢复（记录存在时）：
  - `apix.yaml` 存在 → 初始化已提交：只删除陈旧记录，不重写任何 YAML。
  - `apix.yaml` 缺失 → 用记录中的 `requestId`/`workspaceId` **确定性地完成初始化**：补写缺失的 seed 请求（已有则复用）、写 `collection.yaml`、补写缺失的默认环境文件（已有则复用）、写 `apix.yaml`、删除记录。任一步失败返回 `STORAGE_ERROR` 并保留记录供下次重试；因此半完成初始化不会以“引用缺失请求/缺失环境”或加载失败的形式出现。

### 6.3 陈旧临时文件

- 本应用临时文件命名严格匹配 `.<base>.<32 位小写十六进制>.tmp`：`base` 非空、长度 ≤255、仅 ASCII 字母数字与 `.` `-` `_`，整体必须是单个文件名。不匹配的用户文件（如 `notes.tmp`、`.hidden.tmp`、`.foo.tmp`、大写 hex、`.tmp.txt`、无前导点等）永不删除。
- `open`/`save_request` 在持工作区锁时递归清理工作区根下匹配的残留 `.tmp`（不跟随符号链接、不匹配目录）。
- 清理只按文件名模式匹配，不解析/不覆盖任何用户 YAML；与恢复记录的交互顺序为先清理临时文件、再恢复事务。

### 6.4 环境创建与删除（`createEnvironment` / `deleteEnvironment`）

- 新建环境：写恢复记录 → 写 `environments/<envId>.yaml` → 更新 `apix.yaml` 的 `environments` 追加 id 且 `activeEnvironment = envId`（**提交点**）→ 删除恢复记录。
  - 同步失败：尽力删除未提交的环境文件；删除成功则删除恢复记录，删除失败则保留记录由下次 `open` 重试。
  - 崩溃恢复：`apix.yaml` 已引用且文件有效 → 已提交，仅删除记录；引用存在但文件缺失/损坏 → 从列表移除悬空引用并按回落规则修正 `activeEnvironment`，清理坏文件后删除记录；未引用 → 删除孤儿环境文件（失败则返回 `STORAGE_ERROR` 并保留记录），成功后删除记录。
- 删除环境：先校验目标存在且文件有效 → 写恢复记录 → 更新 `apix.yaml` 移除 id（若为激活环境则回落为剩余列表第一个，否则 `null`；**提交点**）→ 删除环境文件 → 删除恢复记录。
  - 提交点写入失败：删除恢复记录并返回错误（环境未变）。
  - 提交点成功后环境文件删除失败：保留恢复记录并返回 `STORAGE_ERROR`；下次 `open` 看到列表已不引用该 id 时重试删除孤儿文件，成功后删除记录。
  - 崩溃恢复：列表仍引用且文件有效 → 删除未提交，仅删除记录；引用存在但文件缺失/损坏 → 剔除引用并修正激活回落，删除坏文件后删除记录；已不引用 → 删除残留文件后删除记录。
- 更新环境（改名/变量）与切换激活环境只原子替换单个文件（环境 YAML 或 `apix.yaml`），不需要恢复记录；所有环境写操作与请求保存共用同一 `.apix/workspace.lock` OS 锁与进程内互斥锁。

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
- **环境与变量扩展点（V0.1-002/V0.1-004）**：环境文件为独立 YAML，`formatVersion: 1` 不递增；V0.1-004 以向后兼容方式扩展为 `plain`/`secret` 两类变量（secret 只存 `secretRef`，明文只在 OS Keychain；见 §10.4）。仍不改变既有单次插值、未解析错误与脱敏语义；集合级/请求级/全局变量作用域与动态变量不在当前范围。环境变量内容不进入 SQLite。

## 10. 环境与变量（V0.1-002 + V0.1-004 敏感变量扩展）

### 10.1 环境文件 `environments/<envId>.yaml`

```yaml
formatVersion: 1
id: env-2b7d6f3a4c5e4b6a8d9c0e1f2a3b4c5d
revision: rev-91c2d3e4f5a6478b9c0d1e2f3a4b5c6d
name: Staging
variables:
  - key: host
    enabled: true
    value: staging.local          # plain：旧字段形状，缺省 valueKind 视为 plain
  - key: api_token
    enabled: true
    valueKind: secret             # secret：只序列化 secretRef，绝不序列化 value
    secretRef: keychain://apix-rust/env/env-2b7d6f3a4c5e4b6a8d9c0e1f2a3b4c5d/api_token
```

- 文件名必须为 `<id>.yaml`（`environments/<id>.yaml`），文件内 `id` 必须与文件名一致；`id` 使用安全 ID 语法：`env-` 前缀后仅 ASCII 字母、数字、`-`、`_`，长度 `> 4` 且 `<= 64`，禁止路径分隔符、`..` 等；新建时生成 `env-<32 hex>`。
- `formatVersion` 必须为 `1`，否则 `UNSUPPORTED_FORMAT`；`revision` 每次成功更新生成新 `rev-<32 hex>`，用于乐观并发。
- `name`：去除首尾空白后 1..=128 字节、单行、不含控制字符；应用层校验失败返回 `INVALID_INPUT`（字段 `name`）。
- `variables`：有序数组，每项为 `EnvironmentVariable { key, enabled, valueKind?: plain|secret（缺省 plain）, value?, secretRef? }`，保留顺序、重复 key、禁用行与空值；不进入 SQLite。启用行的 `key` 必须匹配 `[A-Za-z_][A-Za-z0-9_]*` 且不超过 64 字节（`variables[i].key` 校验失败返回 `INVALID_INPUT`）；禁用行原样保留但不参与解析。
- **plain / secret 互斥校验**（领域层 + 存储读取双重校验）：plain 必须有 `value` 且不得有 `secretRef`；secret 必须有规范 `secretRef` 且不得有 `value`。任何违反（含旧式 secret 条目夹带 `value`、plain 条目夹带 `secretRef`、未知字段 `deny_unknown_fields`、`secretRef` 非规范或与 key/envId 不匹配）均返回 `STORAGE_ERROR`，不静默改写。
- **旧文件向后兼容**：缺 `valueKind`/`secretRef` 的旧条目按 plain 读取并保留原 `value`；plain 条目序列化时省略 `valueKind`/`secretRef`（保持旧形状）；secret 条目序列化为 `{key, enabled, valueKind: secret, secretRef}` 且省略 `value`。`formatVersion` 保持 `1`。
- 读取时校验 `formatVersion`、安全 ID、文件名=id、`revision` 非空与内容合法性；损坏/不一致返回 `STORAGE_ERROR`，不静默改写。

### 10.2 环境 CRUD 规则

- 列表按 `apix.yaml` 的 `environments` 顺序返回，`activeEnvironmentId` 来自 `activeEnvironment`（可为 `null`）。
- 新建环境总是追加到列表末尾并设为激活环境（`activeEnvironment = 新 id`）。
- 更新环境要求 `baseRevision` 必填且等于当前 `revision`，否则 `SAVE_CONFLICT`，`details.currentRevision` 为当前 revision；更新只原子替换该环境文件。
- 删除激活环境后，`activeEnvironment` 回落为剩余列表的第一个环境（按 `environments` 顺序）；无剩余环境时为 `null`（显式保留空列表，下次启动不会重建默认环境）。删除非激活环境不改变 `activeEnvironment`。
- 切换激活环境要求目标存在且文件有效，仅原子写 `apix.yaml`。
- 环境操作接口错误：不存在环境返回 `ENVIRONMENT_NOT_FOUND`（`retryable=false`），非法 id 返回 `INVALID_INPUT`（字段 `environmentId`），锁超时 `WORKSPACE_LOCKED`，I/O/格式/恢复记录问题 `STORAGE_ERROR`。
- 只读读取激活环境变量（保存校验与执行快照使用）不获取工作区写锁：`apix.yaml` 缺失时视为空变量，激活引用悬空返回 `STORAGE_ERROR`；所有环境写操作均持锁并先执行 `prepare_workspace()`（临时文件清理→恢复记录→初始化→旧工作区默认环境迁移）。

### 10.3 变量引用语法与解析（单次、非递归）

- 语法：`{{name}}`，`name` 与启用变量名规则一致；仅当前激活环境参与解析，禁用变量行不参与；同名重复启用行以**第一个**为准。
- 转义：`\{{` 输出字面 `{{`，`\}}` 输出字面 `}}`；未配对的 `}}` 原样保留；`{{` 未闭合、空名 `{{}}`、非法变量名均返回 `VARIABLE_UNRESOLVED`（`retryable=false`）。
- 单次左到右扫描：替换值不会再被扫描（值内含 `{{other}}` 保持字面，不递归解析）。
- 扫描字段：`url`；`query` 所有行的 `key`、`value`（含禁用行）；`headers` 所有行的 `key`、`value`（含禁用行）；`bodyKind` 为 `json`/`raw` 时的 `body` 文本；`bodyKind` 为 `formUrlEncoded` 时 `formFields` 所有行的 `key`、`value`。禁用的变量行不参与，禁用 query/header 行仍被扫描（保存时不能带未解析引用）。
- 顺序唯一：保存（`request_save`）与执行（`request_execute`）先插值得到 resolved draft → 方法大写归一 → 对 resolved 内容做 `validate_request_content`（插值后的 URL 可能在替换后才合法/非法）→ 执行快照再调用 `resolve_url` 合并 URL query 与独立 query 并对最终 URL 重新校验。
- 未解析/非法引用在保存校验与执行快照两处拦截，返回 `VARIABLE_UNRESOLVED`；`fieldErrors[].field` 为字段路径（如 `url`、`query[0].key`、`headers[1].value`、`body`、`formFields[0].value`），`message` 仅包含变量名或固定语法描述（如 `Unresolved variable: missing`、`Unclosed variable reference`），**不包含变量值、完整 URL 或 query 串**；被拦截的执行不发送任何网络请求、不产生历史记录。
- 原请求模板按未插值文本保存（`request_save` 写入原 draft，不写入解析后的值）；历史/日志/错误进入前沿用既有脱敏：`finish_execution` 对解析后快照的 URL query 值与敏感 Header 做 `[REDACTED]`，错误/history 摘要不包含变量值。
- 仅环境作用域；动态变量、集合/全局/请求级变量、导入导出、Mock/测试/压测变量、formatVersion 2/W0 布局不在当前范围。secret 变量解析与脱敏见 §10.4。

### 10.4 敏感环境变量（secret）与 SecretRef（V0.1-004）

- **唯一 SecretRef 格式**：沿用 `keychain://apix-rust/<account>`；环境 secret 变量账号由服务端确定性推导为 `env/<envId>/<normalizedKey>`，不接受调用方传入 `secretRef` 或明文（`environment_update` 对 secret 行的 `value`/`secretRef` 或 plain 行的 `secretRef` 返回 `INVALID_INPUT`）。
- **normalizedKey 规则**：若变量名本身是合法账号段（ASCII 字母/数字/`-`/`_`，1..=64 字节）且不以保留前缀 `sha256-` 开头，则原样使用（可逆）；否则映射为 `sha256-<SHA-256(envId字节 ‖ 0x00 ‖ key UTF-8 字节) 前 32 位小写 hex>`。直接名与哈希名命名空间以 `sha256-` 前缀隔离，因此不会碰撞；哈希名不可逆但跨进程/平台稳定可重现。实现为 `apix-core::domain` 内纯标准库 SHA-256，不引入新依赖；启用变量名仍遵守 V0.1-002 `{{name}}` 的 ASCII 标识符规则（禁用行可保留任意 key 并同样获得稳定哈希引用）。
- **写入/清除/状态**：`environment_set_secret` 值必须 1..=4096 字节且不含 NUL/CR/LF，写入/覆盖 `env/<envId>/<normalizedKey>`；`environment_clear_secret` 幂等；均返回最新环境列表且只含 `secretConfigured` 布尔状态，不回显明文；不提供读取明文出口。`environment_list` 探测每个 secret 行 `get_secret(...).is_ok()`，任何错误视为未设置。`environment_set_secret`/`environment_clear_secret` 要求目标环境存在且对应 key 是已保存的 secret 行（否则 `INVALID_INPUT` 字段 `key`；环境不存在 `ENVIRONMENT_NOT_FOUND`）。
- **解析时机与失败**：`resolve_request_draft_variables` 只在实际引用 `{{name}}` 时经 `KeychainPort::get_secret` 取 secret 明文（仅内存；未引用的 secret 行不触发读取），明文不落盘。读取失败（不存在/不可用/IO）分别返回 `SECRET_NOT_FOUND`/`KEYCHAIN_UNAVAILABLE`/`STORAGE_ERROR`（`retryable=false`，固定消息，不含 secret 值/URL），在保存校验与执行快照两处拦截，不发送、不产生执行事件或历史。
- **重命名/删除/改类型策略**：不静默迁移密钥。`environment_update` 对比更新前后的 secret 账号集合，被重命名、删除或改为 plain 的旧账号被 best-effort 删除；新 key 的 `secretConfigured` 显示为 `false`，需重新写入密钥（UI 状态徽标显示“未设置”，提示先保存环境再写入密钥）。删除失败写入清理账本 `accounts` 并在后续 `environment_list`/`auth_list` 重试。
- **删除环境级联清理**：删除环境后 best-effort 删除其全部 secret 账号（规范账号 + `env/<envId>/` 前缀匹配；`list_accounts` 失败也记入账本），失败写入 `.apix/keychain-cleanup.json`（只含 auth/env 前缀与账号名，绝不含密钥值），账本前缀校验同时接受 `auth/<authId>/` 与 `env/<envId>/`；后续 `environment_list`/`auth_list` 开头重试，成功清空后删除文件。
- **脱敏**：执行快照记录本次解析出的全部 secret 明文值（`sensitive_values`，含认证密钥）并手写 `Debug` 脱敏；`request_digest_with_redactions` 扩展接收敏感值集合，对 URL（含 percent-encoded 的 query/path/fragment）、Header key/value 做值替换，同时沿用 `sensitive_headers`/`sensitive_queries` 整值脱敏；请求正文不进入历史/SQLite。错误消息只含字段路径/变量名或固定描述。

## 11. 认证配置与密钥（V0.1-003）

### 11.1 认证文件 `authConfigs/<authId>.yaml`

```yaml
formatVersion: 1
id: auth-0123456789abcdef0123456789abcdef
revision: rev-91c2d3e4f5a6478b9c0d1e2f3a4b5c6d
name: GitHub
type: bearer           # bearer | basic | apiKey
tokenSecretRef: keychain://apix-rust/auth/auth-0123456789abcdef0123456789abcdef/token
```

```yaml
# basic
formatVersion: 1
id: auth-11111111111111111111111111111111
revision: rev-2b7d6f3a4c5e4b6a8d9c0e1f2a3b4c5d
name: Basic auth
type: basic
username: alice
passwordSecretRef: keychain://apix-rust/auth/auth-11111111111111111111111111111111/password
```

```yaml
# apiKey（apiKeyLocation: header | query）
formatVersion: 1
id: auth-22222222222222222222222222222222
revision: rev-3c8e7a5b6d4f3e2a1b0c9d8e7f6a5b4c
name: Header key
type: apiKey
apiKeyName: X-Api-Key
apiKeyLocation: header
apiKeyValueSecretRef: keychain://apix-rust/auth/auth-22222222222222222222222222222222/apiKey
```

- **SecretRef 唯一格式**：`keychain://apix-rust/<account>`；service 固定 `apix-rust`。`account` 为 `/` 分隔的 1..=8 个非空段（总长 ≤160 字节，每段 1..=64 字节，仅 ASCII 字母、数字、`-`、`_`），禁止空段、`.`/`..`、反斜杠、百分号编码、`?`/`#`、空白与控制字符。认证密钥账号由 id/type 确定性推导：`auth/<authId>/token`（bearer）、`auth/<authId>/password`（basic）、`auth/<authId>/apiKey`（apiKey）；删除清理前缀为 `auth/<authId>/`。
- **密钥值三铁律（D-005）**：密钥明文只存在于 OS Keychain（Windows Credential Manager / macOS Keychain，service `apix-rust`，target username 为 `<account>.apix-rust`）；工作区 YAML、`apix.yaml`、SQLite、Blob、日志、历史、事件 payload、错误消息、导出与证据文件均不得出现密钥明文；文件只保存 SecretRef。`AuthConfigFile` 使用 `deny_unknown_fields`，出现未知字段（如 `token`/`password`）即拒绝加载。
- `type` 与字段严格互斥：`bearer` 仅允许 `tokenSecretRef`；`basic` 仅允许 `username` + `passwordSecretRef`（`username` 1..=256 字节，不含 `:` 与控制字符）；`apiKey` 仅允许 `apiKeyName` + `apiKeyLocation` + `apiKeyValueSecretRef`（header 位置要求合法 HTTP token 头名；query 位置不允许空白/控制字符）。任一 `*SecretRef` 必须等于由 `id`/`type` 推导的规范引用，否则视为损坏（`STORAGE_ERROR`）。
- `id` 必须为 `auth-` + 32 位小写十六进制；文件名必须为 `<id>.yaml`，读取时校验文件名与文件内 `id` 一致（不一致返回 `STORAGE_ERROR`），不含路径分隔符或 `..`；文件名/`authConfigs` 列表中的非法 id 不会触发任何路径访问。
- `formatVersion` 必须为 `1`，否则 `UNSUPPORTED_FORMAT`；`revision` 每次成功更新生成新的 `rev-<32hex>`，用于乐观并发；`name` 1..=128 字节、不允许首尾空白或控制字符。
- 密钥值独立于认证配置写入/清除（`auth_set_secret` / `auth_clear_secret`）：值长度 1..=4096 字节且不得包含 NUL/CR/LF；写入为覆盖式；清除对不存在密钥幂等成功；接口只返回最新列表（`secretConfigured: boolean`），不回显明文。`auth_list` 以只读探测 `get_secret` 的结果计算 `secretConfigured`，探测失败（NotFound/Unavailable/Io）均显示未设置；真正写入/清除/执行读取仍返回 `SECRET_NOT_FOUND` / `KEYCHAIN_UNAVAILABLE` / `STORAGE_ERROR`。
- `formatVersion: 1` 不递增；后续扩展认证类型/敏感变量时复用上述 SecretRef 与 KeychainPort，不得改变既有文件语义。

### 11.2 认证 CRUD 事务与崩溃恢复

- 新建认证配置（`createAuthConfig`）：写恢复记录 → 写 `authConfigs/<authId>.yaml` → 更新 `apix.yaml` 的 `authConfigs` 追加 id（**提交点**，并写入该可选字段）→ 删除恢复记录。
  - 同步失败：尽力删除未提交的认证文件；删除成功则删除恢复记录，删除失败则保留记录由下次 `open` 重试；`apix.yaml` 保持原样，不留下孤儿文件或悬空引用。
  - 崩溃恢复：`apix.yaml` 已引用且文件有效 → 已提交，仅删除记录；引用存在但文件缺失/损坏 → 从列表移除悬空引用并删除坏文件/记录；未引用 → 删除孤儿文件（失败则返回 `STORAGE_ERROR` 并保留记录），成功后删除记录。
- 更新认证配置（改名/basic username/apiKey 名称与位置）：要求目标存在、`baseRevision` 等于当前 revision（否则 `SAVE_CONFLICT`，`details.currentRevision` 为当前值）、`type` 不可变更（否则 `INVALID_INPUT` 字段 `type`）；仅原子替换单个认证文件，无需恢复记录。修改 basic username/apiKey 名称或位置不改变 SecretRef 账号，已有密钥继续生效。
- 删除认证配置（`deleteAuthConfig`）：校验目标存在且文件有效 → 写恢复记录 → 更新 `apix.yaml` 移除 id（**提交点**）→ 删除认证文件 → 删除恢复记录。
  - 提交点写入失败：删除恢复记录并返回错误（配置未变）。提交点成功后认证文件删除失败：保留恢复记录并返回 `STORAGE_ERROR`；下次 `open` 看到列表已不引用该 id 时重试删除孤儿文件，成功后删除记录。
  - 崩溃恢复：列表仍引用且文件有效 → 删除未提交，仅删除记录；引用存在但文件缺失/损坏 → 剔除引用并删除坏文件/记录；已不引用 → 删除残留文件后删除记录。
- 所有认证写操作与请求/环境保存共用同一 `.apix/workspace.lock` OS 锁与进程内互斥锁，并先执行 `prepare_workspace()`。旧工作区缺少 `authConfigs` 字段时自动兼容为空列表，不修改既有文件内容；`apix.yaml` 中 `authConfigs` 含非法 id 或重复 id 时返回 `STORAGE_ERROR`。

### 11.3 密钥清理账本 `.apix/keychain-cleanup.json`

```json
{
  "version": 1,
  "prefixes": [
    "auth/auth-22222222222222222222222222222222/",
    "env/env-0123456789abcdef0123456789abcdef/"
  ],
  "accounts": [
    "auth/auth-22222222222222222222222222222222/apiKey",
    "env/env-0123456789abcdef0123456789abcdef/api_token"
  ]
}
```

- 删除认证配置或环境成功后，应用以 **best-effort** 方式清理其名下密钥：删除规范 SecretRef 账号，并尝试用 `KeychainPort::list_accounts` 列出并删除所有以 `auth/<authId>/` 或 `env/<envId>/` 为前缀的账号（NotFound 忽略）。`keyring` 在 Windows/macOS 上不提供平台级账号枚举，生产 `list_accounts` 是进程内 best-effort 注册表；规范账号始终会被直接删除。环境 secret 变量重命名/删除/改类型时被移除的旧账号也写入同一账本（`accounts`）。
- 清理失败（例如 Keychain 暂时不可用）**不阻塞**删除；失败的前缀/账号写入 `.apix/keychain-cleanup.json`（只含前缀与账号名，绝不含密钥值）。后续 `auth_list` 与 `environment_list` 开头重试清理，成功后从账本移除；账本为空时删除该文件。账本损坏/含非法前缀（仅允许 `auth/<authId>/` 与 `env/<envId>/`）或账号/重复项返回 `STORAGE_ERROR`，不会被静默忽略。
- 删除认证配置不会自动重写引用它的请求文件；请求保留原 `authRef`，下次保存/执行校验会返回 `AUTH_NOT_FOUND`（前端在删除后清除下拉选择并标记草稿未保存）。

### 11.4 KeychainPort 端口与平台策略

- `domain::KeychainPort`（`set_secret` / `get_secret` / `delete_secret` / `list_accounts`）与 `KeychainError`（`NotFound` / `Unavailable` / `Io`）定义在领域层；应用与执行仅依赖该 trait，不直接依赖 `keyring`，依赖方向为 domain ← adapters。
- 生产适配器 `adapters::keychain::KeyringKeychain` 使用 `keyring = 3.6.3`（唯一新增直接依赖，`default-features = false`，启用 `windows-native` / `apple-native`，许可证 `MIT OR Apache-2.0` 已核验并追加至 `docs/governance/license-inventory.md`）：Windows 走 Credential Manager、macOS 走 Keychain。`keyring` 未在 Linux 编译；其他平台（含 Linux）所有操作直接返回 `KeychainError::Unavailable` → `KEYCHAIN_UNAVAILABLE`（`retryable=false`，消息 `OS keychain is unavailable`），**绝不静默降级**到 mock 凭据存储或明文文件。
- 错误映射：`NotFound → SECRET_NOT_FOUND`（`Secret was not found`）、`Unavailable → KEYCHAIN_UNAVAILABLE`、`Io → STORAGE_ERROR`（`Keychain operation failed`）；消息与 `details` 均不含密钥值、账号以外的内部信息或底层错误串。
- 测试使用内存 mock `MemoryKeychain`（无 `Debug` 实现，值只在进程内存），覆盖写入/覆盖/读取/删除/不存在/不可用/非法账号；Rust 集成测试还断言执行前后工作区所有文件（YAML/SQLite/Blob/账本）不含任何测试密钥明文。

## 12. V0.1-005 集合树、文件夹与请求排序（formatVersion 1 向后兼容扩展）

- **树模型与顺序**：集合下 `nodes`（以及文件夹 `children`）数组顺序即显示顺序，所有操作保持未涉及节点的相对顺序；新建 sibling 默认按指定 `index` 插入，未指定追加末尾；不按名称自动排序。`requestIds` 仅作为 DFS 前序派生兼容字段。
- **ID / 名称约束**：新集合 ID `col-<32 低位十六进制>`（兼容 `col-default`），文件夹 ID `fld-<32 低位十六进制>` 由服务端生成（调用方不得传新 ID），请求 ID 沿用 `req-` 安全 ID。集合名、文件夹名、可选请求名：去除首尾空白后 1..=128 字节，禁止控制字符；允许中文、空格、重复名称（ID 才是身份）。单集合最多 5000 个节点，文件夹最大嵌套深度 8（根层深度 0；根层文件夹深度 1；文件夹深度 1..=8），超限返回 `INVALID_INPUT`。
- **乐观并发**：`CollectionSummary.revision` 为 `string | null`（旧文件 `null`）。`collection_update`、`folder_create`、`folder_update`、`folder_delete`、`tree_move` 的 `baseRevision` 必须与当前集合 revision 完全一致（旧集合双方均为 `null`），否则 `SAVE_CONFLICT` 且 `details.currentRevision` 为当前值（旧集合为字符串 `"null"`），不写入任何字节。`request_save` 提供 `placement`（仅新请求）时同样校验目标集合 `baseRevision`、集合/文件夹存在与 `index` 范围；缺省 `placement` 保持旧行为：新请求追加到第一个集合根层末尾，旧请求仍按自身 `baseRevision` 乐观并发保存。
- **文件操作与事务**：
  - `collection_update`、`folder_create`、`folder_update`、`folder_delete`、`tree_move` 只原子替换 `collection.yaml`，成功推进 revision，失败不推进。
  - `collection_create`：写恢复记录 `createCollection` → 创建集合目录与空 `collection.yaml`（新格式、空 `nodes`、新 revision）→ 更新 `apix.yaml` 追加 id（提交点）→ 删除恢复记录。提交前失败回滚目录并清记录；重复/崩溃恢复：已被 `apix.yaml` 引用且文件有效则清记录；引用但文件缺失/损坏则移除引用并删目录；未被引用则删孤儿目录。
  - `collection_delete`：仅允许删除空集合（`nodes == []`）且工作区至少保留一个集合，否则 `INVALID_INPUT`（字段 `collectionId`），不删除任何文件。写恢复记录 `deleteCollection` → 更新 `apix.yaml` 移除 id（提交点）→ 删除集合目录 → 删除恢复记录；提交点失败回滚记录；提交后目录删除失败保留记录并由下次 `open` 重试。
  - `request_save` 新建（含 placement）：写恢复记录 `createRequest` → 写请求文件 → 原子更新 `collection.yaml` 树（提交点，新格式并推进 revision）→ 删除恢复记录；同步失败回滚请求文件；恢复规则按树内引用判断提交/孤儿/悬空引用修复。
  - `request_delete`：写恢复记录 `deleteRequest` → 从 `collection.yaml` 树中移除引用（提交点，推进 revision）→ 删除请求文件 → 删除恢复记录；提交点前失败不删除请求文件；提交点后删除失败保留恢复记录，下次 `open` 幂等重试删除。
- **`tree_move` 语义**：只能在同一集合内移动；`targetIndex` 为**先移除被移动节点后**在目标父节点剩余子项中的 0-based 插入位置，等于目标剩余子项数表示末尾；越界返回 `INVALID_INPUT`（字段 `targetIndex`）。同父节点向后移动必须按移除后索引计算（例如 `[A,B,C]` 将 B（index 1）下移使用 `targetIndex=2` 得 `[A,C,B]`，上移使用 `targetIndex=0` 得 `[B,A,C]`）。文件夹不得移入自身或其后代，移动结果不得产生重复/超过深度 8；不提供跨集合移动。
- **错误码**：新增 `COLLECTION_NOT_FOUND`、`FOLDER_NOT_FOUND`（`retryable=false`，固定脱敏消息 `Collection was not found` / `Folder was not found`）；非法名称/非空删除/最后一个集合/非法索引/自后代移动/深度或节点数超限均 `INVALID_INPUT`；并发冲突 `SAVE_CONFLICT`；请求不存在 `REQUEST_NOT_FOUND`；存储/恢复失败 `STORAGE_ERROR`；锁超时 `WORKSPACE_LOCKED`。所有写操作共用 `.apix/workspace.lock` 与进程内互斥锁，失败不写入任何字节。

## 13. V0.1-006 Saved Example / DebugCase（formatVersion 1 从属资产）

- **布局与真相源**：Example 是请求的从属资产，位于 `collections/<collectionId>/requests/<requestId>/examples/<exampleId>.yaml`。请求文件 `requests/<requestId>.yaml` 仍是请求基础定义（方法/URL/Query/Headers/Body/表单/脚本/超时/AuthRef）与名称的唯一真相源；保存、重命名、复制、删除 Example 均不修改请求 YAML、`collection.yaml` 或 `apix.yaml` 结构。Example 不进入集合树。每个请求 0..=200 个 Example。
- **旧工作区兼容**：缺少 `<requestId>/examples/` 目录时视为 0 个 Example。`example_list`/`example_load` 为只读路径，不创建目录、不改写任何字节、不加工作区写锁；首次成功 `example_save` 才创建 `examples/` 目录，失败时若目录为本次新建则尽力移除。`example_list`/`load`/`delete` 只读取 `examples/*.yaml`，忽略目录内非 `.yaml` 文件与子目录。`example_list` 先枚举文件名再读取；若并发 `example_delete` 在枚举后删除某文件导致读取返回 `EXAMPLE_NOT_FOUND`，该条目被跳过，其余条目正常返回而不使整表失败。
- **文件格式**（`deny_unknown_fields`，未知字段/非法 YAML/非法字段/文件名≠id/requestId 不一致均返回脱敏 `STORAGE_ERROR`）：

```yaml
formatVersion: 1
id: ex-0123456789abcdef0123456789abcdef
requestId: req-0123456789abcdef0123456789abcdef
revision: rev-0123456789abcdef0123456789abcdef
order: 1
name: Login success
request:
  method: POST
  url: http://127.0.0.1:8787/login
  query: []
  headers:
    - key: Accept
      value: application/json
      enabled: true
  bodyKind: json
  body: '{"user":"demo"}'
  formFields: []
  preRequestScript: null
  postResponseScript: null
  timeoutMs: 5000
  authRef: null
response:                # 可省略或为 null（仅请求用例）
  status: 200
  headers:
    - key: Content-Type
      value: application/json
  body: '{"ok":true,"userId":1001}'
  bodyTruncated: false
  bodyInvalidUtf8: false
  bodyBytes: '42'        # 规范十进制 u64 字符串（原始响应字节数）
  durationMs: '8'        # 可空规范十进制 u64 字符串
```

- **嵌套规则**：`id` 为 `ex-<32 位小写十六进制>`，新 ID 与 `revision` 由服务端生成；`revision` 为 `rev-<32 位小写十六进制>`，每次更新推进。`requestId` 必须安全且存在于当前集合树，目录/YAML 内 `requestId` 必须一致；更新时 `requestId` 不得改变（换请求调用返回 `INVALID_INPUT` 且不写）。`order` 为 `1..=u32::MAX`，同一请求列表按 `order` 升序、相同按 `id` 升序；新建/复制取同请求当前最大 `order + 1`，更新保留原顺序（服务端不接受客户端 `order`）。`name` trim 后 1..=128 字节、禁止控制字符，允许同名，ID 才是身份。
- **请求快照**：`request` 必须与 `RequestDraft` 的请求内容一致（`method/url/query/headers/bodyKind/body/formFields/preRequestScript/postResponseScript/timeoutMs/authRef`），不含 `id/revision/name/baseRevision`。`example_save` 在 Application 复用与 `request_save` 相同的**解析后内容校验**流水线（`{{var}}` 解析、方法大写归一、URL/Headers/Form/Timeout、AuthRef 存在性与 Header 冲突校验），校验通过后保存**未解析模板**。存储适配器只执行与变量解析无关的**纯结构校验**（`validate_saved_example_request_storage`：method 白名单、非空且 ≤8192 字节 URL、Header 行数 ≤256、启用 Header 名非空且无控制字符、Header 值无 CR/LF/NUL、timeout 范围、authRef 格式），不在 repository 二次解析 JSON Body / URL scheme / Header token，也不检查 authRef 存在性；因此 `body: "{{payload}}"`、动态 Header 名/值、模板 URL scheme/host 等合法未解析模板可原样保存、list、load 与重启后读回。
- **响应快照**：`status` `100..=599`；`headers` 为有序 `{key,value}` 列表（允许重复），写入前校验 key 为合法 HTTP token、value 不含 CR/LF/NUL、数量 ≤256、key+value 总字节 ≤65536（超限 `INVALID_INPUT` 字段 `response.headers` / `response.headers[i].key|value`）；`body` 为当前有界预览文本，UTF-8 字节数上限 262144（超限 `INVALID_INPUT` 字段 `response.body`）；`bodyTruncated` / `bodyInvalidUtf8` 记录来源预览状态；`bodyBytes` 为原始响应字节数字符串；`durationMs` 可空。响应头校验先于脱敏执行；保存响应时不执行网络请求、不调用 `execution_read_body`、不写 `executions` 历史与 Blob。
- **响应头脱敏**：`example_save` 写入前对响应头（大小写不敏感）`set-cookie`、`cookie`、`authorization`、`proxy-authorization`、`x-api-key`、`x-auth-token`、`x-access-token` 将 `value` 替换为 `[REDACTED]`，保留 key 顺序与重复项；正文不脱敏。请求快照保留模板与 `authRef`，不读取/写入环境 Secret/Keychain 明文。
- **乐观并发与锁**：`example_save` 新建要求 `id=null`、`baseRevision=null`（否则 `SAVE_CONFLICT`，`details.currentRevision="null"`）；更新要求合法 `id`、`baseRevision` 非空且等于当前 revision，否则 `SAVE_CONFLICT` 且 `details.currentRevision` 为当前值，不写任何字节。存在但不存在目标时为 `EXAMPLE_NOT_FOUND`；请求不存在为 `REQUEST_NOT_FOUND`；请求已有 200 个 Example 时新建返回 `INVALID_INPUT` 字段 `examples`。`example_save`/`example_delete` 复用 `.apix/workspace.lock` 与原子临时文件替换，并在写前执行 `prepare_workspace()`。
- **请求删除级联（`deleteRequest`）**：提交点仍为从 `collection.yaml` 树中移除引用。提交点前失败请求 YAML 与全部 Example 保留；提交点后先删除 `requests/<requestId>.yaml`，再递归删除 `requests/<requestId>/`（含 `examples/`），任一删除失败保留 `.apix/pending-tx.json` 并由下次 `open` 幂等重试，不恢复已从树移除的引用。恢复路径覆盖“请求 YAML 已删/Example 目录删除失败”与“Example 目录已删/请求 YAML 删除失败”两种中间态。`createRequest` 回滚只清理本次新请求文件/目录，不触碰其他请求的 Example。`collection_delete` 仍只允许空集合并递归删除集合目录。
- **错误码**：新增 `EXAMPLE_NOT_FOUND`（`retryable=false`，固定脱敏消息 `Saved example was not found`）；其余沿用 `INVALID_INPUT`、`REQUEST_NOT_FOUND`、`SAVE_CONFLICT`、`AUTH_NOT_FOUND`、`VARIABLE_UNRESOLVED`、`SECRET_NOT_FOUND`、`KEYCHAIN_UNAVAILABLE`、`WORKSPACE_LOCKED`、`STORAGE_ERROR`。不新增 SQLite 表、Blob 文件或 `ExecutionEvent` 类型。

## 14. V0.1-007 请求编辑器扩展（formatVersion 1 向后兼容扩展）

- **版本与兼容**：`formatVersion: 1` 不变，不新增 Command、不新增 Cargo/npm 依赖；只扩展 `RequestDraft` / `RequestDefinition` / `SavedExampleRequest` 及对应 YAML 字段。旧请求/旧 Example 缺少新字段时默认 `pathParams=[]`、`multipartFields=[]`、`bodyFileName=null`、`graphqlVariables=''`、`graphqlOperationName=null`，读取/列表示例不改写任何字节；保存时为空/空串/null 的字段省略（`skip_serializing_if`），因此旧文件首次保存新字段后仍保持 `formatVersion: 1`。
- **新增字段**（YAML camelCase；`RequestFile` 与 `SavedExampleRequestFile` 同名同形状；`KeyValueFile`、`MultipartFieldFile` 为 `deny_unknown_fields`）：
  - `pathParams: KeyValue[]`（`key/value/enabled`；禁用行保留但不参与占位符匹配）。
  - `multipartFields: MultipartField[]`，每项 `{ key, kind: "text"|"file", value, fileName?: string|null, contentType?: string|null, enabled }`。`text` 的 `value` 为文本；`file` 的 `value` 为有界标准 Base64，`fileName` 必须是单个安全文件名，`contentType` 可选且须为合法 media type；文件内容不写本地路径。
  - `bodyFileName: string|null`：Binary 模式只记录 UI 显示/校验用的单个安全文件名；不写绝对路径。
  - `graphqlVariables: string`、`graphqlOperationName: string|null`：GraphQL 模式变量 JSON 原文与可选操作名。
- **BodyKind 扩展**：
  - `xml`：`body` 原样作为字节发送；无启用 `Content-Type` 时快照补充 `application/xml; charset=utf-8`；显式启用 `Content-Type` 原样保留。
  - `binary`：保存/执行严格校验 `body` 为**规范标准 Base64**（解码后再编码必须完全相等，拒绝空白/非字母表/错误 padding/非零尾位），解码后 ≤ 2,097,152 字节（2 MiB）；执行时直接发送解码后的原始字节；无启用 `Content-Type` 时补充 `application/octet-stream`。
  - `graphql`：`body` 为非空 Query；`graphqlVariables` 为空时执行按 `{}`，非空时必须为合法 JSON **对象**（数组/标量拒绝），≤262,144 字节；`graphqlOperationName` 若提供，trim 后 1..=128 字节且无控制字符。执行时发送标准 HTTP POST JSON envelope `{"query":"...","variables":{...},"operationName":"..."}`（空 operationName 省略）；无启用 `Content-Type` 时补充 `application/json`。不实现 GraphQL schema/introspection/subscription/WebSocket。
  - `formData`：`multipartFields` ≤32 行；启用行字段名 1..=128 字节且无控制字符（键值可重复）；`text` 值 ≤65,536 字节；`file` 须有合法 `fileName`，单个文件解码 ≤2 MiB、全部文件总计 ≤4 MiB。执行时仅编码启用行，使用 CRLF、标准 `Content-Disposition`（`name` 与 `fileName` 对反斜杠/双引号转义并去除 CR/LF）和可选 `Content-Type`；边界为服务端生成的 `----apix-<fnvhex>` 唯一 boundary。**校验按激活模式分流**：仅在 `bodyKind=formData` 时校验 multipart 行内容，禁用行跳过 key/文件名/Base64/Content-Type/大小必填校验（保留行数上限与最终编码跳过）；仅在 `binary` 校验 `bodyFileName` 与规范 Base64；仅在 `graphql` 校验 GraphQL 变量/操作名/非空 Query；Path 参数与通用上限始终校验；Application 保存校验与存储结构校验共用同一规则。若请求有启用的 `Content-Type` 且媒体类型不是 `multipart/form-data`，保存/执行返回 `INVALID_INPUT`（字段 `headers[i].value`）；执行快照移除启用的手写 `Content-Type` 并写入生成的 `multipart/form-data; boundary=...`。**boundary 冲突检查对象是最终写入字节**（转义后的 key/fileName、text 值、有效 Content-Type、解码后的文件字节）；任一包含候选 boundary 时递增 `-N` 后缀重试直到无冲突，`encode_multipart_body` 防御检查使用同一逻辑。
- **Path 参数与占位符**：
  - 占位符只扫描 URL 的 path 部分，支持 `:name`（位于路径段首，`/` 后）与 `{name}`；scheme/host/port/query/fragment 与 `{{envVar}}` 不扫描。`name` 须匹配 `[A-Za-z_][A-Za-z0-9_]*`；剩余未匹配的 `:...`/`{...}` 视为普通文本。
  - 保存校验与执行校验：每个 URL path 占位符必须有**启用的**同名 `pathParams` 行，否则 `INVALID_INPUT`（字段 `pathParams.<name>`，消息 `Path parameter is missing an enabled value`）；`pathParams` ≤64 行、key 合法且全局唯一（含禁用行）、值 ≤2048 字节。
  - 执行顺序：变量解析（含 `pathParams` 值、GraphQL 字段、multipart 文本；文件 Base64 不插值）→ 校验 → 用 `replace_path_placeholders` 替换路径占位符（按 UTF-8 字节进行 path-segment percent-encoding，保留 `A-Za-z0-9-._~`，其余字节编码为大写 `%XX`，`/` 编码为 `%2F`）→ 再 `resolve_url` 合并 query。
  - UI 的“添加缺失项”仅为本地辅助，不改变保存格式；启用的 Path 行参与占位符匹配，禁用行保留在 YAML 但保存/执行校验视为缺失。
- **前端 Body 独立草稿（仅会话态，不改变线格式）**：JSON/Text/XML/GraphQL Query/Binary 在前端按模式维护独立草稿缓存；切换模式保存当前模式内容并恢复目标模式上次内容，Binary Base64/文件名与文本模式隔离，只有当前激活模式的 `body`（及 Binary 的 `bodyFileName`）进入保存/执行/Example 快照；切换请求、加载 Example、新建请求清空缓存，重启后从 YAML/Example 重建。
- **Headers Bulk Edit**：UI 仅对 `headers` 请求头提供多行文本编辑（每行 `Name: Value`，`//` 前缀表示禁用，空行忽略；缺冒号/空名称/控制字符/超过 256 行报本地化错误），应用后仍写回原有 `headers: KeyValue[]` 结构并保留 `enabled` 语义；不引入新 YAML 字段或格式。
- **保存/执行校验与脱敏**：
  - 保存（`request_save`）与执行（`prepare_snapshot`）共用 `validate_request_extension_fields` + `validate_path_placeholders` / GraphQL 变量对象校验 / FormData Content-Type 冲突校验，Application 保存时先归一化可选字段名与 GraphQL 操作名 trim。
  - 存储读取在 `RequestFile::into_definition` 与 `SavedExampleRequestFile` 上执行同一结构校验，非法扩展字段/文件名/Base64/重复 path key/YAML 未知嵌套字段返回脱敏 `STORAGE_ERROR`；不泄漏原始 multipart/binary 正文。
  - 错误、日志、历史摘要与 `ExecutionSnapshot` 的 `Debug` 不输出原始 multipart/binary 请求正文；`ExecutionEvent` 不新增字段/事件类型，新增请求正文只进入执行快照的 HTTP body 与必要的 Content-Type 头。
- **与 Example 的关系**：Example 的 `request` 快照同步包含上述新字段（`SavedExampleRequest` / YAML 默认与省略规则一致），旧 Example 仍可读取；不改变 Example 布局、ID、revision、order、200 上限、脱敏字段集合与确认语义。
- **测试**：`domain.rs::path_placeholders_scan_replace_encode_and_validate`、`body_kind_extensions_validate_binary_graphql_and_multipart`；`contract.rs::request_builder_contract_roundtrips_new_fields_body_kinds_and_legacy_defaults`；`crates/apix-adapters/tests/request_builder.rs`（旧文件不改写、首次保存新字段 formatVersion 1、非法存储/API 校验、真实回环发送 path/headers/Text/XML/Binary/GraphQL/multipart 字节与 Content-Type）。`IPC_CONTRACT_VERSION` 仍为 `"2"`，`WORKSPACE_FORMAT_VERSION` 仍为 `1`。

## 15. V0.1-008 变量作用域与动态变量（formatVersion 1 向后兼容扩展）

- **冻结边界**：工作区仍为 `formatVersion: 1`，IPC 仍为 `"2"`；不引入 v2 信封、不新增 Cargo/npm 依赖、不写 SQLite/Blob/历史变量副本。除 §10.1 既有 Environment plain/secret（Keychain/脱敏语义不变）外，本轮新增作用域只支持 plain 行 `KeyValue { key, value, enabled }`：启用行 `key` 必须匹配 `[A-Za-z_][A-Za-z0-9_]*` 且 ≤64 字节，`value` 为任意 UTF-8 文本（含空串）；禁用行原样保留、不校验、不参与解析；允许重复 key。不得在 plain 行上增加 `valueKind/secretRef/secretConfigured`。
- **Globals：`globals.yaml`（可选，工作区根）**：
  ```yaml
  formatVersion: 1
  revision: rev-0123456789abcdef0123456789abcdef
  variables:
    - key: base
      value: https://api.example.test
      enabled: true
  ```
  缺失时读取为空 `variables: []`、`revision: null`，不创建文件、不改写旧字节；首次 `globals_update` 且 `baseRevision: null` 时原子创建并生成 `rev-<32 hex>`；之后必须匹配当前 revision，否则 `SAVE_CONFLICT` 且 `details.currentRevision` 为当前 revision（不存在时为 `"null"`），失败不写任何字节。文件存在时严格校验 `formatVersion: 1`、规范 revision、variables 行及未知字段，损坏/非法返回脱敏 `STORAGE_ERROR`，不静默修复。`globals.yaml` 不加入 `apix.yaml` 索引；保存 globals 不改写 `apix.yaml`/`collection.yaml`/请求文件。写入复用 `.apix/workspace.lock`、进程内互斥、原子临时文件替换；持锁后统一先执行 `prepare_workspace()`（陈旧 `.tmp` 清理 → `pending-tx.json` 恢复 → 未初始化根目录初始化 → 旧工作区默认环境迁移），再校验/读取/写入，避免绕过恢复流程或留下半提交状态。
- **Collection：`collections/<collectionId>/variables.yaml`（可选）**：
  ```yaml
  formatVersion: 1
  collectionId: col-0123456789abcdef0123456789abcdef
  revision: rev-0123456789abcdef0123456789abcdef
  variables: []
  ```
  缺失时读取为空、`revision: null`，不创建；首次保存原子创建。文件名/`collectionId` 必须匹配存在集合，否则 `COLLECTION_NOT_FOUND`/`STORAGE_ERROR`（应用层非法 id 为 `INVALID_INPUT`）。集合变量 revision 独立于 `collection.yaml` 树 revision：保存集合变量不改写 `collection.yaml`，树操作也不改写 `variables.yaml`。删除集合沿用目录删除/恢复路径一并清理 `variables.yaml`，不新增单独清理命令；文件严格校验与 Globals 相同，不进入 SQLite。`collection_variables_update` 与 `globals_update` 一样持锁后先执行完整 `prepare_workspace()` 流程。
- **Request：请求 YAML 可选 `variables` 字段**：`RequestDraft`、`RequestDefinition`、`SavedExampleRequest`、请求 YAML/Example 请求快照新增 `variables: KeyValue[]`（缺省默认 `[]`，空数组合并省略；旧请求/旧 Example 读取不改字节，首次保存仍为 `formatVersion: 1`）。Request 变量随 `request_save` 一起乐观并发保存并推进请求 revision；`example_save` 写入请求变量快照，加载 Example 恢复快照中的 Request 变量；不另建请求变量文件。仅当前激活请求或新请求草稿的 `variables` 属于 Request 作用域，切换请求不串用。
- **Temporary（仅会话内存）**：`KeyValue[]` 由前端会话持有，可增删/启停，不写 YAML/SQLite/Blob/历史/Example/日志；同一工作区会话跨请求保留，应用重启/工作区重新加载/显式清空后清空，切换工作区不带走。通过 `RequestSaveParams.temporaryVariables`、`RequestExecuteParams.temporaryVariables`、`ExampleSaveParams.temporaryVariables`（均可选，默认 `[]`）传入，仅参与本次保存校验/执行解析；不写回工作区，错误与历史不泄露临时变量值（解析时其值等效敏感值进入脱敏集合）。
- **五层优先级与遮蔽**：固定 `Temporary > 当前 Environment > Request > Collection > Global`。同一作用域按数组顺序第一个 `enabled` 且同名行生效，重复 key/disabled 行保留但不参与解析；高作用域同名完整遮蔽低作用域，不合并。Environment 现有 plain/secret 与 Keychain 读取保持：仅当 secret 真正被引用且赢得优先级时读取 Keychain，被更高作用域遮蔽的 secret 不读取；读出的 secret 值进入 `sensitive_values`，错误/历史/日志不回显。
- **统一装配语义**：`request_save`/`example_save` 与 `request_execute` 共用同一作用域装配与解析实现；已有请求按 requestId 定位所属集合，新请求保存按 `placement.collectionId`（无 placement 用默认第一集合），新请求执行按 `RequestExecuteParams.collectionId`（缺省第一集合）。保存/Example 校验使用确定性动态值；执行使用真实动态值。
- **单次非递归插值与扫描位置**：单次从左到右替换，值不再递归扫描；`\{{`/`\}}` 转义、未闭合/空名/非法名规则沿用。扫描覆盖 V0.1-007 全部可插值位置：`url`、`query` key/value、`headers` key/value、`pathParams` key/value、JSON/Text/XML/GraphQL body、`formFields`、启用 multipart 文本行 `value`、`graphqlVariables`、`graphqlOperationName`；Binary/multipart 文件 Base64 不扫描。
- **动态变量**：保留名仅 `{{$guid}}`（小写 UUID v4）、`{{$timestamp}}`（Unix 秒十进制字符串）、`{{$isoTimestamp}}`（UTC RFC 3339 秒级 `...Z`）、`{{$randomInt}}`（`0..=1000` 十进制）、`{{$randomAlphaNumeric}}`（单个 ASCII `[A-Za-z0-9]`）。同一解析调用内同一动态 token 多处出现得到同一个值；不同执行重新生成。保存/Example 校验使用确定性验证值：固定 UUID `00000000-0000-4000-8000-000000000000`、`0`、`1970-01-01T00:00:00Z`、`0`、`A`，不消耗真实随机；执行快照使用真实动态值。未知 `{{$foo}}` 返回 `VARIABLE_UNRESOLVED`（只含变量名），不回退为普通变量或原样发送；用户启用变量 key 不得以 `$` 开头。
- **未解析定位与错误**：缺失变量/未知动态/未闭合/空名/非法名返回 `VARIABLE_UNRESOLVED`，`fieldErrors` 逐项指向字段路径（如 `url`、`query[0].value`、`pathParams[0].value`、`headers[1].key`、`body`、`formFields[0].value`、`multipartFields[1].value`、`graphqlVariables`），仅含变量名/固定语法描述与字段路径，不含值、URL、query/header 明文或 secret；被拦截的执行不发请求、不产生历史。前端收到后定位第一项并切到对应参数/Headers/Body 页签、聚焦并临时高亮，Toast 列出变量名与本地化字段描述。
- **兼容与清理**：旧工作区缺新文件/请求 `variables` 时打开不改字节；首次保存才创建对应 v1 文件；临时文件清理匹配 `.globals.yaml.<uuid>.tmp`、`.variables.yaml.<uuid>.tmp` 等既有原子写命名且不删除用户文件（如 `notes.tmp`、`.hidden.tmp`、大写后缀）。测试：`crates/apix-core/src/domain/tests/variable_scope_tests.rs`（五层优先级/遮蔽/首 enabled/disabled/动态/字段定位）、`crates/apix-core/src/contract/tests/scope_contract_tests.rs`（4 个新 Command/DTO/旧缺省）、`crates/apix-adapters/tests/variable_scopes.rs`（旧文件兼容、首次创建/修订/严格校验/并发冲突/隔离/删除清理/临时清理、回环优先级/secret 遮蔽与历史脱敏/动态格式/保存与执行一致）、`crates/apix-adapters/tests/variable_workspace_prepare.rs`（C2：未初始化根目录、pending transaction 恢复、陈旧 `.tmp` 清理与旧环境迁移）、`src-tauri/src/tests/variable_command_tests.rs`、`src/variables.test.tsx` 与 `src/variablesCollection.test.tsx`（C1 跨集合安全确认/在途保存/加载失败/工作区刷新/关闭重开）。

## 16. V0.1-009 网络设置与 Cookie Jar（formatVersion 1 向后兼容扩展）

- **冻结边界**：工作区仍为 `formatVersion: 1`，IPC 仍为 `"2"`；不新增 Cargo/npm 依赖、不新增 `ExecutionEvent` 类型、不改写既有请求/响应/Example/变量/历史语义；不实现系统代理/PAC/代理认证、SOCKS、HTTP/2、TLS 协议版本/密码套件排序、Cookie 导入导出/持久化、证书库持久化。
- **工作区网络默认值：`network.yaml`（可选，工作区根）**：
  ```yaml
  formatVersion: 1
  revision: rev-0123456789abcdef0123456789abcdef
  settings:
    followRedirects: true
    maxRedirects: 5
    preserveMethodOnRedirect: false
    preserveAuthorizationOnCrossHost: false
    removeRefererOnRedirect: true
    retry:
      maxAttempts: 1
      backoffMs: 500
      maxBackoffMs: 30000
      jitter: true
      totalDeadlineMs: null
      allowNonIdempotent: false
    tls:
      insecureSkipVerify: false
    proxy:
      mode: none
      url: null
      noProxy: []
    cookieJar:
      enabled: true
      domainsAllowlist: []
  ```
  缺失时只读返回默认值 + `revision: null`，不创建文件、不改写旧字节；首次 `network_update` 且 `baseRevision: null` 原子创建并生成 `rev-<32hex>`，之后必须匹配当前 revision，否则 `SAVE_CONFLICT`（`details.currentRevision` 为当前 revision 或 `"null"`）。文件存在时严格校验 `formatVersion: 1`、规范 revision、未知字段与字段边界（`maxRedirects 0..=20`、`maxAttempts 1..=10`、`backoffMs 0..=60000`、`maxBackoffMs 0..=300000`、`totalDeadlineMs null 或 1..=300000`；代理 URL 仅 `http/https`、禁止 userinfo、≤2048 字节；`noProxy`/`domainsAllowlist` ≤100 项且为 host 或 `*.suffix`），损坏/非法返回脱敏 `STORAGE_ERROR`，不静默修复。`network.yaml` 不加入 `apix.yaml` 索引、不改写其他文件；写入复用 `.apix/workspace.lock`、进程内互斥、`prepare_workspace()`、原子写与乐观并发；`network_load` 为只读路径，不取写锁。
- **请求级网络覆盖**：`RequestDraft`、`RequestDefinition`、`SavedExampleRequest` 增加可选 `network`（空对象/全部继承时省略，旧请求/旧 Example 缺省为空且不改字节）：
  ```yaml
  network:
    followRedirects: false
    maxRedirects: 3
    preserveMethodOnRedirect: true
    preserveAuthorizationOnCrossHost: true
    removeRefererOnRedirect: false
    retryMaxAttempts: 2
    retryAllowNonIdempotent: true
    tlsInsecureSkipVerify: false
    cookieJarDisabled: true
    proxyMode: inherit
  ```
  所有字段可选；未设置继承工作区默认值，显式 `false`/`0` 是有效覆盖；`maxRedirects 0..=20`、`retryMaxAttempts 1..=10`。请求覆盖随 `request_save` 乐观并发保存并推进请求 revision；Example 保存/加载原样往返；不另建请求网络文件。`timeoutMs` 仍为单次尝试/下载超时；`retry.totalDeadlineMs=null` 时取有效 `timeoutMs`，非 null 时为跨重试总截止时间。
- **证书与私钥（仅会话内存）**：`network.yaml` 只保存布尔/非敏感设置，不保存 PEM、私钥或密码。CA PEM 与客户端证书+私钥组合 PEM 由前端读取文本后传入 `network_certificate_set`，仅保存在后端当前工作区会话内存（进程内、按工作区隔离）；应用重启、切换工作区或显式清除后清空。设置校验非空、UTF-8、≤64 KiB、PEM 标记完整（CA 至少 CERTIFICATE；客户端身份同时含 CERTIFICATE 与 PRIVATE KEY）；失败 `INVALID_INPUT` 且不回显 PEM；执行时 PEM 解析/identity 构建失败映射脱敏 `TLS_ERROR`。不写磁盘/Keychain/SQLite/Blob/日志/历史/证据。
- **Cookie Jar（仅进程内会话内存）**：按工作区隔离，不写 `network.yaml`/请求 YAML/SQLite/Blob/历史/日志/证据；应用重启、切换工作区、手动清除后清空。上限 300 条、单条 ≤4096 字节、总计 ≤64 KiB，过期清理，超限淘汰最旧条目。解析 `Set-Cookie` 的 `name=value`、`Domain`、`Path`、`Max-Age`、`Expires`、`Secure`、`HttpOnly`、`SameSite`；默认 host-only；无 Path 时按请求 URL 目录推导；`Max-Age<=0` 或已过期删除匹配 Cookie；Domain 必须 domain-match 请求 host（IP 仅精确匹配），拒绝明显不合法/TLD-only 的 Domain；域名白名单为空不限制，非空仅允许精确 host 或 `*.suffix`。仅 http/https 发送、`Secure` 仅 https、按 path 长度降序拼接；请求已有启用手动 `Cookie` 头时手动头优先且不自动追加，但仍捕获 `Set-Cookie`；跨 host 重定向丢弃手动 Cookie，Jar Cookie 按目标 host 重算。`cookie_jar_list` 只返回脱敏视图（`valueMasked` 固定 `••••`），不返回原始 value；`Cookie`/`Set-Cookie` 在 debug/历史/Tauri 响应头保留既有脱敏语义，live 响应 Cookies 页签不持久化到历史。
- **执行语义**：HTTP 适配器内手动重定向循环（相对 Location、仅 http/https、`maxRedirects` 限制，0/关闭/超限返回最后 3xx；301/302/303 默认改 GET 丢弃正文、HEAD 保持、`preserveMethodOnRedirect` 可保留；307/308 保持；跨 host 默认移除 Authorization、始终移除 Proxy-Authorization、按配置移除 Referer；每跳重算 Host 与 Jar Cookie）。重试仅幂等 `GET/HEAD/OPTIONS/PUT/DELETE` 默认启用，`POST/PATCH` 需 `allowNonIdempotent=true`；可重试 `CONNECT_FAILED`/`TIMEOUT`/`TRANSPORT_ERROR` 与 HTTP `429/502/503/504`，不重试 `TLS_ERROR`/`INVALID_INPUT`/`VARIABLE_UNRESOLVED`/其他 4xx；退避 `min(maxBackoffMs, backoffMs * 2^(attempt-1))` ±20% 抖动并尊重 `Retry-After`（秒/HTTP-date，上限 `maxBackoffMs`）；取消在重定向/退避/尝试/流式阶段立即生效；流式正文开始后不重试。TLS 默认系统/webpki 信任；会话 CA 通过 `add_root_certificate` 加载；会话客户端身份用于 mTLS；`insecureSkipVerify` 只能显式开启。代理 `mode=custom` 使用 reqwest HTTP(S) 代理，`noProxy` 按精确 host/`*.suffix` 绕过，请求 `proxyMode=direct` 绕过全局代理；`none`/direct 保持 `.no_proxy()`。
- **测试**：`crates/apix-core/tests/network_domain.rs`（默认值/边界/覆盖合并/退避与 Retry-After/PEM/Cookie Jar 解析/域名/白名单/容量/脱敏）；`crates/apix-adapters/tests/network_config.rs`（network.yaml 延迟创建/严格 YAML/冲突/prepare_workspace、请求覆盖与 Example 往返）；`crates/apix-adapters/tests/network_runtime.rs`（重定向矩阵/重试计数与取消/TLS CA+insecure+mTLS+损坏 PEM/代理与 noProxy/direct/Cookie Jar 捕获发送手动优先白名单清除与重启隔离）；`src-tauri/src/tests/network_command_tests.rs`；`src/network.test.tsx`（面板加载保存冲突重载/证书/Cookie/请求覆盖/示例/守卫/中英文/执行后刷新）。

## 17. V0.1-010 Auth 扩展与继承（formatVersion 1 向后兼容扩展）

- **冻结边界**：工作区仍为 `formatVersion: 1`，IPC 仍为 `"2"`；不引入 v2 信封/多协议；不实现 OAuth1/Digest/Hawk/AWS Signature/NTLM/ASAP/Akamai EdgeGrid、JWT RS256/ES256、OAuth2 自动内嵌浏览器/本地回环回调服务器、OAuth2 401 自动重放、脚本/断言/Runner/Mock。新增直接依赖仅 `ring = 0.17.14`（`Cargo.lock` 既有）与 `ts-rs` 的 `serde-json-impl` feature；不新增外部包或 npm 依赖。
- **OAuth2 认证文件**（`authConfigs/<authId>.yaml`，`AuthConfigFile` 仍 `deny_unknown_fields`；未知字段/类型与字段混用返回脱敏 `STORAGE_ERROR`）：
  ```yaml
  formatVersion: 1
  id: auth-0123456789abcdef0123456789abcdef
  revision: rev-...
  name: OAuth2 API
  type: oauth2
  oauth2:
    grantType: authorizationCode      # authorizationCode | clientCredentials
    authorizationUrl: https://idp.example.test/authorize
    tokenUrl: https://idp.example.test/oauth/token
    clientId: apix-client
    scopes: [read, write]
    redirectUri: http://127.0.0.1:53682/callback
    tokenEndpointAuthMethod: clientSecretBasic   # none | clientSecretBasic | clientSecretPost
    pkce: true
    audience: null
    extraParams: {}
  ```
  - 校验：`authorizationCode` 必须有 `authorizationUrl`、`tokenUrl`、`clientId`、`redirectUri`（绝对 http/https URL，禁止 userinfo/fragment，≤2048 字节）且 `pkce=true`（S256）；`clientCredentials` 不要求 `authorizationUrl/redirectUri`。`tokenEndpointAuthMethod=none` 为 public client（无 client secret）；`clientSecretBasic/Post` 要求 Keychain 存在 client secret。`extraParams` ≤20 项、键 ≤64 可打印 ASCII、值 ≤1024 字节且无 NUL/CR/LF，禁止保留键 `grant_type/client_id/client_secret/code/redirect_uri/code_verifier/refresh_token/scope/state`。
- **JWT Bearer 认证文件**：
  ```yaml
  formatVersion: 1
  id: auth-11111111111111111111111111111111
  revision: rev-...
  name: JWT API
  type: jwtBearer
  jwtBearer:
    algorithm: HS256
    keyId: null
    issuer: null
    subject: null
    audience: null
    ttlSeconds: 300
    claims: {}
  ```
  - `algorithm` 固定 `HS256`（其他值 `INVALID_INPUT`）；`ttlSeconds 1..=86400`；`claims` 必须为 JSON 对象、序列化后 ≤4096 字节且不含保留键 `iat/exp/nbf/iss/sub/aud`；`keyId ≤128`、`issuer/subject/audience ≤256`。签名密钥由 `auth_set_secret` 写入 Keychain；JWT 签名密钥长度 32..=4096 字节且不含 NUL/CR/LF。
- **确定性 Keychain 账户**（均以 `auth/<authId>/` 开头，`auth_delete` 前缀清理覆盖；文件/日志/历史/错误/事件/导出/证据均不含明文）：
  - 既有 legacy：`token`（bearer）、`password`（basic）、`apiKey`（apiKey）；
  - `auth/<authId>/client-secret`：OAuth2 client secret（仅 confidential client）；
  - `auth/<authId>/access-token`：JSON `{ accessToken, tokenType, expiresAt, scope }`（`tokenType` 仅接受 `Bearer`）；
  - `auth/<authId>/refresh-token`：refresh token 原文；
  - `auth/<authId>/signing-key`：JWT HS256 签名密钥。
- **`secretConfigured` 语义**：bearer/basic/apiKey 为原密钥状态；oauth2 为 client secret 状态（`none` public client 恒 `false`，`auth_set_secret` 返回 `INVALID_INPUT`）；jwtBearer 为签名密钥状态。`AuthConfigView`/`auth_list` 只读探测 Keychain，oauth2 额外返回非敏感 `oauth2Status { accessTokenConfigured, refreshTokenConfigured, expiresAt }`，不回显密钥/Token 明文。
- **OAuth2 会话流程**：Token endpoint 使用 `application/x-www-form-urlencoded` 并复用工作区网络设置（TLS/CA/insecureSkipVerify/proxy/noProxy；不写 Cookie Jar/历史；超时 ≤30s；响应 ≤64 KiB）。`auth_oauth2_begin` 生成随机 `state` 与 43..=128 字符高熵 `code_verifier`、`code_challenge=base64url(SHA256(verifier))`，授权 URL 携带 `response_type=code/client_id/redirect_uri/scope/state/code_challenge/code_challenge_method=S256/audience/extraParams`；待完成会话仅进程内存保存、TTL 10 分钟、单次使用并绑定 `authId`。`auth_oauth2_complete` 解析粘贴回调 URL 的 `code/state/error`，校验 state/TTL/单次使用后以 `authorization_code` + `code_verifier` 交换；拒绝授权/Token endpoint 失败返回固定脱敏 `AUTH_REFRESH_FAILED`（`retryable=false`，消息 `OAuth2 token refresh failed`）；回调格式/state 无效返回 `INVALID_INPUT`（字段 `callbackUrl`）。`auth_oauth2_acquire` 仅 clientCredentials；`auth_oauth2_refresh` 使用 refresh token 刷新（不回显）；`auth_oauth2_clear` 清除 access/refresh token 并保留配置与 client secret。
- **执行期行为**：读取 OAuth2 access token；缺失/已过期（30s skew）且有 refresh token 时刷新一次并更新 Keychain，无 refresh token 返回固定 `SECRET_NOT_FOUND`；刷新失败返回 `AUTH_REFRESH_FAILED` 且不发送请求、不写历史；401 不自动重放。JWT Bearer 在快照准备时用 Keychain 签名密钥生成 `header { alg: "HS256", typ: "JWT", kid? }` + `payload { iat, exp=iat+ttlSeconds, iss?/sub?/aud?, claims }`（Base64URL 无 padding，HMAC-SHA256），注入 `Authorization: Bearer <jwt>`；签名密钥与生成 JWT 进入敏感值集合，历史/日志/错误/证据不回显。缺少密钥/密钥链不可用返回固定 `SECRET_NOT_FOUND`/`KEYCHAIN_UNAVAILABLE`；保存请求/Example 只校验配置/引用/Header 冲突，不要求密钥已写入。
- **认证继承**：
  - `collection.yaml` 根可选 `authMode: none | config` 与 `authRef`（缺省且无 `authRef` = `none`；`inherit` 非法）；文件夹节点可选 `authMode: inherit | none | config`（缺省 `inherit`）与 `authRef`（配置写入、默认继承时省略）。
  - 请求 YAML 与 Example 请求快照可选 `authMode: inherit | none | config`，既有 `authRef` 语义保持（旧文件缺省不改字节）；缺失 `authMode` 时：非空 `authRef` 按旧语义 `config`，否则 `none`（旧请求/旧 Example 绝不自动继承）。
  - 有效认证解析顺序：请求 `config` → 请求 `none` → 请求 `inherit` 沿父文件夹向上找最近 `none`/`config` → 集合根 `config`/`none` → 无认证。`authMode=config` 要求合法且存在的 `authRef`（否则 `AUTH_NOT_FOUND`）；`inherit/none` 要求 `authRef` 为空。Example 保存原始 `authMode`/`authRef`，加载/执行按当前树解析。
  - 保存请求/保存 Example/执行均按**有效认证**做 Header 冲突检查：若有效认证注入 `Authorization`（或 API Key Header）而请求存在同名启用 Header（忽略大小写）返回 `INVALID_INPUT` 字段 `headers[i].value` 消息 `Header conflicts with authentication`。删除配置不自动改写引用，引用缺失配置的保存/执行返回 `AUTH_NOT_FOUND`。
  - 未保存新请求（`draft.id = null`）执行时，执行请求以可选 `RequestExecuteParams.parentFolderId` 携带目标文件夹：后端在目标集合内校验为真实文件夹（格式非法、集合不存在/不匹配、文件夹不存在或把请求 ID 当文件夹均返回脱敏 `INVALID_INPUT`，字段 `parentFolderId`，零网络发送），再按“请求 → 父文件夹最近优先 → 集合根”解析有效认证；`parentFolderId = null` 或缺省表示集合根，旧调用保持兼容。文件夹 `none` 阻断集合根认证继续注入。已保存请求（`draft.id ≠ null`）始终按工作区持久化位置解析，外部 `parentFolderId` 不覆盖真实位置。前端新草稿发送同时携带 `pendingPlacement.collectionId` 与 `parentFolderId`（集合根传 `null`），有效来源摘要、缺失配置与 Header 冲突提示复用同一条文件夹链。
- **测试**：`crates/apix-core/src/domain/tests/auth_ext_tests.rs`（类型/互斥/配置边界/继承矩阵/PKCE/授权 URL/回调/Token 响应/JWT 已知向量）；`crates/apix-adapters/tests/auth_ext_storage.rs`（旧文件字节/新 YAML 严格校验/乐观并发/清理账本/集合与文件夹认证/树移动保留）；`crates/apix-adapters/tests/auth_oauth2_flow.rs`（本地回环 client credentials/授权码+PKCE/refresh/clear/脱敏错误/执行期过期刷新一次/401 不重放）；`crates/apix-adapters/tests/auth_inheritance_execution.rs`（继承矩阵真实回环/未保存新草稿文件夹上下文与非法 placement 零网络/Header 冲突/Example 往返/缺失配置/JWT HS256 与脱敏）；`crates/apix-core/src/contract/tests/scope_contract_tests.rs`（`parentFolderId` 缺省/null/值线形状）；`src-tauri/src/tests/auth_ext_command_tests.rs`；`src/auth.test.tsx`、`src/authPendingFolder.test.tsx` 与 `src/contract/client.test.ts`。

## 18. V0.1-011 导入导出与 `importSource`（formatVersion 1 向后兼容扩展）

- **范围**：cURL 双向、HAR 1.2、Postman v2.1、Postman v3 Local View（基础请求/文件夹/集合变量）与 OpenAPI 3.0/3.1 本地 JSON/YAML 导入；导出仅当前请求 cURL。`formatVersion: 1`、IPC `"2"` 与 SQLite schema 均不变，未新增 `import_jobs` 表、Spec 目录或 `specifications/` 文件。
- **请求可选来源字段**：`RequestDefinition` / 请求 YAML 增加可选 `importSource`，缺省省略，旧请求文件字节不变：
  ```yaml
  formatVersion: 1
  id: req-...
  revision: rev-...
  name: Get user
  method: GET
  url: "{{baseUrl}}/users/{id}"
  query: []
  headers: []
  # ...既有字段...
  importSource:
    kind: openapi        # curl | har | postmanV21 | postmanV3 | openapi
    key: "openapi:GET /users/{id}"
  ```
  - `kind` + `key` 为稳定来源键：Postman v2.1 优先 item `uid`（否则规范化路径），Postman v3 使用相对资源路径，OpenAPI 使用 `method + path`，HAR 使用来源名 + entry 序号 + method + 规范化 URL 的摘要，cURL 使用规范化请求摘要哈希。
  - 普通保存/编辑不会丢失既有 `importSource`；无来源键的旧请求不写入该字段、不改写旧字节。`SavedExampleRequest` 与 Example YAML 不新增该字段，旧 Example 往返保持兼容。
  - 同来源键冲突由应用层在预览与落盘时统一判定：默认 `skip` 跳过并报告；`keepBoth` 新建请求并保留来源键与冲突诊断；不覆盖已有请求。
- **Query 规范化**：导入时 URL 查询串拆为 `url`（不含查询串，保留 fragment）+ 有序 `query[]`。URL 实际出现的参数保持 `enabled: true`，保留重复 key、空值与顺序；仅定义但未出现在 URL 的可选参数写为 `enabled: false` 并产生 `sourceConflict`，不伪造值。执行与 cURL 导出使用同一投影规则，已拆入 `query[]` 的参数不会再次追加到 URL（旧工作区已有 URL 查询行为不变）。
- **批量导入落盘**：`import_apply` 仅创建**新集合**：分配稳定 `col-` / `fld-` / `req-` / `rev-` ID，写 `collections/<collectionId>/collection.yaml`（含嵌套 folder 节点）、按需写 `variables.yaml`（仅集合变量非空时）以及 `requests/<requestId>.yaml`，最后将新集合 ID 追加到 `apix.yaml`。既有集合同名时 `skip` 返回 `IMPORT_CONFLICT`（可改名或选择 `keepBoth`），`keepBoth` 创建带 ` (2)` 等后缀的新集合，不自动复用或覆盖既有集合。
- **导入事务与崩溃恢复**：`.apix/pending-tx.json` 新增 `kind: applyImport` 记录：
  ```json
  {
    "version": 1,
    "kind": "applyImport",
    "collectionId": "col-<32hex>",
    "requestIds": ["req-<32hex>"]
  }
  ```
  写入顺序：journal → 请求 YAML / 可选 `variables.yaml` → `collection.yaml`（集合本身提交点）→ `apix.yaml`（工作区链接提交点）→ 清理 journal。异常同步失败时删除未链接的新集合目录并清理 journal（清理失败保留 journal 待下次恢复）。重开工作区时：
  1. 新集合目录无有效 `collection.yaml` → 删除整个未提交目录与 journal，不留下孤儿请求或 `.tmp`；
  2. `collection.yaml` 有效但尚未写入 `apix.yaml` → 将集合 ID 补写进 `apix.yaml` 完成提交；
  3. `apix.yaml` 已引用且 `collection.yaml` 可读 → 仅清理残留 journal；若引用损坏则移除引用与目录。
  恢复仍复用 OS 锁、`prepare_workspace()`、原子写与临时文件清理；未涉及旧文件字节不变。
- **敏感与限制**：导入不得把 Authorization/Cookie/Proxy 凭据等明文秘密写入请求 YAML、集合变量、设置、预览或报告；敏感值在预览/报告仅显示 `[REDACTED]` 或变量占位并附 `unrecognizedAuth`/敏感诊断。OpenAPI/Postman 集合变量中的敏感值会被清空，需通过 Auth 或环境 secret 另行配置。单次导入总量 ≤ 50 MiB、文件数 ≤ 1000、条目数 ≤ 10000；OpenAPI `$ref` 深度 ≤ 32 且只允许文档内 `#/...`；Postman v3 拒绝 YAML anchor/alias、绝对路径/盘符/`..`/反斜杠/NUL；`import_plan_create` 只读不写工作区；内存计划最多 4 个、TTL 30 分钟，工作区切换失效。

## 19. V0.2-001 S1a：`formatVersion: 2` 模型、纯映射与只读加载（S1a，未激活迁移）

- **范围**：本批次只定义 v2 域模型/文件模型、严格校验、纯函数 v1→v2 映射、v2 加载器对 v1 工作区的只读兼容与 `ensure_writable()` 写守卫。默认 `workspace_open` 与 `FileWorkspaceRepository` 的 v1 读写路径不变；六步迁移编排、备份、journal、原子替换、崩溃恢复与回滚归 S1b；Endpoint/Operation/DataModel/Mock/MCP 语义不在本批。
- **版本常量**：`WORKSPACE_FORMAT_VERSION = 1`（既有 v1 写入不变）、`WORKSPACE_FORMAT_VERSION_V2 = 2`、`MAX_SUPPORTED_WORKSPACE_FORMAT_VERSION = 2`；`IPC_CONTRACT_VERSION` 保持 `"2"`，不新增 Command、权限、SQLite 表、Blob 或依赖。`generate-contract` 输出新增 `WORKSPACE_FORMAT_VERSION_V2 = 2 as const`，错误码不进入生成常量。
- **v2 文件形状**（所有文件 `deny_unknown_fields`，可选字段按 `serde(default/skip_serializing_if)` 省略）：
  - `apix.yaml`：`formatVersion: 2`，`id/name/collections/environments?/activeEnvironment?/authConfigs?` 与 v1 同名同语义；环境/Auth 引用是否存在与列表唯一性严格校验。
  - `collection.yaml`：`formatVersion: 2`、`id/name/revision`（必需规范 `rev-<32hex>`）、可选 `authMode/authRef`、必需 `nodes`（不再接受旧 `requestIds` 形状；未知字段与缺失 revision/nodes 拒绝）。
  - `requests/<requestId>.yaml`：

    ```yaml
    formatVersion: 2
    id: req-...
    revision: rev-...
    name: Get user            # 可选
    description: null         # 可选/省略；迁移不写入
    protocol: http            # S1 仅 http 扩展体可得
    auth:                     # 可选；authMode/authRef 映射
      mode: config            # inherit | none | config，保留显式存在
      ref: auth-...           # 可选
    variables: []             # KeyValue；空省略
    scripts:                  # 可选；保留文本，不执行
      preRequest: null
      postResponse: null
    execution:
      timeoutMs: 30000        # 1..=300000，缺省 30000
      network: {}             # 可选，v1 稀疏覆盖原字段名
    metadata:                 # 可选，空对象省略
      tags: []
      source: { kind: openapi, key: "openapi:GET /users" }  # v1 importSource
      operationKey: null      # 预留稳定操作标识
      createdAt: null         # RFC 3339；迁移不虚构
      updatedAt: null
      updatedBy: user         # user | agent | import | mcp
    extension:
      kind: http              # 必须等于 protocol
      method: GET
      url: "..."
      query: []
      headers: []
      bodyKind: none
      body: ''
      formFields: []
      pathParams: []
      multipartFields: []
      bodyFileName: null
      graphqlVariables: ''
      graphqlOperationName: null
    ```

  - Example：`formatVersion: 2`，`id/requestId/revision/order/name/response` 不变；`request` 为 `RequestContentV2`（只含 `protocol/auth/variables/scripts/execution/extension`，**不含** `id/revision/name/metadata/description`）。
  - `environments/<envId>.yaml`、`authConfigs/<authId>.yaml`、`globals.yaml`、`collections/<id>/variables.yaml`、`network.yaml`：Schema 与 v1 相同，仅 `formatVersion: 2`；secret 行仍只写 `secretRef`，出现明文 `value` 即拒绝。
- **严格校验**：`protocol != extension.kind`、非 `http` 协议、缺 `extension`/`kind`、未知字段、`id`/`revision`/名称非法、URL 空或 >8192 字节、方法白名单外、Header 行数/控制字符非法、timeout 越界、变量 key 非法、auth 组合非法、网络覆盖越界、metadata tags >32/重复/非法、`operationKey` >256、时间戳非 RFC 3339、集合树/文件夹名/深度/认证非法、Example order=0/响应越界等均被拒绝；文件内错误返回 `STORAGE_ERROR`（`fieldErrors` 记录字段路径），`formatVersion` 非 2 返回 `UNSUPPORTED_FORMAT`。存储层校验保持 v1 结构校验语义（模板 URL/`{{payload}}` 等未解析文本合法）。
- **v1→v2 纯映射**（`apix_core::domain::{migrate_request_v1_to_v2, migrate_saved_example_request_v1_to_v2, migrate_saved_example_v1_to_v2, migrate_collection_v1_to_v2}` / `HttpRequestModelMigratorV1ToV2`）：
  - 请求：`id/revision/name` 原值保留；HTTP 字段整体进入 `extension.kind=http`；`authMode/authRef`→`auth.mode/auth.ref` 并保留缺省/显式存在语义；`scripts`、`execution.timeoutMs/network`、`variables`、`metadata.source`（来自 `importSource`）逐项等价；不写入 `description/tags/operationKey/createdAt/updatedAt/updatedBy` 等虚构值。
  - 集合：已有 `nodes` 时 `nodes`、顺序、`revision`、认证设置原样保留；旧 `requestIds` 用 `legacy_request_ids_to_nodes` 升级为根层 request 节点，revision 由调用方提供规范 `rev-<32hex>`（非法返回 `INVALID_INPUT` 字段 `revision`）。
  - 映射成功但显式要求迁移冲突/失败时使用 `MIGRATION_CONFLICT`（`retryable=false`，固定消息 `Workspace migration plan has conflicts`）。
- **加载器分发与只读兼容**（`apix_adapters::workspace::v2::V2Workspace`）：
  - 读取 `apix.yaml` `formatVersion`：`1` → v1 只读句柄（`format_version() == 1`、`is_read_only() == true`），复用 v1 严格读取器，不调用 `prepare_workspace()`、不建 `.apix`/锁、不写任何字节、不支持自动初始化；`load_request`/`load_example` 返回映射后的 v2 域模型；旧 `requestIds` 与 `nodes` 集合形状沿用 v1 解析器兼容路径。
  - `2` → v2 视图（`format_version() == 2`），严格加载根文件、集合、请求、Example、环境、Auth、Globals、集合变量与网络文件并校验引用。
  - 其他版本（0、3+）返回 `UNSUPPORTED_FORMAT`；缺失 `apix.yaml`/损坏返回 `STORAGE_ERROR`。
  - 写守卫：`ensure_writable()` 对 v1 返回 `WORKSPACE_READ_ONLY`（`retryable=false`，固定消息 `Workspace formatVersion 1 is read-only; migrate to formatVersion 2 before writing`，不携带路径/文件名）；`save_request_skeleton` 等写路径在 S1a 仅保留骨架（v1 命中守卫在上述目录/锁/临时文件创建前拒绝，v2 为 `unreachable!`，真实写入在 S1b 激活）。
- **实现位置与测试**：`crates/apix-core/src/domain/{workspace_v2.rs,workspace_migration.rs,limits.rs,hash.rs}`；`crates/apix-adapters/src/workspace/{lock.rs,v2/{mod.rs,files.rs,request_files.rs,loader.rs}}`；测试 `crates/apix-core/src/domain/tests/workspace_v2_tests.rs`、`crates/apix-adapters/src/workspace/v2/tests.rs`、`crates/apix-adapters/tests/workspace_v2_compat.rs`（全部临时目录，不触碰真实 `apix.yaml`）。

## 20. V0.2-001 S1b：六步迁移编排、迁移日志恢复与离线回滚

- **入口（纯 Rust，不接 Tauri Command）**：`apix_adapters::workspace::v2::{migrate_workspace_v1_to_v2(root), resume_migration(root), rollback_migration(root, migrationId)}`；同时导出 `MigrationReport`/`MigrationPlan`/`MigrationAssets`/`MigrationFilePlan`、`BackupManifest`/`BackupManifestFile`、`MigrationJournal`/`MigrationJournalPhase`/`JournalFileEntry`、`MigrationResumeOutcome` 与路径常量。IPC 契约版本仍为 `"2"`，Command/权限/UI/SQLite 均不变；`ensure_writable()` 对 v2 返回 `Ok`，单文件 v2 写入留 S2。
- **六步硬门禁**（全程持有 `.apix/workspace.lock` 排他锁，锁超时返回 `WORKSPACE_LOCKED` 且不写文件；开始前清理本应用 `.<name>.<32hex>.tmp` 残留）：
  1. **扫描 v1 工作区**：复用既有 v1 严格读取器读取 `apix.yaml`、集合（`nodes` 与旧 `requestIds` 两种形状）、请求、Example、环境、Auth、Globals、集合变量与 `network.yaml`；同时执行跨集合重复请求校验；任何损坏/悬空/非法 v1 资产统一返回 `MIGRATION_CONFLICT`（`retryable=false`，固定消息 `Workspace migration plan has conflicts`），不创建备份/staging/journal。
  2. **计划与资产统计**：生成确定性 `MigrationPlan`（源/目标版本、集合/文件夹/请求/Example/环境/Auth/Globals/集合变量/网络/文件计数，逐文件 kind、稳定 ID、源/目标字节数与 SHA-256）；逐文件使用 S1a 纯映射（请求信封、Example `RequestContentV2`、旧集合 `requestIds→nodes` 与 `rev-<32hex>` 生成）并不虚构 metadata 字段。
  3. **校验目标模型与冲突**：把每个目标 YAML 用 v2 严格解析器重新解析并与映射后的域模型逐项相等校验（`WorkspaceFileV2`、`CollectionV2`、`RequestDefinitionV2`、`SavedExampleV2`、`Environment`、`AuthConfig`、`PlainVariableScope`、`NetworkScope`）；失败返回 `MIGRATION_CONFLICT` 且零字节改动。
  4. **哈希备份**：复制全部扫描到的 v1 文件到 `backups/v1-<migrationId>/`（`migrationId` 为 32 位小写十六进制），写入 `manifest.json`：
     ```json
     {
       "version": 1,
       "migrationId": "<32hex>",
       "workspaceId": "ws-...",
       "sourceFormatVersion": 1,
       "files": [{ "path": "apix.yaml", "bytes": 123, "sha256": "<64hex>" }]
     }
     ```
     每个备份文件回读比对字节与 SHA-256，manifest 回读重解析并逐项比对；任一步失败删除本次备份并返回 `STORAGE_ERROR`。备份路径只由校验后的 migrationId 推导，manifest 路径必须为安全相对路径、唯一且包含 `apix.yaml`。
  5. **临时区写出**：在 `.apix/migration/<migrationId>/staging/` 写出完整 v2 树；任一步写失败清理 staging 与本次 backup，原 v1 不变。
  6. **v2 重载校验**：用 `V2Workspace::open(staging)` 以 v2 加载器完整重载 staging（覆盖全部 v2 文件与引用校验），并核对工作区 ID、集合顺序与请求顺序与计划一致；失败清理 staging 与本次 backup，返回 `MIGRATION_CONFLICT`/`STORAGE_ERROR`，原 v1 不变。
  7. **原子替换**：写 `.apix/migration/journal.json`（`phase: applying`，含 `migrationId`、`workspaceId`、推导的 `backupDir`/`stagingDir`、`commitFile: apix.yaml`、`commitSha256` 与每文件目标 SHA-256）→ 按排序逐文件 `atomic_write`+rename（`.<name>.<32hex>.tmp`）→ **最后写根 `apix.yaml` 作为提交点** → 回读校验全部目标哈希 → journal 更新 `phase: committed` → 删除 staging 与 journal，**保留 `backups/v1-<migrationId>/`**。替换失败时立即从已校验备份恢复 v1（恢复成功清理 journal/staging，保留备份；恢复失败保留 journal 供下次 `resume_migration` 重试）。
- **崩溃恢复（`resume_migration(root)`）**：持锁清理陈旧 `.tmp` 后读取严格校验的 journal。提交点判定：`phase == committed` 或根 `apix.yaml` 字节 SHA-256 等于 `commitSha256`。提交点前从校验通过的备份逐文件原子恢复 v1 并回读校验哈希，随后清 journal/staging，返回 `RolledBack`；提交点后不改根文件，仅清 journal/staging，返回 `CleanedCommitted`；无 journal 返回 `NothingToResume`。journal 损坏/未知字段/路径非法或备份缺失/篡改返回 `STORAGE_ERROR` 且不修改根文件；备份始终保留。
- **离线回滚（`rollback_migration(root, migrationId)`）**：持锁校验 migrationId（非法 `INVALID_INPUT` 字段 `migrationId`；存在其他 migrationId 的 journal 时返回 `STORAGE_ERROR` 不写文件）；先验证 manifest 与全部备份文件字节/SHA-256，再逐文件原子恢复到根并回读校验（删除 journal 记录中不属于备份的迁移新增文件，本批迁移不新增路径），清 journal/staging，保留备份可供重复离线回滚；不访问网络/Keychain。
- **错误口径**：扫描/目标冲突 `MIGRATION_CONFLICT`（`retryable=false`）；备份/恢复/校验/IO/journal 损坏 `STORAGE_ERROR`（固定脱敏消息，不含路径）；锁超时 `WORKSPACE_LOCKED`（既有固定消息）；非法 migrationId `INVALID_INPUT`。所有失败路径不留下半 v1/半 v2 可读工作区。
- **实现位置与测试**：`crates/apix-adapters/src/workspace/v2/{migration.rs,journal.rs,backup.rs}`；集成测试 `crates/apix-adapters/tests/workspace_v2_migration.rs`（六步正例与 plan/manifest/根哈希、冲突零改动、staging/backup 故障注入、备份篡改/缺失、崩溃前/后 `resume`、离线 `rollback`、真实子进程持锁；全部临时目录）。

## 21. V0.2-001 S2：Endpoint/Operation 域模型、文件持久化与继承链

- **入口（纯 Rust，不接 Tauri Command）**：`apix_core::domain` 新增 `Endpoint`/`EndpointId`/`EndpointDraft`/`EndpointFolder`/`EndpointNodeV2`/`EndpointTreeV2`/`Override<T>`/`ScriptSlots`/`EndpointMetadataV2`、`is_safe_endpoint_id`、`validate_endpoint_v2`、`validate_endpoint_tree_v2` 与继承解析 `resolve_endpoint_effective`/`resolve_endpoint_in_tree`；`V2Workspace` 新增 `load_endpoint_tree`/`load_endpoint`/`list_endpoints`/`create_endpoint`/`update_endpoint`/`delete_endpoint`/`create_endpoint_folder`/`update_endpoint_folder`/`resolve_endpoint_effective`；导出 `parse_endpoint_file_v2`/`serialize_endpoint_file_v2`/`parse_endpoint_tree_file_v2`/`serialize_endpoint_tree_file_v2`。IPC 契约版本 `"2"`、Command/权限/UI/SQLite/依赖均不变。
- **文件布局**：`collections/<id>/endpoints/<endpointId>.yaml`（单个 Endpoint，`formatVersion: 2`）与 `collections/<id>/endpoints.yaml`（集合级 Folder+Endpoint 混合树，`formatVersion: 2`、`collectionId`、`revision`、`nodes`）。旧 `collections/<id>/collection.yaml` 的 `nodes` 保持只承载 `req-` 请求节点，v1 读写路径与 v1→v2 映射器不改。
- **Endpoint 模型与校验**（文件 `deny_unknown_fields`，可选字段省略）：`id`（`ep-<32hex>`）、`revision`（`rev-<32hex>`）、`name`（trim 后 1–128 字节无控制字符）、`protocol`（必须等于 `operation.protocol`）、`path`（≤8192 字节且无 NUL）、`params`（≤64 行，key 为合法 path 参数名，value ≤2048 字节）、`description`（≤4096 字节无 NUL，可选）、`tags`（≤32 个、≤64 字节、无首尾空白/控制字符、不可重复，可选）、`metadata`（`source/operationKey(≤256)/createdAt/updatedAt(RFC 3339)/updatedBy`，可选；`metadata.tags` 非空拒绝，tags 仅用顶层字段）、`operation`（内嵌 `RequestContentV2` 信封体，复用 S1a 校验，字段错误前缀 `operation.`）。
- **混合树与覆盖三态**：`nodes` 支持 `kind: folder`（`id: fld-<32hex>`、`name`、`authMode: inherit|none|config` + `authRef`、`variables`、`scripts`、`network`、`timeoutMs`、`children` 递归）与 `kind: endpoint`（`endpointId: ep-...`）。`variables/scripts/network/timeoutMs` 使用 `Override<T>` 三态：**键省略 = inherit；显式 `null` = clear（阻断外层）；有值 = set**；`scripts` 支持整块 `null` 及 `preRequest/postResponse` 槽位级三态。约束：节点数 ≤5000、Folder 深度 ≤8、folder id 与 endpoint id 在树内唯一、endpoint id 跨集合唯一、folder id 不与同集合旧 `nodes` 中的 folder id 冲突。
- **继承合并（Endpoint → 父 Folder → 祖 Folder → Collection → 全局缺省）**：
  - **auth**：Endpoint `operation.auth` 缺失/空对象/`mode: inherit` 沿父 Folder（`inherit` 继续）向上，遇到 `mode: none` 阻断返回无认证，遇到 `mode: config` 取 `authRef`（来源标记 Endpoint/Folder/Collection/None）；Folder/Collection 全为 inherit 时落到 Collection 根配置；Collection 禁止 `inherit`。
  - **variables**：按层近→远收集（Endpoint `operation.variables` → Folder 链 `variables` → `collections/<id>/variables.yaml` → `globals.yaml`），同一 key 由近层覆盖远层、未遮蔽的远层行保留、同层重复 key 保留；任一 Folder 的 `variables: null` 阻断后立即停止，不再回退到祖 Folder、Collection 或 Globals（Endpoint 自身行仍保留）。
  - **scripts**：`preRequest` 与 `postResponse` 独立解析，最近的非 inherit 值生效；`Clear` 清空该槽位并阻断外层；Endpoint 的 `Some(text)` 生效、`None` 视为继承；`scripts: null` 同时清空两槽位并阻断外层。
  - **timeoutMs**：Endpoint `operation.execution.timeoutMs` 非默认值 30000 时优先；等于默认 30000 视为未覆盖，沿 Folder 链取最近值；遇到 `Clear` 阻断并回落到默认 30000；全局缺省 30000。
  - **network**：Endpoint `operation.execution.network` 与各 Folder 的 `network` 按 `RequestNetwork` 字段级稀疏覆盖（最近层 `Some` 字段优先）；Folder `network: null` 阻断外层 RequestNetwork 覆盖；结果与工作区 `network.yaml` 的 `NetworkSettings` 通过既有 `apply_request_network` 合成最终网络设置。
- **稳定 ID 与乐观锁**：新建 Endpoint 通过 `UuidGenerator.next_id("ep")` 生成 `ep-<32hex>`（uuid v4），新建/修改 revision 生成 `rev-<32hex>`；`endpoints.yaml` 的 `revision` 为树级乐观锁，`create_*`/`update_*`/`delete_*` 先校验 `baseTreeRevision`（创建时 `None` 表示树文件不存在）再递增，冲突返回 `SAVE_CONFLICT`（`details.currentRevision`，树不存在为 `"null"`）且不改文件；更新 Endpoint 额外校验 `baseEndpointRevision`，不匹配返回 `SAVE_CONFLICT`（`currentRevision` 为当前 endpoint revision）。写入持 `.apix/workspace.lock`，先原子写 `endpoints/<id>.yaml`，再原子写 `endpoints.yaml` 作为提交点；创建时树写失败删除本次新建 endpoint 文件，更新时树写失败尽力恢复旧 endpoint 字节；删除先写树再尽力删除 endpoint 文件，残留文件作为孤儿被加载器跳过。`ensure_writable()` 对 v1 返回 `WORKSPACE_READ_ONLY` 且不创建任何目录/锁/文件。
- **加载与迁移兼容**：`V2Workspace::open` 对 v2 工作区在 `endpoints.yaml` 存在时严格校验树、每个被引用 endpoint 文件存在且 `id` 与文件名一致、endpoint id 不跨集合重复、folder id 不与旧 `nodes` 冲突；未引用的 `endpoints/` 文件按孤儿跳过；v1 工作区不读取 endpoint 文件。S1b 六步迁移仍只产出请求资产，不生成 endpoint；staging 重载经扩展后的 `V2Workspace::open` 校验；旧 `req-` 请求 ID 在迁移前后保持不变，迁移后的 v2 工作区可直接创建/加载 endpoint。
- **错误口径**：存储文件非法/损坏/ID 不符/悬空引用 `STORAGE_ERROR`（含字段路径）；`formatVersion` 非 2 `UNSUPPORTED_FORMAT`；找不到 Endpoint/Folder `ENDPOINT_NOT_FOUND`/`ENDPOINT_FOLDER_NOT_FOUND`（纯 Rust 错误码，不进入 IPC 契约）；乐观锁冲突 `SAVE_CONFLICT`；输入/模型校验失败 `INVALID_INPUT`；锁超时 `WORKSPACE_LOCKED`。
- **实现位置与测试**：`crates/apix-core/src/domain/{endpoint.rs,endpoint/inheritance.rs,endpoint/tests.rs}`（经 `workspace_v2.rs` 挂载导出，`domain.rs`/`workspace.rs`/`workspace_migration.rs` 零改动）；`crates/apix-adapters/src/workspace/v2/{endpoint_files.rs,endpoint_store.rs,loader.rs,mod.rs,request_files.rs}`；集成测试 `crates/apix-adapters/tests/workspace_v2_endpoints.rs`（文件往返、三态、CRUD 回路与乐观锁、继承终值、孤儿/悬空/冲突校验）与 `workspace_v2_migration.rs` 新增迁移兼容回归；全部临时目录。

## 22. V0.2-002 S1：DataModel、JSON Schema 子集与多状态响应

- **入口（纯 Rust，不接 Tauri Command）**：`apix_core::domain` 新增 `DataModelId`/`DataModelV2`/`DataModelDraft`/`JsonSchema`/`DataModelProperty`/`DataExample`/`EndpointResponseMapV2`/`EndpointResponseEntry`、`is_safe_datamodel_id`、`validate_datamodel_v2`、`validate_json_schema`、`validate_response_map_v2`、`resolve_json_schema`/`DataModelCatalog`；`V2Workspace` 新增 `create_datamodel`/`load_datamodel`/`update_datamodel`/`delete_datamodel`/`list_datamodels`/`resolve_datamodel_schema` 与 `create_response_map`/`load_response_map`/`update_response_map`/`delete_response_map`/`list_response_maps`；导出 `parse_datamodel_file_v2`/`serialize_datamodel_file_v2`/`parse_response_map_file_v2`/`serialize_response_map_file_v2`。IPC 契约版本 `"2"`、Command/权限/UI/SQLite 不变；`apix-core` 直接依赖已锁定的 `regex 1.13.2`，仅用于 `pattern` 语法校验（`Regex::new` 失败即拒绝），不执行匹配。
- **文件布局**：`collections/<id>/datamodels/<dmId>.yaml`（单个 DataModel）与 `collections/<id>/responses/<endpointId>.yaml`（单个 Endpoint 的多状态响应，0–1）。两者均为 `formatVersion: 2`、`deny_unknown_fields`，可选字段省略。DataModel 是项目级资产：文件落在集合目录，但 `dm-<32hex>` 在工作区内唯一，`$ref` 可跨集合引用。ResponseMap 通过 `endpointId` 绑定同集合 Endpoint 树中的端点；删除 Endpoint 时同步删除对应 response 文件。
- **DataModel 文件**：`id`（`dm-<32hex>`）、`revision`（`rev-<32hex>`）、`name`（trim 后 1–128 字节无控制字符）、`description`（≤4096 字节无 NUL，可选）、`schema`（JSON Schema 对象）、`examples`（≤32，`label` 1–128 字节、`value` 为任意 JSON）、`metadata`（复用 MetadataV2）。
- **JSON Schema 落盘**：使用 draft 2020-12 标准键（`type`/`properties`/`required`/`additionalProperties`/`items`/`pattern`/`minLength`/`maxLength`/`enum`/`minimum`/`maximum`/`multipleOf`/`minItems`/`maxItems`/`$ref`/`oneOf`/`allOf`）。支持子集：`string`/`number`/`integer`/`boolean`/`array`/`object`/`null`、`$ref`、`oneOf`、`allOf`。对象 `properties` 保持声明顺序；属性可附加 `description`/`example`/`mockHint`（`mockHint` ≤256 字节，只存储不执行）。`required` 以数组为准，属性上的冗余 `required` 标记不落盘。`additionalProperties` 缺省 `true`，仅在 `false` 时写出。`$ref` 值只能是同工作区 `dm-<32hex>`，禁止 URL、`#/` JSON Pointer 与其它关键字（`anyOf`/`not`/`format`/`$defs` 等）。
- **Schema 校验**：根深度计 1、上限 16；单对象 properties ≤256；`enum` ≤100 且不重复；`pattern` 长度 ≤256 且 `regex::Regex::new` 可构造；`oneOf`/`allOf` 至少 1 个、至多 16 个变体；property key 非空、无控制字符、同对象不重复；`required` 必须指向已声明属性。
- **`$ref` 解析**：加载与写入时将 `$ref` 展开为目录模型 Schema；未知目标、循环引用、展开深度 >16 返回 `STORAGE_ERROR`。删除仍被其它 DataModel 或 ResponseMap 引用的模型返回 `STORAGE_ERROR`。
- **多状态响应**：`endpointId`、`revision`、`responses[]`。每条含 `statusCode`（1–599 的数组，Entry 内不重复、跨 Entry 不重叠）、`headersSchema`（省略或 `null` 表示无 Header 契约，否则必须是 `object`）、`bodySchema`（省略或 `null` 表示无 Body 契约）、可选 `description`、`examples`。一个 Endpoint 最多一份 ResponseMap。
- **加载与只读**：`V2Workspace::open` 对 v2 扫描各集合 `datamodels/` 与 `responses/`：文件名必须与内部 id 一致，DataModel id 不跨集合重复，ResponseMap 必须指向同集合树中的 Endpoint，全部 `$ref` 可解析。v1 工作区不读取这两类文件；写路径先走 `ensure_writable()`，v1 返回 `WORKSPACE_READ_ONLY` 且不建目录。S1b 迁移器不生成 DataModel/ResponseMap。
- **稳定 ID 与乐观锁**：新建 DataModel 使用 `UuidGenerator.next_id("dm")`；新建/修改 revision 生成 `rev-<32hex>`。`update_*`/`delete_*` 校验 `baseRevision`，冲突返回 `SAVE_CONFLICT`（`details.currentRevision`）且不改文件。写入持 `.apix/workspace.lock` 并 `atomic_write`。
- **错误口径**：存储文件非法/损坏/ID 不符/悬空 `$ref`/循环引用 `STORAGE_ERROR`；`formatVersion` 非 2 `UNSUPPORTED_FORMAT`；找不到 DataModel/ResponseMap `DATAMODEL_NOT_FOUND`/`RESPONSE_MAP_NOT_FOUND`（纯 Rust 错误码，不进入 IPC 契约）；乐观锁冲突 `SAVE_CONFLICT`；输入/模型校验失败 `INVALID_INPUT`；锁超时 `WORKSPACE_LOCKED`。
- **实现位置与测试**：`crates/apix-core/src/domain/{datamodel.rs,datamodel/{schema,validate,resolve,instance,instance_schema,tests}.rs}`（经 `workspace_v2.rs` 挂载，`domain.rs`/`workspace.rs` 零改动）；`crates/apix-adapters/src/workspace/v2/{datamodel_schema.rs,datamodel_files.rs,datamodel_store.rs,loader.rs,mod.rs}`；集成测试 `crates/apix-adapters/tests/workspace_v2_datamodels.rs`；全部临时目录。
- **响应实例校验（V0.2-002 S5，纯 Rust + 只读 Command）**：`validate_response_payload` 校验的是实例（状态码、headers 对象、任意 JSON body），不是再次校验 Schema 文档；复用上述 Schema 子集与 `$ref` 解析，`pattern` 对实例字符串做 `Regex::is_match`。先按状态码命中唯一 Entry；无匹配返回 `target="status"` 且不套用其它 Entry。`headersSchema`/`bodySchema` 为无契约（省略、`null` 或 `{"type":"null"}`）时跳过该侧实例校验，但非法 JSON 仍失败。`additionalProperties: false` 时额外字段失败，`true` 放行；未知/循环 `$ref` 失败。校验只读，不写 YAML 或历史；v1 返回 `WORKSPACE_READ_ONLY`，未绑定返回 `RESPONSE_MAP_NOT_FOUND`。
