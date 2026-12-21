//! Q and bandwidth of an EQ band (#165): ReaEQ takes the width in octaves. Pure functions.

use anyhow::{bail, Result};

/// The width in octaves of a band with this Q.
pub fn bandwidth_of_q(q: f64) -> Result<f64> {
    if !(q.is_finite() && q > 0.0) {
        bail!("q must be greater than 0");
    }
    Ok(2.0 / std::f64::consts::LN_2 * (1.0 / (2.0 * q)).asinh())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn q_becomes_a_width_in_octaves() {
        // The usual table: Q 1.414 is one octave, Q 0.667 two.
        assert!((bandwidth_of_q(std::f64::consts::SQRT_2).unwrap() - 1.0).abs() < 1e-3);
        assert!((bandwidth_of_q(2.0 / 3.0).unwrap() - 2.0).abs() < 1e-3);
        assert!(bandwidth_of_q(0.0).is_err());
    }
}
