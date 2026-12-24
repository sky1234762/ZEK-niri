// Normalized AdwEasing curves for the GTK4 renderer.
pub fn ease_out_cubic(t: f64) -> f64 {
    1.0 - (1.0 - t).powi(3)
}
