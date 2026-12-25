# 第三方组件许可证清单（license-inventory）

- 版本：v0.1（2026-12-22 建，D-050）
- 制度：**未登记许可证的组件不得进入依赖/打包清单**；新增依赖的 PR/总结必须更新本表（字段见下）。
- 结论规则：`commercialUse` = `allowed`（已核）/`pending`（待法务或待核查）/`restricted`（限制使用）。**本表结论以官方 LICENSE 文本为准，不凭记忆下结论**；带“待核查”的条目在核实前不得标记 allowed。
- 负责人/复核：总监登记；法务确认由永哥安排并行推进（D-050）；`cargo audit`/前端审计纳入 CI（工程阶段补脚本）。

## 字段

`component` | `version` | `license (SPDX)` | `usageMode`（bundled/linked/external-process/user-provided/dev-only） | `commercialUse` | `obligations` | `verifiedBy` | `verifiedAt` | `evidence`

## 1. 现有已使用（M0 已验收，基线内）

| component | version | license (SPDX) | usageMode | commercialUse | obligations | verifiedBy | verifiedAt | evidence |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| Rust workspace crates（`serde`, `serde_json`, `ts-rs`, `time`, `async-trait`, `base64`, `futures-util`, `tokio`, `url`, `serde_yaml_ng`, `rusqlite`, `reqwest`, `uuid`, `tempfile`, `rustls`, `tokio-rustls`, `tauri`, `tauri-build` 等） | 见 `Cargo.lock` | 以各 crate 官方为准（多数 MIT/Apache-2.0；`rusqlite` 为 MIT；`tauri` MIT/Apache-2.0） | bundled/linked | pending（逐项核对） | 署名/许可声明；注意 `rusqlite` bundled 内 SQLite 公有领域 | 待核 | 2026-12-22 | 各 crate LICENSE / `Cargo.lock` |
| `keyring`（V0.1-003 OS Keychain：Windows Credential Manager / macOS Keychain；Linux 无服务时显式 `KEYCHAIN_UNAVAILABLE`） | 3.6.3 | MIT OR Apache-2.0 | linked | allowed（已核） | 保留版权与许可声明；按 MIT 或 Apache-2.0 任一许可使用 | 开发 AI（官方 crate 文本核验） | 2026-12-22 | crate 源码 `LICENSE-MIT` + `LICENSE-APACHE` 与 `Cargo.toml` `license = "MIT OR Apache-2.0"`（crates.io `keyring 3.6.3`） |
| `ring`（V0.1-010：OAuth2 PKCE S256 SHA-256 与 JWT HS256 HMAC-SHA256；由 `Cargo.lock` 既有传递依赖提升为 apix-core/apix-test-server 直接 workspace 依赖；未引入新包/新许可证） | 0.17.14 | Apache-2.0 AND ISC | linked | allowed（已核） | 保留版权与许可声明；遵守 Apache-2.0 与 ISC 文本（含 `LICENSE-BoringSSL` / `LICENSE-other-bits`） | 开发 AI（crate 官方 `Cargo.toml` `license = "Apache-2.0 AND ISC"` 与 LICENSE 文本核验） | 2026-12-24 | `cargo registry ring-0.17.14/Cargo.toml` + `LICENSE`/`LICENSE-BoringSSL`/`LICENSE-other-bits`；`Cargo.lock` ring 0.17.14 原已存在 |
| `regex`（V0.2-002 S1：JSON Schema `pattern` 语法校验；由 `Cargo.lock` 既有传递依赖提升为 apix-core 直接 workspace 依赖；未引入新包/新许可证） | 1.13.2 | MIT OR Apache-2.0 | linked | allowed（已核） | 保留版权与许可声明；按 MIT 或 Apache-2.0 任一许可使用 | 开发 AI（crate 官方 `Cargo.toml` `license = "MIT OR Apache-2.0"` 与 LICENSE 文本核验） | 2026-12-25 | crate 源码 `LICENSE-MIT` + `LICENSE-APACHE` 与 `Cargo.toml` `license = "MIT OR Apache-2.0"`（`regex 1.13.2`）；`Cargo.lock` regex 1.13.2 原已存在 |
| 前端：`react`, `react-dom` | 19.2.3 | MIT | bundled | 待核（预期 allowed） | 保留版权声明 | 待核 | 2026-12-22 | `package.json`/LICENSE |
| 前端开发依赖：`vite`, `vitest`, `typescript`, `@biomejs/biome`, `@tauri-apps/api`, `@tauri-apps/cli`, `jsdom`, `@testing-library/react` 等 | 见 `pnpm-lock.yaml` | 以各包官方为准（多数 MIT/Apache-2.0；注意 `jsdom`/`@biomejs/biome` 需核实） | dev-only（`@tauri-apps/api` 为 bundled） | pending | 逐项登记 | 待核 | 2026-12-22 | `package.json`/`pnpm-lock.yaml` |

