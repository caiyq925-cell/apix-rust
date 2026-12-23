# Apifox + Postman 功能基线与 APIX 分阶段集成设计

- 文档版本：v0.2
- 整理日期：2026-12-22
- 状态：产品与架构参考基线（不改变 D-073；用于后续 PRD/TDD 细化与任务拆分）
- 实测环境：本机 Apifox **2.8.59**（项目 `softlinker`）；本机 Postman Desktop **12.42.2**、内置 Postman CLI **1.94.0**
- 关联文档：`docs/product/PRD.md`、`docs/tdd/02-core-data-model.md`、`docs/tdd/03-api-execution-engine.md`、`docs/tdd/11-test-engine.md`、`docs/tdd/12-mock-engine.md`、`docs/tdd/13-import-pipeline.md`、`docs/governance/07-decision-register.md`
- 开发批次计划：`docs/product/feature-integration-development-plan.md`（任务编号、批次依赖、交付物与退出条件）
- 本地样本说明：`.box-agent-scratch/apifox-import-demo/README.md`（真实 Apifox 项目数据，仅本地隔离使用，不提交）、`.box-agent-scratch/postman-demo/README.md`（合成 Postman 实验与真实导出迁移样本，不提交）

## 1. 目的与边界

APIX 的方向是“本地优先 + Git 友好 + 统一 Rust 内核 + 安全可审计 + AI/MCP/插件可扩展”。Apifox 的价值是把 API 设计、文档、数据模型、调试用例、Mock、自动化测试、版本分支和协作放进同一套资产生命周期；Postman 的价值是把请求编辑、认证与协议覆盖、脚本测试、Runner、数据集、Mock、监控、性能、Spec Hub、CLI/CI、治理和 Agent 工程化做成专业执行平台。APIX 的融合路线是“Apifox 资产一体化 + Postman 专业执行与工程化 + 本地优先统一内核”，不是把两份菜单并列摆放。

本文解决四件事：

1. 把本机 Apifox 已确认存在的能力按产品域整理清楚；
2. 把本机 Postman 12.42.2 与 CLI 1.94.0 已实际验证的能力按产品域整理清楚；
3. 标出 APIX 当前已具备、已规划、缺失和有意后置的部分，并给出两套产品的取舍与合并边界；
4. 给出可以分阶段交付、每阶段可独立验收的实施顺序。

本文不直接实现功能，不修改已验收的 M0/V0.1 基线，也不改变以下既有决策：

- D-073：v0.1 继续使用 `formatVersion: 1`，请求模型 v2 信封推迟到 v0.2；
- D-006/D-033：Postman/Apifox 脚本可保留、分析和迁移，执行仍受 JS 沙箱 PoC 门禁约束；
- D-001/D-045：本地优先、密钥只进 OS Keychain、日志/历史/导出脱敏；
- D-048/D-058：不新建仓库、不重排现有目录、每轮 1–2 个目标、accepted 后才提交。

## 2. 实测样本与导出结论

### 2.1 Apifox 原生导出与格式差异

本次通过 Apifox 官方导出接口和导出页面实际拉取：

| 样本 | 实际内容 | 用途 |
| --- | --- | --- |
| Apifox 原生包（含用例） | 318 个 HTTP API、47 个目录、361 个数据模型、300 个接口调试用例、15 个响应示例、33 个 Schema Mock 表达式 | 原生导入主样本 |
| Apifox 原生包（不含用例） | 相同接口与模型，无 300 个调试用例 | 验证导出选项差异 |
| Postman v2.1 Collection | 318 个请求、46 个目录、300 个 Example；11 个 formdata、210 个 raw Body | Apifox→Postman→APIX 兼容链路 |
| OpenAPI 3.0.1 | 249 条 Path、274 个 Operation、`components.schemas=0` | OpenAPI 导入差异验证 |
| OpenAPI 3.1 | 同源 OpenAPI 3.1 表达 | OpenAPI 3.1 适配验证 |
| Markdown 文档 | 约 985 KB | 文档导出形态验证 |

关键事实：

1. **原生包不等于 OpenAPI 导出**：原生包有 361 个数据模型和 300 个调试用例；本次 OpenAPI 导出没有 Schema 组件，也没有调试用例。
2. **Postman 导出也不是完整还原**：Postman 保留了 318 个请求和 300 个 Example，但会丢失 Apifox 的数据模型、接口状态、中文名、目录继承、可见性、项目配置和部分扩展信息。
3. **调试用例是独立资产**：300 个 `api.cases` 绑定在接口上，拥有独立参数、Body、Auth、前后置操作、测试数据绑定和响应引用，不是简单复制请求。
4. **数据模型是项目级资产**：361 个模型包含 2,615 个属性、268 个 `$ref`、95 个示例、33 个 Mock 表达式，并包含可空类型、数组、枚举和格式信息。
5. 当前主样本缺少认证、环境变量、Mock 规则、自动化场景用例、WebSocket/Socket.IO/MCP、数据库连接等资产；后续需补第二个真实导出样本，或为这些模块建立受控合成夹具。

### 2.2 Postman 12.42.2 实测样本与导入链路

本次在本机 Postman 工作区建立隔离 Local View，并用合成集合、回环服务、Postman CLI 和真实 Apifox 导出副本完成实测：

| 样本/实验 | 实际结果 | 用途 |
| --- | --- | --- |
| 合成 Postman v2.1 集合 | 13 个请求、3 个目录、35 条断言；CRUD、JSON/XML/form-data/GraphQL、Bearer、变量、脚本、Cookie、重定向、gzip | Postman 日常调试与断言基线 |
| 合成回环服务 | `127.0.0.1:18765`；无真实接口、无真实凭据 | 可重复 UI/CLI 实验 |
| Local View v3 | 21 个实际文件；在 UI 打开请求、发送、保存 Example 后生成独立 `.example.yaml` | Postman 当前本地仓库格式基线 |
| CLI v2.1 全量运行 | 13 requests、14 pre-scripts、30 post-scripts、35 assertions、0 errors | 验证执行引擎覆盖 |
| CLI v3 本地目录运行 | 13 requests、35 assertions、0 errors；可直接运行 `postman/collections/<name>` | 验证 Local View YAML 可执行性 |
| v3 Lint / AI Readiness | 合成集合 13 scanned、0 error；AI Readiness 85/100、Simple 1.5/10 | 验证当前版本工程化检查面 |
| 本地 Mock 生成 | Collection → `config.yaml` + `default.js`；启动后 `/health` 返回 200 与保存 Example | 验证离线静态 Mock 能力 |
| Dataset 骨架 | `.dataset.yaml`，含 type/name/id/description/data_dir | 验证数据驱动资产格式 |
| Apifox→Postman v2.1→v3 | 318 个请求、47 个 folder/collection 定义、300 个 Example、665 文件 | 真实跨工具迁移样本 |
| 真实样本迁移后 Lint | 24 个 `FMT209`，全部是未选中 Query 定义与 URL 不一致 | 发现导入器必须处理的真实结构冲突 |

Postman 实测关键事实：

1. **Postman 是执行与工程化强项**：请求编辑器、14 种认证、Cookie/TLS/重定向设置、脚本钩子、Runner、Dataset、Mock、Monitor、Performance、Spec Hub、Webhook、SDK、CLI、MCP/Context Graph 已形成完整执行链。
2. **Local View v3 是 Git 友好资产形态**：集合定义、请求、Example、环境、Globals、Mock、Dataset 都拆成独立 YAML/JS 文件；集合级变量、Auth、脚本可继承到请求。
3. **v2.1 不能等价替代 v3 Local View**：v3 把 Example、集合级变量/脚本/Auth、执行顺序和资源引用拆成独立文件，更适合 Diff、Review、代码化生成。
4. **Postman 格式约束会放大上游脏数据**：Apifox 导出的可选 Query 参数在 v2.1 中“有定义、值为空、URL 不含”，Postman migrate 原样写入 v3，随后 v3 lint 报 24 个 `FMT209`。APIX 必须在内部模型分离“参数定义/启用状态/最终 URL”，导出时再规范化。
5. **脚本兼容要靠真实执行校准**：首轮合成运行暴露 `pm.response.history` 不可用、URL 模板不能按字面量比较；修正后 35 条断言全绿。仅扫描脚本文本不能代替沙箱执行验证。
6. **合成样本与真实样本互补**：合成 13 请求样本用于覆盖协议与 UI 行为；真实 318 请求样本用于暴露命名、Query 参数、空 Body、目录层级和大规模迁移问题。

### 2.3 对 APIX 的双基线结论

Apifox 与 Postman 不进入二选一：

