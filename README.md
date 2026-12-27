# 灵创：Android / Rust 创作软件

Android / Rust 创作软件的基础版本。已实现作品与章节、世界与分类条目、原文编辑与查找替换、作用域搜索、独立模型对话、连接配置、设备密钥存储、文本备份恢复及深浅色主题。

这是基础实现，完整的世界关系、时间线、地图、书籍封面/大纲、AI 写作联动和扩展工具仍按清单逐步推进。

- [工具链安装结果与使用方法](docs/toolchain-setup.md)
- [项目目录约定](docs/project-layout.md)
- [产品技术评估和后续任务](docs/android-creation-app-assessment.md)
- [下一阶段产品方向：对话与大型世界观](docs/product-development-direction.md)
- [可执行开发清单](docs/implementation-backlog.md)
- [开源组件评估](docs/open-source-components.md)
- [基础实现、中文搜索与 Unicode 验证契约](docs/foundation-validation.md)
- [正式签名、包名及 Android 图标](docs/signing-and-icons.md)

Windows / PowerShell 入口：

```powershell
# 需 Rust 1.100.1、cargo-ndk 4.1.2、Android SDK 37.1/NDK 28.2.13676358。
# build.ps1 自动校验/准备固定 Temurin OpenJDK 与 Gradle，不使用 Oracle Java。
$env:ANDROID_HOME = '<Android SDK 路径>'
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest
# 真机已授权 USB 调试时：
.\build.ps1 :app:connectedDebugAndroidTest
```

业务源码归入 `app/`、`ai/`，领域目录下按 `rust/`、`kotlin/` 区分语言；资源与原生库分别放在模块的 `res/`、`jniLibs/`。缓存、下载工具与生成物集中在 `build/`。

版本见 [versions.json](toolchain/versions.json)、[Cargo.lock](Cargo.lock) 和 [Gradle 版本目录](gradle/libs.versions.toml)。`build/`、`scripts/` 及模块生成的 `.so` 已按当前要求忽略提交；正式入口及下载校验逻辑位于可提交的 `build.ps1`、`toolchain/windows/` 和 Gradle 文件。

本项目采用 [AGPL-3.0-only](LICENSE)，版权声明见 [NOTICE](NOTICE)，依赖声明见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)。仓库沿用标准 AGPLv3 文本，应用自己的版权与源码地址在 NOTICE、包元数据及“设置”页中声明。