> 说明：上表为“已登记待核”占位；工程规范落地时用脚本/人工逐项补全 SPDX 与结论，未补全前默认 `pending`，不视为已批准。

## 2. 计划引入（阶段 0/1 起，需先核查再引入）

| component | 候选版本/用途 | license（待核） | usageMode | commercialUse | 备注 |
| --- | --- | --- | --- | --- | --- |
| `tracing` / `tracing-subscriber` | 结构化日志 | MIT（待核） | linked | pending | D-019 第一批 |
| `keyring` | OS Keychain（Win Credential Manager / macOS Keychain） | MIT/Apache-2.0（待核） | linked | pending | D-045 第一批 |
| `CodeMirror 6` 系列 | JSON/Raw 编辑器 | MIT（待核） | bundled | pending | D-019 第二批；注意其包系列独立许可证 |
| `axum`（含 hyper/tower） | Mock 引擎（阶段 3） | MIT（待核） | linked | pending | D-036；仅 127.0.0.1 |
| `ECharts` | 图表/压测报告（阶段 5） | Apache-2.0（待核） | bundled | pending | 按需打包，控制体积 |
| `Zustand` / `TanStack Query` / `Radix UI` / `React Flow` | 前端候选（未锁定，D-019） | 各异（待核） | bundled | pending | 引入前登记；**Tailwind 不引** |
| `i18next` | i18n 候选（未锁定） | MIT（待核） | bundled | pending | 现有 `src/i18n.ts` 已验收，迁移收益低 |

## 3. 高风险/需法务确认（阶段 0/1 并行）

| component | 用途 | license（官方为准） | usageMode | commercialUse | 备注 |
| --- | --- | --- | --- | --- | --- |
| **k6 社区版** | 外部压测引擎适配（D-038） | AGPL-3.0 系（**待法务确认闭源商业打包分发影响**） | external-process / user-provided（确认前不打包） | **pending** | 先做验证任务（协议矩阵 + 许可审查 + 适配 PoC）；确认前仅支持用户自备可执行文件 |
| **k6 第三方扩展（xk6-*）** | MQTT/TCP 等协议扩展 | 逐个核查（许可证各异、维护状态） | external-process | pending | 不默认捆绑；逐个审查 |
| **Apache JMeter** | 原生 JMeter Runner（Level 3，D-037） | Apache-2.0（待核官方） | user-provided / external-process（本机 Java+JMeter，用户安装） | pending | 不打包 Java/JMeter 运行时（除非另行决定并过许可/体积评估）；第三方 JMeter 插件许可证各自审查 |
| **WASM runtime（Wasmtime / Wasmer 等）** | 插件沙箱（阶段 6，D-046） | 条款与商业条款不同（待核官方 LICENSE） | linked/bundled | pending | PoC 选型时逐项核查 |
| **JS runtime（QuickJS / Deno Core / V8 系）** | 脚本/Mock JS 沙箱（D-033） | QuickJS MIT；Deno/V8 系 BSD-3/各系列（以官方为准，待核） | linked/bundled/external-process | pending | PoC 决定；未通过前 JS 后置（D-006 仍有效） |
| **插件运行时/AI 框架（LangGraph / MS Agent Framework / OpenAI Agents SDK 等）** | 仅进程边界适配候选（D-031） | 各异 | external-process（仅适配，不内嵌运行时） | pending | 预设不引入；如适配需登记 |

## 4. 结论与行动

- 阶段 0/1 需完成：现有依赖逐项 SPDX 补全；`license-inventory` 与 `cargo audit` 纳入 CI；k6/扩展、WASM runtime、JS runtime 法务确认结论回写本表。
- 任何 `pending` 条目不得进入 `bundled` 打包清单；`external-process`/`user-provided` 条目在 UI 与文档中明示“用户自备、未经本产品打包”。
- 本表由总监维护，开发 AI 不得自行改结论；新增/变更由对应任务总结提出并附证据。
