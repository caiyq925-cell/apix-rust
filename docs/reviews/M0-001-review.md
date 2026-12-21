# M0-001 总监评审

- 评审日期：2026-12-21
- 评审对象：`docs/reviews/M0-001-summary.md` 及当前工程、日志和桌面截图
- 评审结论：**有条件通过，主体保留；M0-002 暂不解锁**
- 返工任务：M0-001-R1

## 1. 总结

开发 AI 的总结总体诚实，声明与代码结构、IPC 配置和运行证据基本一致。没有把 HTTP、工作区、SQLite、安装包或跨平台能力冒充为已完成。原生 WebView2 的真实 IPC、深浅主题、契约负例均有可核查材料。

但总监独立复跑发现 `pnpm format:check` exit 1，因此 A5 的当前状态不是通过。失败原因是 Biome 扫描了宿主 `.box-agent/` 元数据，不是业务源码格式错误。不得格式化或修改该运行时目录，也不得忽略失败继续开发。

## 2. A1–A7 判定

| 标准 | 判定 | 证据与意见 |
| --- | --- | --- |
| A1 安装/启动 | 通过（仅 Windows 开发环境） | 冻结安装复跑成功；开发文档清楚区分前端构建和桌面安装包。 |
| A2 依赖边界 | 通过 | `apix-core` 无 Tauri 依赖；桌面 Command 仅调用 health 用例；React 唯一 invoke 位于 `src/contract/client.ts`。 |
| A3 DTO/TS 防漂移 | 通过（当前无参 DTO 范围） | 生成文件字节校验与字段漂移负例有效；未来命令签名防漂移仍是后续工作。 |
| A4 IDE 应用壳 | 基本通过，需补最小窗口 | 已查看深浅截图，未见空白、裁切、乱码或伪装可用；800×600 最小窗口尚无证据。 |
| A5 质量门禁 | **不通过，需 R1** | 独立复跑 `pnpm format:check` exit 1；其余 lint/typecheck/test/build 与 Rust tests 通过。 |
| A6 桌面与 IPC | 通过（证据审核） | 日志记录真实 WebView2、`health_check` 返回 ready/version 1，无失败请求/控制台错误。本轮未重新启动桌面，未伪称复跑。 |
| A7 范围/治理 | 通过（有环境限制） | 五份治理文件 SHA-256 与冻结值一致；目录不是 Git 仓库，变更审计限制已如实披露。 |

## 3. 问题清单

### P1-001：格式门禁扫描运行时目录，当前失败

- 位置：`biome.json` 的扫描排除配置、`package.json` 检查脚本。
- 证据：独立复跑在 `.box-agent/artifact-metadata/files/` 两个 JSON 上产生格式错误。
- 要求：只排除宿主/运行时目录，明确保留项目源码检查；不得修改 `.box-agent/` 内容，不得关闭整体格式检查。
- 同步：`.gitignore` 未忽略宿主目录，建议按项目实际情况补运行时目录忽略，避免未来误提交。

### P2-001：缺少最小窗口与长文案运行证据

- 已验证：1080×740 深浅主题、中英文。
- 未验证：配置声明的 800×600 最小窗口。
- 要求：补 800×600 深浅至少一种、中文和英文，确认无页面溢出、关键裁切或不可达控件；发现真实问题则修复后复验。

### P2-002：契约演进规则需要冻结，当前不返工模型

以下不是 M0-001 缺陷，但 M0-002 必须处理：

1. `sequence: u32` 与 `durationMs: u32` 不适合作为长期无界协议字段，建议改为 u64，线格式沿用十进制字符串或明确安全上限。
2. `ExecutionEventType` 与 `ExecutionPayload.kind` 是两套可不一致的判别字段；M0-002 应采用单一 tagged union 或运行时一致性校验。
3. `timestamp: String` 需要统一时间类型/校验，不能长期依靠字符串约定。
4. domain 与 contract 的重复模型在实现真实用例时要有明确转换，不得直接混用。

## 4. 独立复跑记录

| 检查 | 结果 |
| --- | --- |
| `pnpm install --frozen-lockfile` | exit 0；保留 esbuild build-script 提示 |
| `pnpm format:check` | **exit 1**，误扫 `.box-agent/` 元数据 |
| `pnpm lint` | exit 0 |
| `pnpm typecheck` | exit 0，Rust/TS 契约一致 |
| `pnpm test` | exit 0，1 文件 6/6 |
| `pnpm build` | exit 0，34 modules |
| `cargo fmt --check` | 组合命令 exit 0 |
| `cargo clippy --all-targets -- -D warnings` | 组合命令 exit 0 |
| `cargo test --workspace` | 组合命令 exit 0；开发总结记录 9/9 |
| `cargo check --workspace` | 组合命令 exit 0 |
| 桌面 smoke | 审核现有日志和截图，不在本轮伪称重新执行 |

## 5. 解锁条件

只有 M0-001-R1 修复格式门禁、补齐最小窗口证据并提交总结，且总监复核通过后，M0-001 才更新为 `accepted`，M0-002 才解锁。

跨平台、安装包、自动更新不是 M0-001 返工范围，继续保留在后续路线图，不以此阻塞骨架验收。
