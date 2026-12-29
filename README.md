<div align="center">

<img src="app/design/icon/store-512.png" alt="灵创图标" height="88">

# 灵创 · LingChuang

**让故事、世界与灵感，在同一个地方生长。**

面向 Android™ 的本地文字创作工具，将写作、世界资料与独立模型对话放在一起。

[![License: AGPL-3.0-only](https://img.shields.io/badge/license-AGPL--3.0--only-5865F2?style=flat)](LICENSE) [![Android foundation](https://img.shields.io/github/actions/workflow/status/YaeNovin/LingChuang/android.yml?branch=main&label=build&style=flat)](https://github.com/YaeNovin/LingChuang/actions/workflows/android.yml)

[![Kotlin](https://img.shields.io/badge/Kotlin-7F52FF?style=flat&logo=kotlin&logoColor=white)](https://kotlinlang.org/) [![Rust](https://img.shields.io/badge/Rust-000000?style=flat&logo=rust&logoColor=white)](https://www.rust-lang.org/) [![Android](https://img.shields.io/badge/Android-263238?style=flat&logo=android&logoColor=3DDC84)](https://developer.android.com/)

[功能](#-现在可以做什么) · [开发计划](docs/implementation-backlog.md) · [本地构建](#-本地构建) · [参与贡献](CONTRIBUTING.md) · [问题反馈](https://github.com/YaeNovin/LingChuang/issues)

</div>

> [!NOTE]
> 当前为 **0.2.0 基础开发版**，仅构建 ARM64，最低 Android 8.0（API 26）。书架、写作 AI 与世界视图已通过本机和单台 Android 16 真机回归；真实模型服务、多设备和完整性能仍待专项验收。

## ✨ 现在可以做什么

| 创作场景 | 已有能力 |
|---|---|
| 📝 项目与写作 | 项目、多书、分卷章节、封面、简介说明、大纲、便签；排序与删除恢复 |
| ✍️ 编辑与辅助 | 原文保存、查找替换、撤销/重做、排版预览、取名、Unicode 统计与正文实体引用 |
| 🌏 世界资料 | 多书共享世界，人物/地点/组织等 10 类模板，别名、标签、类型字段与稳定 ID |
| 🔗 关系与事件 | 双向查询关系、反向引用、来源追踪；参与者、地点、约略/未知日期及事件先后 |
| 🗺️ 世界专用视图 | 规则历法与换算、历史状态、独立分支快照、采样图片地图/标记、有限邻域图与一致性提示 |
| 🗃️ 资料保护 | 修订记录、回收站、正文与附件一致性备份；图片、PDF、UTF-8 文本附件 |
| 🔎 中文搜索 | 名称/别名精确查询、短中文子串和全文检索，支持规范等价字符与非 BMP 字符 |
| 💬 独立对话 | 对话入口位于导航最左侧；停止/重新生成、修改后重发、分支路径、历史分页与 Markdown |
| 🤖 写作 AI | 主动资料快照与来源预算、选区改写/续写/补全、建议比较与采纳撤销、世界草案提案 |
| 🔌 模型连接 | 独立供应商设置；五家预设、四种接口、SSE/JSON 切换；模型手填或动态读取 |
| 🎨 基础外观 | 浅色、深色和跟随系统 |

正式/草案、事实/传闻、作者秘密分别标记。普通对话不会自动附加世界资料；检索默认过滤草案和秘密。API 密钥由 Android Keystore 保护，不进入普通数据库或导出备份。

## 🧭 接下来

- [x] 原生 Android 容器、Rust 桥接与本地存储
- [x] 中文搜索、Unicode 范围契约、附件与备份
- [x] 共享世界、类型实体、关系和基础事件
- [x] 书架、封面、大纲、便签和编辑流程的本机实现与回归
- [x] 可查看的 AI 资料快照、写作建议、提案与对话分支的本机实现与回归
- [x] 写作与世界视图的单台 Android 16 真机功能复验
- [ ] 真实模型服务与长期性能验收
- [x] 规则历法、历史分支快照、地图与局部关系图的本机实现与回归
- [ ] 多设备、多窗口与完整移动端性能验收
- [ ] 自定义背景/字体、动态取色、辅助工具与更多导入导出格式

逐项标准和进度以 [implementation-backlog.md](docs/implementation-backlog.md) 为准。验收范围见[第一批](docs/first-batch-acceptance.md)、[第二批](docs/second-batch-acceptance.md)、[第三批](docs/third-batch-acceptance.md)、[第四批本机验收](docs/fourth-batch-acceptance.md)、[真机复验](docs/device-validation-2026-12-29.md)和[历史设备记录](docs/device-acceptance.md)。模型连接见[协议说明](docs/model-protocols.md)。

下一阶段的执行顺序见[近期任务面板](docs/development-tasks.md)，资料跳转、文学注释与取名见[专题方案](docs/literary-world-interaction.md)。文学扩展和界面专项按对应任务与验收条件推进。

## 🧱 技术与平台

界面使用 Jetpack Compose，核心业务通过 UniFFI 连接 Rust，SQLite / FTS5 管理本地数据与搜索。

## 🛠️ 本地构建

Windows / PowerShell，需要 Rust 1.100.1、cargo-ndk 4.1.2、Android SDK 37.1、Build Tools 36.0.0、NDK 28.2.13676358 和 `aarch64-linux-android` target。

```powershell
$env:ANDROID_HOME = '<Android SDK 路径>'
rustup target add aarch64-linux-android
cargo install cargo-ndk --version 4.1.2 --locked

# 入口准备并固定 Temurin OpenJDK 和项目 Gradle。
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app-toolchain:run

# 真机已连接并授权 USB 调试后。
.\build.ps1 :app:connectedDebugAndroidTest
```

已有完整依赖缓存时可加 `--offline`。debug APK 输出到 `build/modules/app/outputs/apk/debug/`。正式签名、密钥备份和图标复现方法见[签名与图标](docs/signing-and-icons.md)；密钥、安装包、生成绑定和缓存不提交仓库。

## 🧩 项目结构

```text
app/main/
├── bridge/rust/         UniFFI 门面
├── conversation/rust/   对话与生成生命周期
├── context/rust/        资料快照、来源与预算
├── writing/rust/        写作命令与提案契约
├── data/rust/           SQLite、迁移、索引、资产、备份
├── world/rust/          世界领域契约与校验
├── text/                Rust 文本服务 / Kotlin 输入校验
├── platform/kotlin/     Android 平台适配
├── presentation/kotlin/ 页面状态与异步调度
└── ui/kotlin/           Compose 原生页面
ai/main/provider/rust/  模型协议与网络
app/res/ · app/jniLibs/  模块资源与原生库
toolchain/              可复现的构建与工具入口
build/                  本机生成物与报告（忽略提交）
```

详细约定见[目录说明](docs/project-layout.md)，工具版本见[工具链记录](docs/toolchain-setup.md)。

## 🤝 贡献与许可

欢迎提交问题、复现步骤和改进。提交信息采用 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/v1.0.0/)，文档与描述直接说明行为及验证证据；流程、语言规范和可贡献方向见[贡献说明](CONTRIBUTING.md)，模型协作规则见 [AGENTS.md](AGENTS.md)。

灵创采用 **[GNU AGPL v3（AGPL-3.0-only）](LICENSE)**。版权及源码地址见 [NOTICE](NOTICE)，依赖许可见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)，应用内也可查看完整条款。

技术徽章由 [Shields.io](https://shields.io/) 提供，Kotlin、Rust 和 Android 标识仅用于说明所用技术；名称、标识与商标使用规则归属各自项目。Android is a trademark of Google LLC. The Android robot is reproduced or modified from work created and shared by Google and used according to terms described in the [Creative Commons 3.0 Attribution License](https://creativecommons.org/licenses/by/3.0/).
