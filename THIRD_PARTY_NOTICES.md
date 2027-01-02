# Third-party components

LingChuang application code: AGPL-3.0-only; copyright 2026 YaeNovin and contributors.

Direct foundation components include AndroidX/Jetpack Compose and the Mike Penz
Multiplatform Markdown Renderer (Apache-2.0), UniFFI (MPL-2.0), JNA
(Apache-2.0 or LGPL-2.1-or-later; this distribution uses the Apache-2.0 option),
SQLite (public domain), rusqlite (MIT), Tokio (MIT), reqwest, Rustls, serde,
unicode-normalization, unicode-segmentation, and uuid (per the licenses included
in the exact locked source packages). AWS-LC and the CA root bundle include their
own third-party notices. Dependency lockfiles identify the distributed versions.

The Gradle `dependencyNotices` task bundles `DEPENDENCY_LICENSES.txt` into the APK.
It records locked Cargo package metadata and upstream LICENSE/COPYING/NOTICE
files, plus the resolved Android runtime artifact coordinates and embedded legal
files. The Rust list may also include build/test dependencies. AndroidX, Kotlin,
coroutines, and the Markdown renderer use Apache-2.0. Before public distribution,
review source-level notices not embedded by Android dependency publishers.

Upstream sources:
- https://github.com/mozilla/uniffi-rs (MPL-2.0)
- https://github.com/java-native-access/jna (Apache-2.0 option)
- https://android.googlesource.com/platform/frameworks/support (Apache-2.0)
- https://github.com/mikepenz/multiplatform-markdown-renderer (Apache-2.0)
- https://github.com/aws/aws-lc-rs and https://github.com/aws/aws-lc
- https://github.com/rustls/rustls and https://github.com/rustls/webpki-roots
- https://www.sqlite.org/copyright.html (public domain)
- https://github.com/raphlinus/pulldown-cmark (0.13.0, MIT; reading profile `lc-reading-v1`)
- https://github.com/seanmonstar/unicase (2.10.0, MIT option)

The full terms and project details in LICENSE apply
to LingChuang, not as a replacement for upstream
component licenses. Build/release documentation records the resolved dependency
license inventory. Source: https://github.com/YaeNovin/LingChuang.

## 应用功能图标

底部导航使用 Google Material Symbols Rounded 的轮廓图形（Apache-2.0）；彩色功能图标使用 Microsoft Fluent Emoji Flat（MIT，Copyright (c) Microsoft Corporation）。固定来源和完整许可见 [app/design/icons/NOTICE.md](app/design/icons/NOTICE.md)，相同许可文件随应用分发。其余预选图标未加入应用运行时。

## U01/U02 交互原型

独立的 U01/U02 交互原型 `app/test/design` 使用现有版本目录中的 AndroidX、Compose、Kotlin 与 coroutines（Apache-2.0），版本由该模块的 Gradle 锁文件记录；不包含 Rust、JNA、Markdown 渲染器或正式应用图标。几何占位线稿直接由项目代码绘制，不引入新的图标库或更改已有资产授权。AVD 系统镜像为本机验证工具，受 Android SDK/Google APIs 的上游条款约束，不随源码或 APK 分发。
