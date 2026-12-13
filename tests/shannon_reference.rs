//! Reference: wetSpring diversity doctest — uniform 4-class Shannon == ln(4).
fn shannon(counts: &[f64]) -> f64 {
    let n: f64 = counts.iter().sum();
    if n <= 0.0 {
        return 0.0;
    }
    let mut h = 0.0;
    for &c in counts {
        if c <= 0.0 {
            continue;
        }
        let p = c / n;
        h -= p * p.ln();
    }
    h
}

#[test]
fn uniform_four_equals_ln4() {
    let h = shannon(&[25.0, 25.0, 25.0, 25.0]);
    assert!((h - 4.0_f64.ln()).abs() < 1e-12);
}
