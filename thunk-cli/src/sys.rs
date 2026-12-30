use anyhow::Result;

pub use thunk_core::{Subsystem, TargetArch as Arch, TargetOs as OS};

pub fn get_default_arch() -> Result<Arch> {
    get_default_arch_from_rustup()
}

fn get_default_arch_from_rustup() -> Result<Arch> {
    let rustup_show = std::process::Command::new("rustup").arg("show").output()?;
    let output = String::from_utf8(rustup_show.stdout)?;
    let first: Vec<&str> = output
        .lines()
        .next()
        .ok_or_else(|| anyhow::anyhow!("Thunk is outdated"))?
        .split(':')
        .map(|x| x.trim())
        .collect();

    let host = first
        .get(1)
        .ok_or_else(|| anyhow::anyhow!("Thunk is outdated"))?;
    Arch::from_rust_target(host).map_err(|e| anyhow::anyhow!("{e}"))
}

pub fn get_arch_from_args<I, S>(args: I) -> Result<Arch>
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    let mut host: Option<String> = None;
    let mut has_target = false;
    for arg in args {
        if arg.as_ref().starts_with("--target") {
            if arg.as_ref().contains('=') {
                let target: Vec<&str> = arg.as_ref().split('=').collect();
                let target = target.get(1);
                host = target.map(|x| x.to_string());
                break;
            } else {
                has_target = true;
                continue;
            }
        }
        if has_target {
            host = Some(arg.as_ref().to_owned());
            break;
        }
    }

    let host = host.ok_or_else(|| anyhow::anyhow!("Do not know arch"))?;
    Arch::from_rust_target(&host).map_err(|e| anyhow::anyhow!("{e}"))
}

pub fn get_is_lib_from_args<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    for arg in args {
        if arg.as_ref() == "--lib" {
            return true;
        }
    }
    false
}

pub fn get_has_target_dir_from_args<I, S>(args: I) -> bool
where
    I: IntoIterator<Item = S>,
    S: AsRef<str>,
{
    args.into_iter().any(|arg| {
        let s = arg.as_ref();
        s == "--target-dir" || s.starts_with("--target-dir=")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_get_arch_from_args() {
        let args = vec!["--target", "i686-pc-windows-msvc"];
        let result = get_arch_from_args(&args).unwrap();
        assert_eq!(Arch::Win32, result);

        let args = vec!["--target=i686-pc-windows-msvc"];
        let result = get_arch_from_args(&args).unwrap();
        assert_eq!(Arch::Win32, result);
    }

    #[test]
    fn test_get_arch_from_wrong_args() {
        let args: Vec<&str> = vec![];
        assert!(get_arch_from_args(&args).is_err());

        let args = vec!["target", "i686-pc-windows-msvc"];
        assert!(get_arch_from_args(&args).is_err());
    }

    #[test]
    fn test_get_is_lib_from_args() {
        let args: Vec<&str> = vec!["--lib"];
        assert!(get_is_lib_from_args(&args));

        let args = vec![""];
        assert!(!get_is_lib_from_args(&args));
    }

    #[test]
    fn test_get_has_target_dir_from_args() {
        assert!(get_has_target_dir_from_args(["--target-dir", "out"]));
        assert!(get_has_target_dir_from_args(["--target-dir=out"]));
        assert!(!get_has_target_dir_from_args(["--release"]));
    }
}
