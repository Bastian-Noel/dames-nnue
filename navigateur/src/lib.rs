//! Le moteur pour le navigateur. Le cerveau est un fichier à part, donné par la page.
//!
//! `reserve(n)` rend l'adresse de n octets à remplir ; ensuite `cerveau(n)` les
//! lit comme un réseau, ou `joue(n, noeuds)` comme une position suivie des coups
//! joués, une ligne chacun. La réponse est à l'adresse `reponse()`.

use shashki::{Engine, Limits, Network, Options, Position};
use std::cell::RefCell;
use std::sync::Arc;

#[derive(Default)]
struct State {
    input: Vec<u8>,
    output: String,
    network: Option<Arc<Network>>,
}

thread_local! {
    static STATE: RefCell<State> = RefCell::default();
}

#[unsafe(no_mangle)]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    STATE.with_borrow_mut(|s| {
        s.input = vec![0; len];
        s.input.as_mut_ptr()
    })
}

#[unsafe(no_mangle)]
pub extern "C" fn reponse() -> *const u8 {
    STATE.with_borrow(|s| s.output.as_ptr())
}

/// 1 si le réseau est lisible.
#[unsafe(no_mangle)]
pub extern "C" fn cerveau() -> u32 {
    STATE.with_borrow_mut(|s| {
        // Un par chargement de page : le garder pour toujours ne coûte rien.
        let bytes: &'static [u8] = Vec::leak(std::mem::take(&mut s.input));
        s.network = Network::from_static(bytes).ok().map(Arc::new);
        s.network.is_some() as u32
    })
}

/// Longueur de la réponse, « coup, score, profondeur, positions vues, coups légaux » ligne à ligne ; 0 si la demande est mauvaise.
#[unsafe(no_mangle)]
pub extern "C" fn joue(nodes: u32) -> usize {
    STATE.with_borrow_mut(|s| {
        let request = std::mem::take(&mut s.input);
        s.output = std::str::from_utf8(&request).ok().and_then(|r| answer(r, s.network.clone(), nodes)).unwrap_or_default();
        s.output.len()
    })
}

fn answer(request: &str, network: Option<Arc<Network>>, nodes: u32) -> Option<String> {
    let mut lines = request.lines();
    let start: Position = lines.next()?.parse().ok()?;
    let (mut p, mut moves) = (start, Vec::new());
    for line in lines {
        let m = p.parse_move(line).ok()?;
        moves.push(m);
        p = p.make(m);
    }
    let legal = p.legal_moves();
    if legal.is_empty() {
        return Some("-\n0\n0\n0\n".into());
    }
    let names = legal.iter().map(|&m| p.move_text(m)).collect::<Vec<_>>().join(" ");
    let mut engine = Engine::new(&Options { network, threads: 1, hash_kb: 4096, ..Options::default() }).ok()?;
    engine.set_position(start, &moves);
    let info = engine.go(&Limits::nodes(nodes as u64), |_| {});
    Some(format!("{}\n{}\n{}\n{}\n{names}", p.move_text(info.best()?), info.score, info.depth, info.nodes))
}
