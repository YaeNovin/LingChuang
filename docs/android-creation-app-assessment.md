# 灵创 Android 创作软件：技术评估与后续任务

检查日期：2026-12-27，Asia/Shanghai。工作区：`D:/Codex/LingChuang`。

后续已补齐 rust-analyzer、UniFFI、JNA 和独立的新 Gradle；当前版本与验证结果请以 [toolchain-setup.md](toolchain-setup.md) 为准。下文环境表保留初始评估快照。

目录结构已调整为 `app`、`ai`，具体位置以 [project-layout.md](project-layout.md) 为准；当前构建固定使用 Temurin OpenJDK。

新增独立模型对话和大型世界观需求后的最新开发顺序，以 [product-development-direction.md](product-development-direction.md) 与 [implementation-backlog.md](implementation-backlog.md) 为准。

建议采用 **Kotlin / Jetpack Compose 原生界面 + Rust 业务核心 + UniFFI + Rust 管理的 SQLite / FTS5**。默认离线可用、按章节编辑，先完成写作与数据可靠性闭环，再加入 AI 和扩展玩法。

这里的“Rust 为主”按业务职责划分：领域规则、项目数据、文本处理、搜索、AI 编排、导入导出主要由 Rust 承担；输入法、渲染、Android 生命周期和系统能力由 Kotlin 承担。Rust 可以通过 FFI 调用许多 Android 能力，但让平台层承接这些职责更适合维护原生编辑体验，不必追求所有功能都用 Rust。

此处保留最初技术评估和编译探针的历史记录；当前产品代码与验证见 [foundation-validation.md](foundation-validation.md)。含本机路径及安装清单的完整环境证据仅保留在本地，不提交到公开仓库。

## 1. 本机环境与可用边界

| 项目 | 初始检查结果 | 对后续工作的影响 |
|---|---|---|
| 工作区 | 开始检查时为空目录，没有已有 Android/Rust 工程 | 可以独立初始化，不必依赖 RikkaHub 的业务代码 |
| 系统 | Windows 11，x64；ADB 报内核 10.0.26300 | 使用 PowerShell、MSVC host、Android NDK Windows 工具链 |
| Rust | rustc / cargo 1.100.1；stable MSVC | 已完成无第三方依赖的 Windows release 编译 |
| Rust Android target | 已安装 `aarch64-linux-android`；未列出 `x86_64-linux-android` | ARM64 真机路线已具备编译基础；x64 模拟器路线需补 target |
| cargo-ndk | 4.1.2 | 实际 ARM64 release 交叉编译通过 |
| JDK | `D:/Apps/Java`，21.0.12.1，java/javac 可运行 | 可作为当前 Gradle 的启动 JDK，不需要先重复安装 JDK |
| Gradle | 本地 9.5.0，`--version` 运行通过 | 项目应生成并锁定自己的 Wrapper；全局 PATH 没有 gradle 不构成缺失 |
| Android SDK | API 36、37.0；均有 android.jar | 版本选择有本地基础；正式 targetSdk 仍需结合发行时要求确定 |
| Build Tools | 34.0.0、36.0.0、37.0.0 | 初始可使用 36.0.0 |
| NDK | r28c / 28.2.13676358、r30 / 30.0.16248370 | 建议先固定 r28c；编译探针实际使用 r28c |
| CMake / Ninja | SDK 内有 CMake 3.22.1、4.1.2；已找到 Ninja；系统也有 CMake | 普通 Rust 工程不必强制经 CMake；C/C++ 依赖可按需使用 |
| Android 设备 | `adb devices -l` 为空 | 无法宣称 JNI 加载、输入法、字体或 UI 已通过设备验证 |
| 模拟器 | Emulator 37.1.11.0；未列出 AVD；SDK 未发现 system-images 目录 | 需准备系统镜像、AVD，并完成实际启动 |
| 虚拟化 | accel-check 返回代码 6，提示检测到 Hyper-V、需确认相关功能 | 尚未证明硬件加速可正常使用 |
| Android Studio | PATH、检查的常见安装位置和卸载记录未发现 | 建议补装；命令行构建本身不依赖必须安装 IDE |
| 已有依赖缓存 | AGP 9.3.1、Kotlin 2.3.20/2.4.10、Compose foundation-android 1.12.0 | 可作为工程版本验证的起点，缓存存在不等于新工程可完整离线构建 |
| FFI 缓存 | 检查到的两个 Gradle 缓存中的 JNA 只有 5.6.0；未发现 UniFFI crate 缓存 / 全局 bindgen 命令 | 需获取并锁定匹配的 UniFFI 和 JNA Android AAR |
| Rust 工具 | 已安装 rustfmt / clippy；rust-analyzer 只有代理文件，组件列表未包含它 | 补 rust-analyzer；不能把代理文件存在视为语言服务已安装 |
| 质量工具 | PATH 未发现 nextest、deny、audit、llvm-cov、fuzz | 按阶段补充；普通 cargo test 已可用 |
| 磁盘 | D 盘检查时约 92.9 GiB 可用 | 足够开始；模拟器镜像和多 ABI 构建缓存应控制数量 |

