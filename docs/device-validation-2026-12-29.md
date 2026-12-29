# 写作与世界视图真机复验

日期：2026-12-29，Asia/Shanghai。设备 V2301A、Android 16（API 36）、ARM64，实际内存页为 4096 字节。应用 0.2.0 / versionCode 2，SQLite schema v5。此记录补充[第三批本机验收](third-batch-acceptance.md)与[第四批本机验收](fourth-batch-acceptance.md)，不改写[2026-12-28 的历史设备结果](device-acceptance.md)。

## 验证结果

AndroidJUnitRunner 直接在保留安装的 debug 目标执行，13 项通过，0 失败、0 跳过。未调用真实模型服务，协议请求只发往设备自己的 `127.0.0.1`，使用固定假密钥。

| 测试 | 实际覆盖 |
|---|---|
| FoundationDeviceTest，5 项 | 自适应/单色图标；ARM64 中文一/二/三字、NFC 与非 BMP 检索；UTF-8/UTF-16/字素范围；真实 InputConnection composing、保存、替换与 Activity 重建；SSE 停止/部分结果；Keystore 地址隔离及备份不含密钥 |
| WorldDeviceTest，2 项 | 共享世界/书籍、改名后关系、正式/秘密过滤、原文与附件、事件不确定性、索引重建、修订、回收和备份恢复 |
| WorldUiDeviceTest，1 项 | 资料页面保存、别名检索、未保存确认、关系与事件入口、返回 |
| DocumentIoDeviceTest，1 项 | Android ContentResolver/MediaStore 输入输出流、原件字节与备份恢复；不等于所有文件选择器或文档提供器均已通过 |
| CreationDeviceTest，2 项 | 分卷、章节/便签、回收恢复、封面、简介说明、稳定引用、显式资料快照、备份与重新打开；四接口 × SSE/JSON 共 8 次本地请求，写作建议采纳/撤销和 usage，备份无假密钥 |
| AtlasMapDeviceTest，1 项 | 逐行生成有效 8192×8192 PNG；原生 BitmapRegionDecoder 局部采样到 1024×1024，检查实际像素缓冲分配上限，不先创建整图像素 |
| AtlasUiDeviceTest，1 项 | 事件日期回填、历史状态与提示、图节点点击/预览返回、分支快照切换；真实图片和标记的屏幕像素检查，放大/旋转、保存视口与 Activity 重建；图层开关、标记列表及地图上方控件的可见性 |

大图样本是规则灰度 PNG；地图交互像素用例采用小的固定色 PNG。两者分别验证解码路径与变换，不把小图交互计为复杂大地图的性能通过。当前设备为 4 KiB 页，16 KiB ELF/ZIP 静态对齐不等于 16 KiB 页设备运行。

## 修正的界面问题

- 世界视图的中心选择、日期等临时弹窗按 branch、作者视图与当前页面共同隔离，切换页面不保留过期弹窗。
- 原生地图画布显式裁切到自身矩形，避免填色、图片或标记越过 AndroidView 的区域遮挡 Compose 控件。
- 地图、图层与标记共用单一虚拟滚动列表，按页限制标记数量；离屏图片释放解码资源，临时原件与未保存视口由面板持有，重新显示后可继续操作。

## 原有资料与安装保留

测试前让 debug 应用进入后台并停止进程，保存数据库及 WAL 一致性快照。原有 2 个项目、2 个章节、1 个世界及其资料、关系和修订，从 v3 实际升级到 v5；升级后及测试结束后，以旧列投影逐行摘要核对，原有行均保留，`integrity_check=ok`，`foreign_key_check` 为 0 条。

没有执行 `pm clear` 或卸载工作应用。debug 与 release 均保留安装；正式包按原签名更新并检查冷启动。UI 测试创建带验收名称的项目/世界，测试前后的原始数据库、摘要和现场截图仅保留在忽略目录，不公开工作正文、设备序列号或凭据。隔离数据库、协议夹具与临时封面在各自用例结束时清理。

## 构建、README 与提交范围

固定工具链下 Rust 59 项、JVM 6 项、宿主 UniFFI 和 debug/release/R8/AndroidTest 构建通过；Lint 0 错误、22 项警告，含新增画布裁切的 KTX 写法建议，未压制检查。正式签名 v1/v2/v3 及 debug 原证书均保持，ARM64 原生库 ELF LOAD 与 APK ZIP 的 16 KiB 静态对齐通过。

README 保留 88px 产品主图，将 Kotlin、Rust、Android 改为与许可证/构建状态相同的顶部 flat 徽章。GitHub GFM 渲染和 320/390/1280px 深浅色预览检查中，五个徽章均为 20px 高，页面未横向溢出；不增加正式版本徽章。

美化、原创图标设计与预选对比材料留在本地。运行时使用的图标及其来源、原件和许可随功能源码保留，见[图标资产说明](../app/design/icons/NOTICE.md)。六个世界组件隔离实验、密钥、安装包、生成绑定、原生库和构建报告不进入提交。

原始证据位于忽略的 `build/reports/device-2026-12-29/`，包括升级/保留检查、构建、instrumentation 与 QA 地图截图；README 预览在 `build/reports/readme-badges/`，静态产物检查为 `build/reports/device-2026-12-29-artifacts.json`。

## 继续保留的验收

- 真实提供商、实际模型参数和公网 TLS/网络环境；本地协议夹具不关闭 A05/X01。
- 多厂商输入法、TalkBack、200% 字体、多窗口/横屏/折叠，以及系统文件选择器和多文档提供器。
- JPEG/EXIF、复杂高熵地图、密集标记/关系图、长期会话、冷/热查询、手机峰值内存和大型世界语料性能；V06 保持部分验收状态。
- 进程被系统终止、完整设备重启、16 KiB 页设备及更广的 Android 版本矩阵。Activity 重建与重新打开数据库分别记录，不代替上述场景。
