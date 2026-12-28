use std::ffi::c_void;
use std::io;
use std::ptr;

const USE_SYSTEM_PREFERRED_RNG: u32 = 0x0000_0002;
const TOO_LONG: &str = "too many random bytes were asked at once";
const NO_RANDOM: &str = "the system random generator failed";

#[link(name = "bcrypt")]
unsafe extern "system" {
    fn BCryptGenRandom(algorithm: *mut c_void, buffer: *mut u8, length: u32, flags: u32) -> i32;
}

pub(super) fn fill(buffer: &mut [u8]) -> io::Result<()> {
    let length = u32::try_from(buffer.len())
        .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, TOO_LONG))?;
    // SAFETY: the pointer and the length describe `buffer`, which is exclusively borrowed for the
    // whole call, and a null algorithm is what the system preferred generator flag requires.
    let status = unsafe {
        BCryptGenRandom(
            ptr::null_mut(),
            buffer.as_mut_ptr(),
            length,
            USE_SYSTEM_PREFERRED_RNG,
        )
    };
    if status < 0 {
        return Err(io::Error::other(NO_RANDOM));
    }
    Ok(())
}
