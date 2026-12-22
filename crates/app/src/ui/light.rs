//! How the steps light up with the beat.

use runpukone_core::HeardHit;

/// How brightly a step is lit, from 0 to 1: at its brightest when its hit is
/// heard, and fading from there.
///
/// A step that is hit again and again in quick succession, such as by a ratchet
/// or on a very short track, would flicker. So the more often it is hit, the
/// less its light falls in between.
pub fn brightness(hit: HeardHit, sample_rate: f64) -> f32 {
    /// How long the light takes to fade out, in seconds.
    const FADE: f64 = 0.35;
    /// Light that comes and goes at most three times a second doesn't disturb.
    const CALM: f64 = 1.0 / 3.0;
    let fade = |since: f64| (1.0 - since / FADE).max(0.0).powi(2);
    let since = hit.since as f64 / sample_rate;
    let kept = hit.gap.map_or(0.0, |gap| {
        let gap = gap as f64 / sample_rate;
        // Until the next hit is due. From then on it fades as well.
        (1.0 - (gap / CALM).powi(2)).max(0.0) * fade((since - gap).max(0.0))
    });
    fade(since).max(kept) as f32
}
