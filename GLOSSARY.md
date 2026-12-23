# Glossary

## Entry

一条来自 Miniflux 订阅源的文章。Agent 阅读和标记状态的最小单位。

## API Key

Miniflux 签发的长期访问凭据。`auth login` 可以通过用户名和密码换取一把新 key，也可以通过 `--api-key-stdin` 导入既有 key；token 都会保存在本地 Auth Config 中。CLI 创建的 key 保存 Miniflux 的 API-key ID，导入 key 的该 ID 是 `null`。

## Auth Config

`auth login` 写入的本地 JSON 文件。它保存 Miniflux base URL、API token 和可选 API-key ID；`auth logout` 只能使用已知 ID 撤销 CLI 创建的 key。导入 key 的 ID 是 `null`，因此 logout 只删除本地文件。环境变量优先于其中的同名字段。

## Entry Content

Miniflux 为 Entry 保存的最终 HTML。它不一定等于订阅源中的原始 HTML，因为 Miniflux 在刷新流程中可能已经应用过滤、重写和抽取规则。

## Original URL

Entry 在发布方网站上的页面地址，对应 CLI 输出中的 `original_url`。当 Entry 的正文不足以直接阅读时，这是浏览器 fallback 的目标。

## Body Text

由 Entry Content 或 Fetched Content 归一化得到的纯文本。它用于判断 Entry 是否可以直接交给 Agent 阅读。

## Fetched Content

Miniflux 在请求时从 Original URL 下载并抽取的 HTML。它只在当次响应中使用，不自动保存为 Entry Content。

## Needs Browser

Entry 的 Body Text 为空或过短，不适合直接阅读；Agent 应使用 Original URL 在浏览器中获取完整内容。

## Read Status

Entry 在 Miniflux 中的已读 / 未读状态。改变该状态是显式操作，不会因为 Agent 只是读取 Entry 而自动发生。

## Saved Status

Entry 在 Miniflux 中的收藏 / 取消收藏状态。改变该状态是显式操作。
