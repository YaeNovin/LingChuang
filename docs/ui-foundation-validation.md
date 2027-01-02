# U01/U02 原型与 AVD 验证

日期：2026-12-29。范围：设计契约、独立低保真 Android 原型、本机构建与 AVD。正式应用的 UI 迁移、高保真和业务接入仍按 U03/U04 推进。

后续图标按钮、分散对齐和摄像头安全区域的真机验证见 [2027-01-02 布局复验](ui-foundation-device-2027-01-02.md)。本文件保留 2026-12-29 的 AVD 历史范围。

## 1. 产物

- [U01 场景与状态契约](ui-foundation-contract.md)：四入口、设置分类、共用对话、浮层、工具栏、阅读/编辑和状态矩阵。
- [U02 设计基线](ui-foundation-design.md)：窄屏流程、排版、色彩、线稿和可访问性基线。
- [`app/test/design`](../app/test/design)：可操作 Android 原型，包名 `io.github.yeanovin.lingchuang.prototype`；独立于正式/debug 工作应用，无网络权限、native 或工作数据库。
- [AVD 准备入口](../toolchain/windows/Initialize-UiAvd.ps1)与[验证入口](../toolchain/windows/Test-UiFoundationAvd.ps1)。镜像版本固定在 [versions.json](../toolchain/versions.json)。

## 2. 环境

| 项目 | 实际配置 |
|---|---|
| 参考手机 | V2301A，Android 16 / API 36；只读获取显示参数，不在手机安装或运行原型 |
| 显示 | 1260 × 2800，560dpi，约 360 × 800dp；参考字体比例 1.0 |
| AVD | `LingChuang_UI_API36`，`emulator-5580`；WHPX 可用，SwiftShader 后台渲染 |
| 镜像 | Google APIs x86_64，API 36，extension 17，revision 7 |
| 资源 | 4 vCPU、4096MiB RAM、4GiB 数据分区；不复制手机的全部硬件参数 |
| 工具链 | 项目 Temurin 21.0.13.1+2、Gradle 9.7.1、既有 Kotlin/Compose/AGP 版本 |

镜像包、解压文件、AVD 用户数据、下载临时文件和启动日志都在指定的本机 AVD 根目录下。仓库仅保存准备入口和版本信息，不提交镜像、本机路径清单、安装包或截图报告。

系统 SDK 管理器的仓库连接失败后，通过 Google 官方[镜像元数据](https://dl.google.com/android/repository/sys-img/google_apis/sys-img2-3.xml)取得并下载 `x86_64-36_r07.zip`。大小为 1,895,447,397 字节，SHA-1 为 `c6bf44bdcd885bb902b4ba752d111a073ad7a817`，下载大小及上游校验值一致。未关闭 TLS 校验，也未替换 SDK/Java 全局设置。

## 3. 构建与静态检查

执行：

```powershell
.\build.ps1 :ui-prototype:assembleDebug :ui-prototype:assembleDebugAndroidTest :ui-prototype:lintDebug --offline
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest --offline
```

原型和测试 APK 构建通过；原型 Lint 为 0 错误、5 警告：目标 API、数据提取规则、占位应用图标，以及两处版本目录建议。没有批量升级或为通过检查禁用规则。原型 ListItem 还存在上游弃用提示，正式组件实施时迁移。

正式 app debug 构建通过，构建依赖的 Rust workspace 回归实际执行通过；JVM 测试任务为 `UP-TO-DATE`，没有将其描述为重新执行。正式 app 的页面、签名、应用 ID 和资料位置未迁移。

原型首次使用两个既有固定版本的 jar：`kotlinx-coroutines-android:1.10.2` 和 `kotlinx-coroutines-test-jvm:1.10.2`。分别与 Maven Central 的 `.jar.sha256` 核对后补充依赖校验记录；没有放宽校验模式。模块使用独立锁文件。

## 4. AVD 运行记录

验证入口对序列号限定为 `emulator-*`，安装时使用明确序列号。三组检查结束或失败后均恢复原始字体和密度；不对工作应用执行 `pm clear`、卸载或数据替换。

最终复验三组共 21 次用例执行全部通过。报告目录为本机忽略的 `build/reports/ui-foundation`；按环境保存原始测试日志与截图，不以截图代替断言结果。

| 环境 | 实际显示设置 | 结果 |
|---|---|---|
| `reference-100` | 1260 × 2800、560dpi、字体 1.0，约 360dp 宽 | 7/7 通过 |
| `reference-200` | 1260 × 2800、560dpi、字体 2.0 | 7/7 通过 |
| `narrow-320-200` | 同分辨率临时覆盖 630dpi，约 320dp 宽、字体 2.0 | 7/7 通过 |

早期窄屏复验有两项失败：滚动区域外的状态选项点击未命中，以及虚拟化消息尚未进入可见范围。测试改为先滚动到目标，并在检查发送消息时关闭键盘和定位列表；复验通过，没有通过放宽断言或缩小文字绕过。截图复核还修复了原型深色主题未同步系统栏明暗的问题，补充系统栏状态断言并复验。记录只证明对应访问路径可用，不代替长内容性能结论。

### 自动化覆盖范围

1. 工作台进入二级会话列表、独立询问、分类设置与返回。
2. 章节初始 IME 不可见；正文经共用聊天页面往返不丢失；聊天草稿在页面/浮层间保留。
3. 浮层打开后用原工具栏按钮的真实触摸事件收起；Activity 重建后恢复文档、页面和浮层模式。
4. 实际长按拖动排序、拖到更多收纳、从菜单拖回工具栏；更多入口始终可见。
5. 取消拖动不提交；不用拖动也能整理和重新固定工具。
6. 世界默认阅读，关联预览关闭后回到原资料。
7. 离线与冲突布局样例保留正文；深色主题关键按钮在当前密度下至少 48 × 48dp。

以上保存、校对、回复、离线和冲突都是显式示例状态，不证明正式数据库、网络或校对引擎行为。拖动与原型状态为可运行交互；正式工具配置的冷启动持久化仍未接入。

## 5. 对比度

计算了设计基线中的 11 组不透明前景/背景配对，最小对比度 6.209:1，均达到常规文字 4.5:1 基线。原始数值在本机 `contrast.json`。这只覆盖列出的配对，不代表动态取色、自定义背景、透明浮层、全部 Material 派生色或正式应用全界面通过。

## 6. 继续验收的范围

- U03 高保真、完整状态稿、正式原创图标与投放反馈。
- U04 正式导航/共用聊天接入、真实保存与冲突、工具配置持久化、取消/恢复和资料作用域。
- 真正的 IME composing、多厂商输入法、TalkBack 全流程、全进程终止与冷启动、多窗口和完整自适应。
- 真实模型、真实校对、完整长文/世界库性能、多 Android/厂商与 16KiB 页设备。

AVD 的 API 与显示参数相同不意味着厂商系统、输入法、CPU、内存、时延或像素级系统栏相同。原型验收不改写既往真机记录，也不关闭上述产品验收。
