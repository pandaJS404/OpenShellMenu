# 安全策略 / Security Policy

## 支持的版本

| 版本 | 安全更新支持 |
| --- | --- |
| `0.1.x` | ✅ 支持 |

## 设计安全边界

- 主程序 `openshellmenu` 强制启用 `#![forbid(unsafe_code)]`。
- 所有 Win32 / COM 扩展加载隔离在独立的 `osm-probe.exe` 子进程中执行，带超时保护与崩溃自动跳过机制。
- 默认以普通用户权限（Medium IL）运行；涉及 `HKLM` 的可逆操作仅在用户主动触发保存并确认时通过单次 UAC 提权执行。
- 所有写操作均支持差异预览与自动备份回滚。

## 报告漏洞

如果你发现了潜在的安全漏洞（例如命令注入、路径穿越或意外的权限提升），**请勿直接公开提交 Issue**。

请通过 GitHub 的 [Private Vulnerability Reporting](https://github.com/pandaJS404/OpenShellMenu/security/advisories/new) 报告问题，或在说明中联系维护者。我们会在收到报告后尽快确认并跟进修复。
