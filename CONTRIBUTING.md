# 参与灵创开发

灵创是一款面向 Android 的本地文字创作工具。欢迎贡献代码、复现步骤、设备测试、文档与无障碍改进。

开始前阅读 [README](README.md)、[开发清单](docs/implementation-backlog.md)、[目录约定](docs/project-layout.md)和[模型协作约定](AGENTS.md)。功能进度以开发清单和对应验收记录为准；模型辅助产出的代码与文档同样需要审阅和验证。

## 可以贡献什么

| 方向 | 可推进的工作 | 对应任务 |
|---|---|---|
| 写作闭环 | 书架、封面、简介、大纲、便签和排序的设备体验；长文、输入法、撤销与恢复回归 | E01–E03 |
| 写作 AI | 完善已有资料快照、建议和世界提案的可读性、冲突提示与设备验证 | C01–C03 |
| 独立对话 | 分支路径和协议兼容回归、真实服务验证、usage 缺失语义与错误处理 | C04、A05、X01 |
| 大型世界 | 自定义历法、连续性分支、图片地图、局部关系图和一致性规则 | V01–V05 |
| 性能与可靠性 | 长文、冷/热搜索、分页、迁移、备份恢复、内存与长时间会话基准 | V06、X05 |
| Android 体验 | 多厂商输入法、字体/背景、动态取色、TalkBack、导入导出和生命周期 | E02、X03–X05 |
| UI 设计 | 信息架构、阅读/编辑流程、排版与组件规范、窄屏/多窗口及状态稿 | U01–U06 |
| 文学与资料互联 | 稳定引用、注释锚点、校勘见证本、来源与文献样例；候选组件评估 | L01–L05 |
| 命名与外部资料 | 授权明确的命名规则/词库、编码和格式导入样例、存储预算评估 | N01–N03、F01–F05、S01/S02 |
| 文档与测试 | 修复失效链接、完善复现说明、提供脱敏语料和明确的验收边界 | 各任务 |

W01–W06 已具备共享世界、实体、关系、事件和检索基础；第三批 E01–E03、C01–C04 已加入实现和本机回归，设备与真实服务范围见[第三批验收](docs/third-batch-acceptance.md)。事件列表不等于完整历法，关系表不等于关系图。第三方候选组件的隔离原型不属于已集成功能。

## 问题反馈与协作流程

问题反馈请说明应用/提交版本、Android 版本、设备、复现步骤、预期与实际结果，并给出最小化的脱敏日志或语料。请勿附上 API 密钥、签名密码、私人正文、完整工作数据库或含敏感内容的备份。

较大功能或依赖调整适合先通过 Issue 说明目标、对应任务、接口和验收方式，避免重复实现。常规修复可直接准备改动和 PR。推荐从最新 `main` 建立有意义的功能分支，一项 PR 围绕一个可审阅目标；PR 描述说明触发问题、最终行为、兼容影响、验证结果和剩余限制。

仓库当前的 `protect` 规则集作用于所有分支，禁止删除和 non-fast-forward 更新；没有配置强制 PR 或必需状态检查。PR 是推荐的协作与审阅方式，不能把推荐流程描述成 GitHub 强制规则。不要改写已发布历史、force push，或为了清理分支关闭保护规则；无法删除的已合并分支可保留。

## 代码与依赖约定

- Rust 实现领域、SQLite、搜索、Unicode、模型协议与生成编排；Kotlin / Compose 实现平台、页面状态与 UI，跨语言接口通过 UniFFI。
- 按“模块 / 职责 / 语言”存放。数据库代码进入 `data`，领域、平台、呈现和界面使用同级职责目录；新增 Kotlin source root 时同步注册 Gradle source set。
- 正式与测试包根均为 `io/github/yeanovin/lingchuang`。`res`、`jniLibs` 与模块 `main` 同级；生成绑定、native、APK 和报告按现有规则进入生成目录。
- Unicode 偏移标明 UTF-8/UTF-16 单位，保留原文与 IME composing；数据迁移不静默重置；正文、修订和索引事务更新。列表、附件、搜索与模型上下文保持有界。
- 普通对话不自动发送世界或作品资料，草案/秘密与正式/公开内容分开。密钥只走现有 Keystore 路径，生成 POST 不自动重发。
- 新增第三方库先给出实际需求、官方来源、许可、版本、传递依赖、Android 兼容及资源预算，必要时隔离验证后再接入；同步锁文件与第三方许可说明。

