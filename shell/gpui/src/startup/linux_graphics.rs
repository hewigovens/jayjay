use std::env;
use std::ffi::{c_char, c_int, c_void};
use std::fs;
use std::path::Path;
use std::ptr;

const EGL_VENDORS: &str = "__EGL_VENDOR_LIBRARY_FILENAMES";
const EGL_EXTENSIONS: c_int = 0x3055;

/// gpui ranks virgl's OpenGL above software Vulkan, but its windows stay blank there, so a virtio guest with Vulkan hides OpenGL from this process.
pub(super) fn avoid_virgl() {
    if env::var_os(EGL_VENDORS).is_some()
        || !has_only_virtio_gpus(Path::new("/sys/class/drm"))
        || !can_present_with_vulkan()
    {
        return;
    }
    // SAFETY: startup has created no threads yet, and the Vulkan check leaves none running.
    unsafe { env::set_var(EGL_VENDORS, "/dev/null") };
    let loaded = load_egl_vendors();
    // libglvnd reads the list once, so editors and terminals launched later must not inherit it.
    // SAFETY: as above.
    unsafe { env::remove_var(EGL_VENDORS) };
    if let Err(error) = loaded {
        eprintln!("warning: could not turn off OpenGL: {error}");
    }
}

fn has_only_virtio_gpus(drm: &Path) -> bool {
    let drivers: Vec<_> = fs::read_dir(drm)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_name().to_string_lossy().starts_with("renderD"))
        .map(|entry| fs::read_link(entry.path().join("device/driver")).unwrap_or_default())
        .collect();
    !drivers.is_empty()
        && drivers.iter().all(|driver| {
            driver
                .file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("virtio"))
        })
}

fn can_present_with_vulkan() -> bool {
    // SAFETY: the instance is destroyed before the loader it came from is dropped.
    unsafe {
        let Ok(entry) = ash::Entry::load() else {
            return false;
        };
        let Ok(instance) = entry.create_instance(&ash::vk::InstanceCreateInfo::default(), None)
        else {
            return false;
        };
        let found = instance
            .enumerate_physical_devices()
            .unwrap_or_default()
            .into_iter()
            .filter_map(|device| instance.enumerate_device_extension_properties(device).ok())
            .flatten()
            .any(|extension| extension.extension_name_as_c_str() == Ok(ash::khr::swapchain::NAME));
        instance.destroy_instance(None);
        found
    }
}

fn load_egl_vendors() -> Result<(), &'static str> {
    type QueryString = unsafe extern "C" fn(*mut c_void, c_int) -> *const c_char;
    // SAFETY: the symbol has eglQueryString's signature, and the client extension query takes no display.
    unsafe {
        // Never closed: unloading would let the renderer load the vendors again, without the list.
        let egl = libc::dlopen(c"libEGL.so.1".as_ptr(), libc::RTLD_NOW);
        if egl.is_null() {
            return Err("libEGL.so.1 did not load");
        }
        let query = libc::dlsym(egl, c"eglQueryString".as_ptr());
        if query.is_null() {
            return Err("libEGL.so.1 has no eglQueryString");
        }
        std::mem::transmute::<*mut c_void, QueryString>(query)(ptr::null_mut(), EGL_EXTENSIONS);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::os::unix::fs::symlink;

    use super::*;

    #[test]
    fn only_a_guest_without_a_real_gpu_counts_as_virtio() {
        let drm = tempfile::tempdir().unwrap();
        let add = |node: &str, driver: &str| {
            let device = drm.path().join(node).join("device");
            fs::create_dir_all(&device).unwrap();
            symlink(
                Path::new("/sys/bus/drivers").join(driver),
                device.join("driver"),
            )
            .unwrap();
        };
        assert!(!has_only_virtio_gpus(drm.path()));
        add("renderD128", "virtio-pci");
        add("renderD129", "virtio-mmio");
        assert!(has_only_virtio_gpus(drm.path()));
        add("renderD130", "amdgpu");
        assert!(!has_only_virtio_gpus(drm.path()));
    }
}
