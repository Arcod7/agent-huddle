use std::{fs, io, path::Path};

#[cfg_attr(windows, allow(unused_variables))]
fn mode(o: &mut fs::OpenOptions, mode: u32) -> &mut fs::OpenOptions {
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(o, mode);
    o
}

pub fn dir(p: &Path) -> io::Result<()> {
    let mut b = fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.recursive(true).create(p)
}

pub fn create_new(p: &Path, exec: bool) -> io::Result<fs::File> {
    mode(fs::OpenOptions::new().write(true).create_new(true), if exec { 0o700 } else { 0o600 }).open(p)
}

pub fn create(p: &Path) -> io::Result<fs::File> {
    let f = mode(fs::OpenOptions::new().write(true).create(true).truncate(true), 0o600).open(p)?;
    close(p)?;
    Ok(f)
}

#[cfg_attr(windows, allow(unused_variables))]
pub fn close(p: &Path) -> io::Result<()> {
    #[cfg(unix)]
    fs::set_permissions(p, std::os::unix::fs::PermissionsExt::from_mode(0o600))?;
    Ok(())
}