可复用的 SDK 在 `D:/Codex/rikkahub/build-resources/android-sdk`，Gradle 在 `D:/Codex/rikkahub/build-resources/gradle/gradle-9.5.0`。C 盘旧 SDK 路径是到该 SDK 的目录联接。新工程只引用工具路径；为灵创建立自己的配置、数据和构建缓存。

资源库 README 标明：Maven 仓库与缓存存在硬链接，不能手工改写；`private-config` 可能含密钥与签名材料。环境检查未读取或复制这些私有材料。不要将整个旧项目资源库打包进入新仓库。

官方 AGP 9.3 兼容表给出 Gradle 9.5.0、最低 JDK 17、默认 NDK 28.2.13676358，最高支持 API 37。[S1] 本机 JDK 21 / Gradle 9.5 已运行通过；AGP、Kotlin、Compose 的组合仍须通过新工程构建验证，不能只依据各自版本号判断兼容。

## 2. 模块边界与工程结构

```mermaid
flowchart TD
    UI[Compose 界面与原生编辑器] --> VM[Kotlin ViewModel / Coroutines]
    VM --> FFI[UniFFI 类型化接口]
    FFI --> CORE[Rust 应用服务与领域模型]
    CORE --> STORE[SQLite / 迁移 / 快照]
    CORE --> TEXT[文本操作 / Unicode / 搜索]
    CORE --> AI[AI 提供商 / 流式协议 / 上下文]
    CORE --> EXT[命令 / 模板 / 受限扩展]
    CORE --> PLATFORM[平台能力接口]
    PLATFORM --> ANDROID[Keystore / SAF / WorkManager]
```

建议初始保持少量模块，不按每个页面拆 crate：

```text
android/
  app/                  Compose、导航、主题、编辑器、平台适配
  core-bridge/          生成的绑定、依赖与加载封装
rust/
  crates/core/          领域模型、应用服务、文本、存储、搜索
  crates/ai/            提供商适配、流处理、上下文预算
  crates/ffi/           UniFFI 导出，隔离跨语言边界
  crates/bindgen/       与运行库同版本的绑定生成入口
docs/                   需求、架构决策、验收标准
```

| 职责 | 首选承担方 | 实现要点 |
|---|---|---|
| 项目 / 书籍 / 分卷 / 章节 / 排序 | Rust | 稳定 ID、关系与校验、回收站、版本 |
| 大纲 / 角色 / 设定集 / 灵感便签 | Rust | 层级节点、类型化实体、标签和双向关联 |
| 简介 / 说明 / 封面记录 | Rust + Kotlin | Rust 管元数据；Kotlin 负责选图、裁切、预览 |
| 查找替换 / 一键排版 / 统计 / 快速取名 | Rust | 生成可预览、可撤销、带版本的操作 |
| 编辑缓冲区 / IME / 光标 / 选区 | Kotlin | 避免等待 Rust 网络或存储后才响应输入 |
| 正文持久化 / 版本历史 / 索引 | Rust | 统一事务与错误模型；不再建立一份 Kotlin 业务数据库 |
| 背景 / 字体 / 护眼配色 / 深浅模式 / 动态取色 | Kotlin | 持久化设置可以经 Rust；渲染与系统适配留在 Android |
| AI 连接 / 请求构造 / 上下文 / 流处理 | Rust | Kotlin 仅展示状态、选择操作和确认落笔 |
| Keystore / 文件选择 / 分享 / 后台调度 | Kotlin | 通过窄接口给 Rust 提供平台能力 |
| 扩展玩法 | Rust 优先 | 先内置命令与数据模板，再研究脚本插件 |

