# 基础实现与验证

本阶段建立可运行的单人离线基础：Rust 掌管 SQLite、索引、文本范围及生成请求；Kotlin/Compose 掌管页面、IME、Keystore、文件选择和生命周期。

本文件记录 2026-12-27 的基础实现与验证。第一批本机验收见 [first-batch-acceptance.md](first-batch-acceptance.md)，下方“最初基础验证记录”保留初始真机结果；后续 schema v3 与页面设备复验分别见[第二批验收](second-batch-acceptance.md)和[真机验收](device-acceptance.md)。真实模型服务仍待验收。

## 中文搜索

默认 FTS5 `unicode61` 不能提供中文任意子串查找：正文“主角走进长安城”查询“长安”无法命中。存储回归测试先复现此行为，再验证以下路径：

| 查询的 NFC Unicode 标量数 | 实现 | 语义 |
|---|---|---|
| 1–2 | `short_grams(gram,doc_rowid)` 主键索引 | 精确子串；支持单字、双字及非 BMP 字符 |
| ≥3 | FTS5 `trigram case_sensitive 1` | 精确子串；不是中文词语分词或语义搜索 |
| 包含 NUL | 作用域内 `instr` | 罕见输入的正确性回退 |

正文是唯一真源，NFC 仅用于派生索引；原文不被规范化。保存正文、修订号和两种索引位于同一事务。查询绑定参数，FTS 表达式转义为字面短语，不把作者输入解释成 FTS 运算符。搜索按作品/世界隔离，最多返回 100 条。

已覆盖中文一/二/三字、人名、罕见字、emoji、引号、百分号、下划线、NUL 前后及规范等价组合音符。`EXPLAIN QUERY PLAN` 验证短词查询使用主键。第一批验收补充 501 篇文档的宿主基准及每页 100 条、160 标量预览；真实大型语料和手机性能仍待后续测量。短词倒排索引会增加写入与存储成本。

## Unicode 编辑契约

| 单位 | 使用位置 | `a𠮷é` 的长度 |
|---|---|---|
| UTF-8 字节 | Rust 字符串切片 | 8 |
| UTF-16 代码单元 | Android 输入/选区 | 5 |
| Unicode 标量 | 分词长度与底层遍历 | 4 |
| 扩展字素簇 | 用户可见字符统计及安全替换 | 3 |

范围采用半开区间，字段显式命名 `start_utf8/end_utf8`、`start_utf16/end_utf16`。转换拒绝 UTF-8 字节内部和 UTF-16 代理对内部的位置；替换进一步拒绝切断组合音符、ZWJ 家庭、肤色修饰符、国旗及 IVS。查找将 NFC 命中映射回原文完整字素，返回值不能作为规范化字符串的偏移使用。

Java 字符串可能包含孤立代理项，Kotlin 在进入 UniFFI 的 UTF-8 编码前验证其完整性。编辑器使用 Compose 的状态式文本输入，不在 composing 过程中改写正文；仅在组合结束后提交有效文本。原始 CRLF、NUL、ZWJ、IVS 不被擅自删除，不进行 NFKC、全半角转换或大小写折叠。字素统计不等同于传统中文“字数”，界面明确标为“字素”。

## 持久化与对话

SQLite 开启外键、WAL、FULL 同步与 busy timeout；未知来源/未来版本拒绝打开，不重置数据。正文以修订号防止陈旧保存覆盖。第一批 schema 为 v2，保留 v1 的事务迁移；后续 v3 迁移见第二批验收。附件以受限 BLOB 与正文同库保存；SQLite online backup 同时包含正文、附件与普通配置。恢复先在临时磁盘数据库检查结构、完整性及外键，再替换活动数据库；损坏或未来版本不破坏当前数据。

普通对话只发送当前会话消息，不自动发送世界条目或作品。首个协议为 Chat Completions，支持 SSE 分片、取消、部分结果与明确终态；POST 不自动重发。重试保留用户消息并创建新的 assistant/attempt，记录无密钥的上下文快照、模型、usage、时间和状态；消息分支/编辑重发尚未实现。独立定时检查点保存停流前的部分输出，进程重启将未完成消息标记为 interrupted。消息每页 40 条，UI 通过 UTF-16 增量获取流式正文。

密钥由 Android Keystore AES-GCM 包装后存入私有配置，并在附加认证数据中绑定具体服务地址；更换地址不会向新地址沿用旧密钥。设置页使用安全输入框，密钥不进 SQLite/导出备份。恢复时更新可见连接配置，并清空当前进程旧的生成快照。HTTPS 使用标准 Rustls/AWS-LC 与内置 Mozilla 根证书；只为本机测试开放 loopback HTTP。Android 用户证书、自定义 CA、其它模型原生协议尚未提供。

## 构建与验证入口

