# 第三批本机验收

日期：2026-12-29（UTC+08:00）。代码基于 0.2.0 开发版，schema 从 v3 升至 v4。本记录覆盖 E01–E03、C01–C04，以及提前加入的多协议连接能力；这是本机验收，不能关闭仍需设备或真实服务验证的完整交付标准。

后续设备结果：见[2026-12-29 真机复验](device-validation-2026-12-29.md)。以下本机记录保留原有时间与范围。

## 功能与证据

| 任务 | 已实现及本机证据 | 仍需验收 |
|---|---|---|
| E01 书架闭环 | 项目改名/回收站；多书、分卷、章节、大纲、便签；排序、软删除恢复；封面与简介说明；备份恢复。Rust 覆盖共享世界、资产及跨书约束，宿主桥接覆盖书籍资料、封面字节往返及恢复 | Android 文件选择、封面方向/裁切、页面切换和恢复实际显示 |
| E02 编辑与保存 | 原生 stateful 输入；正文/标题修订保存；UTF-8/UTF-16 与字素边界校验；统一差量撤销/重做；显式编辑命令与保存互斥，外部应用递增 editor epoch。JVM 2 项历史测试及 Rust Unicode 回归通过 | 多厂商中文 IME composing、硬件键盘、进程终止后已确认保存正文恢复；第三批改动后的复验 |
| E03 文本工具与引用 | 查找/首处替换、四种单位统计、排版预览与一次撤销、快速取名、正文修订恢复、稳定 ID 实体引用；引用随前后文变化移动，失效范围移除；改名保持 ID，错误世界或有引用时阻止破坏性操作 | Android 长文操作耗时、选区、TalkBack、排版/替换/AI 交错撤销体验 |
| C01 资料快照 | 显式选择世界与来源；显示修订、原文、裁剪、传闻/草案/秘密；不可变快照；跨世界隔离；NUL 与字素安全裁剪。普通聊天不自动附资料，会话附加世界后锁定世界作用域 | 手机上确认来源、预算与警告可读；真实服务的实际请求核对 |
| C02 写作建议 | 选区改写、续写、补全及世界提案；准备预览→发送→建议比较→采纳；取消/不完整结果不能采纳；陈旧修订冲突；采纳与撤销均校验正文。宿主 loopback 夹具通过真实 UniFFI 调用采纳/撤销 | 真实模型质量与兼容，Android 后台/旋转/切页和取消交互 |
| C03 世界提案 | schema v1；create_entity/update_entity/link；临时 ID 依赖；预演回滚、版本/作用域校验、整批事务、差异预览；generation/context 追踪；秘密继承与草案状态；撤销保护后续修改、引用与附件 | 模型实际产出与错误提示可用性；设备端批量提案体验 |
| C04 对话分支 | 修改后重发、重新生成与可选父链；只发送当前分支，保留旧消息和独立 attempt；持久化协议、供应商、参数、stream、context、usage 与状态快照 | 设备重启后的分支切换、多轮长时间会话及真实服务 usage |
| 多协议 | 五家预设、单独供应商页；模型手填/动态获取；四种接口 × SSE/JSON，原生参数与鉴权。Rust 协议夹具和宿主桥接夹具均覆盖 | 五家真实服务、各实际模型的参数差异及网络环境 |

正文最大 2000000 UTF-8 字节。正文修订最多保留 32 条，按约 8 MiB 预算淘汰但至少保留两条；写作任务共享同一正文修订快照。编辑撤销最多 100 个命令、通常 4 MiB 差量预算，保留至少一个完整操作以保证单次大排版可撤销，因此单个大操作可能超过常规预算。长期任务与快照总量仍须在后续存储保留策略中评估。

列表采用游标分页：书籍/写作项 100 条，世界实体 50 条；页面 SQL 不先读取完整正文。每篇正文引用最多 200 个，ContextBundle 最多 16 个来源。封面输入最多 8 MiB，先检查尺寸并采样至约 1024 px 边长以内，再按 EXIF 方向及镜像处理、居中裁切为 384×576 JPEG；单封面最多 512 KiB、合计最多 32 MiB。实际 Android 解码及格式差异仍待设备验收。

数据库升级保留旧连接为 `legacy`，保持旧 Keystore 标识与 AAD。v1/v2/v3 迁移、未知未来 schema、损坏结构和备份引用检查继续回归；恢复失败不会用空库替换工作数据。索引重建保留附件所属的 `search_documents` ID。

## 本机检查

环境：Windows 11 专业工作站版 10.0.26300，Intel Core i5-12450H（8 核 / 12 线程），约 16 GB 内存；Rust 1.100.1、Temurin 21.0.13.1+2、Gradle 9.7.1、Kotlin 2.5.0、AGP 9.3.3；compileSdk 37.1、targetSdk 36、minSdk 26，仅 ARM64。

