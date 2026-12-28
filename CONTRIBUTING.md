# 参与灵创开发

请先阅读 [README](README.md)、[开发清单](docs/implementation-backlog.md)和[目录约定](docs/project-layout.md)。问题反馈请说明应用版本、Android 版本、复现步骤和预期结果；日志中不要包含 API 密钥、签名密码或私人正文。

## 提交信息

从本轮提交开始采用 [Conventional Commits 1.0.0](https://www.conventionalcommits.org/zh-hans/v1.0.0/)，保留旧历史，不改写已发布提交。

```text
<type>(<scope>): <简明描述>

<可选正文：说明问题、行为变化与必要验证>

<可选脚注>
```

| type | 用途 |
|---|---|
| feat | 新功能 |
| fix | 问题修复 |
| refactor | 不改变外部行为的结构调整 |
| perf | 性能改进 |
| test | 测试与验收 |
| docs | 文档 |
| build / ci | 构建与持续集成 |
| chore | 其它维护 |

scope 可使用 `world`、`editor`、`chat`、`storage`、`android`、`toolchain` 等实际模块。破坏兼容的变化在 scope 后加 `!`，并用 `BREAKING CHANGE:` 脚注说明。一次提交围绕可审阅的目标组织，不提交密钥、APK、缓存或本机诊断数据。

## 验证

```powershell
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked -- -D warnings
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run
```

更改涉及输入法、平台文件选择、Keystore、native 加载或生命周期时，应补充相应设备验证。宿主测试、设备夹具和真实模型服务分别记录，不能相互替代。

项目默认保留设备测试结束后的安装目标。页面验收会创建自己的测试资料，运行前请备份重要内容；不要对工作数据库使用 `pm clear` 或测试后卸载。具体环境和范围见[真机验收](docs/device-acceptance.md)。