- **资产层吸收 Apifox**：Endpoint/Operation、DataModel、RequestCase、多状态响应、Mock 期望、文档、状态/标签/负责人、分支与项目设置。
- **执行与工程层吸收 Postman**：请求 Builder、Auth/网络设置、脚本与断言、Runner、Dataset、Monitor、Performance、Spec Hub、Lint/Governance、CLI/CI、Mock/Simulation、Webhook、SDK、Agent/MCP/Context Graph。
- **APIX 自身保持差异**：本地优先、YAML/Git 友好、Rust 统一内核、Keychain/脱敏/审计、严格脚本沙箱与工具运行时治理、独立测试/压测/Mock 数据表。
- **外部格式是投影**：APIX 内部模型高于 Apifox 原生 JSON、Postman v2.1/v3、OpenAPI；任何导出都由内部模型生成一致投影，不把某一外部格式的重复字段当成唯一事实来源。

## 3. Apifox 功能全景（2.8.59 实测）

### 3.1 项目、模块与接口树

- 项目下支持多个模块（Module），模块可分别配置前置 URL。
- 接口树支持目录、排序、可见性、责任人、标签、状态、说明。
- 目录可继承 Auth、公共参数、前置操作、后置操作。
- 目录可设置导入匹配用的唯一标识和发布文档时的 Slug、目录展示方式。
- 接口状态可配置，实测包括：设计中、联调中、已发布、待确定、测试中、将废弃、开发中、已测完、有异常、已废弃。

### 3.2 接口设计与文档

单接口工作台分为五个页签：

1. **调试**：执行请求、查看响应。
2. **设计**：维护接口契约和文档。
3. **文档预览**：查看发布态文档渲染。
4. **测试用例**：管理接口调试用例和测试用例。
5. **Mock**：管理接口 Mock 期望和响应。

设计页包含：

- Method、Path、Server、模块、状态、可见性、责任人、标签、Markdown 说明；
- Path/Query/Header/Cookie 参数；
- 请求 Body：none、form-data、x-www-form-urlencoded、JSON、XML、Text、Binary、GraphQL、msgpack；
- 请求体结构化 Schema：字段名、类型、中文名、说明、Mock 表达式、示例、必填、可空、引用模型；
- 多状态响应：200/201/204/401/403/404 等状态码、名称、内容类型、Schema、示例、描述、Headers、OAS 扩展；
- 自定义请求示例代码、Callbacks、自定义字段、OAS 扩展；
- 文档模式与调试模式切换。

### 3.3 数据模型（Schema）

- 独立数据模型库，不属于某个请求；
- 支持 JSON Schema、字段顺序、中文名、说明、可见性、模块归属；
- 支持对象、数组、枚举、可空联合类型、格式（int32/int64/date-time/double 等）、`$ref`；
- 每个字段可配置 Mock、示例、说明；
- 可被接口请求体、响应体、文档、Mock、测试用例复用；
- 项目级常用字段字典：字段名、中文名、说明、导入、批量编辑。

### 3.4 调试请求与请求用例

- 调试页签：Params、Body、Headers、Cookies、Auth、前置操作、后置操作、设置；
- 支持 Path/Query/Header/Cookie 参数和请求体自动生成、动态值、格式化；
- 接口调试用例可以保存多套参数组合，绑定独立响应引用和测试数据；
- 请求历史区分本地与共享；本地最近单接口请求保留 500 条，按日期分组；
- 支持全局 Cookie 开关、Cookie 管理和请求 Cookie 注入。

### 3.5 环境、变量与 Vault

- 环境类型：开发环境、测试环境、正式环境、本地 Mock、云端 Mock、自托管 Mock；
- 每个环境可按模块配置前置 URL；
- 全局变量、全局参数、Vault Secrets；
- 环境变量同时支持“远程值”“本地值”“跟随远程值”和共享；
- 变量优先级：临时变量 > 测试数据变量 > 环境变量 > 全局变量；
- 环境变量支持批量编辑和跨环境配置。

### 3.6 认证、网络与 Cookie

- 认证类型覆盖 Bearer、Basic、API Key、OAuth 2.0（含多种授权类型/PKCE）、OAuth 1.0、Digest、Hawk、NTLM、Kerberos、AWS 等；
- 支持 CA 证书、客户端证书、全局网络代理、自部署 Proxy、按环境配置代理；
- 请求代理面板支持默认跟随全局代理，或使用自部署 Apifox Proxy 进行内网访问和修改请求头；
- 支持跨域代理、请求参数编码解码、实际请求查看和响应校验。

### 3.7 Mock

- 本地 Mock、云端 Mock、自托管 Runner Mock；
- Mock 引擎库：Faker.js，支持默认语言、时间格式、时区；
- 默认 Mock 策略：智能 Mock 优先或响应示例优先；
- 实际优先级：高级 Mock 期望 > 响应示例 > 智能 Mock；
- 支持智能 Mock 匹配规则、自定义 Mock、Mock 优先级、Mock 脚本；
- 接口页签内可查看和配置 Mock。

### 3.8 自动化测试与测试数据

- 单接口用例；
- 场景用例：可视化编排、条件、循环、步骤、前后置操作、优先级、标签、目录；
- 测试套件：编排多个场景、批量运行、套件级配置；
- 测试数据：静态数据集、变量列、分环境配置、批量生成/编辑、CSV/JSON 导入导出；
- 定时任务与测试报告；
- 数据库连接作为测试/脚本步骤的数据源；
- 支持 CLI、CI/CD、Git 提交触发、自托管 Runner。

### 3.9 脚本库与前置/后置操作

- 项目级脚本库：名称、说明、代码、动态值、代码片段；
- 常用片段包括：读取/设置环境变量、读取/设置临时变量、调用接口、状态码断言、JSON/XML 校验、修改 Response Body、Header 检查、耗时检查、JSON Schema 校验；
- 支持公共前置/后置操作、目录继承、接口级覆盖；
- 支持调用外部程序和多语言脚本方案，但需要隔离与权限约束。

### 3.10 版本、分支与导入身份

- 主分支；
- 迭代分支：只包含当前迭代新增和有改动的接口，完成后合并回主分支；
- 通用分支：包含全量接口，用于对外发布或大范围不兼容版本；
- AI 分支：外部 AI 修改默认在 AI 分支进行，查看改动后合并；
- 目录/接口有唯一标识和 `identityPattern`，用于重复导入时匹配；
- 接口有 `operationId`、`sourceUrl`、`ordering`、`visibility`、`moduleId` 等来源信息。

### 3.11 文档发布与分享

- 快捷分享：临时在线文档列表、来源、有效期、创建日期、公开链接；
- 发布文档站：主站点、新建文档站、发布状态；
- 支持自定义域名、可见性、搜索、SEO、自定义 CSS/JS/HTML、鉴权组件、目录树展示、内容展示、自定义 Slug、层级 URL Slug。

### 3.12 导入、导出与数据源绑定

- 导入来源实测约 30 种：OpenAPI/Swagger、Postman、cURL、Apifox、Java 项目代码、Knife4j、YApi、ApiPost、HAR、JMeter、Insomnia、apiDoc、Eolink、RAML、I/O Doc、WSDL、WADL、Google Discovery、RAP2、DOClever、NEI、SosoApi、Apizza、ShowDoc、小幺鸡、EasyDoc、.proto、SoapUI、Hoppscotch、Markdown；
- 导出格式：Apifox、Postman、OpenAPI 3.1/3.0、Swagger 2.0、HTML、Markdown、Word；
- 支持通过 API 导入、定时导入、URL/Git 数据源绑定（OpenAPI Spec、Apifox、apiDoc）；
- 导出接口调试用例时可选择：Postman Example 或 Postman Request。

### 3.13 数据库、Git 与项目资源

- 数据库连接：MySQL、SQL Server、Oracle、Db2、PostgreSQL、ClickHouse、MongoDB、Redis、国产数据库子菜单；
- 数据库连接按默认/开发/测试/正式/本地 Mock/云端 Mock/自托管 Mock 配置，支持 SSH、SSL、Vault Secret 或变量替换；
- 敏感数据库信息未使用 Vault/变量时只存本地，不参与云端同步；
- Git 仓库连接：GitHub、GitLab、极狐 GitLab；
- 自定义 Socket 函数：请求数据处理、返回数据处理、报文接收完成判断。

### 3.14 AI、MCP 与外部 AI 治理