使用AI辅助开发时完整的行为边界见 [AGENTS.md](AGENTS.md)。固定工具版本以 [toolchain/versions.json](toolchain/versions.json)、Cargo/Gradle 配置及锁文件为准，不要求跟随系统最新版。使用项目 Temurin OpenJDK 与 Gradle 入口，不切换到本机 Oracle Java 或修改全局 Java 环境。

源码、配置和文档使用 UTF-8 与 LF；[.gitattributes](.gitattributes) 约束 Git 的索引/检出格式，[.editorconfig](.editorconfig) 约束编辑器保存格式。二进制文件和标有 `-text` 的原始图标保留原始字节。不要通过关闭换行警告代替修正工作区，也不要批量重写法律文本、导入原件或测试语料中的转义字符。

换行检查为只读操作，可在提交前运行，CI 同样执行：

```powershell
.\toolchain\windows\Test-LineEndings.ps1
```

出现 CRLF/mixed 提示时，仅将列出的文本文件实际行尾转换为 LF；不要修改字符串中的字面 `\r\n`。程序生成或编辑源码时显式使用 LF，避免采用 Windows 默认换行。索引已经为 LF 的文件，规范工作区后不会产生内容差异。需要覆盖本机 Git 默认值时，只设置当前仓库，不修改全局配置：

```powershell
git config --local core.autocrlf false
git config --local core.eol lf
```

## 文档及描述规范

规则适用于所有贡献者，包括模型辅助生成的文档、提交信息、PR、Issue、评审说明和变更日志。

- 默认使用简体中文；代码、命令、协议和标准关键字保留原文。官方许可证及第三方法律文本保留原文。
- 直接写问题、行为变化、设计原因、验证和限制，不记述请求来源、对话指示或遵从过程。用具体日期、版本和环境定位验收记录，不使用相对对话轮次表述。
- 描述最终实现，不罗列对话过程或已放弃方案，除非它解释必要的技术取舍。终端使用者、权限和产品操作等必要语义照常保留。
- 清楚区分计划、原型、已实现、已编译和已运行；宿主、协议夹具、设备及真实服务证据分别记录。未验证的能力标明待验收，不能据文档修改补齐测试结论。
- 使用 GitHub Flavored Markdown；仓库内部使用相对链接，标题层级清晰，列表和段落适度留白，避免只在桌面宽屏有效的布局。
- README 先介绍定位与能力，再展示技术。产品 Logo 和技术图标按比例等高显示，兼顾深色模式；状态徽章使用简约样式，正式发行前不添加版本徽章。

根 [LICENSE](LICENSE) 使用完整 AGPLv3 原文，仅替换应用附录中的项目、年份和作者占位，不改写法律条款。[NOTICE](NOTICE) 记录项目版权与源码地址，[THIRD_PARTY_NOTICES.md](THIRD_PARTY_NOTICES.md) 记录依赖许可；技术图标的来源、署名和商标规则见[徽标说明](docs/assets/brands/NOTICE.md)。项目许可不替代第三方图形的授权。

## 提交信息

