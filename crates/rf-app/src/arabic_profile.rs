// Called before either binary starts worker threads. A marker travels with the portable copy.
pub fn init() -> std::io::Result<()> {
    let exe = std::env::current_exe()?;
    let Some(dir) = exe.parent() else { return Ok(()) };
    let defaults = dir.join("Arabic-defaults.toml");
    if !defaults.try_exists()? { return Ok(()); }
    let profile = std::env::var_os("RUSTYFILES_CONFIG_DIR")
        .filter(|s| !s.is_empty()).map(std::path::PathBuf::from)
        .unwrap_or_else(|| dir.join("ArabicProfile"));
    std::fs::create_dir_all(&profile)?;
    let settings = profile.join("settings.toml");
    if !settings.try_exists()? {
        let data = std::fs::read(defaults)?;
        match std::fs::File::create_new(settings) {
            Ok(mut f) => std::io::Write::write_all(&mut f, &data)?,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(e) => return Err(e),
        }
    }
    // SAFETY: single-threaded startup, before GPUI or any worker has been started.
    unsafe {
        std::env::set_var("RUSTYFILES_AR_STANDALONE", "1");
        std::env::set_var("RUSTYFILES_CONFIG_DIR", profile);
        // Let normal launches forward to the existing window. Keep QA overrides intact.
    }
    Ok(())
}
