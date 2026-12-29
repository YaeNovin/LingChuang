# OpenJDK、Rust、UniFFI、JNA 与 Gradle 安装记录

日期：2026-12-27。工作区：`D:/Codex/LingChuang`。

## 选定版本与安装位置

| 项目 | 版本 / 位置 | 说明 |
|---|---|---|
| Rust / rust-analyzer | 1.100.1，当前用户 stable 工具链 | rustup 安装的正式组件，`rust-analyzer --version` 可运行 |
| UniFFI | 0.33.0 | Rust workspace 精确锁定；运行库与本地绑定生成器共用版本 |
| JNA Android AAR | 5.19.1，由 Gradle 缓存管理 | 来自 Maven Central；另解析同版本 JVM JAR 供宿主测试使用；早期手工下载副本已清理 |
| 首选 Gradle | 9.7.1，`build/toolchain/gradle/gradle-9.7.1` | 安装验证的下载、校验和启动成功，实际使用该版本 |
| Gradle 网络故障回退 | 本机 9.5.0 | 安装验证未触发回退；截断下载模拟验证了回退与清理 |
| Kotlin Gradle plugin | 2.5.0 | JVM 探针及 Compose 编译插件；Android 采用 AGP 内置 Kotlin |
| Android Gradle plugin | 9.3.3 | 已用于产品 Android application |
| D8 / R8 override | 9.6.3 | 固定 Google Maven 正式版本，处理 Kotlin 2.5 元数据；根 buildscript 声明 |
| Android SDK | compile 37.1 / target 36 / min 26 | 当前 Compose/Activity 依赖要求编译平台 37.1，已实际安装 |
| Kotlin coroutines | 1.10.2 | Kotlin 绑定基础运行依赖 |
| OpenJDK | Eclipse Temurin 21.0.13.1+2 LTS，`build/toolchain/jdk/jdk-21.0.13.1+2` | ZIP 的 SHA-256 已核验；启动、守护进程和编译工具链均固定使用它 |
| NDK | r28c / 28.2.13676358 | 复用已安装 Android SDK 下的该版本 |

Gradle 官方元数据当时列出的当前稳定版为 9.9.4。Kotlin 官方表列出 KGP 2.5.0 完整支持 Gradle 8.14–9.8.1、AGP 8.8.2–9.4.1；因此选用较成熟的 9.7.1 补丁版。AGP 9.3.3 属于支持范围，最低 Gradle 为 9.5.0，便于遵守本机回退要求。这里没有将 Gradle 自带的 Kotlin 2.4.0 与项目使用的 Kotlin Gradle plugin 2.5.0 混为一谈。

UniFFI 采用标准 Kotlin/JNA 后端，未启用实验性 JNI 绑定生成器。0.33 的 CLI 会自动识别库文件，`--config` 已改为全局配置格式；本工程让它从 Cargo 元数据自动读取 crate 内的 `uniffi.toml`，并启用 `java_8_compatible` 以适配计划中的较低 Android API。

OpenJDK 固定为 Windows x64 / HotSpot / JDK 21 LTS 的具体补丁版本，不使用动态 `latest` 下载入口。Gradle 入口设置项目内 `JAVA_HOME`、PATH、`org.gradle.java.home` 和显式 toolchain 路径，关闭自动发现/下载其它 JDK；Kotlin toolchain 还限定 ADOPTIUM vendor。settings 与 JVM 检查程序会拒绝错误 vendor 或错误 runtime 版本。未修改机器全局环境变量。

## 已执行的安装与验证

