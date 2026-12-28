use std::ffi::{c_char, c_void, CString};
use std::mem::size_of;
use std::ptr::NonNull;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use crate::engine::EngineError;
use crate::frame::{Frame, SharedSurface};
use crate::wire::{Layer, TabId};

type MachPort = u32;
type KernReturn = i32;

const SUCCESS: KernReturn = 0;
const BAD_NAME: KernReturn = 15;
const COMPLEX_MESSAGE: u32 = 0x8000_0000;
const PORT_SEND: u8 = 17;
const MAKE_SEND: u32 = 20;
const PORT_DESCRIPTOR: u8 = 0;
const NULL_PORT: MachPort = 0;
const DEAD_PORT: MachPort = u32::MAX;
const RECEIVE_RIGHT: u32 = 1;
const RECEIVE_MESSAGE: i32 = 0x0000_0002;
const RECEIVE_TIMEOUT: i32 = 0x0000_0100;
const BOOTSTRAP_PORT: i32 = 4;
const FRAME_MESSAGE: i32 = 0x4345_4633;
const FRAME_MESSAGE_BYTES: u32 = 72;
const RECEIVED_BYTES: u32 = 136;
const TRAILER_BYTES: usize = 32;
const POLL_MILLIS: u32 = 100;
const THREAD_NAME: &str = "krad-artifacts-frames";

extern "C" {
    fn mach_task_self() -> MachPort;
    fn task_get_special_port(task: MachPort, which: i32, port: *mut MachPort) -> KernReturn;
    fn mach_port_allocate(task: MachPort, right: u32, name: *mut MachPort) -> KernReturn;
    fn mach_port_insert_right(
        task: MachPort,
        name: MachPort,
        right: MachPort,
        kind: u32,
    ) -> KernReturn;
    fn mach_port_deallocate(task: MachPort, name: MachPort) -> KernReturn;
    fn mach_port_mod_refs(task: MachPort, name: MachPort, right: u32, delta: i32) -> KernReturn;
    fn bootstrap_register2(
        bootstrap: MachPort,
        name: *const c_char,
        port: MachPort,
        flags: u64,
    ) -> KernReturn;
    fn mach_msg(
        message: *mut Header,
        option: i32,
        send_size: u32,
        receive_size: u32,
        receive_name: MachPort,
        timeout: u32,
        notify: MachPort,
    ) -> KernReturn;
    fn mach_msg_destroy(message: *mut Header);
}