| 检查 | 结果 / 范围 |
|---|---|
| `cargo fmt --all --check` | 通过 |
| workspace/all-targets Clippy，`-D warnings` | 通过 |
| Rust workspace tests | 50 项：AI 13、context 1、conversation 1、store 29、text 5、writing 1；包含第三批存储 14 项 |
| Android JVM tests | 4 项：UTF-16 1、有界文件 1、编辑历史 2 |
| 宿主 Kotlin → UniFFI → Rust | 基础文字往返、存储/资产/备份、世界，以及第三批书籍、引用、资料、写作、提案与分支 |
| 第三批宿主协议夹具 | 12 次本地请求，含四接口 × SSE/JSON 及分支、写作和提案；地址仅为 `127.0.0.1`，密钥是固定假值 |
| debug / release / Android 测试 APK、Lint | 全部构建成功，release 经 R8；Lint 0 错误、21 警告，见下方范围 |
| release 签名与 ELF/ZIP 对齐 | v1/v2/v3 均通过；debug 原证书；两份 APK 的三个 ARM64 `.so` 均为 0x4000 LOAD 对齐，ZIP 16 KiB 校验通过 |
| 图标 | 9 组 / 36 个；1200 px、390 px 深浅色渲染；四个产品彩色 PNG 重生成字节一致 |
| 真机 / 真实服务 | 未执行 |

完整离线构建命令：

```powershell
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run --offline --no-daemon --max-workers 2 --console plain
cargo run -p lingchuang-store --example third_batch_benchmark --release --locked --offline
.\toolchain\windows\Test-AndroidArtifacts.ps1 -ReportPrefix third-batch
```

最终 Gradle 构建耗时 2 分 12 秒，145 个任务中 28 个执行、117 个命中现有输出。debug APK 31544903 字节，正式签名 release APK 11026600 字节。该时间是增量离线构建，不是干净检出的构建基准。

Lint 的 21 项警告涉及原生 ExifInterface、targetSdk 36、仅 ARM64、启动图标配置、KTX 写法和依赖目录整理；Gradle 另有弃用特性提示。未提高 targetSdk、引入新 ABI 或压制检查来消除提示。原生 ExifInterface 对部分 PNG/WebP 元数据的支持有限，封面格式与方向应在设备验证后再决定是否采用 AndroidX ExifInterface。

日志与生成报告位于忽略的 `build/reports/`：`third-batch-build.log`、`third-batch-rust.log`、`third-batch-clippy.log`、`third-batch-performance.json`、`third-batch-host.json` 及 `third-batch-artifacts.json`；JVM/Lint 报告位于 `build/modules/app/`。不提交安装包、生成绑定或本机硬件清单。

## 宿主性能快照

release 编译、本机临时 SQLite、合成 Unicode/NUL 语料。初始化默认章节后新增 300 项，合计 301 个章节/便签，每个正文 2112 UTF-8 字节；资料源正文约 33 KiB。分页、准备快照与资料预算各连续测 30 次，包含第一次访问，后续为同进程热访问；不清理操作系统页缓存，不代表冷启动或 Android 性能。单次写入与备份分别计时，不含编译时间。

| 测量 | p50 | p95 |
|---|---|---|
| 首屏 100 章节 | 0.145 ms | 0.239 ms |
| 首屏 100 便签 | 0.107 ms | 0.304 ms |
| 准备共享修订写作快照 | 0.497 ms | 0.807 ms |
| 4096 字节资料预算 | 0.358 ms | 0.442 ms |

新增 300 项并写入正文、修订与索引共 694.1 ms；游标遍历 301 项 1.29 ms；备份 28.26 ms，5406720 字节。这里只验证有限语料下的读取与写入路径，不关闭 V06；手机长文、百万字世界资料、冷查询、内存峰值和长期存储增长仍待专项基准。

## 限制与后续验收

- 本机应用构建和测试 APK 编译不证明 Android 界面、IME、SAF、Keystore 或生命周期正确。旧的 API36 设备验收见[2026-12-28 记录](device-acceptance.md)，不能覆盖第三批新增功能；连接手机后继续执行升级、输入、文件、分支、恢复与 native 加载验收。
- 16 KiB ELF/ZIP 静态对齐不等于 16 KiB 页设备运行。不同 Android 版本、设备密度、动态配色和无障碍仍待验证。
- 真实模型服务未调用，A05 和多协议服务兼容继续待验收；不把本地 HTTP 夹具计作联网通过。token 计数初始化为 0，尚不能区分服务未报告与实际零用量；界面予以说明，没有费用估算。
- 提案差异是字段/操作与原建议比较，受限于 schema v1；没有任意模型工具执行、图片/音频对话、自动联网资料查询或完整大型世界历法/地图/关系图。
- 首次联网检出、远端 CI 和设备测试未在此执行；离线构建只证明现有缓存下可重建。六个世界组件隔离实验仍只保留本地，未作为正式依赖或此次交付提交。

连接操作与官方来源见[模型协议说明](model-protocols.md)；运行时图标来源与授权见[资产说明](../app/design/icons/NOTICE.md)。