- AI 功能设置默认关闭外部 AI 编辑权限；
- 外部 AI 通过 CLI/MCP 默认只能写 AI 分支，再走合并流程；
- 可分别打开主分支、迭代分支、通用分支、AI 分支的直接编辑权限；
- MCP Server 可暴露项目 API 文档、在线文档和 OpenAPI 文档；
- AI Agent Debugger：提示词、内置工具、MCP 工具、技能、认证、模型参数、会话、轮次、调用追踪、模型对比；
- A2A Debugger：连接 A2A Agent、发送测试消息、查看回复、Agent Card、附件、认证、Headers、Metadata；
- 提供 CLI + AI Agent Skills、AI 分支差异查看/合并。

### 3.15 响应校验与项目级设置

- 响应校验可按接口运行/调试用例、单接口用例、测试步骤分别开关；
- 校验 HTTP 状态码、响应 Body 结构与文档 Schema 一致性；
- 可配置 Object 未定义额外字段时是否允许实际响应出现额外字段；
- 支持 JSONC 注释兼容、WHATWG/RFC 3986 URL 编码、BigInt 兼容、HTTP/2 实验开关、测试场景全局前后置操作。

## 4. Postman 功能全景（12.42.2 + CLI 1.94.0 实测）

### 4.1 Workspace、Local View 与集合工作台

- Team Workspace 与 Local View 双形态；Local View 通过 `.postman/resources.yaml` 绑定工作区，自动注册 `postman/` 下资源。
- 资源目录实测：Collections、Environments、Documents、Specs、Mocks、Datasets、Toolsets、Flows。
- Collection 工作台实测五页签：Overview、Authorization、Scripts、Variables、Runs。
- 集合可继承 Auth、脚本、变量到 Folder/Request；请求可覆盖继承配置。
- 新建菜单实测资产：Request、Collection、Environment、Document、Spec、Mock、Mock Server、Monitor、Flow、Dataset、AI Toolset。
- v3 文件按资源拆分：`definition.yaml`、`*.request.yaml`、`*.example.yaml`、`*.environment.yaml`、`*.globals.yaml`、Mock `config.yaml` + JS handler、Dataset `.dataset.yaml`。

### 4.2 请求 Builder、响应区与执行设置

- 请求页签：Docs、Params、Authorization、Headers、Body、Scripts、Settings。
- Body 模式实测：none、form-data、x-www-form-urlencoded、raw、binary、GraphQL。
- Headers 实测：Key/Value/Description、逐项启用、自动生成隐藏头、Bulk Edit、Presets。
- 请求 Settings 实测：SSL 校验、自动重定向、重定向保留原方法、跨主机保留 Authorization、重定向移除 Referer、Cookie Jar 禁用、最大重定向次数、禁用 TLS/SSL 协议、密码套件顺序。
- 响应区实测：Body、Cookies、Headers、Test Results、Preview、Visualize、Search、Filter、Wrap、Copy、Save Response、Load test、History、Network info。
- Save Response 实测生成独立 Example 文件，保存请求与响应状态码/Headers/Body。

### 4.3 协议与请求类型

- 本机 12.42.2 新建 Request 菜单实测：HTTP、GraphQL、AI、MCP、gRPC、WebSocket、Socket.IO、MQTT、Data、Kafka。
- CLI `request` 实测子命令：HTTP、GraphQL、gRPC；gRPC 支持 reflection、proto、protoset。
- CLI `webhook` 独立域提供公网 Webhook、请求查看/重放、脚本、转发、鉴权与环境绑定。
- 脚本钩子已按协议区分：HTTP、GraphQL、gRPC、MCP。
- 官方文档中的 SOAP、UDS/Named Pipe、插件与云端协议能力列为后续专项验证，不混入本机 12.42.2 新建菜单的已实测清单。

### 4.4 认证、Cookie、TLS 与网络

- Authorization 下拉实测 14 项：Inherited、API Key、Basic、Bearer、Digest、Hawk、JWT Bearer、OAuth 1.0、OAuth 2.0、Akamai EdgeGrid、ASAP (Atlassian)、AWS Signature、NTLM、No Auth。
- OAuth 2.0 配置、OAuth 1.0、AWS Signature、Digest、NTLM 在请求/集合/目录继承链中配置。
- Cookie 管理器实测：Manage Cookies、Sync Cookies、Add domain、Domains allowlist。
- CLI 支持 Cookie Jar 导入/导出、重定向策略、超时、重试、重试间隔、mTLS、客户端证书、额外 CA、关闭 SSL 校验。
- 官方文档中的系统代理、Proxy/Interceptor/Capture、CA/客户端证书管理、网络诊断作为工程化能力并入后续阶段。

### 4.5 变量、环境、Globals 与 Vault

- 集合变量：变量名/值/启用语义，可被请求、脚本、Auth 与子目录继承。
- 环境：Environment 文件含 `values[{key,value,enabled}]`；UI 可增改变量、激活环境。
- Globals：全局 Variable/Value、Add variable、Export。
- Local Vault：通过 `{{vault:secret-name}}` 在请求、脚本、Auth、环境引用；Vault Key 与登录状态解耦；支持 Open Vault。
- CLI 变量面：`--env-var`、`--global-var`、环境/Globals CRUD、team shared Vault `secret create/list`。
- Runner/Request 支持迭代数据、Dataset view、`pm.datasets(<id>)` 访问数据集。

### 4.6 Scripts、断言与沙箱 API

- 集合与请求均可配置前置/后置脚本；集合级脚本按协议提供不同钩子。
- 脚本面板实测 Packages、Snippets、Beautify。
- 脚本运行 API 实测覆盖 `pm.test`、`pm.expect`、`pm.response`、`pm.variables`、`pm.request.headers.upsert`、`pm.environment.set`、动态变量 `{{$guid}}`。
- CLI 支持 `--script-pre-request`、`--script-post-request`、内联脚本或 `@file`，退出码反映失败测试数。
- `pm.response.history` 在本机 CLI 运行中不可用，说明外部脚本兼容必须通过真实沙箱回归，不得只做静态解析。

### 4.7 Runner、Dataset、Monitor、Performance、Flow 与 Simulation

- Collection Runner：Run order 可勾选请求；Run type 分 Functional/Performance；Run method 分 Local/Postman CLI/Configure CI/CD。
- Runner 设置：Iteration data、Iterations、Persist responses、关闭日志、失败停止、保留变量值、Cookie 策略、请求间延迟。
- Dataset：`.dataset.yaml`、视图、查询、多数据源、JDBC driver；Runner/Performance 可按视图迭代与分发数据行。
- Monitor：创建、更新、立即运行、历史、单请求指标、暂停/恢复、共享；cron、时区、通知、重试、超时、延迟、严格 SSL、数据集迭代、自托管/区域 Runner。
- Performance：fixed、ramp-up、spike、peak 四种负载曲线；peak/base VU、持续时间、分段、setup/teardown collection、数据集分布、mTLS、Mock 重定向、本地/云端/静态 IP Runner、NDJSON 输出与 SLO 条件（avg/p90/p95/p99/error_rate/rps）。
- Flows：本地创建/运行、云端部署/触发/更新、运行历史。
- Simulation：多个 Mock 共用地址并按 routeKey 路由，本地与云端运行、日志与部署。

### 4.8 Mock、Spec Hub、Lint、Governance 与 SDK

- Mock：本地/云端生成、运行、停止、推送、部署、日志；static、stateful、AI 三模式；输入 Collection、OpenAPI、Dataset 或内置样本。
- 本地 Mock 实测输出 `config.yaml` + 可运行 JS handler；配置记录协议、端口、场景、生成来源、specHash、handlerHash、生成器版本。
- Spec Hub：OpenAPI/GraphQL/AsyncAPI 等规格资产入口，支持创建、lint、文件管理、集合生成、同步。
- Collection lint：当前 v3 规则可发现 `queryParams` 与 URL 不一致等格式问题。
- AI Readiness：对集合/规格输出 0–100 分、复杂度、文档覆盖率、鉴权/错误面/分页/限流信号与改进项。
- API Governance/API Catalog/Secret Scanner/Scorecards/Reports 在官方产品中已形成治理面；本机完成了 Collection/Spec lint、AI Readiness 与 CLI 域验证，云端治理留待独立 PoC。
- SDK：init、generate、track、list、fetch、connect；从 Collection/OpenAPI/AsyncAPI 生成 SDK 并跟踪本地修改。
- Webhook：创建、启停、状态、请求查看/重放、脚本、转发、鉴权、环境。

### 4.9 CLI/CI、Agent、MCP 与 Context Graph

