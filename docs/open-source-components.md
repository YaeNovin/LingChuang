# 开源组件评估与原型门槛

核验日期：2026-12-27。已用 AnySearch、DeepSeek Search 交叉检索，并读取下列原始项目文档/许可证。**候选不等于已经集成；初次选型阶段未下载、编译或设备测试这些新组件。**

本文保留初次评估快照。2026-12-29 的文学注释、引用、命名及新增候选见[专题方案](literary-world-interaction.md)，现有集成状态以[第三批本机验收](third-batch-acceptance.md)为准；旧的六个候选隔离实验继续按本地排除规则保留。

原生优先用于表单、列表、编辑输入、消息和常规导航。引入组件是为了减少成熟渲染、布局和采样算法的重复实现，不把领域数据、世界规则和全部 UI 交给第三方。

## 1. 建议进入原型的组件

| 用途 | 候选与已核对许可 | 建议 | 必须验证的边界 |
|---|---|---|---|
| 对话 Markdown | [mikepenz/multiplatform-markdown-renderer](https://github.com/mikepenz/multiplatform-markdown-renderer)，Apache-2.0 | 第一批候选；原生 Compose，官方文档包含流式 Markdown、表格、代码、异步状态与可选图片/代码模块 | 稳定 release 是否具有所需 API；与本项目 Kotlin/Compose 组合的构建；长会话选择复制、未闭合 Markdown、表格宽度、链接和流式重组 |
| 大幅虚构地图 | [panpf/zoomimage](https://github.com/panpf/zoomimage)，[Apache-2.0](https://github.com/panpf/zoomimage/blob/main/LICENSE.txt) | 地图阶段优先原型；官方支持缩放、定位、旋转、EXIF 与大图 subsampling | 大图真实峰值内存；原图坐标与标记转换；手势冲突；后台资源释放；离线和无障碍 |
| 复杂关系图 | [Cytoscape.js](https://js.cytoscape.org/)，核心 MIT | 先做原生关系清单；需要复杂交互时将其封装为局部 WebView 视图 | Android WebView 触摸、布局耗时、中文/emoji 标签、节点预算、选择与原生页面联动、导出、离线资源加载 |

Markdown 项目 README 中的流式 API、示例和主分支变化，不代表已经发布到选中的稳定 artifact。先用发布版本/POM 和本机配置建立原型，再固定坐标和版本；不根据搜索结果自动采用同名 fork。

ZoomImage 解决图片查看与采样，不提供世界地图的实体模型、区域规则和权限。Cytoscape 解决图显示与部分算法，不是业务数据库，也不负责批准世界设定。

## 2. 按明确需求再采用

| 用途 | 组件与许可 | 触发条件 | 当前取舍 |
|---|---|---|---|
| 复杂自动布局 | [kieler/elkjs](https://github.com/kieler/elkjs)，[EPL-2.0](https://github.com/kieler/elkjs/blob/master/LICENSE.md) | 内置布局不能满足复杂层级/连边、端口或嵌套结构 | 暂缓；它是布局器，不是渲染器。Worker、取消和耗时需单测；分发/修改义务与 MIT 不同 |
| 富文本输入 | [MohamedRejeb/compose-rich-editor](https://github.com/MohamedRejeb/compose-rich-editor)，[Apache-2.0](https://github.com/MohamedRejeb/compose-rich-editor/blob/main/LICENSE) | 结构化富文本、内嵌对象或高级格式成为确定需求 | 暂缓替换主编辑器。官方有格式、mention、撤销、HTML/Markdown 与版本化 JSON，但长章、中文 composing、光标、格式往返仍须自行验证 |
| 真实地理地图 | [MapLibre Native](https://github.com/maplibre/maplibre-native)，[BSD-2-Clause](https://github.com/maplibre/maplibre-native/blob/main/LICENSE.md) | 真实经纬度、瓦片、地理投影与地理图层 | 虚构图片地图不先引入。新增 native 库需检查 ABI/16 KB；底图/瓦片数据授权另算，不由代码许可覆盖 |
| 语义检索 | SQLite 向量扩展或独立 Rust 向量索引 | 普通全文+关系召回已经用真实问题证明不足 | 暂缓具体选型；先定义 revision、embedding 模型/维度及可重建性，不因“支持 AI”就安装向量数据库 |
| 多模型高级编排 | 各提供商 SDK、通用 agent/RAG 框架 | API 覆盖、工具流和维护量证明需要 | 首轮用小的 Rust provider trait；若选 SDK，也在 adapter 内封装，不能让其消息结构成为应用数据库唯一格式 |

EPL-2.0 不是不能使用；它意味着需要按实际选中版本和修改/分发方式处理相应义务。无需为原型先引入更复杂的布局器。

## 3. Rust 基础依赖方向

存储继续评估 `rusqlite` + 自带 SQLite；网络候选 `tokio`、`reqwest`、`serde`；文本候选 `unicode-segmentation`、`unicode-normalization`、`regex`；中文词典/分词候选 `jieba-rs`。需要图算法时可评估 `petgraph`，但不要将算法库误当成 UI。

这些属于后续集成候选，不是产品已安装清单。每项在实际 crate 引入时确认版本、features、许可证、传递依赖、Android 交叉编译和测试；功能少时优先复用标准库和现有 Android 能力。对数据库和网络能力，官方接口类型也必须映射到本项目自己的状态与错误契约。

## 4. 局部 WebView 的落地规则

官方 [WebViewAssetLoader 文档](https://developer.android.com/develop/ui/views/layout/webapps/load-local-content) 支持通过 HTTPS origin 加载本地 JS/CSS/图片。用于图形原型时：

- 代码只来自固定版本的本地包，不运行时访问 CDN；生成资源和 lockfile 纳入可重建流程。
- JS 源码如需维护，归 `app/main/ui/javascript`；模块打包资源归 `app/assets/world-graph` 等对应位置，生成缓存归根 `build`，不新增一个独立的全站 Web 产品。
- JS 收到的是受范围限制、带版本的节点/边 DTO；选择、展开、移动等通过有限消息回到原生层。
- Rust/原生层验证实体 ID、当前 world/continuity 和 revision 后才查询或修改。图页面没有任意 SQL、任意文件或通用代码执行接口。
- 本地路径、origin、消息类型和大小可验证；缺失资源明确返回错误，不回退到网络请求。用户标签当文字处理，不能成为 HTML/JS。
- 先做关系列表作为可用入口，再加图，避免 WebView 或布局失败导致整个世界无法访问。

这些约束对应本组件实际需要的桥接与离线能力，不要求普通消息页或写作页全部采用 WebView。

## 5. 原型验收清单

| 原型 | 语料/操作 | 去留依据 |
|---|---|---|
| Markdown | 长回答、每次少量增量、未闭合代码块、表格、链接、混合 CJK/emoji、选择复制 | 不整段高频重排；阅读位置稳定；输出完整；不能把渲染缓存当消息真源 |
| 编辑器 | 1 万/10 万/30 万码点章节，极长单段，多种中文输入法，组合字符，撤销与进程恢复 | composing/选区/保存/格式往返正确；延迟与内存达标后才替换原生原型 |
| 地图 | 8192×8192 及更大图片、旋转、缩放、密集标记、窗口变化、返回前台 | 不依赖整图 Bitmap；坐标可逆且稳定；关闭后释放资源 |
| 关系图 | 初始 200 节点/400 边、邻域展开、类型/时间过滤、长中文标签、反复进入退出 | 手机交互流畅、可取消布局、内存可控、消息接口范围正确；不将大图全量一次装入 |
| 布局器 | 层级图、嵌套图、循环/无向关系、图变化中的旧结果回调 | 渲染器与布局器职责分离；旧布局不覆盖新版图，耗时可接受 |

版本验收通过后，将 Maven/Cargo/npm 的版本和校验记录固定下来；若新增含 native 的依赖，重新检查所有库与 release 包装，不沿用“Rust 探针 16 KB 通过”作为整个新依赖图的证明。

## 6. 不直接采用的“完整世界构建产品”

[Kanka](https://kanka.io/) 对实体、时间线、历法、地图和资料链接的组合有参考价值；其官网自述为 source available。这里不把公开可见源码等同于已经确认适用本项目的开源 SDK，也不复用未经核实许可的产品代码。

完整桌面/网页世界构建工具可作为交互和导入导出格式的参考，但不因此自动适配 Android、Rust 领域层或本地数据库。选组件时优先原始上游、明确许可和可隔离 API；搜索结果中的私有 fork、营销介绍、star 数和“高性能”形容不作为集成验收。

## 7. 选型结论

先进入原型清单的是 **Markdown Renderer、ZoomImage**；**Cytoscape.js** 随关系图里程碑进入；**elkjs、Compose Rich Editor、MapLibre Native** 仅按实际需求启用。没有理由为了当前对话和世界实体 CRUD 一次安装全部组件。
