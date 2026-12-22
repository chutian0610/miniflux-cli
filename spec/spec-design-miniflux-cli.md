---
title: Miniflux CLI for AI Readers
version: 1.0.0
date_created: 2026-12-22
last_updated: 2026-12-22
owner: victorchu
tags: [design, tool, cli, miniflux, rss, ai-agent]
---

# Introduction

本规范定义 `miniflux-cli` 的 MVP 行为。该工具用 Rust 实现，是 Miniflux REST API 的 curated thin facade，帮助 AI Agent 阅读 RSS Entry、判断是否需要浏览器 fallback，并显式维护 Entry 状态。

## 1. Purpose & Scope

### 目的

提供一个稳定、无本地状态、JSON-first 的命令行工具，让 Agent 可以：

- 读取分类和未读 Entry。
- 获得 token-efficient 的正文摘要或完整正文。
- 判断 Entry 是否应通过浏览器打开 Original URL。
- 显式请求 Miniflux 服务端抽取网页内容。
- 显式修改 Read Status 和 Saved Status。

### 范围

MVP 包含：

- `categories list`
- `entries list`
- `entries get`
- `entries fetch-content`
- `entries read`
- `entries unread`
- `entries save`
- `entries unsave`

MVP 不包含 feed 管理、订阅发现、用户管理、规则编辑、本地缓存、浏览器自动化、网页抓取、自动 fallback、交互式登录或 pretty printing。

### 读者和假设

读者是实现者、评审者和调用本 CLI 的 Agent。假设调用方已有 Miniflux API key，并能够为 CLI 提供环境变量。

## 2. Definitions

- **Entry**: 一条来自 Miniflux 订阅源的文章，是阅读和标记状态的最小单位。
- **Entry Content**: Miniflux 为 Entry 保存的最终 HTML；不保证等于订阅源原始 HTML。
- **Original URL**: Entry 在发布方网站上的页面地址，对应输出字段 `original_url`。
- **Fetched Content**: Miniflux 在请求时从 Original URL 下载并抽取的 HTML，只在当次响应中使用。
- **Body Text**: 由 Entry Content 或 Fetched Content 归一化得到的纯文本。
- **Needs Browser**: Body Text 为空或长度小于阈值；此时 Agent 应显式用浏览器打开 Original URL。
- **Read Status**: Entry 的 `read` / `unread` 状态。
- **Saved Status**: Entry 的 starred / unstarred 状态。

完整术语定义见根目录 `GLOSSARY.md`。

## 3. Requirements, Constraints & Guidelines

### 产品要求

- **REQ-001**: 可执行文件名为 `miniflux-cli`。
- **REQ-002**: 成功的命令执行必须向 stdout 输出一个 JSON document。
- **REQ-003**: 失败的命令执行必须向 stdout 输出稳定错误 JSON，并向 stderr 输出人类可读诊断。
- **REQ-004**: 读取 Entry 不得自动修改 Read Status；状态变化必须由显式标记命令触发。
- **REQ-005**: CLI 不得自动调用网页抓取或浏览器；`needs_browser` 只是指示，不是自动动作。
- **REQ-006**: CLI 必须无本地状态；Miniflux 是 Entry 状态的唯一 source of truth。
- **REQ-007**: 默认输出必须 token-efficient，不输出完整 HTML，除非显式请求。

### 认证与配置

- **REQ-010**: `MINIFLUX_BASE_URL` 必须是 `http` 或 `https` URL，可包含 path prefix。
- **REQ-011**: Base URL 不得包含 query 或 fragment。CLI 必须移除末尾斜杠后拼接 `/v1`。
- **REQ-012**: `MINIFLUX_API_TOKEN` 必须通过 HTTP header `X-Auth-Token` 发送。
- **REQ-013**: 两个配置项只能从环境变量读取，不得提供 CLI flag。
- **SEC-001**: CLI 不得在任何 stdout、stderr、错误或日志中输出 API token。

### HTTP 行为

