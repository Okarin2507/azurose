// The spike must refuse any AZUROSE_APPDIR that overlaps ~/.azurose (house rule 5).
#[test]
fn refuses_home_and_missing() {
    let home = std::env::var("HOME").unwrap();
    // SAFETY: single-threaded test; nothing else reads the environment concurrently.
    unsafe { std::env::set_var("AZUROSE_APPDIR", &home) };
    let err = rust_lib_azurose_spike::api::player::init_spike().err().expect("must refuse $HOME");
    eprintln!("$HOME -> {err}");
    unsafe { std::env::remove_var("AZUROSE_APPDIR") };
    let err = rust_lib_azurose_spike::api::player::init_spike().err().expect("must refuse unset");
    eprintln!("unset -> {err}");
}
