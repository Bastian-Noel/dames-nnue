// node essai.mjs MODULE.wasm CERVEAU.bin : charge le moteur comme une page le ferait, mesure sa vitesse et joue une partie.
import { readFileSync } from 'node:fs'

const [, , module, cerveau] = process.argv
const { instance } = await WebAssembly.instantiate(readFileSync(module))
const m = instance.exports
function donne(octets) {
  const adresse = m.reserve(octets.length) // peut agrandir la mémoire : à faire avant de la lire
  new Uint8Array(m.memory.buffer, adresse, octets.length).set(octets)
}

donne(readFileSync(cerveau))
if (!m.cerveau()) throw new Error('cerveau illisible')

const DEPART = 'W:Wa1,c1,e1,g1,b2,d2,f2,h2,a3,c3,e3,g3:Bb6,d6,f6,h6,a7,c7,e7,g7,b8,d8,f8,h8'
function demande(coups, noeuds) {
  donne(new TextEncoder().encode([DEPART, ...coups].join('\n')))
  const longueur = m.joue(noeuds)
  if (!longueur) throw new Error('demande refusée')
  const [coup, score, profondeur, vues] = new TextDecoder().decode(new Uint8Array(m.memory.buffer, m.reponse(), longueur)).split('\n')
  return { coup, score: +score, profondeur: +profondeur, vues: +vues }
}

for (const noeuds of [25_000, 100_000, 500_000]) {
  const debut = performance.now()
  const r = demande([], noeuds)
  const ms = performance.now() - debut
  console.log(`${noeuds} positions : ${ms.toFixed(0)} ms, profondeur ${r.profondeur}, ${(r.vues / ms / 1000).toFixed(2)} M/s, ${r.coup}`)
}
const coups = []
while (coups.length < 120) {
  const { coup } = demande(coups, 5000)
  if (coup === '-') break
  coups.push(coup)
}
console.log(`partie de ${coups.length} demi-coups : ${coups.slice(0, 12).join(' ')} …`)