- 内置 CLI v1.94.0 一级能力：`api`、`collection`、`dataset`、`environment`、`flows`、`fn`、`globals`、`mock`、`monitor`、`request`、`runner`、`sdk`、`spec`、`workspace`、`agent`、`context-graph`、`describe`、`init`、`search`、`skills`、`application`、`dependency`、`feedback`、`mcp`、`performance`、`secret`、`simulation`、`status`、`team`、`update`、`webhook`。
- Collection 导入实测支持 cURL、HAR、JMeter `.jmx`、ReadyAPI/SoapUI `.xml`；支持 v2.1→v3 migrate、v3 lint、AI Readiness、从集合生成 OpenAPI。
- Agent 工程化：`agent discovery-hints/plugins`、`init`、`search`、`describe`、`skills`、`context-graph ask/status/ingest`。
- MCP：inspect、tools、resources、prompts、OAuth login/logout、凭据清单；支持 HTTP 与本地 stdio MCP，带超时和凭据优先级。
- 官方文档覆盖 Agent Mode、MCP requests、Context Graph、团队协作、评论、Live Sessions、Native Git、API Catalog、Governance、Vault 外部密钥集成；这些云端/协作能力按 APIX 本地优先路线分层吸收。

### 4.10 Postman 侧关键限制与实测结论

1. Postman v3 是严格的投影格式，`queryParams` 与 URL 字符串必须一致；上游导出常见“参数定义存在但未启用”的表示，导入器必须做规范化与诊断。
2. Local View 的 v3 文件可运行、可保存 Example，但脚本 API 与云端/旧版本存在版本差异，必须锁定 CLI/App 版本回归。
3. 本机 Electron 内置 Node 执行 v2.1→v3 migrate 曾触发 `mkdtempDisposableSync` 错误；改用系统 Node 执行同一 bundled CLI 成功。APIX CLI 不依赖 Electron，属于本地优先路线的工程优势。
4. Postman 的强项在运行、协议、脚本、数据驱动与工程化；项目级 DataModel、接口状态机、多状态响应契约、文档资产一体化仍以 Apifox 模型为参考主轴。

## 5. APIX 现状与缺口映射

状态说明：`已验收` 表示已有 accepted 基线；`开发中` 表示当前工作树已有实现但尚未复核；`已规划` 表示 PRD/TDD 已提及；`缺失` 表示设计文档没有完整产品模型。

| 功能域 | Apifox 实测基线 | Postman 实测基线 | APIX 现状 | 缺口与动作 | 阶段 |
| --- | --- | --- | --- | --- | --- |
| 集合树与继承 | 多模块/目录/排序/可见性，目录继承 Auth、公共参数、前后置 | Collection/Folder/Request，继承 Auth、Variables、Scripts | V0.1-005 集合树开发中/待复核 | 先完成树 CRUD/排序，再补集合/目录继承与 Sources | Phase 1/2 |
| Endpoint/Spec 资产 | 设计/调试/文档/测试/Mock 围绕接口；多状态响应 | Spec Hub、OpenAPI/GraphQL/AsyncAPI、Spec lint/生成集合同步 | 只有 `RequestDefinition` | 增加 Endpoint/Operation、ResponseDefinition、Spec Hub | Phase 2 |
| 请求 Builder | Params/Body/Headers/Cookies/Auth/前后置/设置，9 种 Body | Docs/Params/Auth/Headers/Body/Scripts/Settings；6 种 Body、隐藏头、Bulk Edit | 方法/URL/Query/Header/JSON/Raw/Form | 补 Path、multipart、Text/XML/Binary/GraphQL、响应预览/搜索/下载 | Phase 1 |
| RequestCase/Example | 300 个接口调试用例，独立参数/Body/Auth/响应/数据绑定 | 集合内 Request + 独立 `*.example.yaml` 保存响应 | 单请求草稿 + 执行历史 | 增加 Saved Example/DebugCase；先 v1 兼容，再绑定 Endpoint | Phase 1/2 |
| DataModel/Schema | 361 个项目级模型、引用、示例、Mock、可空类型、字段字典 | Collection/Spec 级 schema 信号与 AI Readiness，不是完整模型库 | 无项目级 Schema 库 | 增加 DataModel、字段字典、`$ref`、Schema 校验 | Phase 2 |
| 环境/变量/密钥 | 全局/环境/模块/临时/测试数据/团队，远程/本地/Vault | Collection/Environment/Globals/Dataset/Vault；enabled 语义、`{{vault:...}}` | 环境级 plain/secret | 统一作用域、优先级、enabled、脱敏与 Keychain/Vault 适配 | Phase 1/2 |
| Auth/Network/Cookie | 12+ 认证、CA/mTLS、代理、Cookie 管理 | 14 项 Auth、Cookie Jar、TLS/重定向设置、重试、mTLS、代理/抓包生态 | Bearer/Basic/API Key | 优先 OAuth2/JWT、认证继承、Cookie Jar、TLS/重定向/代理设置 | Phase 1/4 |
| Scripts/Tests | 脚本库、前后置、代码片段、JSON/XML/Schema 断言 | HTTP/GraphQL/gRPC/MCP 钩子、`pm.*`、Packages/Snippets、CLI 脚本 | D-033 保留不执行 | 先资产化/兼容报告；沙箱 PoC 后执行，统一断言模型 | Phase 3 |
| Runner 与数据集 | 单接口/场景/套件/数据库步骤/定时/报告 | Functional Runner、Iterations、Delay、JSON/CSV/Dataset view | Test Engine TDD，缺产品资产层 | 独立 `test_runs`，Dataset 导入/视图，CLI 退出码与报告 | Phase 3 |
| Mock/Simulation | 本地/云/自托管、Faker、示例优先、期望优先级、脚本 | static/stateful/AI Mock，Collection/OpenAPI/Dataset 输入，本地 JS、云部署、Simulation 路由 | 本地 Axum 规则设计 | 先本地 static/stateful/示例/Faker；云 Mock 与 Simulation 后置 | Phase 3 |
| Monitor/调度 | 定时任务、测试报告、数据库步骤 | Cron/时区/通知/重试/数据集/区域或自托管 Runner/指标 | 仅规划 | 增加本地计划任务与 Monitor 资产；云端调度独立产品线 | Phase 3/4 |
| Performance | Apifox 侧压测能力有限，重点在功能测试 | fixed/ramp-up/spike/peak、VU、数据集、SLO、本地/云 Runner、NDJSON | 仅阶段规划 | 独立 `load_runs` 与压测引擎；不复用交互 `executions` | Phase 3 |
| Spec/文档/治理 | 设计页、文档预览、发布站、Markdown/HTML/Word | Spec Hub、lint、AI Readiness、API Catalog/Governance/Reports 生态 | 只有文档预览 | 先本地 Schema 文档、lint、AI Readiness；在线发布后置 | Phase 2/4 |
| 导入/导出 | 约 30 种导入、7 种导出、数据源绑定 | cURL/HAR/JMeter/ReadyAPI、v2.1↔v3、Collection→OpenAPI、SDK | ImportPlan/TDD 有设计，真实迁移刚起步 | 内部模型 + 规范化投影；SourceConflict/AdapterLoss/TargetConstraint 诊断 | Phase 1/2 |
| 分支/Git/协作 | 主/迭代/通用/AI 分支、Diff/Merge、identityPattern | Local View + Native Git、Workspace/Fork/PR/评论/Live Sessions | revision + 快照设计 | 项目级快照/分支/合并；Local View 兼容由导出器生成 | Phase 4 |
| 代理/Capture/Webhook | 全局代理、自部署 Proxy、抓包/HAR | Cookie 管理、Proxy/Interceptor/Capture 生态、Webhook CLI 全生命周期 | 只有 Set-Cookie 展示 | 先 Cookie Jar/HAR，再本地代理与抓包；Webhook 放协议阶段 | Phase 4 |
| CLI/CI/自动化入口 | Apifox CLI、CI、Git 触发、自托管 Runner | 30+ CLI 域，collection/request/dataset/mock/monitor/performance/spec/sdk/webhook | CLI/CI 仅阶段 3/4 提及 | 固定 APIX CLI：run/request/import/lint/mock/dataset/performance/report | Phase 3 |
| 多协议 | HTTP/GraphQL/WS/Socket.IO/MCP/AI/A2A 等 | 新建菜单：HTTP/GraphQL/AI/MCP/gRPC/WebSocket/Socket.IO/MQTT/Data/Kafka | HTTP 已实现，部分协议已规划 | 先 HTTP/GraphQL/SSE/WebSocket/Webhook，再 gRPC/MCP/MQTT/Kafka | Phase 4/5 |
| MCP/Agent/Context | MCP Server、Agent/A2A Debugger、AI 分支治理、Skills | MCP 客户端、Agent Mode、Context Graph、describe/search/skills、plugins | Harness/Gateway/MCP Server 已规划 | 统一 MCP 调试、Agent 工具权限、Context Graph、AI/A2A 分支 | Phase 5 |
| 数据库与数据步骤 | 8+ 数据库、SSH/SSL、分环境、Vault | Dataset/JDBC driver/数据视图；无 Apifox 同等的接口测试数据库步骤 | 未进入设计 | 数据库连接资产 + 受控测试步骤 + Dataset 适配 | Phase 3 |
| SDK/Webhook/企业治理 | AI/MCP/Skills、团队/企业能力 | SDK、Webhook、API lint/publish、Secret Vault、Scorecards/SSO 生态 | 未进入设计 | SDK/Webhook 先做本地 CLI；云治理与 RBAC 单列服务端 | Phase 4/5 |
| ProjectSettings | 状态机、自定义字段、常用字段、编码、Mock/响应校验设置 | Collection/Workspace 设置、Vault、AI Toolset、Runner 默认项 | 无项目级设置资产 | 增加 ProjectSettings，统一记录资产/执行/校验默认值 | Phase 2 |

