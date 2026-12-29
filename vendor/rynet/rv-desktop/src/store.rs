// Veyra: never read user-controlled paths in the elevated host.
pub fn geo_dir() -> std::path::PathBuf {
    std::env::current_exe()
        .expect("executable")
        .with_file_name("veyra-geo-disabled")
}