- **REQ-020**: MVP 使用 Rust blocking HTTP，不引入 async runtime。
- **REQ-021**: 所有 Miniflux 请求使用固定 30 秒 timeout。
- **REQ-022**: CLI 不自动重试任何请求。
- **REQ-023**: Entry 列表始终调用 `GET /v1/entries`，通过 query 参数过滤。
- **REQ-024**: 批量状态或收藏操作使用 `PUT /v1/entries` 的官方批量 API。
- **REQ-025**: `entries fetch-content` 调用 `GET /v1/entries/{entryID}/fetch-content`，不得发送 `update_content=true`。

### 正文归一化

- **REQ-030**: Body Text 必须由 HTML 归一化为纯文本；实现使用 `html2text`。
- **REQ-031**: 归一化必须将 Unicode whitespace 序列折叠为单个空格，并 trim 首尾空白。
- **REQ-032**: 字符计数和截断必须按 Unicode scalar value 计算，不得按 byte 或 grapheme cluster。
- **REQ-033**: `needs_browser` 必须在完整 Body Text 上计算，然后再做输出截断。
- **REQ-034**: Needs Browser 阈值默认为 `120`。
- **REQ-035**: `--needs-browser-threshold <N>` 是全局参数，`N >= 1`，可覆盖默认阈值。

## 4. Interfaces & Data Contracts

### 全局参数

```text
miniflux-cli --needs-browser-threshold <N> <COMMAND>
```

`--help`、`--version` 和 clap 参数解析错误保持人类可读文本，不使用 JSON error envelope。只有命令实际执行失败时才输出错误 JSON。

### `categories list`

调用 `GET /v1/categories?counts=true`。

```json
{
  "data": [
    {
      "id": 1,
      "title": "News",
      "feed_count": 3,
      "total_unread": 12
    }
  ]
}
```

分类列表不分页。

### `entries list`

```text
miniflux-cli entries list \
  [--category-id <ID>] \
  [--feed-id <ID>] \
  [--search <TEXT>] \
  [--status unread|read] \
  [--starred] \
  [--limit <N>] \
  [--offset <N>]
```

- `--status` 只接受 `unread` 和 `read`，默认 `unread`。
- `--starred` 是 flag；出现表示只查 starred Entry，不出现表示不过滤收藏状态。
- `--limit` 默认 `20`，`--offset` 默认 `0`。
- 排序固定为 `order=published_at&direction=desc`。
- `entries list` 不提供 `--include-html`。

成功输出：

```json
{
  "data": [
    {
      "id": 42,
      "feed_id": 7,
      "category_id": 2,
      "title": "Example article",
      "author": "Alice",
      "published_at": "2026-12-01T10:00:00Z",
      "original_url": "https://example.org/article",
      "comments_url": "https://example.org/article#comments",
      "status": "unread",
      "starred": false,
      "reading_time": 4,
      "feed_title": "Example Feed",
      "body_text": "First 500 characters of normalized body text",
      "body_text_truncated": true,
      "needs_browser": false
    }
  ],
  "pagination": {
    "limit": 20,
    "offset": 0,
    "total": 34,
    "has_more": true,
    "next_offset": 20
  }
}
```

列表 `body_text` 默认截断到 500 Unicode scalar value，不追加省略号。`body_text_truncated` 表示完整 Body Text 超过 500。`content_html` 必须省略。

### `entries get`

```text
miniflux-cli entries get <ENTRY_ID> [--include-html]
```

调用 `GET /v1/entries/{entryID}`。

输出使用 Entry 完整投影：

```json
{
  "data": {
    "id": 42,
    "feed_id": 7,
    "category_id": 2,
    "title": "Example article",
    "author": "Alice",
    "published_at": "2026-12-01T10:00:00Z",
    "original_url": "https://example.org/article",
    "comments_url": "https://example.org/article#comments",
    "status": "unread",
    "starred": false,
    "reading_time": 4,
    "feed_title": "Example Feed",
    "body_text": "Full normalized body text",
    "body_text_truncated": false,
    "needs_browser": false
  }
}
```

