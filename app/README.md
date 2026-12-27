# app 模块

`main/data` 保存数据库、数据访问与持久化代码，`main/core` 保存主要业务与应用编排，`main/ui` 保存界面代码。每个领域按语言继续分为 `rust/`、`kotlin/`；未来纯 Java 源码使用 `java/`。

现有 Rust / UniFFI 接口位于 `main/core/rust`；`test/toolchain` 为跨语言验证工程，不是产品 Android UI。生成的 Kotlin 绑定位于根目录 `build/generated/app/kotlin`。

产品入口为 `main/ui/kotlin` 的原生 Compose 页面，数据库位于 `main/data/rust`。正式应用 ID 为 `io.github.yeanovin.lingchuang`，debug 附加 `.debug`，源码 namespace 为 `dev.lingchuang.app`；正式签名与图标说明见 [signing-and-icons.md](../docs/signing-and-icons.md)。

`res/`、`jniLibs/` 与 `main/` 同级。ARM64 库由构建脚本生成到 `jniLibs/arm64-v8a/liblingchuang_ffi.so`。Native 中间产物、宿主 DLL 和 Rust 编译缓存统一位于根目录 `build/rust`。
