// node demo.mjs MODULE.wasm NETWORK.bin: loads the engine as a page would, measures its speed and plays a game.
import { readFileSync } from 'node:fs'

const [, , module, network] = process.argv
const { instance } = await WebAssembly.instantiate(readFileSync(module))
const m = instance.exports
function give(bytes) {
  const address = m.reserve(bytes.length) // may grow the memory: do it before reading the buffer
  new Uint8Array(m.memory.buffer, address, bytes.length).set(bytes)
}

give(readFileSync(network))
if (!m.load_network()) throw new Error('unreadable network')

const START = 'W:Wa1,c1,e1,g1,b2,d2,f2,h2,a3,c3,e3,g3:Bb6,d6,f6,h6,a7,c7,e7,g7,b8,d8,f8,h8'
function ask(moves, nodes) {
  give(new TextEncoder().encode([START, ...moves].join('\n')))
  const length = m.play(nodes)
  if (!length) throw new Error('request refused')
  const [move, score, depth, seen] = new TextDecoder().decode(new Uint8Array(m.memory.buffer, m.answer(), length)).split('\n')
  return { move, score: +score, depth: +depth, seen: +seen }
}

for (const nodes of [25_000, 100_000, 500_000]) {
  const start = performance.now()
  const r = ask([], nodes)
  const ms = performance.now() - start
  console.log(`${nodes} positions: ${ms.toFixed(0)} ms, depth ${r.depth}, ${(r.seen / ms / 1000).toFixed(2)} M/s, ${r.move}`)
}
const moves = []
while (moves.length < 120) {
  const { move } = ask(moves, 5000)
  if (move === '-') break
  moves.push(move)
}
console.log(`game of ${moves.length} plies: ${moves.slice(0, 12).join(' ')} …`)
