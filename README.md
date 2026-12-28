<div align="center">
<p align="center">
  <a href="https://github.com/lincitation/lincitation/">
    <img width="200" height="200" alt="lincitation-logo" src="https://github.com/user-attachments/assets/682126cd-b03b-4ce4-81d7-fbc2e806e087" />
  </a>
</p>

Lincitation
============
</div>

Simple LSP-compliant language server which compiles diagnostics from natural language using an inference server. It is built on [tower-lsp](https://github.com/ebkalderon/tower-lsp) and communicates with client through STDIO.

<img width="635" height="357" alt="lincitation-demo-compressed" src="https://github.com/user-attachments/assets/f43ab25e-bba8-4db4-a47d-b467662db9ab" />

<br />

<em>Video 1: Lincitation language server running under Neovim editor. Using Claude API with haiku 4.5 model</em>

## Installation

Build using Cargo:

> [!NOTE]
> [MSRV](https://github.com/foresterre/cargo-msrv) is 1.91.1

```bash
cargo install lincitation
```

Build from source repository:

```bash
git clone https://github.com/lincitation/lincitation.git
cd lincitation
cargo build --release
```

## Basic usage

```bash
export OPENAI_API_KEY=<key>

lincitation --inference-server-address 127.0.0.1:8080 \
	--model <model-name> \
	--temperature 0.8
```

Lincitation requests an OpenAI compatabile server, you can specify that through `--inference-server-address`. The editor starts the process and exchanges LSP messages through its standard input and output.

> [!NOTE]
> `temperature` is set to 0.8 in the example so most models will have reasonable decoding settings. Consider a lower value for bigger models so diagnostic feedback messages are deterministic. Consider using higher values for smaller models to avoid [potential inifinite loops](https://arxiv.org/html/2512.12895v1) caused by greedy decoding.

## Command-line arguments

| Flag | Description |
|---|---|
| `-i`, `--inference-server-address` | Address of the OpenAI-compatible inference server. Accepts `host:port` (assumes `http`) or an `http`/`https` URL. A bare origin gets the `/v1`. |
| `-m`, `--model` | Model name sent in each chat completion request. |
| `-t`, `--temperature` | Sampling temperature sent in each chat completion request. |

## Using with editors

Lincitation needs [custom hooks](https://github.com/lincitation/lincitation#editor-lifecycle) to work, editors need to implement these custom calls to work with the server. Current supported editors are:

- Neovim: [lincitation-nvim](https://github.com/lincitation/lincitation-nvim)

### API key

`lincitation` reads the API key from the `OPENAI_API_KEY` environment variable of the shell where server runs and sends it as a bearer token to the inference server. Since the editor starts the server, the variable must be set in the environment the editor inherits.

## Prompts

The server has a built-in system prompt. The system prompt sets the diagnostic format, the default severity and the word ID convention.

But you can write a custom prompt in `./prompts/system_prompt.txt` relative to the path where the server is running. This file is read on every request.

The user prompt, sent by the editor through `experimental/didChangePrompt`, is appended to it and states what must be flagged.

## Protocol

### Server capabilities

| Capability | Value |
|---|---|
| `textDocumentSync` | `Full` |
| `diagnosticProvider` | `{ "identifier": "lincitation", "interFileDependencies": false, "workspaceDiagnostics": false }` |
| `experimental` | `{ "didChangePrompt": true }` |

### Supported methods

| Method | Kind | Description |
|---|---|---|
| `initialize` | request | Returns the server capabilities. |
| `shutdown` | request | Shuts the server down. |
| `textDocument/didOpen` | notification | Stores the document content. |
| `textDocument/didChange` | notification | Replaces the document content with the last full change and requests `workspace/diagnostic/refresh`. |
| `textDocument/didClose` | notification | Forgets the document. |
| `textDocument/diagnostic` | request | Returns a full diagnostic report for the document. |

### Added methods

#### `experimental/didChangePrompt`

Notification sent from the editor to the server with the user prompt.

```json
{
  "jsonrpc": "2.0",
  "method": "experimental/didChangePrompt",
  "params": { "prompt": "Flag every missing semicolon." }
}
```

## Editor lifecycle

The server does not support `textDocument/publishDiagnostics`. It works only with the pull diagnostics model so the client can cancel one request before issuing another one. So the editor requests diagnostics with `textDocument/diagnostic`.

Besides the required lifecycle requests, the editor must:

1. Set a hook which sends `experimental/didChangePrompt` with the prompt typed by the user.
2. Send `textDocument/diagnostic` when it receives `workspace/diagnostic/refresh`, which the server requests after `textDocument/didChange` and `experimental/didChangePrompt`.
3. Before changing the prompt and pulling diagnostics again, cancel the pending `textDocument/diagnostic` request with `$/cancelRequest` and that request's `id`:

```json
{
  "jsonrpc": "2.0",
  "method": "$/cancelRequest",
  "params": { "id": 7 }
}
```

Before any prompt is set, `textDocument/diagnostic` returns an empty report. Requesting diagnostics for a document that is not open returns an `InvalidParams` error. Inference failures return an `InternalError` with the cause in the message.

## Development

| Command | Description |
|---|---|
| `make fmt` | Formats the code with `cargo fmt`. |
| `make clippy` | Lints the code with `cargo clippy`. |
| `make test` | Runs the tests with `cargo test`. |
| `make unused-dependencies` | Finds unused dependencies with `cargo machete`. |
| `make check` | Runs `fmt`, `clippy`, `test` and `unused-dependencies`. |
| `make clean` | Removes build artifacts with `cargo clean`. |

## How it works

On a `textDocument/diagnostic` request, the server indexes the document words, appending an ID to each word in the format `word[id]`, numbered from 1, and records each word's line and column.

It sends the indexed document, the system prompt and the user prompt to the OpenAI-compatible server through the chat completions API. Structured output with a strict JSON schema defines every diagnostic field in LSP format (feedback, fix, severity and range) except the line and column: the range holds the IDs of the first and last words of the error. Feedback and fix are separate fields, which Lincitation joins into the diagnostic message.

The server converts those IDs into line and column ranges and returns the diagnostics to the editor.
