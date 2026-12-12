use std::process::exit;

pub fn crash<S: AsRef<str>>(a: S, b: i32) -> ! {
    log::error!("{}", a.as_ref());
    // In tests, panic instead of exiting so failure paths can be tested.
    if cfg!(test) {
        panic!("crash({}): {}", b, a.as_ref());
    }
    exit(b);
}
