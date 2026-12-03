#[uniffi::export]
fn toast_duration_seconds(message: String, has_action: bool) -> f64 {
    jayjay_core::toast::duration_seconds(&message, has_action)
}
