# Android 真机验收

日期：2026-12-28，Asia/Shanghai。设备为 V2301A / Android 16（API 36）/ ARM64，实际内存页大小 4096 字节。应用为 0.2.0 / versionCode 2，SQLite schema v3。本次验证产品现有功能，第三方候选库的隔离原型不在本次提交范围内。

## 自动化结果

真机 instrumentation **9 项全部通过，0 失败、0 跳过**，随后启用保留安装模式复跑仍为 9/9。

| 验证入口 | 覆盖范围 |
|---|---|
| FoundationDeviceTest（5 项） | 自适应/单色图标；ARM64 SQLite、中文一/二/三字和 NFC 搜索；UTF-8/UTF-16/字素范围；真实 InputConnection composing、保存、替换和 Activity 重建；本机 SSE 正常/停止/部分结果、恢复后快照清理；Keystore 地址隔离与备份无密钥 |
| WorldDeviceTest（2 项） | 多书绑定共享世界、删除书籍保留世界、实体改名与关系稳定、秘密过滤、重开恢复；附件字节/修订/回收站、约略事件、引用约束、索引重建和一致性备份 |
| WorldUiDeviceTest（1 项） | 原生世界/资料创建，Unicode/别名/正文保存；正式标记、未保存离开确认、别名搜索、关系展示、事件页面 |
| DocumentIoDeviceTest（1 项） | 实际 ContentResolver 与 MediaStore 文档流；有界附件导入、备份外部写入与恢复、附件导出字节一致；仅删除本用例自己创建的文档 |

原生页面用例最初因搜索框与弹窗输入框同时满足定位条件失败，定位器限定到弹窗后通过；这次失败不计作产品保存缺陷。设置页硬编码版本号已修复，统一从 BuildConfig 读取。

## 升级与数据保留

设备原先安装 debug/release 0.1.0。测试前留存 debug 数据库与 WAL 的一致性基线，原有资料为 1 个项目、1 个章节。

首次 Gradle instrumentation 结束后，其默认清理行为卸载了 debug 目标。原有文字资料已从测试前的一致性快照恢复，再由 0.2.0 实际执行 schema v1→v3 迁移。项目现已设置 `android.injected.androidTest.leaveApksInstalledAfterRun=true`；复跑整套测试后，debug 仍安装，所有原有行逐项摘要一致，`integrity_check=ok`、`foreign_key_check` 为 0 条。

此保留选项防止测试结束时卸载目标，并不使测试自动无副作用：页面测试会创建带验收名称的项目/世界；测试使用自己的资料，不清空已有数据。使用真实工作资料前仍应先导出备份。升级基线数据库、摘要和测试详情保留在忽略目录，不公开私人正文或凭据。

正式版使用原正式证书 `adb install -r` 升级成功，R8 后的 Application/Activity/UniFFI 加载及界面显示正常。最终冷启动单次样本为 TotalTime 268 ms、WaitTime 271 ms；只是该设备该次观察，不是稳定性能承诺。

## 系统文档与许可页面

除 ContentResolver 自动化外，实际操作了系统 CreateDocument 保存界面和厂商 OpenDocument 文件选择器：导出一份专用 SQLite 备份、拉回核对 schema v3 与完整性，再从同一备份恢复；应用显示恢复成功。手机上的专用备份、基线传输文件与窗口树临时文件已删除。

正式版设置页显示 0.2.0，完整 GNU AGPLv3 原文页面成功加载。根 LICENSE 与原始文本相比，只有应用附录的项目名称、年份、作者占位替换；正文条款保持原样。重复 LICENSES 副本和对应重复入口已移除。

## 本机与发布前检查

- Rust **28 项**、Kotlin **2 项**及 Kotlin→UniFFI→Rust 宿主世界/附件/备份验收通过；rustfmt 和 Clippy `-D warnings` 通过。
- debug、正式签名 release/R8、Android 测试包构建通过；Lint **0 错误、18 警告**，没有关闭检查。
- 正式签名 **v1/v2/v3 均通过**，debug 证书保持原值；最终两个 APK 的 Rust/JNA/AndroidX 三个 ARM64 库以及 ZIP 均通过 **16 KB 静态对齐**。
- README 通过 GitHub GFM 渲染检查，Kotlin、Rust、Android 使用官方徽标并记录必要来源/署名。
- 移除 jniLibs 与空 AI res 中重复目录说明的 README、无用途占位及已被替代的路径；本地两个旧分支已确认补丁等价或文件树一致后删除。
- 已合并的远端 Dependabot 分支仍受仓库的全分支删除保护，删除 API 被拒绝。本轮未削弱保护规则；冗余源码文件通过正常提交在远端同步删除。
- 6 个候选库隔离测试的源文件、锁文件、脚本及专用文档仅保留本地，通过 `.git/info/exclude` 排除；没有加入产品依赖或本次提交。

## 复现与证据边界

```powershell
$env:ANDROID_HOME = '<Android SDK 路径>'
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run :app:connectedDebugAndroidTest '-Plingchuang.requireReleaseSigning=true' --offline --no-daemon --max-workers 2 --console plain
.\toolchain\windows\Test-AndroidArtifacts.ps1 -ReportPrefix device-acceptance-final
```

本机证据位于 `build/reports/device-acceptance/` 的 final-build-and-device.txt、instrumentation-preserve-data.txt、upgrade-result.json、saf-result.json、release-cold-start.txt 和页面截图。JUnit 结果位于 `build/modules/app/outputs/androidTest-results/connected/debug/`；最终签名/哈希为 `build/reports/device-acceptance-final-artifacts.json`。这些生成物不提交。

设备测试器提示缺少 `androidx.test.services` 的可选 appops 对象，并未取得逐案例 logcat；9 项 JUnit 和界面断言均完成。未取得日志不能作为“完全没有运行警告”的证据。

仍未验收：真实模型服务、收费请求/usage 兼容性、16 KB 页设备运行、多厂商/多版本输入法、TalkBack、长期会话与大规模世界库的手机性能。上述 SSE 为真机本地夹具；不把它当作 A05 的真实服务验收，也不将基本事件列表当作完整自定义历法。
