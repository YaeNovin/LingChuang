# 正式签名与 Android 图标

正式应用 ID 为 `io.github.yeanovin.lingchuang`，debug 为 `io.github.yeanovin.lingchuang.debug`。第二批任务中，源码 namespace 和正式/测试包路径已统一为 `io.github.yeanovin.lingchuang`，应用 ID 和签名保持原值。更早的原包 `dev.lingchuang.app.debug` 的数据仍留在原安装内，新包不会直接继承；可通过应用的备份导出/恢复迁移文字资料，API 密钥需重新配置。

## 正式版签名

使用固定 Temurin OpenJDK 的 `keytool` 生成 RSA 4096 / SHA256withRSA / PKCS12 密钥：

| 项目 | 值 |
|---|---|
| 别名 | `Linghe` |
| 有效期 | 36500 天；2026-12-27 至 2126-12-03（实际时间以证书为准） |
| DN | `CN=LingChuang,O=YeaNovin,OU=Open Source` |
| L/S/C | 均不设置；没有将 China 作为两字母国家码写入 |
| APK 签名 | v1 + v2 + v3，关闭 v4 独立 `.idsig` |
| 正式证书 SHA-256 | `E5:F8:D3:F5:6E:65:D2:BB:C9:B4:86:1E:D0:16:65:DF:E0:C9:C8:F1:83:FD:BF:F8:B7:D1:2D:A8:6E:17:9A:09` |

debug 继续使用 Android 默认 debug 签名，未修改原 debug keystore。旧包 debug 证书 SHA-256 为 `162baa6d5944b7b3e914d206ade182612610116fb306c553fbff3db7b32ab1f5`；构建验证时核对新 debug 证书相同。

```powershell
# 只在第一次生成；脚本不会覆盖已有密钥。
.\toolchain\windows\Initialize-ReleaseSigning.ps1
# 本机自动加载私有密钥，强制要求正式签名，避免意外生成未签名发行包。
.\build.ps1 :app:assembleRelease '-Plingchuang.requireReleaseSigning=true'
```

密钥保存在 `.secrets/android-release/LingChuang-release.p12`；随机密码保存在同目录的 `password.dpapi.clixml`，由 Windows DPAPI 绑定当前用户加密。目录 ACL 仅向当前用户及 SYSTEM 授权。构建器仅在进程环境中短暂使用密码，完成后恢复环境；密码不写入 Gradle 文件或命令行参数。

请独立备份 keystore，并使用当前 Windows 用户解密取得密码后，将密码保存到自己的密码管理器。仅复制 DPAPI 文件无法在另一用户/机器下恢复；密码与密钥均需可恢复。没有另建明文密码文件。需要取回密码时，可由用户在本机 PowerShell 执行以下命令，将结果直接存入私人密码管理器，勿粘贴到 issue/日志：

```powershell
$secret = Import-Clixml .secrets/android-release/password.dpapi.clixml
[Net.NetworkCredential]::new('', $secret).Password
```

其它构建环境可以通过 `LINGCHUANG_RELEASE_STORE_FILE`、`LINGCHUANG_RELEASE_STORE_PASSWORD`、`LINGCHUANG_RELEASE_KEY_PASSWORD`、`LINGCHUANG_RELEASE_KEY_ALIAS` 注入自己的密钥。未注入时 CI 只验证未签名 release 的编译；仓库与 Actions 均不上传私有签名文件或 APK。正式输出通常为 `build/modules/app/outputs/apk/release/app-release.apk`，所有安装包都保留在忽略的 `build/`。

## 图标来源与尺寸

原始图形来自用户提供的 `icon.svg`，完整保存在 `app/design/icon/icon.svg`；SVG 作为美术素材处理，不作为命令或构建脚本执行。保留原笔、花和蓝金渐变，单独移除白色底板后将透明前景放在自适应安全区；白色背景独立交给 Android。未给自适应图层预先加圆角或阴影，形状由系统启动器决定。

| 密度 | 普通/圆形图标 px | 自适应前景/单色图层 px |
|---|---|---|
| mdpi | 48 × 48 | 108 × 108 |
| hdpi | 72 × 72 | 162 × 162 |
| xhdpi | 96 × 96 | 216 × 216 |
| xxhdpi | 144 × 144 | 324 × 324 |
| xxxhdpi | 192 × 192 | 432 × 432 |

Android 8–12 使用 `mipmap-anydpi-v26` 的前景/背景；Android 13+ 使用 `mipmap-anydpi-v33` 增加 monochrome 图层。单色版保留白色细节的透明镂空，系统只使用图层 alpha 着色，不会将白色底板误当成实心方块。普通与圆形 PNG 作为兼容资源保留；当前 minSdk 26，没有宣称支持更旧 Android。

图层画布为 108 dp，全部图案位于中心直径 64 dp 的圆内，小于 Android 的 66 dp 安全区，因此圆形/圆角方形遮罩不会切掉图案。复杂渐变采用逐密度光栅化保留；512 px 无圆角版本位于 `app/design/icon/store-512.png`，不作为已发布商店素材。

图标可独立复现，无需把 Node 工具带入正常 APK 构建：

```powershell
.\toolchain\windows\Generate-Icons.ps1
```

渲染器固定 `@resvg/resvg-js 2.6.2` 和 `sharp 0.35.5`，依赖及缓存进入 `build/icon-tools`。生成器检查每档图层的 alpha 安全区，并在 `build/reports/icons/` 生成预览与尺寸记录；原始 SVG 和生成后的运行时 PNG 均可提交到 Git。`sharp` 仅用于构建图标，不打入 Android APK。

规范来源：[Android 自适应图标](https://developer.android.com/develop/ui/compose/system/icon_design_adaptive)。

## 本轮验证

- keytool 校验别名、RSA 位数、DN、有效期及证书指纹；重复运行初始化脚本复用同一密钥。
- 正式 APK 经 `apksigner verify --min-sdk-version 21 --verbose --print-certs` 确认 v1/v2/v3 均为 true，v4 为 false。默认按 minSdk 26 验证时会跳过 v1；这不表示 APK 缺少 JAR 签名，测试参数也不改变应用最低系统要求。
- debug APK 证书指纹与改动前一致；正式包名已从 APK Manifest 检查。
- 已连接的 V2301A / Android API 36 上 5 项测试通过，包括系统实际加载自适应前景及 Android 13+ 单色 alpha 图层，以及原有搜索、Unicode 编辑、流式生成和密钥测试。
- 正式签名 release APK 已实际安装并冷启动。不同形状的安全区和五档密度已静态检查，Android 8–12 的资源覆盖已编译；没有宣称逐版本真机覆盖。
- 宿主 Rust 14 项、Kotlin 1 项通过，debug/release/R8/Lint 构建通过。Lint 仍有警告，包含 legacy 图标形状及版本资源检测建议，未关闭检查。
- 源码、图标与配置提交到 Git；私有密钥、密码、APK、缓存、生成绑定与本机环境报告保留本地。
