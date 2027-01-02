# U01/U02 Android 交互原型

独立安装的低保真设计应用，使用示例资料，没有网络权限、Rust/native 依赖、工作数据库或密钥输入。正式应用的导航和业务不随原型改变。

- 契约：[U01](../../../docs/ui-foundation-contract.md)
- 设计基线：[U02](../../../docs/ui-foundation-design.md)
- 实测范围：[AVD 记录](../../../docs/ui-foundation-validation.md)
- 真机布局：[横竖屏、字体与摄像头安全区域](../../../docs/ui-foundation-device-2027-01-02.md)
- 包名：`io.github.yeanovin.lingchuang.prototype`
- 默认工具栏：对话、校对、保存；固定更多；支持长按拖动和按钮整理。
- 对话布局：顶部返回与标题、会话列表右上角新建入口、一体圆角输入及内嵌发送，见[调整与验证](../../../docs/chat-ui-validation-2027-01-02.md)。

从仓库根目录使用固定工具链：

```powershell
.\build.ps1 :ui-prototype:assembleDebug :ui-prototype:assembleDebugAndroidTest :ui-prototype:lintDebug --offline
```

安装和执行时指定 AVD 序列号，避免操作同时连接的工作手机：

```powershell
adb -s emulator-5580 install -r build/modules/ui-prototype/outputs/apk/debug/ui-prototype-debug.apk
adb -s emulator-5580 install -r build/modules/ui-prototype/outputs/apk/androidTest/debug/ui-prototype-debug-androidTest.apk
adb -s emulator-5580 shell am instrument -w -r -e class io.github.yeanovin.lingchuang.prototype.UiFoundationAvdTest io.github.yeanovin.lingchuang.prototype.test/androidx.test.runner.AndroidJUnitRunner
```

真机使用 `toolchain/windows/Test-UiFoundationDevice.ps1 -Serial '<明确的手机序列号>'`。它只安装独立原型，运行 10 项检查，记录实际安全区域与按钮边界；200% 字体只覆盖该原型的 Compose 排版，不更改手机全局设置。

配置状态只验证页面往返和 Activity 重建，不代表生产环境的冷启动持久化。校对、保存、错误和模型回复均为交互样例。代码沿用仓库 AGPLv3；几何线稿为低保真占位，不代表完整原创图标或新的资产许可证。