- `rustup component add rust-analyzer --toolchain stable` 安装成功；组件列表和可执行版本均已复核。
- `cargo fetch` 获取 UniFFI 0.33.0 及依赖，生成 Cargo.lock；随后离线编译 workspace。
- 在 Rust 工程中生成了 Kotlin 绑定，当前文件位于 `build/generated/app/kotlin/io/github/yeanovin/lingchuang/bridge/lingchuang_ffi.kt`。
- 含 UniFFI 的 Android ARM64 release 库交叉编译成功，全部 4 个 ELF LOAD 段为 `0x4000`；使用 NDK r28c、API 26，未手工添加页对齐参数。
- JNA AAR 的 ZIP 完整性、classes.jar、ABI 与原生 ELF 均已检查。包含 ARM64、x86_64；AAR 内检查到的全部 7 个 native library 均按 16 KB 对齐。
- Gradle 9.7.1 已启动成功；Kotlin 插件及 JNA Android AAR 解析成功。依赖版本锁及 SHA-256 verification metadata 已生成。
- Gradle 9.7.1 / Kotlin 2.5.0 编译生成的绑定后，JVM 经 JNA 5.19.1 成功调用 Rust；空串、中文/罕见字/组合重音/家庭 emoji、换行及内嵌 NUL 共 4 组往返检查均通过。
- 早期跨语言检查使用本机忽略脚本；当前正式入口是 `build.ps1 :app-toolchain:run` 和 `:app:assembleDebug`，分别验证宿主调用与 ARM64 构建。早期脚本已清理。实际项目选择仍为 Gradle 9.7.1。
- 目录迁移后重新执行完整离线入口，全部成功；JVM 校验输出 `Pinned OpenJDK: 21.0.13.1+2-LTS; Eclipse Adoptium`。Rust 库输出到 `app/jniLibs/arm64-v8a/liblingchuang_ffi.so`，全部 4 个 LOAD 段按 16 KB 对齐。
- 使用本地 HTTP 服务发送带错误 Content-Length 的截断响应，实际得到 curl 18；验证了 `.part`、解压暂存目录与未完成安装均不存在，选择结果为本机 9.5.0。测试在独立 fixture 中执行，未改变真实项目仍使用 9.7.1 的选择结果。

JNA AAR 大小为 525093 字节。官方 SHA-1 校验通过，另记录 SHA-256：

```text
b57125cb7d16253f0d65a80f7d3a4c3664effa711b8bdbb7f87fb572ce1624ed
```

Gradle 9.7.1 ZIP 大小为 151433392 字节，官方 SHA-256 校验通过：

```text
acd53f1edaf02f1a8ff99879f8a34b302661a057d9b063ae9e35b552f804d20a
```

摘要及来源分别记录在 `toolchain/versions.json`、`toolchain/artifacts.json`；下载物不提交到仓库。

OpenJDK ZIP 为 205447663 字节，官方元数据与实际下载的 SHA-256 一致：

```text
bbebea1469996b276683c9299c227b294f85c847039c82633218186a4ad4fbf2
```

`java -version`、`javac -version`、Gradle Launcher JVM 和 Daemon JVM 均已确认指向项目内的 Temurin 21.0.13.1+2 LTS。

## 使用入口

产品构建采用可提交的根 `build.ps1` 和 `toolchain/windows/`。下列命令均随源码分发，不依赖本机忽略的 `scripts/`。验收记录见 [第一批验收](first-batch-acceptance.md)。

```powershell
# 初始化固定 OpenJDK 和首选 Gradle；安装成功后无需重复下载。
.\toolchain\windows\Initialize-Jdk.ps1
.\toolchain\windows\Initialize-Gradle.ps1
.\build.ps1 --version

# 获取 Rust 依赖。正常开发使用 Cargo.lock，不自动升级 UniFFI。
cargo fetch --locked --manifest-path .\Cargo.toml

# 构建 host / ARM64、生成绑定并实际调用 Kotlin/JNA。
.\build.ps1 :app:assembleDebug :app-toolchain:run --offline

# 首次在另一台有网络的机器上获取 Gradle/JVM 依赖时移除 --offline。
.\build.ps1 :app:assembleDebug :app-toolchain:run

# 已安装固定工具链且下载依赖完整后，验证无旧输出的源码副本。
.\toolchain\windows\Test-SourceCheckout.ps1

# 默认仅预览；使用 -Apply 清理明确列举的过期产物。
.\toolchain\windows\Clean-Project.ps1
```

