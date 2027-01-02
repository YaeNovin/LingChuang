# 对话页布局调整与验证

日期：2027-01-02。对象：独立低保真 Android 原型 `:ui-prototype`。正式应用界面迁移继续按 U03/U04 推进；本记录补充[设计基线](ui-foundation-design.md)，保留[此前设备验收](ui-foundation-device-2027-01-02.md)的历史范围。

## 调整范围

- 会话列表和完整对话的标题栏移至顶部安全区域下，标题紧邻返回图标。使用默认 16sp 的 `titleMedium`，长标题单行省略；原型标记位于标题栏下。
- 会话列表的“新建对话”按钮移至右上角，使用带无障碍名称的图标，和标题、返回同排，触摸区域为 48 × 48dp。
- 消息气泡按内容收缩，提问/回复宽度上限分别为 78%/90%，缩小纵向留白。输入区改为圆角整体容器，发送按钮位于其内部右侧，不覆盖文字。
- 输入使用共享 `TextFieldState`，页面与写作浮层复用草稿和选区；最多显示四行后内部滚动。空白内容或 composing 尚未结束时禁用发送。回复和保存仍为原型样例，没有模型网络或工作数据库接入。

## 本机构建

```powershell
.\build.ps1 :ui-prototype:assembleDebug :ui-prototype:assembleDebugAndroidTest :ui-prototype:lintDebug --offline
```

最终构建通过，日志为 `BUILD SUCCESSFUL in 4s`，76 个任务中 7 个执行、69 个为最新状态。此前完整重建亦通过。首次受限环境无法访问既有 debug 签名的锁文件，获准访问后沿用原签名完成构建，没有新建或替换密钥。

Lint 为 0 错误、5 个既有警告（目标 API、数据提取规则、占位图标、两处版本目录建议）。ListItem 弃用及 Gradle 未来版本兼容提示继续保留。没有新增依赖或更改锁文件。

## 真机验证

环境为 V2301A、Android 16 / API 36、1260 × 2800、560dpi。测试仅更新独立原型及测试 APK；手机全局字号为 1.0、竖屏锁定，结束后核对字号、密度和旋转模式保持原值，原型保留安装。

| 环境与测试类 | 实际结果 |
|---|---|
| 默认字号，`UiFoundationAvdTest` + `UiFoundationLayoutDeviceTest` | `OK (10 tests)`，34.381 秒 |
| 原型内 200% Compose 字号，`UiFoundationAvdTest` | `OK (7 tests)`，26.165 秒 |

200% 使用 instrumentation 参数 `-e prototype_font_scale 2.0`，不修改手机全局显示配置。测试类保留原有用例数，在已有用例内补充以下检查：

- 标题位于返回图标右侧；新建图标位于标题右侧，两个图标按钮垂直居中对齐。
- 输入与发送均在同一容器内，文字和按钮不重叠，发送触摸区域不小于 48dp。
- 空字符串和纯空格不允许发送；有效文本可发送并保留补充平面汉字。
- 深色对话页、共用聊天页面/浮层、草稿往返与 Activity 重建仍可用。
- 既有工具栏拖动、横竖屏安全区域和世界预览回归通过。

原始报告位于本机忽略的 `build/reports/chat-ui/`，默认/大字日志分别为 `phone-100/instrumentation.txt`、`phone-200/instrumentation.txt`。已复核两组的 `11-conversations-header.png`、`12-chat-composer.png`、`13-dark-chat.png` 及写作浮层截图；报告和安装包不提交。

本记录没有将此前 AVD 结果写成新布局的复验。真实中文 IME composing、长篇多行输入、TalkBack 全流程、更多屏幕尺寸及正式聊天业务仍需专项验收；构建和原型回归不替代这些范围。
