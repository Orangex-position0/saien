# Roadmap

本文件记录待讨论的扩展提案，不覆盖已确认的 [Spec](spec.md) 与 [架构](architecture.md)。未勾选条目尚未批准实施，也不构成发布承诺。

## 已确认并完成

- [x] MVP 模板描述文件采用 TOML，变量说明和默认值见 Spec 的 R13。
- [x] MVP 采用单 crate 的轻量模块化架构，模块边界见架构文档。
- [x] 完成六项 MVP 任务及三系统验收，证据见 `.scratch/saien-mvp/issues/06-ta-template-acceptance.md`。

## 待讨论提案

- [ ] 评估是否需要专门的参数校验引擎，例如 rule matcher + validator。MVP 已直接校验输入；引入引擎前应有实际复杂度或复用需求支撑。
- [ ] 评估交互式参数输入与 Vim mode 等体验。当前仅在写入失败后提供保留/清理选择，其他交互仍属于范围外提案。
- [ ] 如需扩展模板描述能力，再比较嵌套目录声明、其他配置格式及独立配置解析引擎；现行 TOML + `files/` 格式继续作为 MVP 基线。
- [ ] 参考其他开源 CLI 的维护文档，评估是否需要单独的 command map 等索引，并避免与 README 和模板参考重复。