采用 [Conventional Commits 1.0.0](https://www.conventionalcommits.org/zh-hans/v1.0.0/)。标题简明说明变化，正文按需要提供原因与证据，并遵守上面的语言规范。

```text
<type>(<scope>): <简明描述>

<可选正文：问题、行为变化、验证与限制>

<可选脚注>
```

| type | 用途 |
|---|---|
| feat | 新功能 |
| fix | 问题修复 |
| refactor | 不改变外部行为的结构调整 |
| perf | 性能改进 |
| test | 测试与验收 |
| docs | 文档 |
| build / ci | 构建与持续集成 |
| chore | 其它维护 |

scope 使用 `world`、`editor`、`chat`、`storage`、`android`、`toolchain` 等实际模块。破坏兼容的变化在 scope 后加 `!`，并用 `BREAKING CHANGE:` 脚注解释影响与迁移方法。例如：

```text
feat(world): 添加实体关系
fix(editor): 修复组合输入保存
docs(contributing): 补充文档与验收规范
```

## 验证与持续集成

按改动范围运行必要检查，保留结果及未覆盖范围。文档改动检查 GFM、链接、排版和 `git diff --check` 即可；不必为文字修改运行完整 Android 构建。

Rust 变更可先运行目标 crate 的测试，再按影响范围运行 workspace 检查：

```powershell
cargo fmt --all --check
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
```

Android 或桥接变更通过 Windows 正式入口验证；构建前按 [README](README.md#-本地构建) 准备 SDK、Rust target 与 cargo-ndk：

```powershell
.\build.ps1 :app:assembleDebug :app:testDebugUnitTest :app:assembleDebugAndroidTest :app:assembleRelease :app:lintDebug :app-toolchain:run
```

`:app-toolchain:run` 验证宿主 Kotlin → UniFFI → Rust，不能替代设备执行。新检出和 CI 没有正式签名材料时可构建未签名 release；不要创建临时密钥覆盖现有签名。已有完整缓存时可加 `--offline`，这不能证明首次联网安装成功。

U01/U02 的独立原型使用 `:ui-prototype:assembleDebug :ui-prototype:assembleDebugAndroidTest :ui-prototype:lintDebug`；使用相同的固定工具链和依赖校验，不接触正式应用资料。AVD 准备入口为 `toolchain/windows/Initialize-UiAvd.ps1 -AvdRoot '<本机 AVD 目录>' -Start`；验证入口为 `toolchain/windows/Test-UiFoundationAvd.ps1`，仅接受 `emulator-*` 序列号。它在结束时恢复 AVD 的字体和密度，并将报告写入 `build/reports/ui-foundation`。原型行为、产品实现与设备结果分别记录，见 [U01/U02 验证](docs/ui-foundation-validation.md)。

真机布局使用 `toolchain/windows/Test-UiFoundationDevice.ps1 -Serial '<手机序列号>'`，不修改全局字号或密度；报告记录系统栏/挖孔与按钮的实际边界。验证后可先运行 `toolchain/windows/Clean-UiValidation.ps1 -AvdRoot '<本机 AVD 目录>'` 查看明确清单，再加 `-Apply` 清理已解压镜像的下载副本和指定的可再生构建缓存；保留系统镜像、AVD 用户数据、安装包及当前验收报告。不要用全目录清空代替目标核对。

[Android foundation](.github/workflows/android.yml) 在 `main` 的 push、PR 和手动触发时运行，当前包含两个 job：

- `icon-tools`：使用固定 Node 版本复现图标，执行高危级别以上依赖审计，并检查生成图标无差异。
- `build`：准备固定工具链，运行 Rust 格式与 Clippy，构建 debug/release/测试 APK，执行 JVM、宿主桥接测试和 Lint；构建任务同时运行 Rust 回归。上传验证报告及许可资产，不上传 APK 或私钥。

CI 没有真机或真实模型服务验证；测试 APK 编译不等于设备测试通过。

第四批宿主性能可选执行 `python toolchain/benchmarks/fourth_batch.py`（Python 3，仅标准库）。入口生成固定合成语料与有效大 PNG，编译 release example，将时间及 Windows 进程峰值写入忽略的 `build/reports/`；不读取工作数据库、不运行设备或真实服务。测量范围、语料和限制见[第四批验收](docs/fourth-batch-acceptance.md)，不能以宿主数字代替手机性能。

涉及输入法、系统文件选择、Keystore、native 加载或生命周期时，应补充适用的设备验证：

```powershell
.\build.ps1 :app:connectedDebugAndroidTest
```

设备测试前保护工作资料。沿用现有测试数据隔离，保留测试结束后的安装目标；不要对工作应用执行 `pm clear` 或卸载。16 KB ELF/ZIP 静态对齐与 16 KB 页设备运行分别验收。最新设备范围见[真机验收](docs/device-acceptance.md)。

A05 的真实模型服务验证仍待完成。本地 SSE 不替代真实服务；使用真实服务前明确连接与费用范围，密钥仅在本机安全配置，记录协议、模型、日期及脱敏结果。

## 提交范围与检查

提交前检查 `git status` 和完整差异，确保只包含相关改动及必要文档。不得提交密钥、签名材料、APK/AAB、数据库、生成绑定、`.so`、依赖缓存、本机诊断清单或私人数据。

`build/`、`scripts/` 等目录按 [.gitignore](.gitignore) 忽略。现有六个候选库的隔离源码、锁文件、脚本及专用报告通过本地排除规则保留，正式接入另行处理，不使用 `git add -f` 绕过。可分发的构建逻辑必须进入 `toolchain`、Gradle/Cargo 或 CI，而不是只留在忽略目录。

清理仅限明确生成物，先核对绝对目标路径，不删除现用工具链、签名、工作数据、未提交改动或隔离实验。完成说明应列明实际变更、验证和未解决事项；推送与发布按任务授权执行，不因文档修改自动发行版本。
