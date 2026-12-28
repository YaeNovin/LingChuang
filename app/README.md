# app 模块

`main/data/rust` 保存唯一的 SQLite 访问入口；`main/conversation/rust` 管理生成生命周期，`main/bridge/rust` 是 UniFFI 门面，`main/text/{rust,kotlin}` 管理文本边界；平台适配位于 `main/platform/kotlin`，页面编排位于 `main/presentation/kotlin`，界面位于 `main/ui/kotlin`。

`test/toolchain` 执行宿主 Kotlin/JNA→Rust 的真实搜索、附件与备份集成验收。生成的 Kotlin 绑定位于根目录 `build/generated/app/kotlin`，由 Gradle 自动生成；职责目录详见 [project-layout.md](../docs/project-layout.md)。

产品入口为 `main/ui/kotlin` 的原生 Compose 页面，数据库位于 `main/data/rust`。正式应用 ID 和源码 namespace 均为 `io.github.yeanovin.lingchuang`，debug 应用 ID 附加 `.debug`；正式和测试 Kotlin 路径均与 package 匹配。正式签名与图标说明见 [signing-and-icons.md](../docs/signing-and-icons.md)。

`res/`、`jniLibs/` 与 `main/` 同级。ARM64 库由构建脚本生成到 `jniLibs/arm64-v8a/liblingchuang_ffi.so`。Native 中间产物、宿主 DLL 和 Rust 编译缓存统一位于根目录 `build/rust`。
