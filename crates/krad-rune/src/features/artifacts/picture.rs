use krad_artifacts::Frame;
use rune::NativeSurface;

#[cfg(target_os = "macos")]
pub(super) fn paint(frame: &Frame, surface: &NativeSurface) -> Result<(), String> {
    use rune::native_surface::{
        macos::{IOSurfaceRef, PixelBuffer},
        ColorInfo,
    };
    const GONE: &str = "the frame is gone";
    let shared = IOSurfaceRef::lookup(frame.surface.id().0).ok_or(GONE)?;
    surface.push(
        PixelBuffer::from_io_surface(&shared, ColorInfo::default())?,
        frame.number,
    )
}

#[cfg(not(target_os = "macos"))]
pub(super) fn paint(_frame: &Frame, _surface: &NativeSurface) -> Result<(), String> {
    Err(krad_artifacts::EngineError::Unsupported.to_string())
}
