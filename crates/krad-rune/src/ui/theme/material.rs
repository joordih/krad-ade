use super::colors::{color, Paint};
use crate::{ui::BACKDROP, State};
use krad_domain::WindowMaterial;
use rune::{col, provided, Cx, El, SystemMaterial, Tx, WindowBackdrop};

const WINDOW_TINT: f32 = 0.76;

const fn backdrop(material: WindowMaterial) -> WindowBackdrop {
    match material {
        WindowMaterial::Opaque => WindowBackdrop::None,
        _ if cfg!(target_os = "linux") => WindowBackdrop::Blur,
        WindowMaterial::Mica => WindowBackdrop::Mica,
        WindowMaterial::Blurred | WindowMaterial::Glass => WindowBackdrop::Acrylic,
    }
}

pub(super) fn apply(material: WindowMaterial, tx: &mut Tx) {
    tx.set_window_transparent(material.is_translucent());
    if !cfg!(target_os = "macos") {
        tx.set_window_backdrop(backdrop(material));
    }
}

pub(crate) fn background(cx: &Cx<State>) -> El {
    let root = col().w_full().h_full();
    let fill = color(BACKDROP);
    let Some(paint) = provided::<Paint>() else {
        return root.fill(fill);
    };
    if cx.system_reduced_transparency() || paint.material == WindowMaterial::Opaque {
        return root.fill(fill);
    }
    if cfg!(target_os = "macos") {
        let material = match paint.material {
            WindowMaterial::Glass => SystemMaterial::Glass,
            WindowMaterial::Mica => SystemMaterial::Sidebar,
            WindowMaterial::Blurred => SystemMaterial::Popover,
            WindowMaterial::Opaque => return root.fill(fill),
        };
        let surface = root.system_material(material).fill(fill);
        return surface.children(super::is_light().then(|| {
            rune::el()
                .key("light-window-tint")
                .absolute(0., 0.)
                .w_full()
                .h_full()
                .fill(fill.alpha(WINDOW_TINT))
        }));
    }
    if cx.window_backdrop_supported(backdrop(paint.material)) {
        return root.fill(fill.alpha(WINDOW_TINT));
    }
    root.fill(fill)
}