本工程的 `build.ps1` 调用 `toolchain/windows/gradle.ps1`，读取 `build/toolchain/gradle-selection.json`，使用 `build/cache/gradle-user-home` 和 `build/cache/gradle-project`。本机 Gradle 9.5.0 仍仅是网络故障回退，启动时也使用固定的项目 OpenJDK。

`Initialize-Gradle.ps1` 从官方地址下载到 `.part`，先校验再解压到 staging，最后移动到正式目录。DNS、连接、超时、传输截断及特定 HTTP 访问错误才触发网络回退；校验不匹配、磁盘错误或配置错误会报错。清理函数检查解析后的绝对路径，限定在本项目 `build/` 下。OpenJDK 下载失败则终止，不回退到 Oracle。

新机器先运行 OpenJDK 初始化脚本，再配置 `ANDROID_HOME`、对应 Rust Android target 和 NDK；无需预装 Oracle Java。项目入口自行选择固定 JDK。迁移到其它机器时，如需 Gradle 网络故障回退，应调整版本文件中的 fallbackHome。

## 文件职责

- `app/main/bridge/rust`：UniFFI 门面；存储、文本、会话分别位于同层的 `data`、`text`、`conversation`。
- `app/test/toolchain/rust/bindgen`：与运行库同版本的项目内生成器，避免全局 CLI 版本漂移。
- `app/test/toolchain`：Kotlin/JVM 验证工程 `:app-toolchain`，同时解析 `jna:5.19.1@aar`；Android app 已实际使用该 AAR。
- `gradle/libs.versions.toml`、各 Gradle lockfile、`gradle/verification-metadata.xml`：JVM 依赖的版本与校验信息。
- `build/generated/app/kotlin`、`app/jniLibs/arm64-v8a`：生成源码和本模块 Android 库。
- `app/res`、`ai/res`、`ai/jniLibs`：按所属模块保留资源与原生库位置，详见 [目录约定](project-layout.md)。

## 验证边界

工具链安装、Rust/ARM64 编译和 ELF 检查，不等于 Android 运行验证。此前 4 KB 真机的结果见 [基础验证](foundation-validation.md) 和 [签名与图标](signing-and-icons.md)。第一批本机验收未连接设备；后续附件、分页、attempt UI 与世界资料的设备复验见[真机验收](device-acceptance.md)。真实服务及 16 KB 页设备运行仍待完成。debug、release/R8 与源码副本离线重建结果见[第一批验收](first-batch-acceptance.md)，schema v3 构建结果见[第二批验收](second-batch-acceptance.md)。

## 官方来源

- [Gradle 版本元数据](https://services.gradle.org/versions/all)、[9.7.1 校验值](https://services.gradle.org/distributions/gradle-9.7.1-bin.zip.sha256)。
- [Kotlin / Gradle / AGP 兼容表](https://kotlinlang.org/docs/gradle-configure-project.html)、[AGP 9.3 官方说明](https://developer.android.com/build/releases/agp-9-3-0-release-notes)。
- [UniFFI crates.io 索引](https://index.crates.io/un/if/uniffi)、[UniFFI 变更记录](https://github.com/mozilla/uniffi-rs/blob/main/CHANGELOG.md)。
- [JNA Maven Central 元数据](https://repo.maven.apache.org/maven2/net/java/dev/jna/jna/maven-metadata.xml)、[5.19.1 AAR](https://repo.maven.apache.org/maven2/net/java/dev/jna/jna/5.19.1/jna-5.19.1.aar)。
- [Adoptium OpenJDK 21 官方 API](https://api.adoptium.net/v3/assets/latest/21/hotspot?architecture=x64&image_type=jdk&os=windows&vendor=eclipse)、[固定 Temurin 版本](https://github.com/adoptium/temurin21-binaries/releases/tag/jdk-21.0.13.1%2B2)。

版本选择时使用了 AnySearch 与 DeepSeek Search 交叉检索，并以官方元数据、实际下载文件及构建结果确认可用性。
