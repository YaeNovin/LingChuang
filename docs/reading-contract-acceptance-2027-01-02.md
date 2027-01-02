# L01/L03 与世界入口验收

日期：2027-01-02，Asia/Shanghai。应用版本 0.2.0 / versionCode 2，SQLite schema v5；对应[引用与阅读契约 v1](reading-reference-contract.md)、[开发清单](implementation-backlog.md)和[近期任务](development-tasks.md)。本记录关闭 L01 的契约/可执行规则与 L03 的语法配置/显示适配范围，不关闭 L02/L04 或正式 UI 整体迁移。

## 交付

| 项目 | 已实现和验证的行为 |
|---|---|
| 稳定引用 | 严格 v1 URI；世界/连续性/作者视图解析；改名按 ID 保持有效；删除与不可见统一不可用；冻结快照保留当时版本 |
| 名称消歧 | NFC 名称/别名精确候选，同名保留；主线复用索引，冻结分支每次扫描 50 条，空匹配页仍继续分页，不自动生成引用 |
| 返回与路由 | UTF-16 字素锚点检查 route/source/revision；Kotlin 票据在请求替换、世界/分支/作者视图切换及离开时失效。正式阅读页面的滚动还原留给 L02/U04 |
| 阅读投影 | `lc-reading-v1` 固定 Rust 解析器及开关，分别输出源码 UTF-8/UTF-16 与可见 UTF-16 片段；链接保留标签范围；原文 JSON 往返无损 |
| GFM 与脚注 | 表格、任务、删除线和标准链接逐项覆盖；脚注开关、重复引用/回链与未定义标记；`[[名称]]` 不自动解析。独立注释存储和脚注点击仍为 L04/L02 |
| 显示边界 | 常规 GFM 保留 Compose 样式；脚注开启、HTML、图片及非允许链接用 Rust 文字投影回退。外链只允许确认后的 HTTP/HTTPS，不获取图片、不执行脚本 |
| 世界操作 | 世界目录和专用视图目录使用抽屉；索引维护、分支/历法辅助操作、资料附件/关系/修订/回收收进“更多”；保存、查询、新建及筛选保留 |
| 其它区域 | 对话的供应商和历史分支收进“更多”；选择资料保留。写作页工具栏保持现有行为 |

共享样例位于 [app/test/fixtures/reading-v1.md](../app/test/fixtures/reading-v1.md)，Rust、JVM、宿主 UniFFI 和设备测试分别消费；测试另追加 NUL，覆盖非 BMP、组合字符和 ZWJ。未改变签名、应用 ID、密钥标识、持久化 schema 或原有正文。

## 本机验证

Windows 固定 Temurin OpenJDK `21.0.13.1+2-LTS`、Gradle `9.7.1`、Rust `1.100.1`，新增 `pulldown-cmark=0.13.0`，锁文件、许可说明与 APK 依赖许可清单同步。固定运行时仍为 Markdown Renderer `0.46.0` / JetBrains Markdown `0.7.17`。

| 执行 | 结果 |
|---|---|
| `cargo fmt --all -- --check` | 通过 |
| `cargo test --workspace --locked` | 68 项通过；包括候选分页/快照、引用身份、返回字素、Markdown 源码映射和预算 |
| `cargo clippy --workspace --all-targets --locked -- -D warnings` | 通过 |
| `:app:testDebugUnitTest` | 9 项通过，含渲染器 GFM AST 与 URL 边界、路由过期回调 |
| `:app-toolchain:run` | Kotlin→UniFFI→Rust 引用/投影及原有宿主验收通过 |
| `:app:assembleDebug` / `:app:assembleDebugAndroidTest` | 通过，ARM64 native 链接成功 |
| `:app:lintDebug` | 0 错误、22 项警告；保留报告，无新增禁用检查 |

Gradle 通过 `build.ps1` 执行，使用 `--offline`；Cargo 首次下载固定依赖后，最终检查使用锁文件。没有切换全局 JDK 或改用另一份 debug 签名。APK 依赖许可资产已包含 pulldown-cmark 与 unicase 的上游条款。

## 单台设备验证

设备 V2301A、Android 16/API 36、ARM64、1260×2800、560dpi、默认字号，内存页 4096 字节。最终同一组 5 项测试通过、0 失败：

| 用例 | 覆盖 |
|---|---|
| `ReadingContractsDeviceTest.nativeProjectionKeepsOriginalAndExplicitCoordinateUnits` | 共享语料与 NUL 原文往返；每片段源码 UTF-8→UTF-16 对照；可见文字切片；脚注开关与两次引用 |
| `ReadingContractsDeviceTest.nativeReferencesDisambiguateWithoutLeakingUnavailableTargets` | 隔离数据库：同名不同 ID、改名解析、隐藏/缺失统一结果、严格 URI、返回票据 |
| `ReadingContractsDeviceTest.composeRendererShowsGfmAndConfirmsExternalLinksWithSafeExtensionFallback` | 实际 Compose 表格/任务/删除线；外链确认及取消；脚注、HTML 与双链的安全文字显示，不访问外部站点 |
| `WorldUiDeviceTest` | 新建/保存/名称检索；抽屉返回先关闭；未保存“更多”禁用关系；确认离开；通过菜单进入关系与事件 |
| `AtlasUiDeviceTest` | 抽屉切换时间/历史/提示/局部图；“更多”创建快照；资料预览返回；地图像素与标记、缩放旋转、保存视口及 Activity 重建 |

截图复核覆盖资料页、目录抽屉和世界视图“更多”；当前标题、主操作与菜单文字可见。此处是正式业务界面验证，与之前独立低保真原型的验证分开。窄屏、200% 字号、横屏、多窗口与 TalkBack 的完整矩阵不在这次单台默认配置范围内。

测试前将 debug 应用置后台并停止进程，复制数据库及存在的 WAL/SHM，作一致性快照。最终逐表使用原有列投影核对行摘要：原有行缺失为 0，`integrity_check=ok`，`foreign_key_check` 为 0 条。未清除应用数据或卸载工作应用；原有资料保留，UI 测试创建的验收世界保留，隔离契约测试目录在用例结束后移除。最终保留更新后的 debug 安装并核对可冷启动。

## 证据与后续

本机原始日志在忽略目录 `build/reports/literary-contracts/`：`rust-workspace.txt`、`final-store.txt`、`clippy.txt`、`final-build.txt`、`final-candidate-build.txt`、`final-device.txt`、`final-native-candidates.txt`、数据库一致性摘要及菜单截图。最终主线候选 SQL 使用名称索引先生成 ID 集合，并有 `EXPLAIN QUERY PLAN` 断言覆盖 `entity_names_lookup`；更新安装后 3 项阅读契约与渲染用例再次通过，原有行摘要仍全部保留。这只验证查询路径与功能，不代表大型文库延迟或内存已经达标。JVM XML 和 Lint 位于 `build/modules/app/` 的既有报告目录。截图、数据库、设备标识、安装包、生成绑定及原生库不提交。

尚未验收：L02 的正文点击/预览/关联分页和实际返回位置，L04 的注释持久化/见证本/失效锚点，完整 CommonMark/GFM 规范符合性，长文/大型世界的冷/热与内存指标、其它 ABI/多设备/16 KiB 页运行及真实模型服务。现有预算和固定样例通过不代替这些范围。
