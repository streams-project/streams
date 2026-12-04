//! `ProfileScope` cannot be constructed outside `server-accounts/src/door.rs`.

#[test]
fn profile_scope_cannot_be_built_outside_the_door() {
    let cases = trybuild::TestCases::new();
    cases.compile_fail("tests/compile_fail/*.rs");
}
