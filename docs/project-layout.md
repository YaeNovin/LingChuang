# 项目目录约定

按“模块 / 功能职责 / 语言”组织。新功能与 `data` 同级建立职责目录，只有数据库访问、索引、迁移和持久化归入 data，不把平台或网络代码放入其中。没有实现的语言目录不保留占位文件。

```text
app/
  main/
    bridge/rust/           UniFFI 记录、范围契约、对外门面
    conversation/rust/     生成生命周期、取消、定时落库、增量事件
    context/rust/          不可变资料快照、来源与可见性、字节预算
    writing/rust/          写作选区、排版、取名、建议与提案契约
    world/rust/            世界领域契约、模板校验、atlas 历法/区间/视口
    data/rust/             单一 SQLite 入口
      src/                 文档、search、chat、assets、backup、migration
        world/             实体、关系、事件、提案、检索与存储回归
        atlas/             历法/分支/时间状态/地图/局部图持久化及校验
        writing/           书籍、分卷章节/便签、修订、引用和写作任务
      examples/            可复现宿主性能基准
    text/rust/             UTF-8/UTF-16、字素、NFC 匹配、版本化 Markdown 阅读投影
    text/kotlin/           UTF-16 完整性验证、差量撤销/重做
    platform/kotlin/       Keystore、SAF 有界适配；world 下原生区域解码/几何
    presentation/kotlin/   页面状态、异步调用、保存与分页调度
    ui/kotlin/             原生 Compose 页面
      io/github/yeanovin/lingchuang/  navigation、library、editor、chat、world、reading、settings
    AndroidManifest.xml
  res/                     Android 资源（与 main 同级）
  jniLibs/arm64-v8a/        本模块生成的 liblingchuang_ffi.so，忽略提交
  design/icon/             原始 SVG 与商店尺寸图
  design/icons/            功能图标原图、固定来源与许可
  test/
    unit/kotlin/           JVM 单元测试
    android/kotlin/        Android instrumentation（需要设备）
    fixtures/              Rust/JVM/设备共用的 UTF-8 语法与引用样例
    toolchain/             JVM→UniFFI→Rust 宿主集成验收及 bindgen
    design/                U01/U02 独立 Android 低保真原型；main/kotlin 与 android/kotlin 分开
ai/
  main/provider/rust/      Chat/Responses/Messages/GenerateContent、SSE/JSON、HTTP
  res/                     未来模块资源
  jniLibs/                 确需独立 .so 时使用
LICENSE                     完整 AGPLv3 原文；仅替换应用附录的项目/年份/作者占位
toolchain/windows/          可提交的工具准备、构建、清理与图标入口
toolchain/icons/            固定 Node 工具与图标生成器
toolchain/benchmarks/       可选宿主性能驱动；生成语料和报告只写 build
build/                      忽略：工具、下载缓存、生成绑定、APK、测试报告
scripts/                    保持忽略；正式构建不依赖该目录
```

Rust workspace 显式列出 bridge、conversation、context、writing、world、data、text、AI provider 和 bindgen crates。world/context/writing 定义领域契约与校验，data 依赖这些领域；conversation 依赖 data/provider，bridge 依赖业务服务。数据库不依赖 UI、Android 或 UniFFI。AI provider 不拥有第二个数据库，也不读取作品或世界资料。当前 AI rlib 链接入 app 的 `.so`，没有无用途的独立原生库。

Gradle 显式注册每个 Kotlin 职责目录。正式与测试源码统一采用 `io/github/yeanovin/lingchuang/`，与 namespace/正式包名 `io.github.yeanovin.lingchuang` 一致；宿主工具位于其 `toolchain/` 子包，生成绑定位于 `bridge/` 子包。`release`/`debug` 属于构建变体，不作为反向域名包的顶级名称。保留 `app/res` 和 `app/jniLibs` 的模块归属，生成物与中间文件集中在根 `build/`。

空模块和 jniLibs 不保留仅重复目录说明的 README；首次产生资源或独立原生库时再建立实际内容。

目录迁移同步更新 package/import、R8 keep、UniFFI 配置、宿主 mainClass 和 instrumentation 启动类。应用 ID、签名和 SQLite 文件位置保留；Keystore 的历史别名 `dev.lingchuang.provider.*` 作为持久化标识保留，避免已有密钥失效。

使用 [build.ps1](../build.ps1) 构建。[第四批验收记录](fourth-batch-acceptance.md)覆盖世界专用视图的本机范围。[第三批验收记录](third-batch-acceptance.md) 逐项区分本机实现、设备与真实服务待验收项；早期范围见[基础验收记录](first-batch-acceptance.md)。
