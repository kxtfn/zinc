pub fn scale(levels: &[u8], target: u8) -> Vec<u8> {
    let max = levels.iter().copied().max().unwrap_or(0) as u16;
    let t = target.min(100) as u16;
    levels
        .iter()
        .map(|&v| (v as u16 * t + max / 2).checked_div(max).unwrap_or(t) as u8)
        .collect()
}
#[test]
fn mix() {
    assert_eq!(scale(&[80, 20], 60), [60, 15]);
    assert_eq!(scale(&[0, 0], 120), [100, 100]);
    assert!(scale(&[], 30).is_empty());
    assert_eq!(scale(&[1, 2], 1), [1, 1]);
}
#[test]
fn bounds() {
    for m in 1..=100 {
        for t in 0..=100 {
            let a = scale(&[0, m / 2, m], t);
            assert_eq!(a[2], t);
            assert!(a.is_sorted());
            assert_eq!(a[0], 0);
        }
    }
}
