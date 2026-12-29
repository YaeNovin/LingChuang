# 第四批本机验收

日期：2026-12-29（UTC+08:00）。应用 0.2.0 开发版，SQLite schema v4 → v5。范围为 V01–V06 的本机实现、回归及宿主基准；设备运行、真实服务与完整性能验收继续独立保留。

后续设备结果：见[2026-12-29 真机复验](device-validation-2026-12-29.md)。以下本机记录保留原有时间与范围。

## 功能与操作入口

在“世界”中打开世界，选择“世界视图”，使用历法与事件、历史状态、图片地图、局部关系图、一致性提示。旧实体、关系列表和基础事件入口保留，不依赖图形视图。

| 任务 | 实现与本机范围 | 剩余边界 |
|---|---|---|
| V01 | 自定义规则月长、固定周期闰日、纪元、显式共同日轴；日期登记/编辑、包含末日的输入、约略/未知精度、日期过滤与换算入口。Rust 覆盖两种历法和无映射情况；时间线按历法分组并分页 | 非规则天文历法、多纪元切换、负年份和任意闰月不在当前模型；设备日期输入和窄屏布局待验收 |
| V02 | 主体属性/关系有效区间、指定日期查询；正式/草案、事实/传闻与秘密独立；历史状态增改删校验 revision。事务分叉冻结实体/基础关系，复制独立日期和历史状态 | 快照实体不能任意编辑/合并，不是完整世界版本控制；书籍绑定仍指向原有 continuity，未增加绑定快照入口 |
| V03 | 离线 PNG/JPEG 原件、图层、实体标记、显式保存视口、删除地图及标记；Android BitmapRegionDecoder 按可见矩形采样、单 worker、有界输出、过期结果丢弃。几何 JVM 回归与原生大图测试包编译分别记录 | Android 真正解码、SAF、生命周期与手势需设备；没有整图像素缓存、复杂多瓦片预取、矢量地理系统或自动 EXIF 归一 |
| V04 | 中心一层邻域、基础关系类型/历史日期过滤、临时 radial-v1 布局，最多 101 节点/200 边；节点点击预览及等价列表，预览可转查看关联、关闭回到原页 | 历史关系以属性 key 表达，基础关系类型筛选不包含它们；复杂布局/拖拽固定位置未实现；当前布局每次确定性派生，不写业务关系或存独立布局缓存；正文引用、GFM 和统一阅读导航仍属 L01–L03 |
| V05 | 未知区间、来源缺失、同主体/属性/对象/历法重叠异值三类确定性提示；每条带实体、来源记录、区间/时间标签和规则编号。传闻/约略降为 hint；约束错误与写作提示分开 | 这是有界的规则提醒，不是全世界无矛盾证明；尚无跨历法冲突推导、自然语言事实抽取或 AI 检查调用 |
| V06 | 固定宿主合成语料，热查询、新连接首查、时间分页、局部图、分支、地图存储、索引重建、备份/恢复与进程内存观测 | 新连接不等于清理 OS 缓存的冷查询；手机、长文、复杂图片与长期增长待专项，V06 全项保持未关闭 |

## 作用域与时间契约

- 世界、branch、实体均以稳定 ID 传递；默认 branch 沿用 `continuity:<world ID>`，子 branch 是独立 UUID。更名不改变引用，跨世界、草案/秘密过滤在 SQL LIMIT 前执行；作者视图显式开启。
- 日期是世界内历法坐标，不是 Android 时间戳。年 1–1000000；每历法 1–24 月，每月 1–1000 天，允许每 2–1000 年向指定月增加一天。`epoch_day` 只表示世界内共同日轴的明确映射，留空不猜测转换。
- 持久化区间采用半开日序 `[start,end)`；界面以历法/纪元和年/月/日显示，输入末日为包含末日。unknown 不写伪造端点；不同历法的时间线分组，指定日期的历史图只包含明确覆盖该日的关系。
- 日期 revision 与实体 revision 分离，状态和视口也校验自己的 revision。分叉时日期/状态复制到新 branch，后续主线和分支互不覆盖。被冻结的实体 JSON 保留原修订及事件字段，但附件原件不另建历史版本。
- 地图是世界共享资产，视口、图层和标记不是分支独占；查询标记时按当前 branch 的可见实体过滤。坐标为未旋转原图的归一化坐标，视图旋转/缩放/窗口尺寸变化通过同一几何变换作用于图片与标记。
- 所有操作由 Rust 封闭 tagged JSON 契约校验，不接受 SQL 或可执行表达式。Kotlin 负责平台文件/解码与显示，不重复实现历法算法。路由切换、分支/作者切换、取消和恢复清空过期视图，异步回调核对身份。