`--include-html` 时增加 `content_html` 字段。未传该 flag 时省略字段，而不是输出 `null`。

### `entries fetch-content`

```text
miniflux-cli entries fetch-content <ENTRY_ID> [--include-html]
```

命令先读取 Entry 以获得 Original URL，再调用 Miniflux fetch-content endpoint。它不得把 Fetched Content 保存回 Entry。

```json
{
  "data": {
    "id": 42,
    "original_url": "https://example.org/article",
    "body_text": "Full text extracted from the original page",
    "body_text_truncated": false,
    "needs_browser": false,
    "reading_time": 7
  }
}
```

`--include-html` 时增加 `fetched_content_html` 字段；未传时省略。`needs_browser` 基于本次 Fetched Content 重新计算。

### 标记命令

```text
miniflux-cli entries read <ENTRY_ID>...
miniflux-cli entries unread <ENTRY_ID>...
miniflux-cli entries save <ENTRY_ID>...
miniflux-cli entries unsave <ENTRY_ID>...
```

每个命令必须发送一次 `PUT /v1/entries`：

- `read`: `{"entry_ids":[...],"status":"read"}`
- `unread`: `{"entry_ids":[...],"status":"unread"}`
- `save`: `{"entry_ids":[...],"starred":true}`
- `unsave`: `{"entry_ids":[...],"starred":false}`

成功输出：

```json
{
  "data": {
    "ids": [1, 2],
    "status": "read"
  }
}
```

save / unsave 输出：

```json
{
  "data": {
    "ids": [1, 2],
    "starred": true
  }
}
```

官方批量 API 在整体成功时返回 `204`，不会报告每个 ID 的独立结果，并且不属于用户的 ID 会被忽略。因此 CLI 不提供 partial failure 契约。

### 错误契约

```json
{
  "data": null,
  "error": {
    "kind": "api",
    "message": "Miniflux returned HTTP 500",
    "status": 500
  }
}
```

`error.status` 只在存在 HTTP status 时出现。`error.kind` 只能是：

- `invalid_input`
- `config`
- `auth`
- `not_found`
- `api`
- `network`
- `internal`

退出码：

| Exit code | Error kinds |
| --- | --- |
| `0` | success |
| `2` | `invalid_input`, `config` |
| `3` | `auth` |
| `4` | `not_found`, `api`, `network` |
| `5` | `internal` |

HTTP status 映射：

- `400`, `422` -> `invalid_input`
- `401`, `403` -> `auth`
- `404` -> `not_found`
- `5xx` -> `api`

CLI 内部无法发送请求的错误使用 `network`；未分类错误使用 `internal`。

## 5. Acceptance Criteria

- **AC-001**: Given 环境变量有效，When `entries list` 执行，Then stdout 是合法 JSON，包含 `data` 和 `pagination`，且默认 status 是 unread、limit 是 20、offset 是 0。
- **AC-002**: Given Entry Content 归一化后长度小于阈值，When list/get/fetch-content 输出，Then `needs_browser` 是 `true`，并包含 `original_url`。
- **AC-003**: Given 未传 `--include-html`,When `entries get` 输出，Then JSON 中不存在 `content_html` 字段。
- **AC-004**: Given `entries fetch-content` 成功，When 输出结果，Then Entry Content 未被更新，且 `body_text` 来自 Fetched Content。
- **AC-005**: Given `entries read 1 2` 成功，When CLI 返回，Then stdout 的 `data.ids` 是 `[1, 2]`，`data.status` 是 `"read"`。
- **AC-006**: Given API 返回 401，When 命令失败，Then stdout 的 `error.kind` 是 `"auth"`，stderr 包含诊断，且退出码是 `3`。
- **AC-007**: Given CLI 处理任何请求或响应，When 产生输出，Then 输出中不包含 `MINIFLUX_API_TOKEN` 的值。
- **AC-008**: Given Body Text 超过 500 字符，When `entries list` 输出，Then `body_text` 是 500 字符前缀，`body_text_truncated` 是 `true`，而 `needs_browser` 基于完整 Body Text 判定。

