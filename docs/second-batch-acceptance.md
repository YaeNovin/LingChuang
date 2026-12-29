# 第二批世界资料：实现与本机验收

日期：2026-12-27。对应 [implementation-backlog.md](implementation-backlog.md) 的 W01–W06，应用版本 **0.2.0 / versionCode 2**，SQLite schema **v3**。该日期的验收覆盖本机实现、宿主测试和 Android 构建；未连接真机或真实模型服务，不将编译结果算作新增页面的设备验收。

本文件保留第二批本机验收快照。随后已完成 API36 真机的 9 项产品测试、升级/恢复核对及正式版运行，最新范围与剩余项见 [真机验收](device-acceptance.md)。

## W01–W06 的落地范围

| 任务 | 实现与本机证据 | 边界 |
|---|---|---|
| W01 世界/项目/书籍/默认连续性 | 项目包含书籍，书籍包含章节；可独立写作，也可将多本书绑定同一世界的默认主线。宿主及 Rust 验证两书共用世界、删除书籍不删除世界、章节按书籍读取及跨世界查询隔离 | 仅默认连续性，多分支/历史快照属于 V02；项目书籍选择器当前最多读取 100 本 |
| W02 类型实体 | 10 种内置 v1 模板；text/number/boolean/entity 字段，类型/未知字段/版本校验；名称、别名、简介、正文、标签、附件、软删除回收站和修订恢复。改名保持 ID，同名实体不合并；过期修订拒绝覆盖 | 任意自定义模板编辑器留待扩展；回收站目前提供还原，不提供永久清空。引用尚未解除时拒绝移入回收站 |
| W03 关系与反向引用 | 自定义关系类型、正向/反向标签、有向标记、两端与来源、说明、移除；按实体和类型每页 50 条。字段引用、参与者、地点、来源及事件先后关系可反查并跳转 | 采用列表，不加载全量关系图；关系两端/来源/类型必须属于同一世界及连续性 |
| W04 检索与重建 | NFC 名称/别名精确查询、名称子串及全文模式；一/二字短词索引、三字及以上 FTS5 trigram、NUL 回退。全文包含正文、简介、别名、标签和类型字段。事务重建保留 search_documents ID，附件仍完整 | 字面匹配，不提供中文词语语义分词；冷缓存、巨大世界库和手机性能仍待测试 |
| W05 基础事件 | 事件作为实体类型；日期描述、未知/约略/明确精度、可选相对排序值、参与者、地点、来源、前置事件和分页列表。跨世界引用与先后环路被拒绝，失败整体回滚；修订恢复同时恢复事件详情 | 录入时间不作为事件日期；排序值由作者明确填写，不自动换算虚构历法或推导真实年代。未知日期单列排序 |
| W06 可见性标记 | 正式/草案、事实/传闻、作者秘密三类独立字段。“正式传闻”可表达；新资料默认草案。默认搜索先过滤草案/秘密再限制数量；作者可显式切换视图。对话夹具中真实创建秘密世界资料，确认普通聊天请求不包含它 | 普通对话继续仅使用会话消息，C01 的可见上下文包、资料引用与写作 AI 联动尚未实现 |

W01–W06 的上述本机项目通过；新增原生页面的人工交互、升级安装、IME、进程/后台恢复以及手机性能仍待设备验收，因此这里不宣称完整设备交付。

## 目录和 Kotlin 包路径

采用与正式应用 ID 一致的标准反向域名，正式与测试的包根均为 `io/github/yeanovin/lingchuang/`。示例：

```text
app/main/platform/kotlin/io/github/yeanovin/lingchuang/FoundationApplication.kt
app/main/presentation/kotlin/io/github/yeanovin/lingchuang/AppViewModel.kt
app/main/presentation/kotlin/io/github/yeanovin/lingchuang/world/WorldPresenter.kt
app/main/ui/kotlin/io/github/yeanovin/lingchuang/world/WorldScreen.kt
app/test/android/kotlin/io/github/yeanovin/lingchuang/WorldDeviceTest.kt
app/test/unit/kotlin/io/github/yeanovin/lingchuang/UnicodeTextTest.kt
app/test/toolchain/kotlin/io/github/yeanovin/lingchuang/toolchain/Main.kt
build/generated/app/kotlin/io/github/yeanovin/lingchuang/bridge/lingchuang_ffi.kt
```

同步更新 namespace、package/import、R8 keep、UniFFI package、宿主 mainClass 和 instrumentation 的 Activity 启动类；生成绑定前清理其专用输出目录，避免旧包残留。7 个空的旧 `kotlin/dev` 包根已删除。`release/debug` 继续作为构建变体。

应用 ID 和签名不变。`SecretStore` 的历史 Keystore 别名及 AAD `dev.lingchuang.provider.*` 是持久化标识，刻意保留，已有私有配置不会因源码目录迁移改用另一把密钥。SQLite 文件路径也不变。

领域契约、模板和类型校验放在 `app/main/world/rust`；SQL、迁移和持久化引用校验放在 `app/main/data/rust/src/world/` 的 books/entities/relations/events/search/validation 文件。Kotlin 页面位于 ui/world，页面调度位于 presentation/world。没有增加第二套数据库，也没有为本阶段引入额外远程依赖。

## 数据与交互保护

v1/v2 原库按事务迁移到 v3，原项目获得默认书籍，原世界获得主线，原条目正文、修订和附件保留。旧中文分类映射到类型键；无法识别的旧分类转为便签，并在简介保留原分类文本。未来 schema 继续拒绝打开，不重置数据。