## 6. APIX 目标资产模型

在 v0.1 继续保留 `RequestDefinition`（可执行请求/草稿）的前提下，v0.2 的 `formatVersion: 2` 应升级为“Apifox 资产层 + Postman 执行/工程层 + APIX 本地治理层”的混合关系：

```text
Project
  ├─ ProjectSettings
  │    ├─ apiStatuses
  │    ├─ customFields
  │    ├─ commonFields
  │    ├─ testCategories / testTags
  │    ├─ commonPreProcessors / commonPostProcessors
  │    └─ defaults(runner / request / validation / mock / lint)
  ├─ Module / Service
  │    └─ baseUrl per environment
  ├─ Folder
  │    ├─ parentId / ordering / visibility
  │    ├─ auth / commonParameters
  │    ├─ preProcessors / postProcessors
  │    └─ inherit flags
  ├─ Endpoint / Operation
  │    ├─ operationKey / identityPattern / sourceKey
  │    ├─ protocol / method / path / serverRef / moduleId
  │    ├─ name / description / status / owner / tags
  │    ├─ parameterDefinitions(path/query/header/cookie)
  │    │    ├─ schema / required / enabled / style / example / description
  │    │    └─ source(import / manual / generated)
  │    ├─ requestBodySchema / responseSchemas
  │    ├─ responseDefinitions / responseExamples
  │    ├─ auth / securityScheme
  │    ├─ preProcessors / postProcessors
  │    ├─ mockExpectationRefs / documentation
  │    └─ oasExtensions / callbacks / codeSamples
  ├─ RequestDefinition / RequestCase / DebugCase
  │    ├─ endpointId
  │    ├─ name / description / tags / category
  │    ├─ URL template + enabled parameters + body + auth + advancedSettings
  │    ├─ savedResponseRefs
  │    ├─ dataBindings
  │    └─ preProcessors / postProcessors
  ├─ DataModel
  │    ├─ name / displayName / description
  │    ├─ jsonSchema / fieldOrder
  │    ├─ examples / mockHints
  │    └─ visibility / moduleId
  ├─ AuthProfile / SecurityScheme
  ├─ Environment / GlobalVariables / VariableScope / VaultRef
  ├─ ScriptLibrary / AssertionLibrary / CookieJar / NetworkProfile
  ├─ TestDataSet / TestScenario / TestSuite / RunnerProfile
  ├─ Monitor / PerformanceProfile / FlowDefinition
  ├─ MockRuleSet / MockExpectation / Simulation
  ├─ ImportSourceBinding / ImportJob / ImportDiagnostic
  ├─ DatabaseConnection / GitConnection
  ├─ Branch / Snapshot / Review
  └─ AgentProfile / ToolBinding / AuditEvent
```

兼容原则：

- 独立请求可以存在；首次需要文档、Mock、测试或示例时，自动拥有一个隐式 Endpoint；
- 正式 Endpoint 的 `operationKey` 用于文档、Mock、测试、MCP、Agent 的统一引用；
- RequestCase 是 Endpoint 的可执行变体，不污染接口定义；Saved Example 保存一次请求/响应对，不替代契约；
- URL 模板、参数定义、参数启用状态、运行时变量值分开存储；导出 Postman v3/OpenAPI 时再生成一致投影，避免 `FMT209` 类重复事实冲突；
- DataModel 是项目级资产，不嵌入单个请求；
- Vault/Keychain 只存引用，`secretRef` 不落入普通 YAML 与日志；环境值分本地/远程时保持来源字段；
- Runner/Monitor/Performance/Mock 运行记录分别落表，不混用交互请求历史；
- 脚本、Flow、Agent 工具只经 Tool Runtime/Application 用例访问资产，外部 AI 默认写草稿或 AI 分支；
- 所有导入资产写入 `sourceKey`/`identityPattern`/`rawPreserved`，重复导入可幂等匹配；
- 无法映射的字段进入结构化 MappingReport，并区分源冲突、适配损失、目标格式约束，不静默丢弃。

## 7. 导入、导出与兼容设计

### 7.1 Apifox 原生导入适配器

输入：`apifoxProject: 1.0.0` 原生 JSON。

优先级：

1. `apiCollection` 递归目录/接口树；
2. `api.cases` 接口调试用例；
3. `schemaCollection` 数据模型；
4. `projectSetting`（状态、字段、模块、Server、公共前后置、Mock 设置）；
5. `responseCollection`、`securitySchemeCollection`、`oasComponentCollection`；
6. `environments`、`globalVariables`、`commonScripts`、`databaseConnections`；
7. `apiTestCaseCollection`、测试分类/标签/数据；
8. 非 HTTP 集合：`webSocketCollection`、`socketIOCollection`、`socketCollection`、`mcpClientCollection`。

验收输出：

- `ImportPlan`：资产数量、映射状态、冲突、待确认项；
- `MappingReport`：完整/部分/不支持/脚本保留/未识别认证/待确认变量；
- `rawPreserved`：未映射原始片段；
- `ImportJob`：导入结果与审计记录。

### 7.2 Postman v3 Local View、v2.1 与请求采集格式

- **Postman v3 Local View**：识别 `.postman/resources.yaml` 与 `postman/` 资源树；解析 `definition.yaml`、`*.request.yaml`、`*.example.yaml`、`*.environment.yaml`、`*.globals.yaml`、Mock `config.yaml`/handler、`.dataset.yaml`。
- **Postman v2.1**：导入目录、请求、Example、Auth、Body、Collection/Folder 变量、脚本保留与报告。
- **其他 Postman CLI 导入源**：cURL、HAR、JMeter `.jmx`、ReadyAPI/SoapUI `.xml` 纳入适配器路线；先实现 cURL/HAR/Postman，后补 JMeter/SoapUI。
- **实际迁移基线**：Apifox→Postman v2.1→v3 样本产出 318 请求、47 folder/collection 定义、300 Example、665 文件。
- **规范化规则**：解析 `url.raw`、路径、Query 定义与 enabled 状态，生成内部 `Endpoint.parameterDefinitions` 与 `RequestDefinition` 的 URL/参数投影；导出 Postman v3 时同时生成一致的 `url` 与 `queryParams`。
- **真实冲突**：上述样本产生 24 个 `FMT209`，来自“空值 Query 参数已定义但未进入 URL”。导入时归为 `SourceConflict`，保留参数定义，输出启用归一化结果，不直接照抄目标格式。
- **脚本兼容**：保留全部脚本、协议钩子与语言版本；静态扫描之外，建立 `pm.*` API 兼容矩阵，用沙箱执行回归；`pm.response.history` 等差异进入 `ScriptCompatibilityReport`。
- **变量与密钥**：`enabled`、作用域、Secret/Vault 引用分开存；任何导出先做脱敏和占位符转换。
- **Mock/Dataset**：v3 Mock 的 source/mode/scenario/port/hash 与 Dataset view/source 导入 APIX 对应资产；云端部署 ID、账号与密钥不进入项目文件。

### 7.3 OpenAPI、Spec Hub 与导出投影

- OpenAPI 3.0/3.1/Swagger 2.0：导入操作、Schema、响应、示例、Servers、Security Schemes；
- 支持从 Collection 生成 OpenAPI、从 Spec 生成 Collection 的语义对齐；
- OpenAPI 导入明确报告与原生 Apifox 的差异，不能把“OpenAPI 未导出模型”误判为“项目没有模型”；
- Spec lint、AI Readiness、文档覆盖、错误面、分页与限流信号进入 APIX 检查报告；
- 导出至少支持：APIX 原生格式、OpenAPI 3.0/3.1、Postman v2.1、Postman v3 Local View、cURL、HAR、Markdown；
- 后续增加 SDK 生成、Webhook 导出、文档站与 CI 报告器；外部格式均由内部模型生成，不反向成为存储真相。

