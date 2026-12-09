//! Ensures only one copy of the program runs.
//!
//! Two copies would install two sets of input hooks and judge every click twice.

use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, GetLastError, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::core::HSTRING;

/// Proof that this is the only running instance. Dropping it lets another start.
#[derive(Debug)]
pub struct SingleInstance {
    mutex: HANDLE,
}

// SAFETY: the handle is an opaque identifier owned by this value and only
// closed once, in `drop`.
unsafe impl Send for SingleInstance {}
// SAFETY: as above; nothing is done with the handle through a shared reference.
unsafe impl Sync for SingleInstance {}

impl SingleInstance {
    /// Claims the instance named `name`. Returns `None` if another process
    /// holds it already, or if Windows refuses to create the lock.
    #[must_use]
    pub fn acquire(name: &str) -> Option<Self> {
        let name = HSTRING::from(name);
        // SAFETY: `name` is a valid null-terminated wide string that outlives
        // the call, and no security attributes are passed.
        let mutex = unsafe { CreateMutexW(None, false, &name) }.ok()?;
        // SAFETY: no requirements. CreateMutexW succeeds with this error code
        // when the named mutex existed before the call.
        if unsafe { GetLastError() } == ERROR_ALREADY_EXISTS {
            // SAFETY: `mutex` is a handle this function just received.
            let _ = unsafe { CloseHandle(mutex) };
            return None;
        }

        Some(Self { mutex })
    }
}

impl Drop for SingleInstance {
    fn drop(&mut self) {
        // SAFETY: the handle was returned by CreateMutexW and is closed only here.
        let _ = unsafe { CloseHandle(self.mutex) };
    }
}
