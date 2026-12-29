# 模型连接与协议

本机核验日期：2026-12-29，上游检索核验日期：2026-12-28。实现位于 `ai/main/provider/rust`，连接配置、生成记录与上下文仍由应用的单一 SQLite 管理；API 密钥只经 Android Keystore 保存。验收范围见[第三批本机验收](third-batch-acceptance.md)。

## 供应商与模型

底部导航从左到右为对话、创作、世界、设置。设置中的“供应商”进入独立页面，预设 OpenAI、Claude、Gemini、DeepSeek、千问；升级时原有连接保留为 `legacy`，密钥历史别名和 AAD 不变。每个连接分别保存地址、协议、模型 ID、参数和流式开关。

模型 ID 不内置。可以手填，也可以显式读取已保存连接的模型列表，再搜索选择。读取列表需要网络与对应密钥，列表可用不代表该模型的生成接口或参数均可用。Anthropic / Google 列表按游标分页，总量限制为 10 页、1000 个 ID；Google 只保留支持 `generateContent` 的模型。

| 预设 | 初始基础地址 | 初始协议 |
|---|---|---|
| OpenAI | `https://api.openai.com/v1` | OpenAI Responses |
| Claude | `https://api.anthropic.com/v1` | Anthropic Messages |
| Gemini | `https://generativelanguage.googleapis.com/v1beta` | Google GenerateContent |
| DeepSeek | `https://api.deepseek.com/v1` | OpenAI Chat Completions |
| 千问 | `https://dashscope.aliyuncs.com/compatible-mode/v1` | OpenAI Chat Completions |

基础地址可修改，保留服务文档中的 `/v1`、`/v1beta` 或兼容模式路径，不附上具体生成接口。千问的地域、工作空间与密钥须匹配；已有兼容地址作为初值，新工作空间地址按实际服务配置填写，不猜测工作空间 ID。切换供应商使用其已保存的连接，切换协议时参数输入重置为 `{}`，保存后生效。

## 四种接口

| 协议 ID | 生成接口 | 鉴权 | 历史与终态 |
|---|---|---|---|
| `openai_chat` | `/chat/completions` | Bearer | `messages`；`finish_reason`、usage 和 `[DONE]` |
| `openai_responses` | `/responses` | Bearer | 显式重送当前路径的 `input`，系统内容用 `instructions`；`store=false`；Responses 类型事件 |
| `anthropic` | `/messages` | `x-api-key`、`anthropic-version: 2023-06-01` | 系统内容独立；`message_delta` / `message_stop` 与 usage |
| `google` | `/models/{model}:generateContent` 或 `:streamGenerateContent?alt=sse` | `x-goog-api-key` | `contents`、`systemInstruction`；assistant 映射为 `model`；`finishReason` 与 usage |

四种接口都支持 SSE 和普通 JSON。SSE 增量解析保留跨网络块的 UTF-8、BOM、CRLF 和事件边界；EOF、长度限制、拒答、工具结果与未知完成类型不能被当成完整纯文本成功。HTTP 状态错误、超时、取消、限流和截断有可追踪终态。生成 POST 不自动重发，重新生成和修改后重发会建立新的 attempt / 分支，原记录保留。

Responses 使用可承载 user / assistant 文本历史的 `EasyInputMessage`，不依赖服务端会话或 `previous_response_id`。目前是文字能力；工具执行、图片/音频输入、完整思维链展示和服务端托管会话不在此范围。

## 参数与预算

参数 JSON 采用所选协议字段名，Rust 对允许字段、类型、大小和部分组合进行本地校验，服务端再判断实际模型能力。不会根据模型 ID 推断参数。

| 协议 | 常用字段示例 | 本地约束 |
|---|---|---|
| Chat Completions | `max_tokens` 或 `max_completion_tokens`、`temperature`、`top_p`、`reasoning_effort`、`thinking`、`enable_thinking` | 两种输出上限字段互斥；流式请求附 `stream_options.include_usage=true` |
| Responses | `max_output_tokens`、`temperature`、`top_p`、`reasoning`、`text`、`truncation` | `model`、历史、鉴权与 `store` 由引擎管理，不能由参数 JSON 覆盖 |
| Anthropic | `max_tokens`、`temperature` 或 `top_p`、`thinking`、`output_config` | 默认 `max_tokens=4096`；temperature 为 0–1，不能与 top_p 同传；enabled thinking 的 budget 至少 1024 且小于 max_tokens |
| Google | `maxOutputTokens`、`temperature`、`topP`、`thinkingConfig`、`responseMimeType` | 参数放入 `generationConfig`，不嵌套第二层同名对象 |

参数 JSON 最大 16384 字节；单次请求最多 64 条消息、256000 字节正文。模型名单最多 1000 个，界面采用搜索与惰性列表。token usage 来自服务端，不由字符数冒充 token；当前持久化计数以 0 初始化，界面提示 0 也可能表示服务未报告用量，尚不能区分未报告与实际零用量。未维护价格表，因此不显示估算费用。

ContextBundle 是主动选择的不可变世界资料快照，最多 16 个来源，UTF-8 内容预算 1024–64000 字节，含来源标题和修订头部。界面可查看实际文本、来源修订、裁剪及可见性警告。预算是资料预算，不是整个请求或 tokenizer 的 token 预算。草案和秘密须分别开启；普通聊天默认没有附加资料。会话一旦附加世界资料，其世界作用域固定。

写作建议先保存当前修订，再准备选区和资料预览；发送、建议比较、采纳及撤销均显式执行。世界提案仅支持 schema v1 的新实体、更新实体和新增关系，整批校验及事务应用，保留 generation / context 来源；不执行任意代码或工具。

## 来源与兼容边界

上游文档通过 AnySearch 与 DeepSeek Search 交叉检索，并核对官方源码及接口说明；本机夹具不能代替服务端兼容性验收。真实服务验证继续待验收，不因环境中已有密钥而自动发送请求。

- [OpenAI Responses streaming](https://developers.openai.com/api/docs/guides/streaming-responses)
- [OpenAI EasyInputMessage 类型](https://github.com/openai/openai-python/blob/main/src/openai/types/responses/easy_input_message_param.py)
- [OpenAI 会话状态](https://developers.openai.com/zh-Hans/api/docs/guides/conversation-state?api-mode=responses)
- [Anthropic streaming](https://platform.claude.com/docs/en/build-with-claude/streaming)
- [Anthropic Models API](https://platform.claude.com/docs/en/api/models/list)
- [Google GenerateContent](https://ai.google.dev/api/generate-content) 与 [Models](https://ai.google.dev/api/models)
- [DeepSeek Chat Completion](https://api-docs.deepseek.com/api/create-chat-completion)
- [千问 OpenAI 兼容接口](https://help.aliyun.com/zh/model-studio/compatibility-of-openai-with-dashscope)
