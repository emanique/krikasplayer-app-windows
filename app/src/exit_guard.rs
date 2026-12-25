//! Makes sure the process ends once its work is saved.

use std::time::Duration;

/// Time a normal end has after the server and the database are closed.
const EXIT_GRACE: Duration = Duration::from_secs(5);

/// Ends the process if it is still here after [`EXIT_GRACE`]. Call it when everything is saved.
///
/// After that point only native threads (libtorrent, libmpv, the graphics driver) and blocking
/// tasks remain, and one that never returns would keep a process without a window. That process
/// holds the single-instance lock, so the app would not open again, and blocks the installer.
pub fn arm(exit_code: i32) {
    let guard = std::thread::Builder::new()
        .name("exit-guard".to_owned())
        .spawn(move || {
            std::thread::sleep(EXIT_GRACE);
            tracing::warn!("the process did not end by itself; ending it");
            // The log writer runs on its own thread.
            std::thread::sleep(Duration::from_millis(200));
            end_process(exit_code);
        });
    if let Err(error) = guard {
        tracing::warn!(%error, "failed to start the exit guard");
    }
}

/// Unlike `std::process::exit`, runs no destructors of native libraries, which may be what hangs.
#[cfg(windows)]
fn end_process(exit_code: i32) {
    use windows_sys::Win32::System::Threading::{GetCurrentProcess, TerminateProcess};
    // SAFETY: the pseudo handle of the current process is always valid.
    unsafe { TerminateProcess(GetCurrentProcess(), exit_code as u32) };
}

#[cfg(not(windows))]
fn end_process(exit_code: i32) {
    std::process::exit(exit_code);
}
