use std::io;
use std::marker::PhantomData;

const SYSTEM_REQUIRED: u32 = 0x0000_0001;
const CONTINUOUS: u32 = 0x8000_0000;
const AWAKE: u32 = CONTINUOUS | SYSTEM_REQUIRED;
const REFUSED: u32 = 0;
const NOT_CHANGED: &str = "Windows refused to change the execution state";

#[link(name = "kernel32")]
unsafe extern "system" {
    fn SetThreadExecutionState(flags: u32) -> u32;
}

fn set_state(flags: u32) -> io::Result<u32> {
    // SAFETY: the function takes its flags by value, keeps no pointer and may be called from any
    // thread; it only changes the execution state of the calling one.
    let previous = unsafe { SetThreadExecutionState(flags) };
    if previous == REFUSED {
        return Err(io::Error::other(NOT_CHANGED));
    }
    Ok(previous)
}

pub(super) struct Hold {
    before: u32,
    _this_thread_only: PhantomData<*const ()>,
}

impl Hold {
    pub(super) fn take() -> io::Result<Self> {
        Ok(Self {
            before: set_state(AWAKE)?,
            _this_thread_only: PhantomData,
        })
    }

    pub(super) fn is_kept(&mut self) -> bool {
        set_state(self.before | AWAKE).is_ok()
    }

    pub(super) fn release(self) -> io::Result<()> {
        set_state(CONTINUOUS | self.before).map(drop)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hold_keeps_the_system_awake_until_it_is_released() -> io::Result<()> {
        let mut hold = Hold::take()?;
        assert!(hold.is_kept());
        assert_eq!(set_state(AWAKE)?, AWAKE);
        hold.release()?;
        assert_eq!(set_state(CONTINUOUS)?, CONTINUOUS);
        Ok(())
    }
}
