# 第一批任务：本机验收记录

日期：2026-12-27。范围为 [implementation-backlog.md](implementation-backlog.md) 的 A01–A05。本机验收阶段未连接真机或真实模型服务；真实服务单独保留待验收，不将本地 SSE 夹具当作真实服务证据。

本文件保留第一批完成时的记录；当前 schema v3、Kotlin 包路径与 0.2.0 构建结果见 [第二批验收](second-batch-acceptance.md)。第一批的性能、APK 摘要及清理数字是当时的快照。

后续真机复验、测试后数据保留和实际系统文件选择器结果见 [真机验收](device-acceptance.md)；A05 真实模型服务验收仍单独待完成。

## 逐项结果

| 任务 | 实现与验收证据 | 状态与剩余边界 |
|---|---|---|
| A01 Android 容器 | 固定 Temurin 21.0.13.1+2、Gradle 9.7.1；debug、正式签名 release/R8、Android 测试 APK 构建通过；宿主 Kotlin→JNA→Rust 实际调用通过；模块 res/jniLibs 与 main 同层 | 本机通过；以前的设备记录见基础验证及签名文档，新增页面在该阶段仍需设备复验 |
| A02 正式构建与新检出 | Gradle 任务生成绑定、编译宿主/ARM64、运行 Rust 回归；宿主工程显式依赖绑定生成。无旧 build/scripts/密钥的源码副本离线重建成功，136 个任务全部执行，宿主搜索/附件/备份闭环通过 | 本机通过；共享已安装工具链和下载依赖缓存，不代表无缓存联网安装已重新测试。CI 已加入宿主验收入口，该阶段未推送或运行远端 CI |
| A03 存储、迁移、资产与备份 | schema v2，保留原始 v1 迁移；事务内更新正文/修订/两种索引；注入索引错误验证整体回滚。附件二进制、v1 数据迁移、备份删除后恢复及未来/损坏备份保护均通过 | 本机通过；密钥仍由 Android Keystore 管理，普通库/备份不存密钥。SAF 附件操作的设备体验待验收 |
| A04 模型网络与协议 | 共享 HTTP 客户端；手填模型 ID；SSE BOM/CRLF/逐字节 UTF-8、慢流、正常结束、截断、请求中取消、总/空闲超时、鉴权/限流、模型列表与错误脱敏夹具通过；生成 POST 不自动重发 | 本地夹具通过；真实服务 TLS、兼容字段、鉴权与 usage 仍待实际连接验证 |
| A05 独立对话 | 不依赖书籍的普通聊天；独立 attempt、模型/usage/时间/状态/无密钥请求快照持久化；停止、部分回复检查点、重试复用用户消息、重启恢复、40 条分页、基础 Markdown、UTF-16 增量获取。宿主完成→停止→重试→重新打开数据库验证通过 | 本机可验收项完成；**至少一次真实模型服务验证仍待验收，因此 A05 未完整关闭**。新 UI 的交互/长会话/设备生命周期待真机验收 |

Rust 合计 **21 项通过**：AI provider 7、SQLite 8、文本 5、会话集成 1。Kotlin 单元测试 **2 项通过**：孤立代理项校验、有界文件复制及超限后删除不完整文件。宿主另外完成 4 组 Unicode 往返和 Kotlin→UniFFI→Rust 的真实 SQLite、附件与备份恢复调用。

`cargo fmt --all --check` 与 workspace/all-targets Clippy `-D warnings` 通过。最终本机 Gradle 构建通过，Lint **0 错误、18 警告**；包含 target API/ChromeOS ABI 覆盖、legacy/版本化图标提示、KTX 和版本目录建议。没有关闭 Lint；当前固定工具版本还存在 Gradle 10 弃用提示，升级前需另行处理。

## 实现与性能边界

代码按职责拆为 `app/main/{bridge,conversation,data,text,platform,presentation,ui}` 和 `ai/main/provider`，各职责内按语言分类。SQLite 拆为 search/chat/assets/backup/migration；协议与 SSE 解析分文件。数据库不依赖 UI/UniFFI，模型协议不持有业务数据库。完整路径见 [project-layout.md](project-layout.md)。

附件归属具体文档，以 BLOB 与正文同库备份。支持 PNG/JPEG/WebP、PDF 和 UTF-8 文本，检查名称、声明类型及文件头；单件上限 8 MiB、总量上限 128 MiB。附件列表只读取元数据，导入导出有大小限制与临时文件清理。尚未提供图片编辑、地图大图采样或通用文件管理器。

恢复输入上限 512 MiB，先将原始备份作为只读来源，检查版本、表结构、外键和完整性，在临时磁盘 SQLite 内完成迁移，再替换活动数据库；不会把整份备份复制到内存。恢复拒绝覆盖当前数据库路径，有活动生成时拒绝恢复，并清理进程旧生成快照。

消息每页 40 条，文档列表每页 100 条、正文预览最多 160 个标量；打开文档才读取完整正文。流式页面每 250 ms 请求新增文本，不再持续重复读取全部 SQLite 历史；完成/开始时合并消息页并保留已加载的旧消息。生成检查点独立每 400 ms 落库，终态在最终持久化后可见。上下文限 64 条/256 KB，不附加世界资料；进程最多保留 8 份生成快照、同时执行 2 个请求。

