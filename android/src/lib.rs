#[cfg(target_os = "android")]
use android_activity::AndroidApp;

#[cfg(target_os = "android")]
#[unsafe(no_mangle)]
pub extern "C" fn android_main(app: AndroidApp) {
    use android_activity::PollEvent;
    let mut running = true;
    while running {
        app.poll_events(Some(std::time::Duration::from_millis(16)), |event| {
            if let PollEvent::Main(android_activity::MainEvent::Destroy) = event {
                running = false;
            }
        });
    }
}

#[must_use]
pub fn android_crate_ready() -> bool {
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn android_crate_compiles_on_host() {
        assert!(android_crate_ready());
    }
}
