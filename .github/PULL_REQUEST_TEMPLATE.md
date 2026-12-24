## 变更摘要 / Summary

<!-- 请简述本次 PR 解决的问题或新增的能力 -->

## 关联 Issue / Related Issue

<!-- 例如 Closes #12 -->

## 变更类型 / Type

- [ ] Bug 修复 (`fix`)
- [ ] 新功能 (`feat`)
- [ ] 架构 / 重构 (`refactor`)
- [ ] 文档 / 配置 (`docs` / `ci`)

## 自检清单 / Checklist

- [ ] 主 crate 保持 `#![forbid(unsafe_code)]`，未新增未隔离的 `unsafe`
- [ ] `cargo fmt --all -- --check` 通过
- [ ] `cargo clippy --all-targets -- -D warnings` 0 警告
- [ ] `cargo test --lib --no-default-features` 全部通过
- [ ] 未提交个人隐私路径、截图或构建产物
