//! Importancia general de cada bloque (TextRank sobre los vectores) y parecido entre bloques.

/// Amortiguación de TextRank (la de PageRank).
const DAMPING: f32 = 0.85;
/// Vueltas de la iteración: con ~200 bloques converge antes de 20.
const ROUNDS: usize = 20;

/// Coseno entre dos vectores de norma 1.
pub(super) fn cosine(a: &[f32], b: &[f32]) -> f32 {
    a.iter().zip(b).map(|(x, y)| x * y).sum()
}

/// TextRank: un bloque es central si se parece a muchos bloques que a su vez son centrales.
/// Sin vector (no se pudo medir), 0. El resultado va de 0 a 1 (el más central).
pub(super) fn textrank(vectors: &[Option<Vec<f32>>]) -> Vec<f32> {
    let n = vectors.len();
    let mut weights = vec![vec![0.0f32; n]; n];
    for i in 0..n {
        for j in (i + 1)..n {
            if let (Some(a), Some(b)) = (&vectors[i], &vectors[j]) {
                let w = cosine(a, b).max(0.0);
                weights[i][j] = w;
                weights[j][i] = w;
            }
        }
    }
    let out_sum: Vec<f32> = weights.iter().map(|row| row.iter().sum()).collect();
    let mut rank = vec![1.0f32; n];
    for _ in 0..ROUNDS {
        let next: Vec<f32> = (0..n)
            .map(|i| {
                let incoming: f32 = (0..n)
                    .filter(|&j| out_sum[j] > 0.0)
                    .map(|j| weights[j][i] / out_sum[j] * rank[j])
                    .sum();
                (1.0 - DAMPING) + DAMPING * incoming
            })
            .collect();
        rank = next;
    }
    let best = rank.iter().copied().fold(0.0f32, f32::max);
    rank.iter()
        .zip(vectors)
        .map(|(r, v)| {
            if v.is_some() && best > 0.0 {
                r / best
            } else {
                0.0
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_block_most_like_the_rest_is_the_most_central() {
        let unit = |a: f32| Some(vec![a.cos(), a.sin()]);
        // tres bloques del mismo tema (ángulos cercanos) y uno aparte
        let rank = textrank(&[unit(0.0), unit(0.1), unit(0.2), unit(1.5), None]);
        assert!(rank[..3].contains(&1.0));
        assert!(rank[3] < rank[0].min(rank[1]).min(rank[2]));
        assert_eq!(rank[4], 0.0);
    }
}