## 6. Test Automation Strategy

- **Unit tests**: 覆盖 Base URL 归一化、HTML-to-text、Unicode 截断、Needs Browser 判定、错误映射和 JSON envelope。
- **Command tests**: 使用 HTTP mock 验证命令参数、API path、query/body 和输出投影。
- **Contract tests**: 对每个命令验证成功 JSON、错误 JSON、stdout/stderr 分离和退出码。
- **Test data**: 使用 fixture JSON 模拟 Miniflux 响应，不依赖真实账号。
- **CI**: GitHub Actions 中运行 `cargo fmt --check`、`cargo clippy -- -D warnings` 和 `cargo test`。

## 7. Rationale & Context

该 CLI 的价值在于把 Agent 阅读所需的 Miniflux REST 语义收敛成一个小而稳定的 JSON 契约。它不追求完整 Miniflux client，也不承担浏览器或内容管道职责。blocking runtime 适合一次性命令；JSON-first 输出避免 Agent 解析人类界面；无本地状态避免与 Miniflux 的已读状态产生副本冲突。

相关决策：

- `docs/adr/0001-curated-thin-facade.md`
- `docs/adr/0002-json-first-output.md`
- `docs/adr/0003-blocking-runtime.md`

## 8. Dependencies & External Integrations

### External Systems

- **EXT-001**: Miniflux v2 REST API — Entry、Category、状态更新和 fetch-content 的 source of truth。

### Technology Platform Dependencies

- **PLT-001**: Rust stable toolchain。
- **PLT-002**: Rust blocking HTTP client（`reqwest::blocking`）。
- **PLT-003**: JSON 序列化（`serde` / `serde_json`）、CLI 参数解析（`clap`）和 HTML-to-text（`html2text`）。

### Data Dependencies

- **DAT-001**: Miniflux Entry JSON，必须包含识别、状态、时间、URL、来源和 Entry Content 所需字段。
- **DAT-002**: Miniflux Category JSON，必须包含 `id`、`title`、`feed_count` 和 `total_unread`。

## 9. Examples & Edge Cases

### Base URL

```text
https://miniflux.example.org            -> https://miniflux.example.org/v1
https://example.org/miniflux/           -> https://example.org/miniflux/v1
https://example.org/miniflux?x=1        -> config error
```

### Needs Browser

```text
Body Text length 0    -> needs_browser = true
Body Text length 119  -> needs_browser = true (default threshold 120)
Body Text length 120  -> needs_browser = false
```

### Pagination

```text
offset = 20, limit = 20, total = 40 -> has_more = false, next_offset omitted
offset = 20, limit = 20, total = 41 -> has_more = true,  next_offset = 40
```

### 标记未知 Entry

`entries read 999` 可以在 Miniflux 返回 204 时成功，即使该 ID 不属于当前用户；Miniflux 会忽略该 ID。CLI 不得编造 per-ID success result。

## 10. Validation Criteria

- 所有命令成功时输出合法 JSON，失败时输出合法错误 JSON。
- stdout 不包含人类进度文本；stderr 不包含 token。
- 默认列表只返回 unread Entry，且不改变任何状态。
- 所有输出字段使用 snake_case，`published_at` 保持 Miniflux 返回的 RFC3339 字符串。
- Body Text 计数和截断按 Unicode scalar value 执行。
- 所有 REST 调用符合本规范列出的 method、path、query 和 body。

## 11. Related Specifications / Further Reading

- [Miniflux API README](https://github.com/miniflux/v2/blob/main/internal/api/README.md)
- `GLOSSARY.md`
- `docs/adr/0001-curated-thin-facade.md`
- `docs/adr/0002-json-first-output.md`
- `docs/adr/0003-blocking-runtime.md`