UniFFI 支持 Rust 组件到 Kotlin 的绑定，以及异步接口、错误与回调。[S2] 默认从稳定的 Kotlin 绑定后端开始；若所锁版本使用 JNA，显式引入兼容的 Android AAR，并核验原生库和 R8 行为。不要仅因为上游源码出现新 JNI 后端，就假定它已适合本工程。

FFI 接口应包含：`document_id`、`base_revision`、明确单位的范围、操作 ID、类型化错误及取消句柄。搜索结果、排版结果和 AI 建议都绑定源版本；若正文已经改变，重新定位或提示冲突。不能直接用旧偏移覆盖新正文。

## 3. 编辑器和 Unicode：最先验证的产品风险

建议第一版采用原生 Compose `BasicTextField` / `TextFieldState`，按章节加载，正文先支持纯文本及有限标记。官方文档推荐 state-based 文本字段，并提供输入与输出变换接口。[S3] 本机缓存为 Compose 1.12，网页中的 1.13 新接口不能直接假定本地可用。

不要先把整部长篇作品装进一个 TextField，也不要一开始自研全套 Rust 字形排版、选择与输入法桥接。必须先以长章节和中文输入法原型验证原生方案的限度；如果达不到验收，再比较 Android View 编辑器嵌入或专项编辑组件。

编辑时，Kotlin 持有即时的文本、选区和 composing 状态；提交的编辑操作带版本传给 Rust，Rust 管持久化和业务操作。批量替换、排版与 AI 落笔必须进入同一套撤销与版本协议。避免每个按键都跨 FFI 拷贝全文、同步等待数据库，或让 Kotlin 与 Rust 各自维护互不一致的撤销栈。

Unicode 不能只靠“支持 UTF-8”完成，至少落实以下约定：

1. **三种位置不能混用。** Rust 字符串常用 UTF-8 字节偏移；Kotlin / Android 文本通常使用 UTF-16 code unit；用户看到的字符可能由多个码点构成。FFI 范围名中写清 `utf16` 或 `utf8_byte`，转换时验证边界，另建字素簇边界映射。[S4]
2. **保留原文。** 正文保存有效 Unicode 的原始序列；搜索可建立 NFC 派生视图。大小写、全半角、简繁映射分别作为明确选项；不要静默对正文做 NFKC，也不要随意移除 ZWJ、变体选择符、组合符或私用区字符。[S5]
3. **搜索归一化后仍需返回原文范围。** 一个归一化字符可能对应原文多个码点，必须维护映射，否则高亮和替换会错位。
4. **统计定义透明。** 区分字节数、码点数、字素数、中文计字规则与英文词数；不要使用 `String.len()` 充当写作字数。
5. **兼容语料覆盖。** 包含 `𠮷` 等非 BMP 汉字、组合重音、ZWJ 家庭 emoji、肤色修饰、国旗、IVS、混合中英数字、RTL 文本、换行差异及超长段落。验证选区、退格、撤销、查找、替换、保存和导出。
6. **IME 中间态单独处理。** 组合输入期间不进行破坏性自动排版或 AI 自动替换；对从外部收到的非法 UTF-8、孤立 UTF-16 代理项建立明确报错/修复策略，不能悄悄丢字。
7. **字形覆盖是另一层问题。** Unicode 可存储不代表字体有字形。字体导入、字体回退、EmojiCompat / 系统 emoji、字号行高、TalkBack 与键盘操作均需设备检查。

Rust 候选库为 `unicode-segmentation`、`unicode-normalization`、`regex`；需要跨语言一致的分段或排序时再评估 ICU4X。`ropey` / rope 数据结构作为长文性能备选，先测量再引入。

“一键排版”应区分显示排版与内容变换：行高、缩进视觉效果可以只改变展示；空白、标点、段落调整若修改原文，则提供差异预览与一次撤销。护眼模式作为暖色、亮度和对比度的阅读预设，不作医疗效果承诺。

## 4. 数据库建议：SQLite 优先，ObjectBox 保留候选

