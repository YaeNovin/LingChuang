# U01/U02 原型真机布局验收

日期：2027-01-02。对象：独立 Android 原型 `:ui-prototype`，包名 `io.github.yeanovin.lingchuang.prototype`。配套见[场景契约](ui-foundation-contract.md)、[设计基线](ui-foundation-design.md)和[2026-12-29 AVD 记录](ui-foundation-validation.md)。

## 环境与构建

| 项目 | 实际范围 |
|---|---|
| 手机 | V2301A，Android 16 / API 36 |
| 显示 | 1260 × 2800，560dpi；系统字体比例始终为 1.0 |
| 字体检查 | 默认比例及原型内 Compose 200% 排版覆盖，不改变手机全局字号或密度 |
| 方向 | 竖屏、横屏；读取系统栏及显示挖孔的实际 inset |
| 工具链 | 项目固定 Temurin 21.0.13.1+2、Gradle 9.7.1；依赖版本保持锁定 |
| 数据隔离 | 仅安装独立原型及其测试 APK；使用示例正文和会话，无网络权限、工作数据库或密钥输入 |

本机构建执行：

```powershell
.\build.ps1 :ui-prototype:assembleDebug :ui-prototype:assembleDebugAndroidTest :ui-prototype:lintDebug --offline
```

构建通过，日志显示 `BUILD SUCCESSFUL in 1m 19s`。原型 Lint 为 0 错误、5 警告：`OldTargetApi`、`DataExtractionRules`、`MissingApplicationIcon` 及两处 `UseTomlInstead`；还存在 ListItem 弃用和 Gradle 未来版本兼容提示。没有为通过检查放宽依赖校验或关闭规则。

## 交互与布局结果

通过[真机验证入口](../toolchain/windows/Test-UiFoundationDevice.ps1)执行两组测试类，最终日志为 `OK (10 tests)`，耗时 31 秒：

| 检查 | 结果 |
|---|---|
| 工作台二级对话、独立询问、分类设置与返回 | 通过 |
| 章节进入不主动显示 IME，共用聊天页面/浮层保留正文与草稿，Activity 重建恢复 | 通过 |
| 长按排序、拖到更多收纳、从菜单拖回及重建恢复 | 通过 |
| 取消拖动、非拖动方式收纳和重新固定 | 通过 |
| 世界默认阅读、关联预览返回原资料 | 通过 |
| 离线与保存冲突样例保留当前正文 | 通过 |
| 深色系统栏及工具按钮至少 48 × 48dp | 通过 |
| 默认字号横竖屏挖孔避让、按钮边界与分散对齐 | 通过 |
| 原型 200% 字体横竖屏挖孔避让与按钮边界 | 通过 |
| 工具较多时中部滚动，返回/更多可达，保存有无障碍名称 | 通过 |

保存、离线、冲突、校对和模型回复均为显式交互样例，不证明正式数据层或模型服务行为。200% 检查覆盖原型 Compose 排版，不等同于厂商系统全局大字体验收。

### 摄像头与工具栏测量

以下矩形均为窗口像素坐标 `[left, top, right, bottom]`；安全 inset 顺序为 `[left, top, right, bottom]`。内容使用 `systemBars` 与 `displayCutout` 的并集。

| 方向（100%） | 显示挖孔矩形 | 安全 inset | 默认五个按钮的中心间距 |
|---|---|---|---|
| 竖屏 | `[593, 0, 667, 104]` | `[0, 133, 0, 0]` | 均为 273px |
| 横屏 | `[0, 593, 104, 667]` | `[104, 133, 0, 0]` | 均为 632px |

竖屏默认按钮依次为返回、对话、校对、保存、更多，矩形分别为 `[0, 231, 168, 399]`、`[273, 231, 441, 399]`、`[546, 231, 714, 399]`、`[819, 231, 987, 399]`、`[1092, 231, 1260, 399]`。触摸区域为 168 × 168px，即 48 × 48dp。200% 竖屏按钮纵坐标改为 `[287, 455]`，触摸尺寸和横向间距保持一致。

断言检查按钮均处于安全区域内、不与挖孔相交；默认工具分散对齐，多工具时仅中部滚动，返回与更多固定。保存、发送、固定、收纳及整理方向改为带无障碍名称的图标按钮；几何线稿仍为低保真占位。

厂商设备上的 ActivityScenario 启动等待曾停滞，测试宿主改用仓库既有的 shell 启动及生命周期观察方式，并将生命周期等待限定为 15 秒。字体预览使用 Compose `LocalDensity`，避免在 Activity 已访问资源后调用 `applyOverrideConfiguration`；修正后完整 10 项复验通过。

原始证据保留在本机忽略的 `build/reports/ui-foundation-device`：`instrumentation.txt`、`environment.json`、四组 `layout-*.json/png` 和交互截图；构建日志在 `build/reports/ui-foundation/device-font-fix-build.txt`。不提交安装包、截图或设备序列号。

截图复核发现自动化横屏截图可能包含系统旋转过渡帧；Compose 空闲不等同于系统合成动画结束。已在画面稳定后补拍 `layout-landscape-stable.png`，并通过 UI 层级复核上述横屏按钮边界。手动复核临时切换旋转方向，完成后恢复原来的竖屏锁定。自动截图等待系统旋转稳定仍需后续完善，过渡帧不作为静态布局证据。

## 清理与保留

2027-01-02 通过[清理入口](../toolchain/windows/Clean-UiValidation.ps1)预览、核对绝对路径后执行，删除 11 个生成目标，按文件逻辑大小合计 **4,073,014,366 字节（约 3.79 GiB）**，不等同于文件系统实际可用空间变化。

范围包括已完整解压镜像的下载 ZIP、仓库元数据副本、空解压目录及下载时 JNA 临时目录，原型构建中间产物、最初的调试截图/XML，以及 Rust 增量编译目录。实际清单保留在本机忽略的 `build/reports/ui-cleanup-applied.json`。

已安装系统镜像、AVD 用户数据、固定工具链、离线依赖缓存、当前安装包和最新验收报告保留。工作应用未清数据或卸载，独立原型保留安装。签名、工作资料和第三方候选库隔离实验未纳入清理。

## 待验收范围

正式导航、真实保存和配置持久化、共用对话业务接入继续按 U03/U04 推进。多厂商 IME composing、TalkBack 全流程、进程终止/冷启动、多窗口、完整性能、真实模型服务和多设备/16KiB 页运行仍独立待验收。

本记录仅补充单台设备的原型交互及布局证据，不关闭 U04、U05 或 U06，也不改写既往正式应用和 AVD 的验收结果。
