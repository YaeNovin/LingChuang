<div align="center">

<img src="app/design/icon/store-512.png" alt="灵创图标" width="104">

# 灵创 · LingChuang

**让故事、世界与灵感，在同一个地方生长。**

面向 Android™ 的本地文字创作工具，以 Rust 承担核心业务，Kotlin 与 Jetpack Compose 构建原生界面。

[功能](#-现在可以做什么) · [开发计划](docs/implementation-backlog.md) · [本地构建](#-本地构建) · [参与贡献](CONTRIBUTING.md) · [问题反馈](https://github.com/YaeNovin/LingChuang/issues)

<table>
  <tr>
    <td align="center" width="180">
      <a href="https://kotlinlang.org/">
        <picture>
          <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brands/kotlin-dark.svg">
          <img src="docs/assets/brands/kotlin-light.svg" alt="Kotlin 官方徽标" width="120">
        </picture>
      </a>
    </td>
    <td align="center" width="180">
      <a href="https://www.rust-lang.org/">
        <picture>
          <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brands/rust-dark.svg">
          <img src="docs/assets/brands/rust.svg" alt="Rust 官方徽标" width="64">
        </picture>
      </a>
    </td>
    <td align="center" width="180">
      <a href="https://developer.android.com/"><img src="https://developer.android.com/static/images/brand/android-head_flat.svg" alt="Android 官方机器人徽标" width="80"></a>
    </td>
  </tr>
  <tr><td align="center">Kotlin · 原生交互</td><td align="center">Rust · 业务核心</td><td align="center">Android · 创作随行</td></tr>
</table>

</div>

> [!NOTE]
> 当前为 **0.2.0 基础开发版**，仅构建 ARM64，最低 Android 8.0（API 26）。完整写作流程和大型世界专用视图仍在持续开发；真实模型服务兼容性单独验收。

## ✨ 现在可以做什么

| 创作场景 | 已有能力 |
|---|---|
| 📝 项目与写作 | 项目、书籍、章节；原文编辑、自动保存、查找替换、Unicode 字素统计 |
| 🌏 世界资料 | 多书共享世界，人物/地点/组织等 10 类模板，别名、标签、类型字段与稳定 ID |
| 🔗 关系与事件 | 双向查询关系、反向引用、来源追踪；参与者、地点、约略/未知日期及事件先后 |
| 🗃️ 资料保护 | 修订记录、回收站、正文与附件一致性备份；图片、PDF、UTF-8 文本附件 |
| 🔎 中文搜索 | 名称/别名精确查询、短中文子串和全文检索，支持规范等价字符与非 BMP 字符 |
| 💬 独立对话 | Chat Completions 兼容协议、流式回复、停止/重试、历史分页、Markdown 与生成记录 |
| 🎨 基础外观 | 浅色、深色和跟随系统 |

正式/草案、事实/传闻、作者秘密分别标记。普通对话不会自动附加世界资料；检索默认过滤草案和秘密。API 密钥由 Android Keystore 保护，不进入普通数据库或导出备份。

## 🧭 接下来

- [x] 原生 Android 容器、Rust 桥接与本地存储
- [x] 中文搜索、Unicode 范围契约、附件与备份
- [x] 共享世界、类型实体、关系和基础事件
- [ ] 完整书架、封面、大纲、便签和编辑闭环
- [ ] 可查看的 AI 上下文、写作建议、差异预览与采纳
- [ ] 自定义历法、历史分支、图片地图与局部关系图
- [ ] 自定义背景/字体、动态取色、辅助工具与更多导入导出格式

逐项标准和进度以 [implementation-backlog.md](docs/implementation-backlog.md) 为准。已实现能力的验收范围见 [第一批](docs/first-batch-acceptance.md)、[第二批](docs/second-batch-acceptance.md)及[真机验收](docs/device-acceptance.md)。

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
├── data/rust/           SQLite、迁移、索引、资产、备份
├── world/rust/          世界领域契约与校验
├── text/                Rust 文本服务 / Kotlin 输入校验
├── platform/kotlin/    Android 平台适配
├── presentation/kotlin/ 页面状态与异步调度
└── ui/kotlin/           Compose 原生页面
ai/main/provider/rust/  模型协议与网络
app/res/ · app/jniLibs/  模块资源与原生库
toolchain/               可复现的构建与工具入口
build/                   本机生成物与报告（忽略提交）
```

详细约定见[目录说明](docs/project-layout.md)，工具版本见[工具链记录](docs/toolchain-setup.md)。

## 🤝 贡献与许可

欢迎提交问题、复现步骤和改进。**本次起提交信息采用 [Conventional Commits](https://www.conventionalcommits.org/zh-hans/v1.0.0/)**，例如 `feat(world): 添加实体关系`、`fix(editor): 修复组合输入保存`；详见[贡献说明](CONTRIBUTING.md)。

灵创采用 **[GNU AGPL v3（AGPL-3.0-only）](LICENSE)**。版权及源码地址见 [NOTICE](NOTICE)，依赖许可见 [THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md)，应用内也可查看完整条款。

Kotlin、Rust 和 Android 官方徽标仅用于标识所用技术，来源与授权见[徽标说明](docs/assets/brands/NOTICE.md)。Android is a trademark of Google LLC. The Android robot is reproduced or modified from work created and shared by Google and used according to terms described in the [Creative Commons 3.0 Attribution License](https://creativecommons.org/licenses/by/3.0/).