### 7.4 导入诊断模型

- `Complete`：完整映射；
- `Partial`：字段映射但信息损失，给出丢失字段；
- `Unsupported`：当前 APIX 无对应产品资产；
- `PreservedOnly`：脚本、认证、扩展原样保留，暂不执行；
- `SourceConflict`：来源内部字段互相矛盾，例如 Query 定义与 URL 不一致；
- `TargetConstraint`：导出目标要求无法由内部状态直接表达，例如 Postman v3 `FMT209`。

所有诊断均进入 `ImportPlan`、`MappingReport`、`rawPreserved` 与 `ImportJob`；导入页提供逐项确认与修复动作，不静默丢弃。

### 7.5 幂等与冲突

- `sourceKey`：适配器来源稳定 ID；
- `identityPattern`：method + path、operationId、目录唯一标识等组合；
- 冲突策略：skip / overwrite（需确认）/ keepBoth；
- 重复导入必须可预测，不能按数组下标或文件名作为身份。

### 7.6 长尾格式策略

先实现高价值格式：Apifox 原生、Postman v2.1、Postman v3 Local View、OpenAPI/Swagger、cURL、HAR、Insomnia、WSDL、Markdown。

Java 项目代码、Knife4j、YApi、ApiPost、apiDoc、Eolink、RAML、I/O Doc、WADL、Google Discovery、RAP2、DOClever、NEI、SosoApi、Apizza、ShowDoc、小幺鸡、EasyDoc、.proto、SoapUI、Hoppscotch 等格式按真实需求逐个补，不一次性铺开。

## 8. 分阶段实施计划

> 实施原则：每个阶段只在前一阶段通过验收后解锁；每轮只下发 1–2 个开发目标；不把“功能看过”当成“功能完成”。阶段编号是 Apifox + Postman 能力融合路线，不替代现有 M0/v0.1/v0.2/v0.3 版本管理。

> 具体任务编号、31 个开发批次、PoC 门禁、功能归属与当前起点以 `docs/product/feature-integration-development-plan.md` 为准；本文保留阶段目标与退出条件。

### Phase 0：功能基线与导入样本（本次完成）

**目标**：先把 Apifox 2.8.59 与 Postman 12.42.2/CLI 1.94.0 的功能面、真实导出结构、v2.1/v3 差异和可执行样本固定下来。

**已完成**：

- 本机 Apifox 界面逐模块盘点；
- `softlinker` 原生导出、含用例原生导出、Postman v2.1、OpenAPI 3.0/3.1、Markdown 导出；
- 4 个历史项目 OpenAPI 候选扫描；
- 本机 Postman UI 实测：请求 Builder、14 种 Auth、Cookie、Settings、集合工作台、Runner、环境/Globals/Vault、资产入口、协议菜单；
- 合成 13 请求/35 断言集合通过 Postman CLI 与 v3 Local View 双跑，覆盖 CRUD、JSON/XML/form-data/GraphQL、脚本、Cookie、重定向、gzip；
- Postman v3 Local View、静态本地 Mock、Dataset 骨架、Lint 与 AI Readiness 实测；
- 真实 Apifox→Postman v2.1→v3 迁移，318 请求/300 Example 迁移成功并暴露 24 个 `FMT209`；
- 样本覆盖统计、字段清单、导出差异和隐私隔离说明。

**不进入代码**：不改 APIX 生产代码、不把真实项目样本提交到仓库。

### Phase 1：v0.1 核心调试体验收口

**目标**：在继续使用 `formatVersion: 1` 的前提下，让 APIX 能承担日常 HTTP API 调试，并为后续 Endpoint/DataModel 迁移保留兼容字段。

**候选任务顺序**（逐个验收，不并行堆叠）：

1. **V0.1-005 集合树**：多集合、递归文件夹、树 CRUD、手工排序、移动；当前工作树已在实现中，先完成复核。
2. **V0.1-006 Saved Example / DebugCase**：对齐 Apifox DebugCase 与 Postman Example；保存多套请求变体与响应快照；保留现有 RequestDefinition 兼容，不引入 v2。
3. **V0.1-007 HTTP 请求编辑器补全**：Path 参数、multipart、Text/XML/Binary/GraphQL Body、Headers enabled/Bulk Edit、响应 Preview/Search/Filter/Wrap/Download/Save Response。
4. **V0.1-008 环境与变量作用域**：Collection/Environment/Globals/Request/Temporary 作用域、变量优先级、`enabled`、动态变量、未解析定位、自动补全、Secret 占位符与 Keychain 引用。
5. **V0.1-009 网络设置与 Cookie Jar**：超时、重试、重定向策略、TLS/CA/mTLS、Cookie Jar、域名白名单、Cookie 查看/清除。
6. **V0.1-010 Auth 扩展与继承**：OAuth 2.0 授权码/PKCE/Client Credentials/Refresh、JWT Bearer、认证配置复用、集合/目录/请求继承；其余认证分批。
7. **V0.1-011 导入导出 MVP 与诊断**：cURL 双向、HAR、Postman v2.1 与 v3 Local View、OpenAPI 3.0/3.1 基础导入；URL/Query enabled 规范化；统一诊断分类与脱敏报告。
8. **V0.1-012 工作台效率增强**：多标签、独立草稿/revision/执行上下文、集合搜索/过滤；拖拽排序独立评估。

**阶段退出条件**：

- 既有后端/前端门禁全部通过；
- 路由、保存、取消、历史、环境变量、Keychain 回归不破坏；
- 真实桌面完成新增场景和 800×600/960×600/1280×800 视觉回归；
- 不产生 `formatVersion: 2` 文件；旧工作区和旧请求 YAML 可继续读写；
- 导入导出对 secrets、脚本、未知字段、源冲突与目标约束都有明确报告，不静默丢失；
- 用 13 请求合成样本与 318 请求真实 Apifox 导出样本共同验收，Postman v3 投影在规范化后无 `FMT209`。

**本阶段明确不做**：DataModel/Spec Hub、文档站发布、场景编排、Mock 优先级、Monitor/Performance、团队云、AI/MCP、非 HTTP 协议。

### Phase 2：v0.2 API 资产层

**目标**：从“请求中心”升级为“Endpoint/Operation + RequestCase + DataModel + Spec Hub + 文档”的 API 资产中心；资产结构吸收 Apifox，工程检查与集合投影吸收 Postman。

**目标交付**：

- `ProjectSettings`：状态、常用字段、自定义接口字段、标签、分类、公共前后置、Mock 设置、Runner/校验/lint 默认项；
- `Module/Service`：模块归属、每环境前置 URL、服务级配置；
- `Folder`：排序、可见性、Auth/变量/公共参数/前后置继承、唯一标识；
- `Endpoint/Operation`：协议/方法/路径、参数定义与 enabled、Body Schema、多状态响应、示例/Auth/文档/状态/标签/来源；
- `DataModel`：JSON Schema、中文名、说明、字段顺序、`$ref`、可空类型、示例、Mock 提示、跨请求复用；
- `RequestCase/DebugCase`：绑定 Endpoint 的可执行变体；`ResponseExample` 对齐 Postman `*.example.yaml`；
- `Spec Hub`：OpenAPI/GraphQL/AsyncAPI 规格资产、lint、AI Readiness、从 Spec 生成 Collection、从 Collection 生成 OpenAPI；
- `VariableScope`：Collection/Environment/Global/Request/Temporary/Dataset 作用域与优先级；
- `AuthProfile`、`NetworkProfile`、`CookieJar`：认证、TLS/重定向/Cookie 与请求契约分离；
- 文档预览、Markdown/HTML 导出；
- `formatVersion: 2` 显式迁移器：迁移计划 → 用户确认 → 备份 → 临时文件 → 校验 → 原子替换 → 失败回滚；
- Apifox 原生导入适配器、Postman v2.1/v3 导入适配器、OpenAPI 适配器；
- 响应校验：状态码 + Body Schema，允许额外字段规则。

**Apifox 原生样本验收基线**：

- 318 个 HTTP API；
- 47 个目录；
- 361 个数据模型；
- 300 个接口调试用例；
- 15 个响应示例；
- 33 个 Schema Mock 表达式；
- 所有未能进入 APIX 模型的字段进入 MappingReport，并保留原始片段；
- 重复导入同一原生包，按 `sourceKey`/`identityPattern` 幂等，不重复创建；
- v1 → v2 迁移前后请求执行行为一致，备份可恢复；
- Postman 侧用 13 请求合成样本与 318 请求真实导出样本验收：请求/目录/Example 数量一致，规范化后 v3 投影 0 个 `FMT209`；
- Collection/Folder 变量、Auth、Scripts 继承可往返，secret 值不出现在导出与日志。

