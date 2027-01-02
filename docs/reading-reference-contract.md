# 引用与阅读语法契约 v1

日期：2027-01-02。对应 L01/L03；正文点击、完整阅读详情和关联分页由 L02/U03/U04 继续实施，独立注释持久化由 L04 实施。可执行样例为 [reading-v1.md](../app/test/fixtures/reading-v1.md)，验证证据见[验收记录](reading-contract-acceptance-2027-01-02.md)。

## 稳定身份与候选

引用分为三类，不能互相隐式转换：

| 类别 | 标识与行为 |
|---|---|
| 显式内部引用 | `world_id / continuity_id / entity_id`；名称仅作显示，改名不更换身份 |
| 名称候选 | 原文名称或别名，NFC 派生匹配；同名保留多个候选，选择后才生成显式引用 |
| 外部引文 | URL 与出处文本；URL 不当作世界实体 ID，文献版本和页码留待 L04/L05/F01 |

内部 URI 格式固定为 `lingchuang://v1/world/{world_id}/continuity/{continuity_id}/entity/{entity_id}`。每个 ID 为 1–128 字节的 ASCII 字母、数字、`_`、`:`、`-`；拒绝附加 query、fragment、路径、百分号编码和未知版本。v1 不注册 Android 公共 deep link，不能从外部 URI 自动提升作者可见权限。

候选查询接口 `readingNameCandidates` 强制指定世界、连续性和作者视图。主线复用 NFC 名称索引；冻结分支逐页读取快照名称/别名，单次最多扫描 50 条、用第 51 条判断后续页，不读取正文。结果包含 `items / next / has_more / requires_selection`；匹配为空而 `has_more=true` 时继续下一页，不认定没有候选。不在客户端先载入全世界再过滤，不以候选数量断言全库唯一。名称搜索是规范等价的精确匹配，模糊检索仍使用现有搜索服务。

默认过滤回收站、草案和作者秘密；作者视图需显式开启，不能由 URI、模型文本或名称匹配开启。事实/传闻保持独立标记。解析入口 `resolveReadingReference` 对不存在、不可见、已回收、世界/连续性不符统一返回 `{"status":"unavailable"}`，不返回隐藏目标的标题、存在原因或正文。数据库损坏等运行错误仍上报，不伪装成空库。

## 导航、历史和返回

| 场景 | v1 行为 |
|---|---|
| 改名 | 通过稳定 ID 读取当前标题；链接标签保留原始文字，可单独刷新，不按旧名重新绑定 |
| 删除/回收 | 当前主线显示“目标不可用”，保留引用源码并允许返回；不删除正文标签，不跳到同名条目 |
| 冻结分支 | 从 `branch_entries` 读取分叉时的版本及当时可见性；主线改名/回收不会改写快照 |
| 任意历史修订 | 不在 v1 URI 中编码任意 revision；历史查看须另带显式修订选择，缺失时不可退化为当前版 |
| 跨世界/连续性 | 先展示目标作用域，由使用者确认切换，再建立该作用域的路由；不改当前作品绑定、不拼接两个世界资料 |
| 目标不可用 | 当前页面留在原位置；预览关闭后恢复来源，不另行搜索并自动选同名资料 |

Kotlin `ReadingRouteGate` 为单线程 UI 状态门面，票据包含世界、连续性、作者视图及递增 generation；开始新请求、切换作用域或离开后，旧票据失效。Rust 负责目标解析，Kotlin 不另写 URI/名称解析真源。该门面及返回校验已可执行，正式页面接线及实际滚动还原属于 L02/U04。

返回锚点 `ReturnAnchor` 保存 `route_token / source_id / revision / start_utf16 / end_utf16 / item_index / scroll_offset_px`。范围为半开 UTF-16 代码单元；返回时必须同时校验路由、来源 ID、源修订及完整扩展字素边界，拒绝代理对、组合字符和 ZWJ 内部位置。旧修订不做坐标平移；保留来源页面并提示重新定位。视图像素只对原窗口/字体布局有意义，布局变化后以有效源码锚点重新测量，不直接复用旧像素。后续阅读栈上限 16 项，关闭最内层预览/抽屉先于退出来源页；编辑和 IME composing 不因链接探测抢焦点。

时间引用始终携带世界、连续性、事件或断言 ID，以及原有 `Span.calendar_id / precision / start / end`。纪元与日期格式从该世界历法读取；区间仍为半开 ordinal，未知保持未知。没有显式 epoch 映射的历法不能换算，同样的日期标签不能用来合并事件。这些语义复用 V01/V02，不引入按字符串排序的第二套时间模型。

## 阅读配置与范围映射

配置标识固定为 `lc-reading-v1`，解析器锁定 `pulldown-cmark 0.13.0`，默认特性关闭。来源 UTF-8 字符串是唯一原文；投影只读，不通过渲染结果反写正文。

| 语法 | v1 开关与边界 |
|---|---|
| CommonMark 基础 | 标题、段落、强调、列表、引用、代码、标准链接；不声称通过整套规范符合性测试 |
| GFM 子集 | 仅显式开启表格、任务列表、删除线；逐项验收，不将 `ENABLE_GFM` 当作全部 GFM |
| 脚注 | 独立布尔开关，默认关闭；`[^label]` 与 `[^label]: definition`；不是 GFM 0.29 核心规范 |
| 内部链接 | 标准 Markdown 链接的 destination 使用上述 URI；只解析身份，不自动跳转 |
| 双链 | `[[名称]]` 保留字面文本，候选选择后才转换为标准显式链接；不启用自动 wiki 链接 |
| HTML / 脚本 | Rust 投影输出 `raw_html_literal`；Compose 以文字显示，不执行、不交给 WebView |
| 图片 | 输出 `image_blocked` 和替代文字；不获取远程内容，不自动访问本地文件 |
| 其它扩展 | Rust 配置不开启数学、YAML、智能标点、标题属性、GFM alerts 等；保持源码，版本升级另立配置 |