#[link(name = "IOSurface", kind = "framework")]
extern "C" {
    fn IOSurfaceLookupFromMachPort(port: MachPort) -> *mut c_void;
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Header {
    bits: u32,
    size: u32,
    remote_port: MachPort,
    local_port: MachPort,
    voucher_port: MachPort,
    id: i32,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct PortDescriptor {
    name: MachPort,
    first_padding: u32,
    second_padding: u16,
    disposition: u8,
    kind: u8,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct FrameMessage {
    header: Header,
    descriptors: u32,
    surface: PortDescriptor,
    tab: u64,
    number: u64,
    width: u32,
    height: u32,
    layer: u64,
}

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Received {
    message: FrameMessage,
    trailer: [[u8; TRAILER_BYTES]; 2],
}

const _: () = assert!(size_of::<FrameMessage>() == FRAME_MESSAGE_BYTES as usize);
const _: () = assert!(size_of::<Received>() == RECEIVED_BYTES as usize);

const fn is_valid(port: MachPort) -> bool {
    port != NULL_PORT && port != DEAD_PORT
}

const fn checked(result: KernReturn) -> Result<(), EngineError> {
    match result {
        SUCCESS => Ok(()),
        failed => Err(EngineError::Frames(failed)),
    }
}

struct SendRight(MachPort);

impl SendRight {
    fn owning(port: MachPort) -> Option<Self> {
        is_valid(port).then_some(Self(port))
    }

    fn bootstrap() -> Result<Self, EngineError> {
        let mut port = NULL_PORT;
        // SAFETY: `port` is writable for the call and the task port is this process's own.
        checked(unsafe { task_get_special_port(mach_task_self(), BOOTSTRAP_PORT, &raw mut port) })?;
        Self::owning(port).ok_or(EngineError::Frames(BAD_NAME))
    }
}

impl Drop for SendRight {
    fn drop(&mut self) {
        // SAFETY: this value owns one send right on a valid port and releases it once.
        let released = unsafe { mach_port_deallocate(mach_task_self(), self.0) };
        if released != SUCCESS {
            tracing::debug!(released, "a frame port was not released");
        }
    }
}

struct Receiver {
    port: MachPort,
    sender: Option<SendRight>,
}

impl Receiver {
    fn new() -> Result<Self, EngineError> {
        let mut port = NULL_PORT;
        // SAFETY: `port` is writable for the call and the task port is this process's own.
        checked(unsafe { mach_port_allocate(mach_task_self(), RECEIVE_RIGHT, &raw mut port) })?;
        let mut receiver = Self { port, sender: None };
        // SAFETY: `port` is the receive right allocated above.
        checked(unsafe { mach_port_insert_right(mach_task_self(), port, port, MAKE_SEND) })?;
        receiver.sender = SendRight::owning(port);
        Ok(receiver)
    }

    fn register(&self, name: &str) -> Result<(), EngineError> {
        let name = CString::new(name).map_err(|_| EngineError::Frames(BAD_NAME))?;
        let bootstrap = SendRight::bootstrap()?;
        // SAFETY: the bootstrap port, the name and the send right live through the call.
        checked(unsafe { bootstrap_register2(bootstrap.0, name.as_ptr(), self.port, 0) })
    }

    fn next(&self) -> Option<Frame> {
        let mut received = Received::default();
        let header = (&raw mut received).cast::<Header>();
        // SAFETY: `received` is writable for the size given and `self` owns the receive right.
        let result = unsafe {
            mach_msg(
                header,
                RECEIVE_MESSAGE | RECEIVE_TIMEOUT,
                0,
                RECEIVED_BYTES,
                self.port,
                POLL_MILLIS,
                NULL_PORT,
            )
        };
        if result != SUCCESS {
            return None;
        }
        let message = received.message;
        if !is_frame(&message) {
            // SAFETY: `header` starts a whole message the kernel has just delivered.
            unsafe { mach_msg_destroy(header) };
            return None;
        }
        let port = SendRight::owning(message.surface.name)?;
        // SAFETY: `port` is a live send right; the result is null or a reference this owns.
        let surface = NonNull::new(unsafe { IOSurfaceLookupFromMachPort(port.0) })?;
        let surface = SharedSurface::owning(surface);
        Some(Frame {
            tab: TabId(message.tab),
            layer: Layer::try_from(message.layer).ok()?,
            number: message.number,
            surface,
        })
    }
}

impl Drop for Receiver {
    fn drop(&mut self) {
        self.sender = None;
        // SAFETY: this value owns the receive right of the port and releases it once.
        let released =
            unsafe { mach_port_mod_refs(mach_task_self(), self.port, RECEIVE_RIGHT, -1) };
        if released != SUCCESS {
            tracing::debug!(released, "the frame receiver was not released");
        }
    }
}

const fn is_frame(message: &FrameMessage) -> bool {
    message.header.bits & COMPLEX_MESSAGE != 0
        && message.header.id == FRAME_MESSAGE
        && message.header.size >= FRAME_MESSAGE_BYTES
        && message.descriptors == 1
        && message.surface.kind == PORT_DESCRIPTOR
        && message.surface.disposition == PORT_SEND
}

pub(crate) struct FrameListener {
    name: String,
    stopped: Arc<AtomicBool>,
}

impl FrameListener {
    pub(crate) fn start(
        name: &str,
        on_frame: impl Fn(Frame) + Send + 'static,
    ) -> Result<Self, EngineError> {
        let receiver = Receiver::new()?;
        receiver.register(name)?;
        let stopped = Arc::new(AtomicBool::new(false));
        let ended = Arc::clone(&stopped);
        std::thread::Builder::new()
            .name(THREAD_NAME.to_owned())
            .spawn(move || {
                while !ended.load(Ordering::Acquire) {
                    if let Some(frame) = receiver.next() {
                        on_frame(frame);
                    }
                }
            })
            .map_err(EngineError::Start)?;
        Ok(Self {
            name: name.to_owned(),
            stopped,
        })
    }

    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

impl Drop for FrameListener {
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Release);
    }
}
