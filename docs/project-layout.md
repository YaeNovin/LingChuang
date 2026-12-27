# 项目目录约定

目录重整日期：2026-12-27。业务按模块、领域、语言三级组织；当前模块为 `app` 和 `ai`。

```text
LingChuang/
├─ app/
│  ├─ main/
│  │  ├─ data/                 数据库、持久化、数据访问
│  │  │  ├─ rust/
│  │  │  └─ kotlin/
│  │  ├─ core/                 主要业务、应用服务、平台桥接
│  │  │  ├─ rust/              当前 Rust / UniFFI crate
│  │  │  │  ├─ Cargo.toml
│  │  │  │  ├─ uniffi.toml
│  │  │  │  └─ src/lib.rs
│  │  │  └─ kotlin/
│  │  └─ ui/
│  │     ├─ rust/              按需使用的界面辅助计算
│  │     └─ kotlin/            原生界面与输入适配
│  ├─ res/                    app 自有资源
│  ├─ jniLibs/
│  │  └─ arm64-v8a/
│  │     └─ liblingchuang_ffi.so
│  └─ test/toolchain/
│     ├─ kotlin/              JVM 跨语言调用检查
│     ├─ rust/bindgen/        与运行库同版本的生成器
│     ├─ build.gradle.kts
│     └─ gradle.lockfile
├─ ai/
│  ├─ main/
│  │  ├─ data/{rust,kotlin}/
│  │  ├─ core/{rust,kotlin}/
│  │  └─ ui/{rust,kotlin}/
│  ├─ res/
│  └─ jniLibs/                未来 ai 自有的 .so
├─ build/                     忽略提交
│  ├─ cache/
│  │  ├─ gradle-user-home/
│  │  ├─ gradle-project/
│  │  └─ kotlin/
│  ├─ dependencies/jna/
│  ├─ downloads/{gradle,jdk}/
│  ├─ generated/app/kotlin/
│  ├─ modules/app-toolchain/
│  ├─ rust/                   Cargo target、宿主 DLL、编译中间文件
│  ├─ toolchain/
│  │  ├─ gradle/
│  │  ├─ jdk/jdk-21.0.13.1+2/
│  │  └─ gradle-selection.json
│  ├─ tests/
│  └─ environment-check/      早期探针及证据归档
├─ scripts/                   忽略提交，本机构建辅助
│  ├─ powershell/
│  ├─ python/
│  └─ tests/python/
├─ toolchain/                 版本、下载地址、校验值
├─ gradle/                    版本目录与依赖校验记录
├─ .cargo/config.toml         Cargo 缓存目录约定
├─ Cargo.toml                 共享 Rust workspace
├─ Cargo.lock
├─ settings.gradle.kts
└─ build.gradle.kts
```

`data`、`core`、`ui` 表示职责；其下的 `rust`、`kotlin` 表示语言。真正引入 Java 源码时再建 `java`。当前空目录通过 `.gitkeep` 保留，未添加虚构的数据库或 AI 实现。

模块的 `res`、`jniLibs` 与 `main` 同级。`.so` 发布到所属模块的 `jniLibs/<ABI>/`；生成物忽略提交。Cargo 仍在 `build/rust` 保留构建缓存，不把宿主 DLL 或中间文件混入业务源码。

生成的 UniFFI Kotlin 源码是可重建产物，位于 `build/generated/app/kotlin`，通过 Gradle source set 引用。Kotlin/JVM 校验工程是 `:app-toolchain`，目录为 `app/test/toolchain`，尚未创建产品 Android application module。

Rust 的根 workspace 引用 `app/main/core/rust`、`app/test/toolchain/rust/bindgen`。后续增加独立的 data 或 ai crate 时，在对应语言目录创建 manifest，再加入根 workspace；不为每个空目录创建 crate。

当前按要求忽略整个 `build/`、`scripts/`，其余保留版本配置与业务源码。原根目录的 `rust/`、`tools/`、`.tooling/`、`.environment-check/` 已迁走，不保留两套入口。

Gradle 启动脚本配置缓存和构建输出路径；根 Cargo 配置统一 target 位置。使用入口见 [工具链文档](toolchain-setup.md)。
