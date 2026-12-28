use std::ffi::c_void;
use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle, RawHandle};
use std::process::Child;
use std::ptr;

const KILLED: u32 = 1;

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateJobObjectW(attributes: *const c_void, name: *const u16) -> RawHandle;
    fn AssignProcessToJobObject(job: RawHandle, process: RawHandle) -> i32;
    fn TerminateJobObject(job: RawHandle, exit_code: u32) -> i32;
}

pub(super) struct Job(OwnedHandle);

impl Job {
    pub(super) fn holding(child: &Child) -> io::Result<Self> {
        // SAFETY: null attributes and a null name are what an unnamed job with default security
        // takes.
        let job = unsafe { CreateJobObjectW(ptr::null(), ptr::null()) };
        if job.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: the handle was just created, is not null and has no other owner.
        let job = Self(unsafe { OwnedHandle::from_raw_handle(job) });
        // SAFETY: both handles are open and borrowed from their owners for the whole call.
        super::checked(unsafe {
            AssignProcessToJobObject(job.0.as_raw_handle(), child.as_raw_handle())
        })?;
        Ok(job)
    }

    pub(super) fn end(&self) -> io::Result<()> {
        // SAFETY: the handle is open and borrowed from its owner for the whole call.
        super::checked(unsafe { TerminateJobObject(self.0.as_raw_handle(), KILLED) })
    }
}
