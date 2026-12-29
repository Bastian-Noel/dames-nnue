# In the browser

The engine for 64 squares compiles to a small WebAssembly module. There is no browser version for 100 squares yet. The network is a file of its own, given by the page.

```
rustup target add wasm32-unknown-unknown
cd browser
cargo build --release --features italy --target wasm32-unknown-unknown
node demo.mjs target/wasm32-unknown-unknown/release/draughts.wasm ../models/italy.bin
```

Do build from `browser/`: that is where fast instructions (SIMD) are turned on. Without them the engine is much slower.

| Function | Role |
|---|---|
| `reserve(n)` | returns the address of `n` bytes to fill |
| `load_network()` | reads those bytes as a network, returns 1 if it is readable |
| `play(nodes)` | reads a position then the moves played, one per line, and returns the length of the answer |
| `answer()` | address of the answer: move, score, depth, positions seen, legal moves |

[`demo.mjs`](../browser/demo.mjs) shows it all in 40 lines. `play` blocks the thread that calls it: in a page, put it in a Web Worker.

**Setting the strength:** lower `nodes`. On a PC (Ryzen 7 7700, Node), 100,000 positions take about 20 ms and 500,000 take 60 to 140 ms. Phones have not been measured yet.

## The network format

Little-endian, 36,224 bytes.

| Part | Content |
|---|---|
| Header, 64 bytes | `SHNN0001`, then 128 inputs, 128 wide, 6 output sets |
| Columns | 128 × 128 integers of 16 bits, scale 181 |
| Biases | 128 integers of 16 bits, scale 181 |
| Output | 6 × 2 × 128 integers of 16 bits, scale 128 |
| Output biases | 6 integers of 32 bits, then 40 empty bytes |

On 100 squares: 55,680 bytes, header `D10N0001`, 200 inputs and 8 output sets.
