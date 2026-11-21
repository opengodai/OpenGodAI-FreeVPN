//! Platform regression checks for narrowly backported third-party fixes.
#[cfg(test)]
extern crate proc_macro;
#[cfg(test)]
#[path = "../../../third_party/rust/glib-macros-0.18.5/src/diagnostics.rs"]
mod diagnostics;
#[cfg(all(test, target_os = "linux"))]
mod tests {
    use glib::variant::ToVariant;

    #[test]
    #[ignore = "Requires an isolated unlocked Secret Service seeded by the previous backend"]
    fn secret_service_reads_existing_credentials() {
        assert_eq!(
            std::env::var("OPENGODAI_KEYRING_FIXTURE").as_deref(),
            Ok("isolated")
        );
        let entry =
            keyring::Entry::new("ai.opengod.freevpn.audit-fixture", "migration-fixture").unwrap();
        assert_eq!(entry.get_secret().unwrap(), b"synthetic-existing-secret");
        entry.set_secret(b"synthetic-updated-secret").unwrap();
        assert_eq!(entry.get_secret().unwrap(), b"synthetic-updated-secret");
    }

    #[test]
    fn variant_string_iterators_remain_valid_with_optimizations() {
        let value = ["first", "第二", "", "fourth", "last"].to_variant();
        for _ in 0..1000 {
            let mut iter = value.array_iter_str().unwrap();
            assert_eq!(iter.next(), Some("first"));
            assert_eq!(iter.next_back(), Some("last"));
            assert_eq!(iter.nth(1), Some(""));
            assert_eq!(iter.nth_back(0), Some("fourth"));
            assert_eq!(iter.next(), None);
            assert_eq!(value.array_iter_str().unwrap().last(), Some("last"));
            assert_eq!(
                value.array_iter_str().unwrap().collect::<Vec<_>>(),
                ["first", "第二", "", "fourth", "last"]
            );
        }
    }
}
