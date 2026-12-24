//! Runs of numbers, eight at a time.

use wide::f32x8;

/// Numbers worked on together.
pub const LANES: usize = 8;

/// The run that begins at `i`, with zeros beyond the end.
#[inline(always)]
pub fn load(s: &[f32], i: usize) -> f32x8 {
    if let Some(run) = s.get(i..i + LANES) {
        return f32x8::from_array(run.try_into().expect("eight lanes"));
    }
    let mut run = [0.0; LANES];
    run[..s.len() - i].copy_from_slice(&s[i..]);
    f32x8::from_array(run)
}

/// The same back, as far as there is room.
#[inline(always)]
pub fn store(s: &mut [f32], i: usize, w: f32x8) {
    if let Some(run) = s.get_mut(i..i + LANES) {
        run.copy_from_slice(w.as_array());
    } else {
        let rest = s.len() - i;
        s[i..].copy_from_slice(&w.as_array()[..rest]);
    }
}
