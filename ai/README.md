# ai 模块

`main/provider/rust` 实现 Chat Completions 兼容请求、只读模型列表探测、SSE 解码、取消、超时和错误处理，协议测试与流解析已分文件。普通连接配置及会话由 app 的 SQLite 入口持久化，API 密钥由 Android Keystore 包装；AI 引擎不直接读取作品或世界资料。

按功能职责建立与 `provider` 同级的目录，再按 `rust/`、`kotlin/` 区分语言；没有功能代码的目录不保留空占位。自有资源位于 `res/`，独立原生库如有需要位于 `jniLibs/<ABI>/`；当前引擎静态链接到 app 的 `liblingchuang_ffi.so`，不额外生成 AI `.so`。
