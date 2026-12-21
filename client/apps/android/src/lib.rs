//! Atelier on Android: the same app as the desktop build, started by rune's Android host.

#![forbid(unsafe_code)]

pub fn start() {
    atelier_desktop::app().run();
}

rune::android_main!(start);
