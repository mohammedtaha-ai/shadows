//! One job: whether a path is a test, by where the common test layouts put one.

pub(crate) struct TestFile;

impl TestFile {
    /// `path`, with `/`: a file in a folder that holds tests, or one named as a test is.
    pub(crate) fn is(path: &str) -> bool {
        let mut parts: Vec<&str> = path.split('/').collect();
        let Some(file) = parts.pop() else {
            return false;
        };
        let folder = |part: &&str| {
            matches!(
                *part,
                "test"
                    | "tests"
                    | "__tests__"
                    | "__snapshots__"
                    | "e2e"
                    | "integration_test"
                    | "androidTest"
            ) || part.ends_with(".Tests")
                || part.ends_with(".Test")
        };
        parts.iter().any(folder) || Self::named_as_one(file)
    }

    fn named_as_one(file: &str) -> bool {
        // `cart.test.ts`: the stem ends at the first dot, the marks stand between it and the
        // extension.
        let Some((name, extension)) = file.rsplit_once('.') else {
            return false;
        };
        let (stem, marks) = name.split_once('.').unwrap_or((name, ""));
        if marks
            .split('.')
            .any(|mark| matches!(mark, "test" | "spec" | "cy"))
        {
            return true;
        }
        match extension {
            "py" => stem == "conftest" || stem.starts_with("test_") || stem.ends_with("_test"),
            "go" | "dart" | "exs" | "cc" | "cpp" => stem.ends_with("_test"),
            "rb" => stem.ends_with("_spec") || stem.ends_with("_test"),
            "rs" => stem == "tests" || stem.ends_with("_test") || stem.ends_with("_tests"),
            "php" | "java" | "kt" | "cs" | "swift" | "scala" => {
                stem.ends_with("Test") || stem.ends_with("Tests")
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::TestFile;

    #[test]
    fn tests_are_known_by_the_common_layouts() {
        for path in [
            "crates/shop/tests/cart.rs",
            "crates/shop/src/cart/tests.rs",
            "web/src/cart.test.tsx",
            "web/src/__snapshots__/cart.test.tsx.snap",
            "web/e2e/checkout.ts",
            "app/test_cart.py",
            "app/conftest.py",
            "cart/cart_test.go",
            "test/widget_test.dart",
            "tests/Feature/CartTest.php",
            "src/test/java/shop/CartTest.java",
            "Shop.Tests/Cart.cs",
            "spec/models/cart_spec.rb",
        ] {
            assert!(TestFile::is(path), "{path}");
        }
    }

    #[test]
    fn code_whose_name_only_resembles_a_test_is_not_one() {
        for path in [
            "src/latest.rs",
            "src/contest.py",
            "src/Contest.java",
            "docs/specs/cart.md",
            "src/testing.ts",
            "src/attestation/mod.rs",
            "Makefile",
        ] {
            assert!(!TestFile::is(path), "{path}");
        }
    }
}
