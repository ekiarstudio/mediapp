// Fixture for the spec check. Never compiled: only read as text.

/// A lifetime, a char brace and a raw string must not confuse the reader.
pub fn label<'a>(name: &'a str) -> String {
    let open = '{';
    let raw = r#"#[test] fn s001_r17_in_a_raw_string() {}"#;
    format!("{open}{name}{raw}")
}

#[tokio::test]
#[serial_test::serial]
async fn s001_r14_stacked_attributes() {
    assert!(true);
}

#[test]
#[ignore = "slow"]
fn s001_r15_ignored() {}

// #[test]
// fn s001_r17_in_a_line_comment() {}

/* #[test]
   fn s001_r17_in_a_block_comment() {} /* nested */ */

const NOTE: &str = "#[test] fn s001_r17_in_a_string() {}";

#[cfg(target_os = "windows")]
#[test]
fn s001_r18_only_on_windows() {}

#[test]
fn s001_r19_returns_early_on_other_systems() {
    if !cfg!(windows) {
        return;
    }
    assert!(true);
}

#[cfg(target_os = "windows")]
mod windows_only {
    #[test]
    fn s001_r22_in_a_windows_only_module() {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn s001_r23_in_the_test_module() {
        assert_eq!(label("x").is_empty(), false);
    }
}

#[cfg(target_os = "macos")]
mod mac;

#[cfg(feature = "extra")]
#[path = "elsewhere/other.rs"]
mod other;

macro_rules! generate {
    () => {
        #[test]
        fn s001_r39_in_a_macro() {}
    };
}

fn helper() {
    #[test]
    fn s001_r39_inside_a_fn() {}
}

struct Thing;

impl Thing {
    #[test]
    fn s001_r39_inside_impl() {}
}

const C_TEXT: &core::ffi::CStr = cr#"a"b"#;

#[test]
fn s001_r40_after_a_raw_c_string() {}

#[test]
fn r#s001_r41_raw_identifier() {}

#[cfg(any(test, doc))]
mod any_test {
    #[test]
    fn s001_r42_any_test() {}
}

#[test]
#[cfg_attr(windows, ignore)]
fn s001_r43_ignored_on_windows() {}