投影 JSON 返回 `profile / source / footnotes_enabled / visible_text / segments / footnotes`。每个 segment 明确 `source_start/end_utf8`、`source_start/end_utf16` 和 `visible_start/end_utf16`，链接另有 `link_label_end_utf16` 表示其可见标签终点。源码范围来自 Rust offset iterator；Kotlin 仅消费该投影。转义、实体、代码分隔符及合成换行可能改变宽度，映射是片段级来源关系，不能拿可见偏移加常数反推任意源码字符；编辑前仍需原文、revision 与字素校验。合成的换行/tab 是阅读分隔符，不是原文修订。

共享样例包含非 BMP 字、组合字符、家庭 ZWJ、表格、两种任务状态、删除线、三类链接、脚注与 HTML/图片；执行用例另追加 NUL。原文在 JSON 往返后完全相同；CommonMark 对 NUL 的显示替换等解析行为不改变保存的原文。NFC 只用于候选名称比较，不能用投影替换原文。

脚注按解析事件首次出现的 label 分配编号；重复引用共用编号，记录每个 `reference_segments` 回链和定义的 UTF-8 范围。关闭开关后返回普通语法解析，不删除定义或标记；再开启使用相同原文重建。未定义标记保留字面文字；重复定义不自动合并校勘内容，保留原始源码，以固定解析器事件为准。此处不建立注释数据库，不宣称完成 L04 的稳定注释 ID、见证本或失效锚点。

单文档原文上限 256 KiB、解析事件最多 20,000、累计文本及 destination 载荷最多 1 MiB。一次预建 UTF-8→UTF-16 边界表，避免逐事件扫描原文前缀。预算超限有错误结果；不截断后假装解析成功。Compose 在后台线程生成投影，来源变化取消旧任务，解析失败显示保留的原文。当前版本不提供完整长文分页阅读，长文峰值内存和滚动性能仍由 U05/V06 验收。

## 现有渲染器的边界

保留已锁定的 Multiplatform Markdown Renderer 0.46.0 / JetBrains Markdown 0.7.17。JVM 实测共享样例产生表格、任务、删除线和标准链接节点，未产生脚注节点；因此不能把它当成脚注或引用坐标的真源。渲染器默认 flavour 还可能具有其它展示扩展，这些不属于 v1 的保证范围，不能用于存储身份或导入转换；完整语法一致性另做样例与适配。

`ReadingMarkdown` 用于正式对话的已完成模型消息：常规 GFM 子集沿用原生 Compose 样式；含脚注开启、HTML、图片或非允许外链时，使用 Rust 可见文字投影回退，避免两套解析对扩展产生不同的点击位置。样式显示的布局坐标不能代替 Rust 源码坐标。完整内部点击、脚注跳转/回链和原文/阅读切换在 L02/L04 实施；当前安全回退不提供这些点击。

外链仅允许具有 host、无 user-info、无控制符的 HTTP/HTTPS，并弹出外部打开确认；`javascript / data / file / content / intent` 以及内部 URI 都不交给系统打开。不记录 URL 错误日志，不自动下载图片。普通聊天不会因文字带内部 URI 自动附加世界资料。

## 世界页入口整理

- 世界目录抽屉：资料、事件列表、世界视图、回收站；保留当前页标题。世界视图内抽屉：历法与事件、历史状态、图片地图、局部关系图、一致性提示。
- 世界列表“更多”：重建全文索引。资料编辑“更多”：附件、关系与反向引用、事件时间与参与者、修订记录、移入回收站；保存常驻。未保存时关系等操作维持禁用，回收保留二次确认。
- 世界视图“更多”：创建分支快照、新建历法、历法换算、登记事件时间或新增历史状态/关系；查询、筛选、当前分支保留。
- 对话“更多”：供应商、历史分支；选择资料保留。写作页工具栏不在此调整范围。

菜单先关闭再执行操作；作用域变化清理菜单状态。抽屉不启用边缘滑动，避免抢编辑、地图手势；内容可滚动、返回键先关闭抽屉，图标操作目标为 48dp 并具有可访问名称。没有引入新的导航或图标运行库。

## 来源与依赖核验

检索与源码核验日期：2027-01-02。使用 AnySearch 与 DeepSeek 交叉检索，最终以规范、固定发布源码和本机测试为准。

- [GFM 0.29 规范](https://github.github.com/gfm/)：表格、任务、删除线和链接边界；脚注及 wiki 双链不在其核心范围。
- [pulldown-cmark 0.13.0 Options](https://docs.rs/pulldown-cmark/0.13.0/pulldown_cmark/struct.Options.html)及[上游源码](https://github.com/raphlinus/pulldown-cmark)：固定语法开关、事件和源码范围；MIT。Rust 最低版本 1.71.1，低于项目固定工具链。
- [渲染器上游](https://github.com/mikepenz/multiplatform-markdown-renderer)及[0.46.0 官方 source JAR](https://repo.maven.apache.org/maven2/com/mikepenz/multiplatform-markdown-renderer-android/0.46.0/multiplatform-markdown-renderer-android-0.46.0-sources.jar)：默认 GFM、原生 Compose、图片默认 NoOp、默认 URI 处理器及扩展入口；Apache-2.0。

新增 Cargo 锁定包仅 pulldown-cmark 与 unicase；bitflags/memchr 复用锁文件，unicase 按 MIT 选项分发。无额外网络、WebView、JNI 或 Android 最低版本需求。ARM64 编译、许可打包、离线 Gradle 构建与桥接验证分别记录，不从源码支持推断其它 ABI/设备性能。
