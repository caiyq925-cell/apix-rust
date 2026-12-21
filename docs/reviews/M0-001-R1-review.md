# M0-001-R1 总监复核

- 日期：2026-12-21
- 结论：**通过；M0-001 正式 accepted，M0-002 解锁**
- 审核对象：R1 总结、Biome/.gitignore、开发注意事项、800×600 原生日志和中英文截图

## 1. 复核结果

| 项目 | 结论 | 证据 |
| --- | --- | --- |
| P1-001 格式门禁 | 通过 | 总监独立连续两次 `pnpm format:check` exit 0，随后 lint/typecheck/test/build 均 exit 0。 |
| P2-001 最小窗口 | 通过 | 结构化 JSON 共 86 项，程序复核 86/86 pass、0 failed；中英文 viewport 均 800×600，IPC ready/version 1，无失败请求或控制台错误。 |
| P2-002 契约登记 | 通过 | `docs/development.md` 已记录四项风险，R1 未提前修改 DTO。 |
| 范围与运行时保护 | 通过 | 未进入 M0-002；未用修改宿主元数据消错；无关原型目录仅排除检查，不声称其质量通过。 |

## 2. 独立复跑

- `pnpm format:check`：连续两次 exit 0，各检查 14 文件。
- `pnpm lint`：exit 0，检查 15 文件。
- `pnpm typecheck`：exit 0，Rust/TS 契约 current。
- `pnpm test`：exit 0，1 文件 6/6。
- `pnpm build`：exit 0，34 modules。
- MSVC 下 `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test --workspace && cargo check --workspace`：组合命令 exit 0。

本轮桌面部分审核开发 AI 新提交的原生日志、结构化断言和截图，没有再次启动桌面，不伪称重复运行。

## 3. 视觉复核

中文和英文 800×600 截图均保留顶栏、侧栏、请求区、响应区和状态栏；未见关键裁切、重叠、乱码或伪装可用。英文侧栏长文案换行属于可接受布局，不构成阻塞。

## 4. 后续约束

M0-002 必须按总监冻结的契约规则修正早期草案，不得把 R1 的“只登记”误解为继续沿用：

1. sequence、durationMs、字节数等 Rust u64 在线格式使用十进制字符串。
2. 执行事件使用单一判别 tagged union，不再保留可相互矛盾的 type/kind 双判别。
3. 时间使用统一时间类型并校验 UTC RFC 3339 线格式。
4. Domain 与 Contract 显式转换，校验职责清晰，DTO 不进入纯领域模型。

跨平台、安装包、自动更新继续留在后续路线图，不属于 M0-001 的已通过范围。