Unicode 单位继续显式区分 UTF-8 字节、UTF-16 代码单元、标量和扩展字素簇。NFC 查找改用流式规范化加 KMP，匹配映射保留完整原文字素，达到结果数上限即停止；增加随机字面匹配等价回归。UI 异步打开文档/作用域/会话时检查路由版本，迟到结果不覆盖新页面；仍需设备验证快速切页与输入法体验。

宿主固定语料基准来自 `build/reports/foundation-performance.json`：501 篇文档，其中批量写入 500 篇，每篇基准正文约 4.5 KB，搜索各采样 25 次。

| 项目 | 本机观察值 |
|---|---:|
| 批量正文与索引写入 | 1115.50 ms |
| 中文二字查询 p50 / p95 | 0.509 / 0.655 ms |
| 中文三字查询 p50 / p95 | 0.580 / 0.712 ms |
| 分页遍历全部文档预览 | 2.583 ms |
| 含 1 MiB 附件的在线备份 | 43.186 ms |
| 数据库体积 | 8,704,000 字节 |

报告还包含 1.5 MiB 文本开头命中的早停查找均值；它只测第一个命中，不代表全文无命中扫描或一般长文编辑性能。这些是 Windows 宿主样本，未测手机、冷缓存、巨大世界库、内存峰值或持续会话，不能据此承诺设备延迟。

## 复现入口

```powershell
$env:ANDROID_HOME = '<Android SDK 路径>'
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run '-Plingchuang.requireReleaseSigning=true' --offline --no-daemon --max-workers 2 --console plain
.\toolchain\windows\Test-AndroidArtifacts.ps1
.\toolchain\windows\Test-SourceCheckout.ps1
cargo run -p lingchuang-store --example foundation_benchmark --release --locked --offline
```

正式签名构建要求本机已有私有密钥；不带密钥的新检出/CI 可以移除 requireReleaseSigning 参数验证未签名 release。源码副本检查复用项目已安装 JDK/Gradle/SDK 及下载依赖，副本自身的 native、生成代码和模块输出从空目录开始。

本机保留当前产物：

- `build/modules/app/outputs/apk/debug/app-debug.apk`。
- `build/modules/app/outputs/apk/release/app-release.apk`。
- `build/modules/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk`（该阶段仅编译，未上机执行）。
- `build/modules/app/outputs/mapping/release/` 与 native 符号。
- `build/modules/app/reports/lint-results-debug.html`、单元测试报告。
- `build/reports/source-checkout-validation.json`、`source-checkout-build.log`。
- `build/reports/first-batch-artifacts.json` 与签名报告：release v1/v2/v3 均为 true，debug 证书保持原指纹；debug/release 的 3 个 ARM64 库均为 16 KB ELF LOAD 对齐，ZIP 对齐通过。没有在 16 KB 页设备运行。

## 许可证与清理

根 [LICENSE](../LICENSE) 使用完整 AGPLv3 原文，仅替换应用附录中的项目名称、2026 年份与 YaeNovin and contributors 作者占位；正文条款保留。NOTICE 提供项目版权和实际源码地址。重复的 LICENSES 副本已移除，应用设置统一展示根 LICENSE。

执行 `toolchain/windows/Clean-Project.ps1 -Apply` 删除 33 个明确列出的过期/临时目标，共 **4.94 GiB**，其中源码验证副本约 **3.49 GiB**，其余旧缓存、重复工具 ZIP、旧 native 检查副本和临时脚本约 **1.45 GiB**。明细保留于 `build/reports/cleanup.json`，所有列出的目标已确认删除。清理后仅剩当前三个 APK，无残留 `.part` 下载。

正式入口已迁入随源码分发的工具目录，移除了旧的本机 `scripts/`。保留固定 JDK/Gradle、Maven/Cargo 依赖缓存、当前构建产物、报告及 `.secrets/`；删除无用途 `.gitkeep`，修正文档旧路径。该阶段未包含提交或推送；后续设备及源码发布记录见[真机验收](device-acceptance.md)，安装包和密钥继续忽略。

## 后续验收

1. 接入真实模型服务，验证正常回复、usage、停止/失败/重试和费用边界，记录服务协议/模型/日期；只在本机配置环境变量，不把密钥写进文档。已有显式执行入口 `cargo run -p lingchuang-conversation --example live_provider_check --locked`，需要 `LINGCHUANG_AI_BASE_URL`、`LINGCHUANG_AI_MODEL`、`LINGCHUANG_AI_API_KEY`；该阶段未运行。
2. 真机重新连接后，复验新附件 SAF 导入导出、迁移升级、备份恢复、长会话分页、快速切页、后台/进程重启、IME composing 和正式版页面；沿用现有 instrumentation，并补充人工验收。此前真机结果不替代这些新增行为。
3. 再推进 W01 共享世界/作品作用域、W02 类型化实体、W03 关系与反向引用；目前的分类条目、附件和搜索只是基础能力，没有宣称大型世界模型已完成。