**本阶段明确不做**：场景编排、Mock 执行、Monitor/Performance、数据库步骤、团队云、AI 自动改写。

### Phase 3：v0.2 自动化、测试数据、Mock、性能与 CLI

**目标**：把 TDD 11/12 与 Postman Runner/Dataset/Mock/Performance/CLI 的执行能力落成可操作的产品资产，不把测试、Mock、监控与压测塞回 `request_execute`。

**3A：功能 Runner、脚本与数据集**

- 单接口用例、场景用例、测试套件、数据驱动运行；
- Iteration data、Iterations、请求间延迟、失败停止、保留变量、Cookie 策略、响应持久化开关；
- 静态 Dataset：多列/多表、分环境、视图、JSON/CSV/数据源/JDBC 适配、批量编辑/生成；
- `pm.*` 兼容层、Packages/Snippets、HTTP/GraphQL/gRPC/MCP 脚本钩子；先在 JS 沙箱 PoC 验收后开放；
- 条件、循环、步骤间传值、前后置、数据库步骤（先 MySQL/PostgreSQL/SQLite）；
- `test_runs` / `test_run_steps` / `test_reports` 独立落库。

**3B：Mock、Simulation 与 Monitor**

- 本地 Mock：static（Example 回放）、stateful（CRUD 状态）、智能/示例/Faker 优先级；
- Mock 匹配规则、场景、调用日志、未命中诊断、Handler 生成与 source/hash 元数据；
- Simulation：多 Mock 共用地址与 routeKey 路由；
- Monitor 资产：cron/时区、选择请求、通知、重试、超时、延迟、Cookie/TLS、数据集迭代、暂停/恢复、指标历史；
- Mock/Monitor 先本地运行，云 Mock/云调度后置。

**3C：CLI/CI 与性能测试**

- APIX CLI 固定命令面：`collection run`、`request`、`import`、`lint`、`dataset`、`mock generate/run/stop`、`monitor`、`performance`、`report`；
- 退出码、JUnit/JSON/NDJSON、脱敏上传开关、取消与崩溃恢复；
- PerformanceProfile：fixed、ramp-up、spike、peak；base/peak VU、持续时间、分段、setup/teardown、Dataset 分发、Mock 重定向、mTLS；
- 指标：avg、p90、p95、p99、error_rate、rps；支持 `--pass-if` 类 SLO 条件；
- `load_runs` / `load_samples` 独立落库，不复用交互 `executions`。

**阶段退出条件**：

- 测试运行、Mock 日志、Monitor 历史、Load 数据均不污染交互执行历史；
- 所有 Mock 期望/Example/智能 Mock 的优先级有可重复测试；
- 脚本执行通过沙箱越权、超时、资源、网络与文件访问测试；
- 数据库密码、连接信息、Vault/Keychain Secret 不进入普通项目文件、报告与日志；
- CLI 退出码、JUnit/JSON/NDJSON、Runner 取消与崩溃恢复有证据；
- 真实桌面完成 Functional Runner、Dataset、Mock 调试、失败诊断与性能 SLO 报告。

**本阶段明确不做**：云端 Mock 服务、分布式压测、复杂 JS 包生态、任意脚本直接执行、组织级配额、在线 Monitor 告警平台。

### Phase 4：版本、文档、工程治理与协议扩展

**目标**：把单机调试工具升级为可持续演进的 API 工程工作台。

**4A：版本与工程工作流**

- 项目快照、迭代分支、通用分支、AI 分支；
- `identityPattern`、`sourceKey`、Diff/Merge、改动清单、冲突确认；
- Git 友好文件、Postman v3 Local View 投影、可选 Git 仓库连接（GitHub/GitLab/极狐 GitLab）；
- Native Git/PR/Review/评论/Live Sessions 作为团队协作层，先本地 Diff/Review，后云端协作；
- 脚本库（资产化保存、公共前后置、代码片段、兼容报告）；
- 常用字段字典、自定义字段、状态生命周期；
- 本地 Proxy/Interceptor/Cookie 抓包与 HAR 回溯；Cookie 域名白名单与同步；
- Collection/Spec lint、AI Readiness、Secret Scanner、Scorecards/Reports 本地化检查报告。

**4B：文档与多协议**

- 本地文档预览、Markdown/HTML 导出、发布文档站；
- 自定义 Slug、层级 URL、搜索、可见性、鉴权组件；
- GraphQL、WebSocket、SSE、Webhook 优先；Webhook 支持创建/启停/请求查看重放/脚本/转发/鉴权；
- gRPC、MCP、MQTT、Kafka、Socket.IO、Dubbo、TCP/UDP、SOAP、UDS/Named Pipe 按真实需求分批；
- `.proto`、WSDL、GraphQL SDL、Insomnia、HAR、JMeter 等导入适配器按价值逐步补齐；
- 导出扩展：OpenAPI 3.1/Swagger 2.0/Postman v2.1/v3/Markdown/HTML；
- SDK 生成与变更跟踪、Webhook 生命周期、自托管 Runner 作为工程化交付。

**阶段退出条件**：

- 分支 Diff/Merge 不丢字段，冲突处理可回滚，审计可查；
- 文档站可本地导出/发布，鉴权组件和响应 Schema 正确渲染；
- 每种已交付协议有正常/超时/取消/错误/重连测试与双平台验证；
- 导出后可回到 Apifox/Postman/APIX 继续工作，Postman v3 投影通过 lint，未映射项有报告；
- Git Diff/Merge、Lint/Governance 报告、Secret 扫描与 SDK 生成有真实样本证据。

### Phase 5：AI/MCP/A2A 与长尾能力

**目标**：融合 Apifox AI/A2A/MCP 与 Postman Agent Mode/Context Graph/MCP/Plugins 的产品层，同时保持 APIX 原有 Harness/Gateway 自研路线。

**目标交付**：

- MCP Server：向外部客户端暴露已授权 API 文档、Schema、测试、Mock、规范摘要；
- MCP Client/Debugger：对齐 Postman `mcp inspect/tools/resources/prompts/login/credentials`；支持 HTTP 与本地 stdio、OAuth、凭据来源优先级、超时；
- AI Agent Debugger：提示词、内置工具、MCP 工具、技能、认证、模型参数、会话、轮次、调用追踪、模型对比；
- A2A Debugger：Agent Card、消息、附件、认证、Headers、Metadata、回复追踪；
- 外部 AI/CLI 修改默认只写 AI 分支，查看 Diff 后合并；按主分支/迭代分支/通用分支/AI 分支分别授权；
- CLI + Agent Skills、`init/search/describe/skills`、Context Graph/项目 API 上下文查询与 ingest；
- AI Toolset、Plugins/Discovery Hints、Flow 可视化编排、Agent 工具权限与审计；
- 长尾导入格式（Java 项目代码、Knife4j、YApi、ApiPost、apiDoc、Eolink、RAML、WADL、Google Discovery、RAP2、DOClever、NEI、SosoApi、Apizza、ShowDoc、小幺鸡、EasyDoc、SoapUI、Hoppscotch）；
- 云端 Mock/Simulation、API Catalog/Hub、API Governance、SSO/SCIM、团队 RBAC、Shared Vault/外部 Secret Manager、Word/PDF 导出等企业能力按服务端产品线单列。

**阶段退出条件**：

- 外部 AI/MCP 默认无写权限，越权在 Application/Tool Runtime 被拒绝；
- AI 分支改动可查看、比较、合并、回滚；工具调用/审批/审计全链路可追踪；
- MCP Server 不直接读文件、数据库或 Keychain，只经 Application 用例；
- 所有可执行脚本/外部程序在沙箱 PoC 通过前保持不执行；
- Agent/Context Graph/MCP 凭据不进入日志、导出与普通项目文件；stdio 进程默认禁止，需显式授权；
- 新增协议/格式都有真实样本、反例故障和双平台验证。

## 9. 依赖与优先级规则

