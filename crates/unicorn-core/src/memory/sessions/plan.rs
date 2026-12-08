//! El orden de una tanda: de qué historiales y cuántos bloques de cada uno. Los recientes van
//! primero porque es lo que se retoma; los atrasados tienen una reserva porque los agentes borran
//! sus historiales (Claude Code y Gemini CLI a los 30 días por defecto).

/// Un historial tocado en este lapso es reciente (hoy y ayer). Lo demás es atraso y va del más
/// viejo.
const RECENT: u64 = 48 * 60 * 60;

/// Orden de una tanda: `(índice del historial, bloques a tomar)`. `shape` trae, por historial,
/// su fecha y cuántos bloques listos tiene. Los recientes, del más nuevo, usan hasta tres cuartos
/// del cupo; los atrasados, del más viejo, tienen reservado el resto; lo que un grupo no usa
/// pasa al otro.
pub(super) fn plan(shape: &[(u64, usize)], now: u64, max_blocks: usize) -> Vec<(usize, usize)> {
    let (mut recent, mut backlog): (Vec<usize>, Vec<usize>) =
        (0..shape.len()).partition(|&i| now.saturating_sub(shape[i].0) < RECENT);
    recent.sort_by_key(|&i| std::cmp::Reverse(shape[i].0));
    backlog.sort_by_key(|&i| shape[i].0);
    let total = |group: &[usize]| group.iter().map(|&i| shape[i].1).sum::<usize>();
    let reserve = (max_blocks / 4).max(1).min(max_blocks);
    let recent_first = total(&recent).min(max_blocks - reserve);
    let backlog_quota = total(&backlog).min(max_blocks - recent_first);
    let recent_extra = max_blocks - recent_first - backlog_quota;

    let mut left: Vec<usize> = shape.iter().map(|s| s.1).collect();
    let mut out = Vec::new();
    take(&recent, recent_first, &mut left, &mut out);
    take(&backlog, backlog_quota, &mut left, &mut out);
    take(&recent, recent_extra, &mut left, &mut out);
    out
}

/// Toma hasta `n` bloques de `group`, en su orden, de lo que le queda a cada historial.
fn take(group: &[usize], mut n: usize, left: &mut [usize], out: &mut Vec<(usize, usize)>) {
    for &i in group {
        if n == 0 {
            return;
        }
        let k = left[i].min(n);
        if k > 0 {
            out.push((i, k));
            left[i] -= k;
            n -= k;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plan con `recent` historiales recientes y `old` atrasados, cada uno con `blocks` bloques.
    /// Los recientes van de `now` hacia atrás y los atrasados desde hace 10 días.
    fn plan_of(recent: &[usize], old: &[usize], max: usize) -> (Vec<(usize, usize)>, usize) {
        let now = 1_000_000_000;
        let mut shape: Vec<(u64, usize)> = recent
            .iter()
            .enumerate()
            .map(|(k, &b)| (now - k as u64 * 60, b))
            .collect();
        shape.extend(
            old.iter()
                .enumerate()
                .map(|(k, &b)| (now - 10 * 86_400 - k as u64 * 60, b)),
        );
        (plan(&shape, now, max), recent.len())
    }

    /// Bloques del plan que van a recientes y a atrasados.
    fn split(order: &[(usize, usize)], recents: usize) -> (usize, usize) {
        order.iter().fold(
            (0, 0),
            |(r, o), &(i, k)| {
                if i < recents { (r + k, o) } else { (r, o + k) }
            },
        )
    }

    #[test]
    fn recent_first_with_a_reserve_for_the_backlog() {
        let (order, n) = plan_of(&[10, 10, 10], &[10, 10, 10], 20);
        assert_eq!(split(&order, n), (15, 5));
        // recientes del más nuevo (índice 0); atrasados del más viejo (el último)
        assert_eq!(order[0], (0, 10));
        assert_eq!(order.last(), Some(&(5, 5)));
    }

    #[test]
    fn a_group_alone_or_short_leaves_its_quota_to_the_other() {
        assert_eq!(split(&plan_of(&[40], &[], 20).0, 1), (20, 0));
        let (only_old, _) = plan_of(&[], &[20, 20], 20);
        assert_eq!(only_old, vec![(1, 20)]);
        assert_eq!(split(&plan_of(&[3], &[40], 20).0, 1), (3, 17));
        let (order, n) = plan_of(&[30], &[2], 20);
        assert_eq!(split(&order, n), (18, 2));
        // el reciente vuelve al final y sigue donde quedó
        assert_eq!(order, vec![(0, 15), (1, 2), (0, 3)]);
    }

    #[test]
    fn with_a_single_block_the_backlog_goes_first() {
        assert_eq!(plan_of(&[5], &[5], 1).0, vec![(1, 1)]);
        assert_eq!(plan_of(&[5], &[], 1).0, vec![(0, 1)]);
    }
}
