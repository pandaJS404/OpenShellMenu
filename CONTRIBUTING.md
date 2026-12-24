# 贡献指南 / Contributing

感谢你关注 **OpenShellMenu**！无论是提交 Bug、提出新功能建议，还是直接贡献代码与文档，都非常欢迎。

## 开发环境准备

- Windows 11 (x64)
- Rust 工具链（`rustup` + MSVC Build Tools）

## 开发与提交流程

1. Fork 本仓库并创建新分支（例如 `feat/custom-feature` 或 `fix/probe-edge-case`）。
2. 确保遵循项目的核心工程与安全约束：
   - 主 crate（`openshellmenu`）必须保持 **`#![forbid(unsafe_code)]`**，所有 Win32 / COM 调用统一隔离在 `probe-helper/` 中。
   - 保持 `unwrap_used = "deny"`、`wildcard_imports = "deny"`，公共 API 必须补齐文档注释。
   - **绝不静默修改 `HKLM`**；任何需要提权的系统项恢复必须由用户显式确认并通过按需单次 UAC 完成。
   - 不提交个人机器路径、构建产物或临时截图。
3. 提交 PR 前请确保以下命令全部通过：

```powershell
# 1. 构建隔离探测子进程
cargo build --release --manifest-path probe-helper\Cargo.toml

# 2. 格式检查、Clippy 严格模式与全部单元测试
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test --lib --no-default-features

# 3. 验证 Release 构建
cargo build --release
```

4. 提交清晰的 Commit Message（推荐使用 [Conventional Commits](https://www.conventionalcommits.org/)：`feat:`、`fix:`、`docs:`、`refactor:`、`test:`、`ci:`）。
5. 发起 Pull Request 并填写 PR 模板中的变更说明与验证结果。

## 反馈 Bug

请通过 [Issues](https://github.com/pandaJS404/OpenShellMenu/issues) 提交问题，并尽量附上：
- Windows 11 版本号（如 `24H2 Build 26100`）
- 出现问题的场景（`桌面` / `文件夹` / `文件` / `图片` / 自定义扩展名）与层级（一级 / 显示更多选项）
- 复现步骤及对比截图（请注意遮盖个人文件名或隐私路径）