| 维度 | SQLite + Rust | ObjectBox |
|---|---|---|
| Rust 主业务适配 | `rusqlite` 等成熟方案，可由 Rust 统一管理 | 官方当前列出的语言有 Kotlin/Java、C/C++、Swift、Dart、Go、Python，未列出官方 Rust SDK；可自建 C ABI 适配，但增加工作 [S6] |
| 项目关系与查询 | SQL 适合层级、标签、角色与章节关联 | 对象模型、关系与生成器适合其原生 SDK；需验证与 Rust 领域层的契合 |
| 全文搜索 | FTS5 有成熟索引能力，但中文需单独设计 | 不能将 `contains` 或向量搜索视为本需求的中文全文索引已解决 |
| 迁移、诊断、备份 | SQL 迁移和生态工具便于检查；须采用一致性备份 | 需要单独验证模型演进、恢复和导出链路 |
| 额外能力 | 同步、向量检索可在后续另加 | 对象/向量/同步有吸引力，但要核查 SDK 支持、授权和实际体积 |
| 选型结论 | **首选，进入原型验证** | 当其对象/同步能力成为明确需求时，再用相同语料基准比较 |

这不是数据库通用速度排名。初始评估没有进行 ObjectBox 与 SQLite 的性能对照，不能把厂商宣传倍数用于本产品结论。

建议由 Rust 独占业务库访问，使用 `rusqlite` 加自带 SQLite，固定实际版本并在运行时检查 FTS5 能力。不要混用 Android 系统 SQLite 与另一套 Rust SQLite 来注册扩展，也不要让 Room 和 Rust 各自负责同一业务库的 schema。自带 SQLite 是 C 依赖，不意味着 Rust 业务职责被转移。

模型至少覆盖：Project、Book、Volume、Chapter、OutlineNode、Character、SettingEntry、IdeaNote、Tag、EntityLink、Asset、Revision、Template、AiProviderConfig。角色/设定的可扩展字段使用带版本的 schema 或结构化 JSON，避免所有业务数据都塞进无约束 JSON。

封面、背景和导入字体存到应用私有文件目录，数据库保存资产 ID、相对路径、类型和校验信息。批量导入、删除和备份必须保证数据库与资产清单一致。

### 中文高性能搜索的落地路径

SQLite 官方文档说明：`unicode61` 将连续的字母/数字等视为 token，并不自动提供中文词语切分；trigram 按三个 Unicode 字符切片，少于三个字符的 `MATCH` 查询不会命中，部分短 `LIKE` 查询会退回扫描。[S7]

本机 Python SQLite 3.50.4 的独立复核，输入为 `主角走进长安城，遇见欧阳明。`：

| 查询 | unicode61 MATCH | trigram MATCH |
|---|---:|---:|
| 长 | 0 | 0 |
| 长安 | 0 | 0 |
| 长安城 | 0 | 1 |
| 欧阳明 | 0 | 1 |

`LIKE '%长安%'` 能返回内容，但不能因此认定查询使用了高效索引。这里仅验证宿主 SQLite 的行为，没有测试 Android 打包后的 SQLite 或性能。

建议按用途分层：

- **当前章节精确查找 / 替换：** Rust 在当前缓冲区扫描，支持普通文本和可选正则；返回原文偏移，处理零宽匹配和取消。
- **跨作品子串查找：** 先实现 FTS5 trigram 的三字及以上路径；对一字、二字查询先提供明确的限域扫描基线，再比较专门的 unigram / bigram 倒排或自定义 n-gram tokenizer。必须测量索引体积和高频词成本，不能把短查询缺失留给用户。
- **按词与相关性搜索：** 用 `jieba-rs` 或其他分词候选建立中文 tokenizer，提供人名/地名用户词典；保留原文偏移。分词搜索不替代任意子串查找。
- **语义检索 / AI 资料召回：** 第二阶段再测 embedding 与向量索引；先以结构化关联和全文检索构建上下文。无需一开始部署向量数据库。

跨作品索引按章节或合适大小的段落建立，带项目、类型和版本过滤。索引是可重建的派生数据；正文和索引的事务一致性、异步索引时的版本标识、删除同步和重建恢复必须有验收。归一化/分词的偏移需要映射回原文；若采用预分词文本，不能直接将其高亮位置当正文位置。

