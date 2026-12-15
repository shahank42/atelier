//! Atelier on Android: the same app as the desktop build, started by rune's Android host.

#![forbid(unsafe_code)]

pub fn start() {
    rune::App::new(atelier_desktop::spec()).run();
}

rune::android_main!(start);