以上仅确定第四批切片使用的引用/时间语义，不关闭完整 L01/L02。

## 资源与分页预算

| 对象 | 上限与行为 |
|---|---|
| 世界视图分页 | 实体、事件、历史状态每页 50；事件以历法/日序/ID 游标排序，不按日期文字或创建时间排序 |
| 历法与分支 | 每世界 32 历法、主线加 16 快照；单快照 25000 实体、50000 基础关系、实体/关系 JSON 合计 64 MiB，全库快照 JSON 128 MiB |
| 历史状态 | 每 branch 25000 条；key 256 UTF-8 字节、value 4096 字节；全库 key/value 合计 32 MiB，更新与分叉超预算事务回滚 |
| 关系图 | 一层、101 节点、200 边；历史关系包含入边；摘要查询不加载完整正文，达到预算显式提示 |
| 预览 | 摘要 2048、正文 8192 UTF-8 字节预算，完整字素安全裁剪，保留原文；不是全文阅读页面 |
| 地图 | 单件 32 MiB、每边 1–32768 px；每世界 32 张、全库原图 128 MiB；每图 16 层/2000 标记，每页最多 200 个可见标记 |
| 解码 | 可见矩形按 sample 解码；目标不超过 2097152 像素、最长边 2048 px，ARGB_8888 像素预算约 8 MiB；使用主线程 Handler 接收解码回调，Compose 最终释放 decoder/临时文件，窗口临时分离可重新连接；异步替换时可能同时持有新旧缓冲，不代表整个 Android 进程的内存上限 |
| 一致性提示 | 当前页 50 条断言，每条最多 4 个冲突对照，输出最多 200 条提示；先筛选冲突再限制对照数量 |

地图压缩原件仍需临时文件和至多单件 BLOB 内存。Rust 只检查格式头及尺寸，不声称完整像素解码；Android 入口另检查 decoder。恢复阶段检查 schema、引用、分支结构/环、历法/区间、图片尺寸与视口及容量，失败不替换当前数据库。恢复总输入仍按现有 512 MiB 上限；各功能预算之和不保证任意长期数据库始终小于它，长期保留/增长仍需后续策略。

## 本机检查与性能

环境：Windows 11 专业工作站版 10.0.26300，Intel Core i5-12450H（8 核/12 线程），约 16 GB 内存，2026-12-29 重新读取硬件快照。固定 Rust 1.100.1、Temurin 21.0.13.1+2、Gradle 9.7.1、Kotlin 2.5.0、AGP 9.3.3；compileSdk 37.1、targetSdk 36、minSdk 26，仅 ARM64。使用既有离线缓存，没有回退本机 Gradle。

| 检查 | 结果与实际范围 |
|---|---|
| Rust 格式与 Clippy | `cargo fmt --all --check`、workspace/all-targets Clippy `-D warnings`；无新增依赖 |
| Rust workspace | 59 项通过：store 36、world 2、AI 13、context 1、conversation 1、text 5、writing 1；其中第四批 store 7 项 |
| Kotlin JVM | 6 项通过，含大图采样预算、旋转/缩放/平移与窗口变化坐标往返 2 项 |
| 宿主 Kotlin → UniFFI → Rust | 前三批回归及新增历法、未知映射、日期/状态、快照、历史入边、确定性提示、有效 PNG 字节往返、备份与恢复和封闭契约拒绝 |
| Android 产物 | debug、正式签名 release/R8、AndroidTest APK 编译；未运行设备测试 |
| Lint | 0 错误、21 项既有警告；地图绘制的 Matrix 已改为复用，新增 DrawAllocation 警告已消除 |
| 签名与静态对齐 | release v1/v2/v3、debug 原签名；两种 APK 的三个 ARM64 原生库均检查 ELF LOAD 0x4000 与 ZIP 16 KiB 对齐，最终重建产物复验通过 |
| 真机、真实模型服务、远端 CI | 未执行 |

