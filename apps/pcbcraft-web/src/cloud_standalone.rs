//! Compile-time guard for standalone browser builds without cloud.

#[cfg(test)]
mod tests {
    #[test]
    fn the_default_build_has_no_cloud_feature() {
        assert!(
            !cfg!(feature = "cloud-web"),
            "standalone CI builds must not enable cloud-web"
        );
    }
}
