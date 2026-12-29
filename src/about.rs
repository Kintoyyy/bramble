//! What the About page says. The license and the notices of others have to go wherever the
//! program goes, so they are inside it.

pub const NAME: &str = concat!("Bramble ", env!("CARGO_PKG_VERSION"));
pub const WEBSITE: &str = env!("CARGO_PKG_REPOSITORY");
pub const SUMMARY: &str = "Touch keyboard and trackpad for Windows 11 tablets\nMade by Kintoyyy\nFree and open source under the MIT License";
pub const LICENSE: &str = include_str!("../LICENSE");
pub const CREDITS: &str = include_str!("../THIRD-PARTY.txt");

/// Letters per line in the texts above; the page is laid out for this many.
pub const LINE: usize = 78;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn everyone_is_named_and_every_line_fits() {
        assert!(LICENSE.starts_with("MIT License") && LICENSE.contains("Kintoyyy"));
        for part in ["windows-rs", "Rust standard library", "mingw-w64", "LLVM libunwind", "Unicode, Inc", "hashbrown", "Sun Microsystems"] {
            assert!(CREDITS.contains(part), "{part}");
        }
        // Everything Cargo builds in comes from one project; anything new has to be added.
        for package in include_str!("../Cargo.lock").lines().filter_map(|l| l.strip_prefix("name = ")) {
            let package = package.trim_matches('"');
            let only_while_building = ["proc-macro2", "quote", "syn", "unicode-ident"].contains(&package);
            assert!(only_while_building || package == "bramble" || package.starts_with("windows"), "{package} is not in the credits");
        }
        for line in LICENSE.lines().chain(CREDITS.lines()) {
            assert!(line.chars().count() <= LINE, "{line}");
        }
    }
}