默认把用户查询当字面文本，单独处理 FTS 查询语法和 SQL 参数绑定。高级查询语法作为显式模式；正则设置资源预算与取消。SQLite 满足不了实测目标时，再以相同语料对照 Tantivy 等独立索引，不预先引入双引擎一致性成本。

## 5. 可靠性、AI 与个性化的实现约束

数据可靠性优先级高于 AI：SQLite 事务、外键、WAL、明确持久性策略、迁移、快照、回收站、备份恢复都应在第一批任务中完成。自动保存不能只依赖 `onStop`，也不能把尚未提交的节流缓冲显示为“已保存”。明确最大未保存窗口与保存状态，后台切换主动刷写；突发进程终止下只能承诺已确认持久化的内容。

WAL 模式下，不要只复制主 `.db` 当作完整备份。优先使用 SQLite 在线备份能力或经过验证的一致性导出，连同资产清单和版本号形成可恢复包；实际演练导入、覆盖冲突、空间不足与损坏场景。

AI 第一版建议实现一个 OpenAI-compatible 适配器及可扩展 provider trait：探测、模型列表、SSE、分块 UTF-8 / 多行事件、超时、取消、限流、离线、鉴权失败和部分输出。请求已开始传输后，默认不自动重试生成类 POST，以免重复请求或费用；允许用户明确重试。

Rust 可使用 Tokio、reqwest、serde 等；必须明确 runtime 归属，处理 Kotlin coroutine 取消到 Rust 请求的传播。Android 系统证书、用户 CA、代理和网络切换不能因使用 Rust TLS 就假定与平台客户端等价；用设备原型验证，必要时通过平台网络适配器满足具体需求，始终保留证书校验。

AI 功能顺序：手动选区改写 / 替换 → 续写 → 主动触发补全 → 防抖补全。请求只取明确选择的上下文与有关设定，设 token 预算；结果以建议和差异显示，经作者确认采纳后再进入正文版本历史。显示将发送哪些材料，并允许禁用项目 AI。

“查询资料”作为可选检索 provider：结果显示来源 URL、时间和可引用片段，网络资料与稿件内容分离。检索文本不能自行发出工具命令或获得写库权限。不要为了资料查询把整本书默认上传。

API key 使用 Android Keystore 支持的既有加密方案保存，Kotlin 提供窄接口；一般配置与“是否已配置”信息可入 SQLite。密钥不进入日志、错误详情、普通数据库或默认备份；验证数据库、WAL/SHM、导出包与日志的泄漏边界。正文若需整库加密，再评估 SQLCipher 的构建、备份和搜索索引保护，不自制加密算法。

个性化建议：Material 3、系统/手动深浅色、暖色阅读预设、背景图及独立遮罩、自定义字体、字号/行距/段距、主题导入导出。动态取色在 Android 12+ 使用系统能力，低版本提供固定配色回退；用户自定颜色与背景须保证文字可读性。系统主题变化不应覆盖用户手动选择。

扩展玩法先实现内置快速取名、随机灵感、写作计时、目标统计、挑战模板与命令面板。随后开放数据包、提示词模板和主题包。若需要用户脚本，优先小范围验证 Rhai：只暴露允许的命令，设置操作数、栈深、字符串/数组大小和执行预算。[S8] 这些限制不等于操作系统级隔离，宿主函数仍需自行限权与限时；不把不受限脚本当作安全插件体系。暂缓动态原生插件和完整 WASM 运行时。

## 6. 后续任务及完成条件

以下是依赖顺序和交付门槛，不是已经完成的功能或工期承诺。