保存正文、字段、名称/别名索引、引用和不可变修订位于事务内。还原历史创建新修订；事件修订同时包含日期与引用。仍有效的引用会阻止目标进入回收站；还原历史若依赖失效引用则失败。备份恢复在临时磁盘数据库额外检查世界/连续性引用、书籍归属和事件先后环路，失败时保留当前数据库。

资料、关系、反向引用、修订与事件均按 50 条读取，选择器可继续加载，文档预览保留 160 标量限制。未保存资料离开前确认；先保存后管理会跳转的关系/事件操作。异步结果检查页面范围，书籍分页还检查当前 book ID，旧结果不混入新书列表。

附件沿用第一批的 8 MiB 单件、128 MiB 总量限制及正文/资产同库备份。未新增图片解码或全量图布局。大段世界资料编辑的手机内存和输入延迟尚未测试。

## 本机验证结果

- **Rust 28 项通过**：AI 7、SQLite 15、文本 5、会话集成 1。存储新增 7 项场景测试，覆盖旧版本迁移、共享世界、类型/修订/回收站、关系分页、事件环路回滚、检索/重建/资产、恢复语义检查和可见性先于数量限制。
- `cargo fmt --all --check`、workspace/all-targets Clippy `-D warnings` 通过。
- Kotlin 单元测试 **2 项通过**；宿主 **4 组 Unicode 往返**通过。
- 新的 **Kotlin→UniFFI→Rust 类型化世界专项验收通过**：书籍共享与删除、字段、别名 NFC、改名后关系、反向引用、事件参与者、可见性、索引重建与完整备份恢复。
- 固定 Temurin **21.0.13.1+2**、Gradle **9.7.1** 下，debug、正式签名 release/R8、Android 测试 APK、Lint 通过，最终构建耗时约 2m09s。
- Lint **0 错误、18 警告**，仍为 target API/ChromeOS ABI、图标资源及 KTX/版本目录建议；Gradle 10 弃用提示仍保留。
- 最终 release 的 **v1/v2/v3** 均通过；debug 沿用原证书。两个 APK 的三个 ARM64 库及 ZIP 通过 **16 KB 静态对齐**。未在 16 KB 页设备运行。
- instrumentation 共 **6 项已编译，未执行**，包含新增 WorldDeviceTest；该阶段没有连接设备。

构建日志为 `build/reports/second-batch-build.log`，产物摘要与证书为 `second-batch-artifacts.json`、`second-batch-signing-*.txt`。当前安装包：

- `build/modules/app/outputs/apk/debug/app-debug.apk`。
- `build/modules/app/outputs/apk/release/app-release.apk`。
- `build/modules/app/outputs/apk/androidTest/debug/app-debug-androidTest.apk`。

映射、原生符号与测试报告保留在 `build/modules/app/`。该本机验收阶段未包含提交、推送或远端 CI；后续设备与发布记录见[真机验收](device-acceptance.md)。密钥和 APK 继续忽略提交。

## 性能与查询计划

运行 `world_benchmark`：1000 实体、两个世界，包含草案、秘密、中文、非 BMP 字符、别名和组合音符。7 组查询逐页收集所有 ID，与独立预期集合相等；每组首个 50 条结果页计时 30 次。数字来自 `build/reports/world-performance.json`，为 Windows 热查询样本：

| 查询 | p50 / p95 |
|---|---:|
| 单字“长” | 4.052 / 4.702 ms |
| 二字“长安” | 4.116 / 4.838 ms |
| 三字“长安城” | 3.611 / 4.312 ms |
| 非 BMP“𠮷” | 4.042 / 4.643 ms |
| 名称精确命中一个角色 | 0.104 / 0.186 ms |
| NFC 别名精确查询“café” | 0.293 / 0.436 ms |
| 名称/别名子串“别名” | 4.224 / 4.669 ms |

含修订写入约 **3448 ms**，索引重建约 **433 ms**，数据库 **14,757,888 字节**。每组完整公共结果为 740 条或精确目标 1 条，其他世界/草案/秘密被排除。

`EXPLAIN QUERY PLAN`：精确名称使用覆盖索引 `entity_names_lookup(world_id,name_norm,entity_id)`；短词使用 `search_scope` 与 `short_grams_document`；三字路径使用 FTS5 虚拟表索引与正文登记表主键。报告中的计划记录基础候选查询；基准计时则执行完整带可见性过滤与分页的业务查询。这不是手机性能、冷启动或百万实体的保证。

## 复现与后续验收

```powershell
$env:ANDROID_HOME = '<Android SDK 路径>'
cargo fmt --all --check
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
cargo run -p lingchuang-store --example world_benchmark --release --locked --offline
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run '-Plingchuang.requireReleaseSigning=true' --offline --no-daemon --max-workers 2 --console plain
.\toolchain\windows\Test-AndroidArtifacts.ps1 -ReportPrefix second-batch
```

设备重新连接后，再执行 `:app:connectedDebugAndroidTest`，并人工验证旧版升级、模板字段/同名资料选择、世界绑定、关系和来源跳转、事件先后错误、回收站、修订、附件 SAF、未保存离开提示、中文组合输入和长会话/长资料性能。A05 真实服务验收继续单独保留。

后续按第三批推进 E01/E02 的完整书籍与编辑闭环，及 C01 可见 ContextBundle；之后再实现写作 AI 提案和第四批自定义历法、历史分支、地图与图形关系视图。
