use std::io;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle, RawHandle};
use std::process::Child;
use std::ptr;

pub(super) const CREATE_SUSPENDED: u32 = 0x0000_0004;
const SNAPSHOT_THREADS: u32 = 0x0000_0004;
const THREAD_SUSPEND_RESUME: u32 = 0x0002;
const NOT_RESUMED: u32 = u32::MAX;
const INVALID_HANDLE: RawHandle = ptr::without_provenance_mut(usize::MAX);
const NO_THREAD: &str = "the main thread of Tailscale was not found";

#[repr(C)]
#[derive(Default)]
struct ThreadEntry {
    size: u32,
    usage: u32,
    thread: u32,
    owner: u32,
    base_priority: i32,
    delta_priority: i32,
    flags: u32,
}

#[link(name = "kernel32")]
unsafe extern "system" {
    fn CreateToolhelp32Snapshot(flags: u32, process: u32) -> RawHandle;
    fn Thread32First(snapshot: RawHandle, entry: *mut ThreadEntry) -> i32;
    fn Thread32Next(snapshot: RawHandle, entry: *mut ThreadEntry) -> i32;
    fn OpenThread(access: u32, inherited: i32, thread: u32) -> RawHandle;
    fn ResumeThread(thread: RawHandle) -> u32;
}

fn threads_of(process: u32) -> io::Result<Vec<u32>> {
    // SAFETY: the call takes its flags by value and keeps no pointer.
    let snapshot = unsafe { CreateToolhelp32Snapshot(SNAPSHOT_THREADS, 0) };
    if snapshot == INVALID_HANDLE {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just created, is valid and has no other owner.
    let snapshot = unsafe { OwnedHandle::from_raw_handle(snapshot) };
    let mut entry = ThreadEntry {
        size: u32::try_from(size_of::<ThreadEntry>()).map_err(io::Error::other)?,
        ..ThreadEntry::default()
    };
    let mut threads = Vec::new();
    // SAFETY: the snapshot is open and `entry` is a valid entry holding its own size.
    let mut found = unsafe { Thread32First(snapshot.as_raw_handle(), &raw mut entry) };
    while found != 0 {
        if entry.owner == process {
            threads.push(entry.thread);
        }
        // SAFETY: the snapshot is open and `entry` is a valid entry holding its own size.
        found = unsafe { Thread32Next(snapshot.as_raw_handle(), &raw mut entry) };
    }
    Ok(threads)
}

fn resume_thread(thread: u32) -> io::Result<()> {
    // SAFETY: the call takes its arguments by value and keeps no pointer.
    let handle = unsafe { OpenThread(THREAD_SUSPEND_RESUME, 0, thread) };
    if handle.is_null() {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: the handle was just opened, is not null and has no other owner.
    let handle = unsafe { OwnedHandle::from_raw_handle(handle) };
    // SAFETY: the handle is open, may resume the thread and is borrowed for the whole call.
    if unsafe { ResumeThread(handle.as_raw_handle()) } == NOT_RESUMED {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

pub(super) fn resume(child: &Child) -> io::Result<()> {
    let threads = threads_of(child.id())?;
    if threads.is_empty() {
        return Err(io::Error::other(NO_THREAD));
    }
    threads.into_iter().try_for_each(resume_thread)
}
