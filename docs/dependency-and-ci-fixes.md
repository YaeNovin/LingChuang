# Dependabot 与 Android CI 修复

2026-12-27 的仓库告警共三条，均属于 `toolchain/icons/package-lock.json` 中的 `sharp 0.34.5`。此库只在构建图标时使用，不进入 APK；仍需升级其附带的原生图像库，不能仅因它是构建工具而忽略告警。

| 告警 | 问题 | 首个修复版本 |
|---|---|---|
| GHSA-f88m-g3jw-g9cj / #1 | libvips 继承漏洞 | sharp 0.35.0 |
| GHSA-rgj7-g3m4-5g8c / #2 | libheif 继承漏洞 | sharp 0.35.4 |
| GHSA-wq5f-xc86-pv6w / #3 | librsvg 继承漏洞 | sharp 0.35.5 |

复用现有 [Dependabot PR #1](https://github.com/YaeNovin/LingChuang/pull/1) 的 package.json/lockfile，统一采用 `sharp 0.35.5`，不逐个打补丁或忽略告警。已用新版本重新生成图标：11 份 PNG 编码发生变化，解码后的像素全部与原版相同；前景/单色安全区验证仍通过。原始 SVG 未改动。Node 构建环境固定为 24.21.0。

本机 npm 审计返回 0 条漏洞；这只表示当前锁文件在审计时没有已知 npm 告警，不等同于证明所有依赖永久安全。

## CI 根因与修复

原 Android foundation 工作流在安装 SDK 时直接调用 PATH 上不存在的 `sdkmanager`，并默认预装 CLI 位于 `cmdline-tools/latest`。Windows runner 上两个假设均不成立，导致工作流在 Android 编译前退出。此前的成功运行是 Dependabot Updates，不能计作 Android 构建成功。

修复方式：

- 使用固定提交的 `android-actions/setup-android` 初始化 CLI 与许可证，明确指定命令行工具构建号 15859902。
- 将 SDK 包安装放入可提交的 `toolchain/windows/Install-AndroidPackages.ps1`。同时识别新版 `android.exe`、PATH 中的 sdkmanager 与 SDK 下带版本号的目录，安装固定的 platform 37.1、NDK 28.2.13676358、Build Tools 36.0.0 和 platform-tools。
- 每个安装命令立即检查退出码，并确认必要文件实际存在；不以最后一个命令成功掩盖前面失败。sdkmanager 使用固定 OpenJDK，结束后恢复调用者环境。
- Rust/构建步骤启用 PowerShell 原生命令失败传播，fmt/clippy 失败不能继续被后续成功命令覆盖。
- 增加独立图标 CI：安装锁定工具、运行 npm audit、生成图标并核对提交资源；Android 构建和图标工具分别显示结果。
- push 仅在 main 执行，其他分支通过 PR 执行；重复运行自动取消。CI 继续不上传安装包、签名文件或密码。

可本地验证：

```powershell
.\toolchain\windows\Generate-Icons.ps1
npm.cmd audit --prefix build/icon-tools --audit-level=high
.\toolchain\windows\Install-AndroidPackages.ps1 -SdkRoot '<SDK 路径>'
.\build.ps1 :app:testDebugUnitTest :app:assembleDebug :app:assembleRelease :app:lintDebug
```

远端 Android foundation 的 build 与 icon-tools 作业需要分别成功，才算完成远端验证；Dependabot Updates 只代表依赖更新检查。漏洞修复进入默认分支后，再通过 Dependabot API 核对告警状态，不手动 dismiss 告警。