`build.ps1` 与 `toolchain/windows/` 是可提交的 Windows 入口，固定 Temurin OpenJDK，设置项目缓存；正式 native 编译和绑定生成任务位于 `app/build.gradle.kts`，不依赖忽略的 `scripts/`。先运行 Rust 正确性测试再构建 APK。Android compileSdk 37.1、targetSdk 36、minSdk 26；当前仅生成 ARM64。

```powershell
$env:ANDROID_HOME = '<Android SDK 路径>'
cargo test --workspace --locked
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest
# 已连接且授权 USB 调试后：
.\build.ps1 :app:connectedDebugAndroidTest
```

CI 文件覆盖构建与宿主测试，真机结果以实际执行记录为准。收费模型服务需要作者自行配置连接；本地 SSE 测试不能证明真实服务兼容性。

依赖许可原文及版本清单在构建时生成并打入 APK；设置页可查看。根 `LICENSE` 保留完整 AGPLv3 原文，仅替换应用附录的项目、年份、作者占位；项目版权与源码地址另见 `NOTICE`。以下历史记录保留最初未签名产物的路径；正式签名、包名及图标见 [signing-and-icons.md](signing-and-icons.md)，最新设备结果见 [真机验收](device-acceptance.md)。

## 最初基础验证记录（2026-12-27，历史记录）

| 检查 | 结果与范围 |
|---|---|
| Rust 回归 | 14 项通过：文本 4、SQLite 5、AI 协议 5；包括随机 Unicode 边界往返、默认分词缺陷复现及恢复前结构检查 |
| Rust 格式与静态检查 | rustfmt 通过；workspace Clippy 初检及变更 crate 复检均通过 `-D warnings` |
| Kotlin 单元测试 | 1 项通过；验证进入 UniFFI 前拒绝孤立代理项 |
| V2301A / Android API 36 / ARM64 | 4 项通过；原生搜索、Unicode、组合输入、替换、Activity 重建、正常流、停止及部分回复保存、恢复后清理生成快照、Keystore 地址隔离及备份无密钥 |
| 进程结束后的恢复 | `am force-stop` 后冷启动，重新从作品进入章节；控件树逐字核对 `中文𠮷 é 👨‍👩‍👧‍👦 洛阳城`，状态为“11 字素 · 已保存” |
| 模型服务 | Rust 与手机端使用 localhost SSE 夹具；未使用真实服务凭据，未进行收费请求 |
| Android 页大小 | 手机实际为 4 KB；两份 APK 内的 Rust、JNA、AndroidX 原生库通过 16 KB ELF LOAD 对齐与 `zipalign -c -P 16 4` 静态检查；未在 16 KB 页设备运行 |
| 构建 | 固定 Temurin 21.0.13.1+2、Gradle 9.7.1、AGP 9.3.3、R8 9.6.3；debug、release/R8/资源压缩均通过，完整缓存下可离线构建；Lint 为 0 错误、12 条警告，主要是 API/ABI 覆盖、图标样式及 KTX/版本目录建议 |
| GitHub | 已配置 origin 与本地 `codex/android-foundation` 分支；初始源码尚未提交/推送；CI 文件已加入，尚未在远程运行 |

手机上的 `ActivityScenario.startActivitySync` 曾出现等待，改为测试通过设备 shell 启动，再以 Compose v2 测试 API 检查页面。此为测试入口适配，产品页面仍由原生 Activity/Compose 承担。InputConnection 组合输入已验证；厂商键盘的人工候选词体验、跨设备字体、长文性能、多 Android 版本及真实服务仍需继续验收。

应用已提供基础自适应启动图标。系统云备份与设备迁移均显式排除应用数据，用户主动选择的 SQLite 导出/恢复入口独立可用；这可避免设备密钥密文经系统迁移后与原 Keystore 脱离。

本机输出位于忽略的 `build/`：

- 可安装 debug：`build/modules/app/outputs/apk/debug/app-debug.apk`。
- 未签名 release：`build/modules/app/outputs/apk/release/app-release-unsigned.apk`。
- Android Lint：`build/modules/app/reports/lint-results-debug.html`。
- 最终手机输出：`build/reports/device/instrumentation-final.txt`。
- 冷启动编辑截图：`build/reports/device/cold-editor.png`。
- 产物摘要及对齐结果：`build/reports/foundation-artifacts.json`。

源码验证入口为 `app/test/android/kotlin/io/github/yeanovin/lingchuang/FoundationDeviceTest.kt`、各 Rust crate 测试及 `.github/workflows/android.yml`。当前仅 ARM64；正式签名及基础附件管理已补齐。第二批新增的共享世界、实体关系与基础事件进展以开发清单及第二批验收为准；x86_64/ChromeOS、正式发布和写作 AI 联动仍待后续开发。
