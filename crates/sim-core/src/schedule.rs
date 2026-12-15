//! Spielplan: Hin- und Rückrunde nach der Kreismethode.
use crate::model::ClubId;

/// Liefert je Spieltag die Paarungen `(heim, auswärts)`; 2 * (n-1) Spieltage (bei ungerader n mit Spielfrei).
pub fn round_robin(ids: &[ClubId]) -> Vec<Vec<(ClubId, ClubId)>> {
    let mut t: Vec<Option<ClubId>> = ids.iter().copied().map(Some).collect();
    if t.len() % 2 == 1 {
        t.push(None);
    }
    let n = t.len();
    let mut first_half = Vec::new();
    for r in 0..n - 1 {
        let mut day = Vec::new();
        for i in 0..n / 2 {
            if let (Some(a), Some(b)) = (t[i], t[n - 1 - i]) {
                day.push(if i == 0 && r % 2 == 1 { (b, a) } else { (a, b) });
            }
        }
        first_half.push(day);
        t[1..].rotate_right(1);
    }
    let second_half: Vec<_> = first_half
        .iter()
        .map(|d| d.iter().map(|&(h, a)| (a, h)).collect())
        .collect();
    first_half.into_iter().chain(second_half).collect()
}