1. **先资产层，后自动化**：没有 Endpoint/DataModel/RequestCase，测试场景、Mock 和文档只能绑定临时请求，会产生大量返工。
2. **先本地运行，后云协作**：本地 Mock、Runner、文档导出先落地；云端 Mock、API Hub、SSO/SCIM 放到团队/企业产品线。
3. **Apifox 做资产、Postman 做执行投影**：资产结构以 Endpoint/DataModel/多状态响应/文档为主轴；请求 Builder、脚本、Runner、Dataset、Mock/Simulation、Monitor、Performance、CLI 按 Postman 工程体验补齐。
4. **内部模型高于外部格式**：URL、参数定义、启用状态、运行时值分开存；Postman v3/OpenAPI/Apifox 导出都是投影，生成前统一规范化。
5. **先导入主格式，后长尾格式**：Apifox 原生、Postman v2.1/v3、OpenAPI、cURL、HAR、Insomnia、WSDL 优先；长尾格式按真实客户样本逐个加。
6. **先兼容保留，后脚本执行**：Apifox/Postman 脚本先保留、扫描、报告和映射，执行严格等沙箱 PoC；`pm.*` 兼容要有版本化执行矩阵。
7. **先显式迁移，后新格式能力**：任何跨 `formatVersion` 的升级均需迁移器、备份、校验、回滚和旧格式只读兼容。
8. **先分支/草稿，后外部 AI 写主数据**：外部 AI、MCP、插件默认只写草稿/AI 分支，合并需审批和审计。
9. **执行记录分域**：交互 execution、功能 test run、mock log、monitor run、load run、import job 各自建模，禁止共表造成语义与容量污染。

## 10. 风险控制

| 风险 | 控制措施 |
| --- | --- |
| 一次性铺功能导致 v0.1 延期 | 每阶段拆 1–2 个任务，先完成日常调试闭环，再进入资产平台 |
| 原生 Apifox 导入丢字段 | 以真实原生包做字段覆盖验收，MappingReport + rawPreserved + 幂等导入 |
| v1→v2 迁移破坏旧工作区 | 显式迁移计划、备份、临时文件、校验、回滚；旧格式只读打开 |
| 测试/Mock 复用交互执行表造成膨胀 | 独立 `test_runs`、`load_runs`、`mock_request_logs`，不复用 `executions` |
| 脚本/数据库/外部程序泄露敏感信息 | 脚本先保留不执行；DB/Vault/Keychain 隔离；日志/导出统一脱敏 |
| 云能力污染本地优先定位 | 云端 Mock、API Hub、SSO/SCIM、组织协作走服务端独立产品线 |
| 外部 AI 越权写项目 | 默认关闭外部 AI 写权限，AI 分支 + Diff + 合并审批 + 审计 |
| 导入格式长尾拖慢主线 | 先验证主格式真实样本，长尾格式按需求插队，不一次性实现 30 种 |
| Postman v3/外部格式投影冲突 | 内部模型分离 URL 模板、参数定义、enabled 与运行时值；导出前规范化；真实 318 请求样本作为回归门禁 |
| 脚本 API 版本漂移 | 固定 Postman CLI 版本基线，维护 `pm.*` 兼容矩阵，沙箱执行回归，不把静态扫描当兼容证明 |
| Monitor/Performance 误打真实环境 | 默认目标白名单/环境标签提示；明确允许生产目标；本地合成样本作为默认演示；运行前展示目标与 VU/时长 |
| Vault/Secret 在导入导出或报告泄露 | Secret 只存引用；所有导入导出/CLI 报告统一字段脱敏；测试覆盖 Vault/Keychain 占位符与第三方 Header |
| CLI 依赖桌面 Electron | APIX CLI 保持独立可执行文件；Postman CLI 仅作为兼容验证工具，不进入生产运行时依赖 |
| 真实大项目导入内存/耗时 | ImportPlan 流式统计、分批写临时文件、导入断点与校验；318 请求样本作为最低回归规模 |

## 11. 当前下一步

1. 先等待并复核当前工作树中的 **V0.1-005 集合树**；不在本阶段夹带 Endpoint/DataModel 或 v2 迁移。
2. 下一步定义一个独立的 **V0.1-006 请求调试用例/Saved Example** 任务，仍使用 `formatVersion: 1`：统一映射 Apifox `api.cases`、Postman Request 与 `*.example.yaml`，保存请求变体与响应示例。
3. 紧接 **V0.1-007 请求编辑器补全**：按 Postman 实测字段补 Headers 启用/Bulk Edit、Body 模式、Cookie Jar、TLS/重定向/重试、响应 Preview/Filter/Save Response。
4. 并行只做隔离 PoC：用 13 请求合成样本和 `.box-agent-scratch/apifox-import-demo/softlinker-with-cases.apifox.json`、Postman v2.1/v3 样本生成 `ImportPlan`/`MappingReport`，专门验证 Query 参数规范化与 24 个 `FMT209` 归零，不改生产代码。
5. V0.1 核心调试体验收口后，再为 Phase 2 的 Endpoint/DataModel/Spec Hub/formatVersion 2 单独下发架构评审和迁移任务。

## 12. 参考依据

### 本机 Apifox 实测

- `softlinker` 项目：接口管理、调试/设计/文档预览/测试用例/Mock 页签；
- 项目设置：接口功能设置、响应校验、AI 功能设置、Mock 设置、高级设置、常用字段、迭代分支、通用分支、脚本库、数据库连接、Git 仓库连接、自定义 Socket 函数；
- 数据管理：绑定数据源、导入数据（约 30 种）、导出数据（Apifox/Postman/OpenAPI/Swagger/HTML/Markdown/Word）；
- 环境管理、Cookie 管理、请求代理、请求历史、自动化测试、分享文档；
- 本地真实导出样本与覆盖统计：`.box-agent-scratch/apifox-import-demo/README.md`。

### Apifox 官方文档

- [文档中心](https://docs.apifox.com/)
- [API 设计优先](https://docs.apifox.com/api-first-design)
- [数据模型（Schema）](https://docs.apifox.com/data-schemas)
- [环境管理](https://docs.apifox.com/environments-and-services)
- [自动化测试](https://docs.apifox.com/automated-testing)
- [Mock 数据](https://docs.apifox.com/mock)
- [数据库操作](https://docs.apifox.com/database)
- [Apifox CLI](https://docs.apifox.com/apifox-cli)
- [API 版本](https://docs.apifox.com/api-version)
- [AI 相关特性](https://docs.apifox.com/ai-features)
- [Apifox MCP Server](https://docs.apifox.com/apifox-mcp-server)
- [AI Agent Debugger](https://docs.apifox.com/ai-agent-debugger)
- [A2A Debugger](https://docs.apifox.com/a2a-debugger)
- [导入导出数据](https://docs.apifox.com/import-and-export)
- [Vault Secrets](https://docs.apifox.com/vault-secrets)

### 本机 Postman 12.42.2 / CLI 1.94.0 实测

- 请求工作台：Docs/Params/Authorization/Headers/Body/Scripts/Settings；14 项 Auth 下拉；Body 六模式；隐藏头/Bulk Edit/Presets；Cookie 管理器；响应 Preview/Visualize/Search/Filter/Save Response/History；
- 集合工作台：Overview/Authorization/Scripts/Variables/Runs；HTTP/GraphQL/gRPC/MCP 协议级脚本钩子；
- Runner：Functional/Performance、Local/Postman CLI/CI、Run order、Iteration data、Delay、Cookie/变量持久化设置；
- Environments/Globals/Local Vault：变量表、Export、`{{vault:secret-name}}`、Vault Key；
- Local View：`.postman/resources.yaml`、`postman/` v3 YAML、集合/目录/请求/Example/环境/Globals；
- 13 请求/35 断言合成集合：v2.1 与 v3 本地目录全绿；Lint 0 错误；AI Readiness 85/100；
- 本地静态 Mock：`config.yaml` + `default.js`，/health 回环 200；Dataset YAML 骨架；
- Apifox→Postman v2.1→v3：318 请求、47 定义、300 Example；Lint 24 个 `FMT209`，定位为未启用 Query 定义与 URL 不一致；
- CLI 全能力面、Mock/Simulation、Monitor、Performance、Spec、SDK、Webhook、MCP、Agent、Context Graph 的帮助输出已逐域核对（详见样本 README）。
- 完整记录：`.box-agent-scratch/postman-demo/README.md`。

### Postman 官方文档与 CLI

- [Postman Docs](https://learning.postman.com/docs/introduction/overview/)
- [Local View / Native Git](https://learning.postman.com/docs/use/native-git/develop-locally/)
- [Spec Hub](https://learning.postman.com/docs/design-apis/specifications/overview/)
- [Mock](https://learning.postman.com/docs/design-apis/mock-apis/mocks/overview/)
- [Datasets](https://learning.postman.com/docs/tests-and-scripts/datasets/overview/)
- [Postman CLI](https://learning.postman.com/docs/postman-cli/postman-cli-overview/)
- [Postman CLI Options](https://learning.postman.com/docs/postman-cli/postman-cli-options/)
- 本机 `postman.cmd --help` 与 `collection/request/environment/dataset/mock/simulation/monitor/performance/flows/runner/spec/api/secret/mcp/context-graph/sdk/webhook/agent --help`。