```powershell
cargo fmt --all --check
cargo test --workspace --locked --offline
cargo clippy --workspace --all-targets --locked --offline -- -D warnings
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run --offline --no-daemon --max-workers 2 --console plain
.\toolchain\windows\Test-AndroidArtifacts.ps1 -ReportPrefix fourth-batch

# 可选基准入口：需要 Python 3，仅标准库，不参与应用构建。
python toolchain/benchmarks/fourth_batch.py
```

性能入口生成固定灰度 PNG，再编译运行 `fourth_batch_benchmark` release example；不读取应用工作数据库。合成数据为 1500 实体、每篇 432 UTF-8 字节（中文、非 BMP、组合字符、ZWJ、NUL），500 个事件、1000 条历史状态、250 条中心关系；分叉复制一次。地图为有效 8192×8192 灰度 PNG，压缩 84360 字节，不能代表照片或高熵地图。

各查询连续测 30 次，包含初次访问，后续为同进程热访问；单独的新连接组每次 reopen 再查询，但不清除 OS 文件缓存。时间仅覆盖 Rust/SQLite，不含 Android、UniFFI、像素解码、界面或编译耗时。

| 测量 | p50 | p95 |
|---|---|---|
| 首屏 50 个历法事件 | 1.977 ms | 2.736 ms |
| 指定日期历史状态 | 0.389 ms | 1.270 ms |
| 主线 101 节点局部图 | 6.583 ms | 7.971 ms |
| 快照 101 节点局部图 | 3.391 ms | 4.029 ms |
| 当前页 50 状态的一致性检查 | 17.085 ms | 20.068 ms |
| 新连接 + 首次时间线查询 | 17.836 ms | 20.425 ms |

单次生成/索引语料 5209.49 ms；分叉 120.89 ms；遍历 500 事件 18.85 ms；地图原件导入存储 17.52 ms；1500 项索引重建 399.85 ms；备份 79.45 ms，15601664 字节；含完整校验的恢复 492.62 ms。备份和恢复包含分叉后的历史状态及地图原件。

Windows 基准进程 PeakWorkingSetSize 约 17.71 MiB，20 ms 间隔读取进程报告的历史峰值，覆盖语料生成与全部操作，排除编译；不等于 Android 堆、解码峰值或系统总内存。当前基准只含小正文和低熵图片，不能用于承诺大型长文世界库的手机延迟。

最终离线增量构建耗时 2 分 13 秒，145 项任务中 29 项执行、116 项命中现有输出。debug APK 31990599 字节，release APK 11537838 字节；这不是全新检出的构建耗时。Lint 保留的 21 项警告涉及既有 ExifInterface、targetSdk、ABI、图标及 KTX/依赖声明，另有 Gradle 弃用提示。

生成报告保留在忽略的 `build/reports/`：`fourth-batch-rust.log`、`fourth-batch-build.log`、`fourth-batch-performance.json`、`fourth-batch-host.json`、`fourth-batch-artifacts.json`；JVM 与 Lint 报告在 `build/modules/app/`。不提交安装包、图片夹具、缓存或本机清单。

文档静态检查覆盖 28 份 Markdown、135 个本地链接，无错误；新增两份文档在 390 px 深浅色预览中页面未横向溢出，表格采用局部滚动。本机渲染不是 Android UI 验收。

## 设备与后续验收

本次不安装或操作手机、不调用真实模型服务、不提交或推送。设备测试包编译不等于运行；大图原型的 JVM 几何正确性也不等于 BitmapRegionDecoder 或 GPU 已验证。

手机可用后按隔离流程检查：已有资料 v4 升级；多历法与未知事件；分支编辑/切换；8192×8192 PNG/JPEG 的区域解码、峰值内存、拖动/缩放/旋转与窗口变化；标记图层与返回；SAF、后台/重建和 TalkBack。`AtlasMapDeviceTest` 以逐行压缩生成有效大 PNG，不先分配整图像素；本次仅编译该测试。4 KiB/16 KiB 页设备和多 Android/厂商仍独立记录，不清除工作应用数据。

六个旧组件隔离实验没有转为正式依赖，保持本地排除。没有新增第三方地图/关系图依赖，现有工具链与许可不变。

原生大图依据：2026-12-29 经 AnySearch 和 DeepSeek Search 交叉核对的 [BitmapRegionDecoder API](https://developer.android.com/reference/android/graphics/BitmapRegionDecoder)与[高效加载大位图](https://developer.android.com/topic/performance/graphics/load-bitmap)；上游文档不替代本机和设备测量。
