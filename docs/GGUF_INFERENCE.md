# GGUF CPU inference

FibU includes a CPU reference decoder for basic Llama models. It reads
little-endian GGUF v2/v3 metadata and tensor directories, and supports
F32, F16, Q4_0 and Q8_0 tensors. The decoder implements RMS normalization,
unscaled RoPE, causal attention with a KV cache, grouped-query attention,
SwiGLU and greedy token selection.

## Inspect and generate

```sh
cargo build --release
./target/release/fibu model inspect path/to/model.gguf
./target/release/fibu model generate-tokens path/to/model.gguf 1,15043 --steps 4
./target/release/fibu model tokenize path/to/model.gguf "Hello"
./target/release/fibu model generate path/to/model.gguf "Hello" --steps 16
./target/release/fibu model chat path/to/model.gguf --steps 32
./target/release/fibu run --model path/to/model.gguf
```

The example token IDs are for the stories15M model below. Token IDs are
model-specific. The token command prints generated IDs. Text generation prints
the generated continuation. Chat uses a plain User/Assistant transcript and
truncates old tokens to fit the context window. Type /exit to quit.
`fibu ask` and `fibu chat` still use the bootstrap engine.

## Reproduce the small-model test

The [stories15M Q4_0 model](https://huggingface.co/ggml-org/tiny-llamas/blob/main/stories15M-q4_0.gguf)
is a small test model. Download it separately and set its path:

```sh
curl -L -o stories15M-q4_0.gguf https://huggingface.co/ggml-org/tiny-llamas/resolve/main/stories15M-q4_0.gguf
export FIBU_TEST_GGUF="$PWD/stories15M-q4_0.gguf"
cargo test --release stories15m_reference -- --ignored --nocapture
./target/release/fibu model generate-tokens "$FIBU_TEST_GGUF" 1,15043 --steps 4
```

The tested file has SHA-256
`6151b1929d7f5aa3385d9ddef3393e55587c0a55de661562322bc51dfda93a04`.
For the prompt IDs `1,15043`, FibU produced `7250,7250,29892,263`.
The corresponding text matched a greedy llama.cpp completion for "Hello"
on this file. This single comparison does not establish general numerical
parity. The reference tokenizer test also checks six prompts, including Unicode and whitespace.

## Current limits

The decoder loads supported weights into RAM and uses reference CPU
operations. It does not support GPU execution, other GGML quantizations,
scaled RoPE, tensor biases, mixture-of-experts models or split GGUF files.
The full model architecture and tensor shapes must match the supported
Llama layout. Text commands support Llama SentencePiece BPE metadata with byte fallback. Other tokenizer families and model-specific chat templates are not supported.

Format reference: [GGUF specification](https://github.com/ggml-org/ggml/blob/master/docs/gguf.md).