| 阶段 | 任务 | 完成条件 |
|---|---|---|
| P0-A 工具与工程 | 独立 Git 仓库、Android 工程、Rust workspace、Wrapper、版本锁、Gradle-Rust 任务衔接；补 FFI 与测试设备 | 全新检出可以重建；至少 ARM64 真机或 x64 模拟器加载 Rust 库；debug/release 都调用成功 |
| P0-B 编辑风险验证 | 长章节编辑、IME、UTF-8/UTF-16 映射、Unicode 语料、选区及统一撤销 | 中文候选不乱跳；emoji/罕见字不损坏；快速输入、旋转与后台恢复通过；测得延迟和内存 |
| P0-C 存储与搜索验证 | schema v1、迁移、自动保存、快照、一致性备份；SQLite FTS5 与短查询方案对照 | 进程终止后已确认保存的内容完整；恢复包可还原正文与资产；单字/双字/人名查询有正确路径及性能记录 |
| P1 写作 MVP | 书籍/分卷/章节、简介/说明/封面、大纲、角色、设定集、灵感便签、标签关联 | 新建项目到写作、关联资料、查找替换、排版预览撤销、备份导出的完整闭环 |
| P2 AI | 密钥存储、provider trait、单个兼容服务、流式建议、取消、差异应用、上下文选择 | 本地夹具覆盖失败场景；实际提供商单独验证；旧版本建议不能覆盖新稿 |
| P3 个性化与工具 | 字体、背景、主题、动态取色、取名、计时、模板与导入导出格式扩展 | 多主题与大字体下可读；资源缺失有回退；导出保留 Unicode 与章节顺序 |
| P4 发布质量与扩展 | 基准、Macrobenchmark/Baseline Profile、release/R8、全原生库 16 KB、无障碍、设备矩阵、受限插件原型 | APK/AAB 可安装可运行；所有 .so 与打包对齐通过；4 KB/16 KB 环境验证；有恢复与升级演练 |

建议将 P0 做成三个可评审原型后再扩大功能页面。最先实现的纵向用例是：**创建书籍 → 中文输入一章 → 自动保存 → 强制结束进程 → 恢复 → 搜索“长安” → 应用并撤销一次排版 → 导出备份**。

性能基线建议先用可生成的测试稿：单章 1 万/10 万/30 万 Unicode 码点；项目 100 万/1000 万码点；另备单段极长、罕见字及大量 emoji 语料。标明设备、冷/热缓存、索引大小与构建耗时，区分“正文码点量”和产品显示的“写作字数”。

初始目标可以设为：固定中端 ARM64 设备上输入到显示 P95 不超过 50 ms，常规索引搜索首屏 P95 不超过 200 ms，大章节打开不超过 500 ms；这些是待实测校准的工程目标，并非已测得的性能结论。单字高频结果需分页并允许取消，不能用小语料的热缓存成绩代表全量性能。

## 7. 需要补充和暂缓的工具

| 优先级 | 工具 / 资源 | 用途与判断 |
|---|---|---|
| 立即 | Android Studio 稳定版 | Compose 预览、SDK/AVD 管理、Profiler、APK Analyzer；当前未发现安装 |
| 立即 | 真机，或 x86_64 系统镜像 + AVD + `x86_64-linux-android` | 完成 Rust 库加载、IME 与 UI 设备验证；不需要为了第一版同时构建全部 ABI |
| 立即 | 项目锁定的 UniFFI、Kotlin 绑定生成器、兼容的 JNA Android AAR | 新依赖需要单独获取；生成器与运行库版本一致。全局安装 bindgen 不是必需 |
| 立即 | rust-analyzer 组件 | 本机组件列表未安装；已有 exe 为 rustup 代理 |
| 立即 | rusqlite / 自带 SQLite，Unicode 库，serde / thiserror | 建立业务和存储最小依赖；先验证跨编译与 FTS5 实际启用 |
| 首轮验收 | Android Lint、JUnit/Compose UI 测试、Rust cargo test、proptest | 覆盖状态、数据库、Unicode 边界；本机编译通过不能替代设备测试 |
| 开发期 | cargo-deny 或 cargo-audit | 依赖授权、来源与已知问题检查，避免重复配置相同检查 |
| 性能阶段 | Criterion、Android Macrobenchmark、Perfetto、Profiler | Criterion 测 Rust 热点，设备工具测整体延迟与耗电；不可相互替代 |
| 按需 | nextest、llvm-cov、cargo-fuzz | 测试调度/覆盖率/边界输入；原生 Windows 的 fuzz / sanitizer / nightly 支持需先核验，可放 Linux CI |
| 按需 | DB Browser for SQLite / SQLiteStudio | 查看开发库与查询计划；不是运行时依赖 |
| 按需 | MockWebServer 或 Rust HTTP/SSE 夹具 | 可重复模拟慢速流、断网、错误、取消及 Unicode 分块 |
| 发布前 | bundletool、zipalign、llvm-readelf、CI 签名与制品配置 | 验证 AAB 分包、所有原生依赖、R8、符号留存；readelf/zipalign 已有本地基础 |
| 暂缓 | 向量数据库、CRDT、完整 WASM 插件、端侧大模型推理运行时 | 没有明确的语义检索、协作或离线推理需求前，先不增加体积和维护负担 |

