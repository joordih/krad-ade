use std::ffi::c_void;
use std::ptr::NonNull;

use crate::wire::{Layer, TabId};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct SurfaceId(pub u32);

#[derive(Debug)]
pub struct SharedSurface(NonNull<c_void>);

#[cfg(target_os = "macos")]
#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    fn CFRelease(object: *const c_void);
}

#[cfg(target_os = "macos")]
#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    fn IOSurfaceGetID(surface: *const c_void) -> u32;
}

impl SharedSurface {
    #[cfg(target_os = "macos")]
    pub(crate) const fn owning(surface: NonNull<c_void>) -> Self {
        Self(surface)
    }

    #[cfg(target_os = "macos")]
    #[must_use]
    pub fn id(&self) -> SurfaceId {
        // SAFETY: this value keeps the surface alive during the call.
        SurfaceId(unsafe { IOSurfaceGetID(self.0.as_ptr()) })
    }
}

// SAFETY: an `IOSurface` may be used and released from any thread.
unsafe impl Send for SharedSurface {}

impl Drop for SharedSurface {
    fn drop(&mut self) {
        #[cfg(target_os = "macos")]
        // SAFETY: this value owns one reference to a live surface and releases it once.
        unsafe {
            CFRelease(self.0.as_ptr());
        }
    }
}

#[derive(Debug)]
pub struct Frame {
    pub tab: TabId,
    pub layer: Layer,
    pub number: u64,
    pub surface: SharedSurface,
}
