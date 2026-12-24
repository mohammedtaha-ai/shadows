//! One job: opening an address in the person's own browser.
use std::io;

/// The caller has checked the address: this hands it to the system as it is.
pub fn open(url: &url::Url) -> io::Result<()> {
    #[cfg(windows)]
    {
        let wide = |text: &str| -> Vec<u16> { text.encode_utf16().chain(Some(0)).collect() };
        let (verb, target) = (wide("open"), wide(url.as_str()));
        // SAFETY: both UTF-16 strings are terminated and remain alive through this call.
        let result = unsafe {
            windows_sys::Win32::UI::Shell::ShellExecuteW(
                std::ptr::null_mut(),
                verb.as_ptr(),
                target.as_ptr(),
                std::ptr::null(),
                std::ptr::null(),
                1,
            )
        };
        if result as isize <= 32 {
            return Err(io::Error::other("system browser launch failed"));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let program = if cfg!(target_os = "macos") {
            "/usr/bin/open"
        } else {
            "xdg-open"
        };
        let mut child = std::process::Command::new(program)
            .arg(url.as_str())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .spawn()?;
        std::thread::spawn(move || child.wait());
        Ok(())
    }
}
