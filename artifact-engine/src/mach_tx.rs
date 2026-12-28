use std::ffi::{CString, c_char, c_void};

use krad_artifacts::wire::{Layer, TabId};

type MachPort = u32;
type KernReturn = i32;

const MACH_MSGH_BITS_COMPLEX: u32 = 0x8000_0000;
const MACH_MSG_TYPE_COPY_SEND: u8 = 19;
const MACH_MSG_PORT_DESCRIPTOR: u8 = 0;
const MACH_PORT_NULL: MachPort = 0;
const MACH_PORT_DEAD: MachPort = u32::MAX;
const MACH_SEND_MSG: i32 = 0x0000_0001;
const MACH_SEND_TIMEOUT: i32 = 0x0000_0010;
const TASK_BOOTSTRAP_PORT: i32 = 4;
const FRAME_MSG_ID: i32 = 0x4345_4633;
const FRAME_MSG_BYTES: u32 = 72;

unsafe extern "C" {
    fn mach_task_self() -> MachPort;
    fn task_get_special_port(task: MachPort, which: i32, port: *mut MachPort) -> KernReturn;
    fn mach_port_deallocate(task: MachPort, name: MachPort) -> KernReturn;
    fn bootstrap_look_up(
        bp: MachPort,
        service_name: *const c_char,
        sp: *mut MachPort,
    ) -> KernReturn;
    fn mach_msg(
        msg: *mut MachMsgHeader,
        option: i32,
        send_size: u32,
        rcv_size: u32,
        rcv_name: MachPort,
        timeout: u32,
        notify: MachPort,
    ) -> KernReturn;
    fn mach_msg_destroy(msg: *mut MachMsgHeader);
}

#[link(name = "IOSurface", kind = "framework")]
unsafe extern "C" {
    fn IOSurfaceCreateMachPort(buffer: *const c_void) -> MachPort;
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct MachMsgHeader {
    bits: u32,
    size: u32,
    remote_port: MachPort,
    local_port: MachPort,
    voucher_port: MachPort,
    id: i32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct MachMsgBody {
    descriptor_count: u32,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct MachMsgPortDescriptor {
    name: MachPort,
    pad1: u32,
    pad2: u16,
    disposition: u8,
    type_: u8,
}

#[repr(C)]
#[derive(Copy, Clone, Default)]
struct FrameSendMsg {
    header: MachMsgHeader,
    body: MachMsgBody,
    port_desc: MachMsgPortDescriptor,
    tab: u64,
    number: u64,
    width: u32,
    height: u32,
    layer: u64,
}

const _: () = assert!(std::mem::size_of::<FrameSendMsg>() == FRAME_MSG_BYTES as usize);

#[inline]
fn is_valid_port(port: MachPort) -> bool {
    port != MACH_PORT_NULL && port != MACH_PORT_DEAD
}

struct OwnedSendPort(MachPort);

impl OwnedSendPort {
    fn new(port: MachPort) -> Option<Self> {
        is_valid_port(port).then_some(Self(port))
    }

    fn raw(&self) -> MachPort {
        self.0
    }
}

impl Drop for OwnedSendPort {
    fn drop(&mut self) {
        if is_valid_port(self.0) {
            // SAFETY: `OwnedSendPort` owns one `MACH_PORT_RIGHT_SEND` reference on `self.0`
            // (guarded against `MACH_PORT_NULL` and `MACH_PORT_DEAD`) and deallocates it once.
            unsafe {
                mach_port_deallocate(mach_task_self(), self.0);
            }
            self.0 = MACH_PORT_NULL;
        }
    }
}

pub fn lookup(name: &str) -> Option<MachPort> {
    let name = CString::new(name).ok()?;
    let mut bootstrap = MACH_PORT_NULL;
    // SAFETY: `bootstrap` is writable for the call and the task port is this process's own.
    let found =
        unsafe { task_get_special_port(mach_task_self(), TASK_BOOTSTRAP_PORT, &raw mut bootstrap) };
    if found != 0 {
        return None;
    }
    let bootstrap = OwnedSendPort::new(bootstrap)?;
    let mut port = MACH_PORT_NULL;
    // SAFETY: the bootstrap port and the name live through the call and `port` is writable.
    let found = unsafe { bootstrap_look_up(bootstrap.raw(), name.as_ptr(), &raw mut port) };
    (found == 0 && is_valid_port(port)).then_some(port)
}

/// # Safety
///
/// `surface` is null or a live `IOSurface`.
pub unsafe fn send_surface(
    remote_port: MachPort,
    tab: TabId,
    layer: Layer,
    number: u64,
    size: (u32, u32),
    surface: *const c_void,
) -> bool {
    if !is_valid_port(remote_port) || surface.is_null() {
        return false;
    }
    // SAFETY: the caller guarantees a live surface, checked non-null above.
    let Some(surface) = OwnedSendPort::new(unsafe { IOSurfaceCreateMachPort(surface) }) else {
        return false;
    };
    let mut message = FrameSendMsg {
        header: MachMsgHeader {
            bits: MACH_MSGH_BITS_COMPLEX | u32::from(MACH_MSG_TYPE_COPY_SEND),
            size: FRAME_MSG_BYTES,
            remote_port,
            local_port: MACH_PORT_NULL,
            voucher_port: MACH_PORT_NULL,
            id: FRAME_MSG_ID,
        },
        body: MachMsgBody {
            descriptor_count: 1,
        },
        port_desc: MachMsgPortDescriptor {
            name: surface.raw(),
            pad1: 0,
            pad2: 0,
            disposition: MACH_MSG_TYPE_COPY_SEND,
            type_: MACH_MSG_PORT_DESCRIPTOR,
        },
        tab: tab.0,
        number,
        width: size.0,
        height: size.1,
        layer: layer.into(),
    };
    let header = (&raw mut message).cast::<MachMsgHeader>();
    // SAFETY: `header` starts a whole message of the size given, and the kernel copies the
    // right of `surface`, which lives through the call.
    let sent = unsafe {
        mach_msg(
            header,
            MACH_SEND_MSG | MACH_SEND_TIMEOUT,
            FRAME_MSG_BYTES,
            0,
            MACH_PORT_NULL,
            0,
            MACH_PORT_NULL,
        )
    };
    if sent != 0 {
        // SAFETY: a failed send leaves in `message` only the rights it still holds.
        unsafe { mach_msg_destroy(header) };
    }
    sent == 0
}