SQLite CLI、Java 或 Gradle 不在预期 PATH 中时，先查实际安装位置；不要仅凭某个命令找不到就重复安装整套环境。初始环境检查未安装以上缺失项，也未修改用户级环境变量。

## 8. 尚待产品决策

目前以 Android 优先、离线单人使用、按章节纯文本写作、云端 AI 可选为默认假设，开发可以先据此完成 P0。以下决策会影响后续设计，但不妨碍先验证基础链路：

- 是否需要富文本、Markdown 源码、脚注、图片内嵌与复杂排版；导出先 TXT/Markdown，EPUB/DOCX 后续排期。
- 最低 Android 版本与 32 位设备覆盖；P0 可先采用 minSdk 26 的 ARM64 路线，这是建议而非既定要求。
- 是否需要跨设备同步、多人协作、历史分支合并；没有该需求时先不引入 CRDT。
- 玩法是内置工具、数据模板还是允许第三方执行代码；三者的成本和权限模型不同。
- AI 服务商、是否允许联网资料查询、是否需要端侧离线推理，以及用户是否要求正文加密。

## 9. 搜索与引用

2026-12-27 选型检索实际使用了 **AnySearch 与 DeepSeek Search**，对 Rust/Android 集成、SQLite、ObjectBox、Unicode、AGP 和 JNA 等进行交叉与扩散检索，再读取官方原文。部分 AnySearch 垂直结果相关性不足，未直接据其摘要定案。来源为核验时快照，不据搜索结果推断“最新版”已适合项目。

- **[S1]** [Android Gradle Plugin 9.3 官方兼容表](https://developer.android.com/build/releases/agp-9-3-0-release-notes)：Gradle、JDK、NDK 与最高 API 支持。
- **[S2]** [UniFFI 项目](https://github.com/mozilla/uniffi-rs)、[Kotlin / Gradle 集成](https://mozilla.github.io/uniffi-rs/latest/kotlin/gradle.html)：语言支持、JNA 和异步依赖。网页最低 JNA 要求不能代替 16 KB 发布检查。
- **[S3]** [Compose 文本输入官方文档](https://developer.android.com/develop/ui/compose/text/user-input)：state-based 编辑状态、输入/输出变换。应以所锁 Compose 版本为准。
- **[S4]** [Unicode UAX #29](https://www.unicode.org/reports/tr29/)：字素簇、词和句子边界。
- **[S5]** [Unicode UAX #15](https://www.unicode.org/reports/tr15/)：规范等价、兼容等价与归一化。
- **[S6]** [ObjectBox 官方文档](https://docs.objectbox.io/)：当前语言与平台入口；没有据此排除自建 Rust C ABI 适配的可能。
- **[S7]** [SQLite FTS5 官方文档](https://www.sqlite.org/fts5.html)：unicode61、trigram、短查询限制、自定义 tokenizer 与索引一致性。
- **[S8]** [Rhai Engine 配置](https://rhai.rs/book/engine/options.html)：操作数、调用深度、字符串/数组大小等限制。
- **[S9]** [Android 16 KB page size 官方指南](https://developer.android.com/guide/practices/page-sizes)：NDK r28+ 默认对齐、ELF 与 APK 检查、实际设备验证。读取时页面列出 Google Play 更新截止为 2027-02-01；以发布时官方要求为准。
- **[S10]** [Gobley 交叉编译说明](https://gobley.dev/docs/cross-compilation-tips)、[JNA CHANGES](https://github.com/java-native-access/jna/blob/master/CHANGES.md)：JNA 5.17+ 与 Android 16 KB 问题。选定当前维护版本后仍须检查实际 AAR 内的库。

初始评估验证的最高层级是：**宿主 Rust 编译 + Android ARM64 无第三方依赖库的交叉编译/ELF 对齐 + 宿主 SQLite 分词行为**。尚未验证 UniFFI 打包、Android SQLite、自定义 tokenizer、APK 安装、真机性能、在线 AI 服务和任何产品功能。
