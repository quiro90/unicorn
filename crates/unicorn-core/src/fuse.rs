//! Reciprocal Rank Fusion (RRF): fusiona listas ordenadas por distintas señales (léxica,
//! semántica, fuentes web) sin comparar sus puntajes.

/// Constante de RRF: amortigua el peso de los primeros puestos (valor estándar de la literatura).
const RRF_K: f32 = 60.0;

/// Ordena `order` (índices de `scores`) de mayor a menor puntaje; empate: el índice menor.
pub fn sort_by_score(order: &mut [usize], scores: &[f32]) {
    order.sort_by(|&a, &b| scores[b].total_cmp(&scores[a]).then(a.cmp(&b)));
}

/// Una señal ordenada: ids de mejor a peor y su peso en la fusión.
pub struct Signal {
    pub ranking: Vec<usize>,
    pub weight: f32,
}

/// RRF: cada señal aporta `peso / (K + puesto)` a los ids que ordena.
pub fn rrf(n: usize, signals: &[Signal]) -> Vec<f32> {
    let mut fused = vec![0.0f32; n];
    for signal in signals {
        for (place, &id) in signal.ranking.iter().enumerate() {
            fused[id] += signal.weight / (RRF_K + place as f32 + 1.0);
        }
    }
    fused
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rrf_rewards_agreement_between_signals() {
        let signals = [
            Signal {
                ranking: vec![0, 1, 2],
                weight: 1.0,
            },
            Signal {
                ranking: vec![2, 1],
                weight: 1.0,
            },
        ];
        let fused = rrf(3, &signals);
        // el 1 es 2º en ambas; el 2 es 3º y 1º; el 0 solo está en una
        assert!(fused[1] > fused[0]);
        assert!(fused[2] > fused[1]);
    }

    #[test]
    fn rrf_weights_scale_each_signal() {
        let fused = rrf(
            2,
            &[
                Signal {
                    ranking: vec![0],
                    weight: 1.0,
                },
                Signal {
                    ranking: vec![1],
                    weight: 0.5,
                },
            ],
        );
        assert!(fused[0] > fused[1]);
    }
}
