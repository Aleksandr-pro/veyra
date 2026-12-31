//! Android WSI capability probe. Does not create a swapchain or interfere with
//! EGL; called only by a future explicit Vulkan admission path.
//! NativeActivity (the caller) retains ownership of ANativeWindow.
use ash::{khr, vk, Entry, Instance};
use std::ffi::{c_void, CStr};

#[derive(Debug, Clone)]
pub struct DeviceSurface {
    pub name: String,
    pub api_version: u32,
    pub graphics_compute_present_family: u32,
    pub min_images: u32,
    pub max_images: u32,
    pub current_extent: vk::Extent2D,
    pub formats: Vec<vk::SurfaceFormatKHR>,
    pub present_modes: Vec<vk::PresentModeKHR>,
    pub color_attachment_supported: bool,
}
struct Probe {
    _entry: Entry,
    instance: Instance,
    loader: khr::surface::Instance,
    surface: vk::SurfaceKHR,
}
impl Drop for Probe {
    fn drop(&mut self) {
        unsafe {
            if self.surface != vk::SurfaceKHR::null() {
                self.loader.destroy_surface(self.surface, None);
            }
            self.instance.destroy_instance(None);
        }
    }
}
/// Probe WSI only; caller MUST keep a valid ANativeWindow alive throughout
/// this synchronous invocation and run it on its native presenter thread.
/// It must not be called while a window-destruction callback can free it.
///
/// # Safety
/// window is a live Android NDK ANativeWindow pointer, not a JNI object.
/// No pointer ownership is transferred. Null is rejected.
pub unsafe fn probe_android_window(window: *mut c_void) -> Result<Vec<DeviceSurface>, String> {
    if window.is_null() {
        return Err("no native Android window".into());
    }
    let err = |e: vk::Result| format!("{e:?}");
    let entry = Entry::load().map_err(|e| format!("{e:?}"))?;
    let extensions = entry
        .enumerate_instance_extension_properties(None)
        .map_err(err)?;
    let wanted = [khr::surface::NAME, khr::android_surface::NAME];
    for name in wanted {
        if !extensions
            .iter()
            .any(|p| CStr::from_ptr(p.extension_name.as_ptr()) == name)
        {
            return Err(format!("missing Vulkan WSI extension {name:?}"));
        }
    }
    let names = wanted.map(CStr::as_ptr);
    let app = vk::ApplicationInfo::default()
        .application_name(c"VEYRA Engine 2 WSI")
        .api_version(vk::API_VERSION_1_0);
    let instance = entry
        .create_instance(
            &vk::InstanceCreateInfo::default()
                .application_info(&app)
                .enabled_extension_names(&names),
            None,
        )
        .map_err(err)?;
    let loader = khr::surface::Instance::new(&entry, &instance);
    let android = khr::android_surface::Instance::new(&entry, &instance);
    let mut probe = Probe {
        _entry: entry,
        instance,
        loader,
        surface: vk::SurfaceKHR::null(),
    };
    probe.surface = android
        .create_android_surface(
            &vk::AndroidSurfaceCreateInfoKHR::default().window(window.cast()),
            None,
        )
        .map_err(err)?;
    let mut result = Vec::new();
    for p in probe.instance.enumerate_physical_devices().map_err(err)? {
        if !probe
            .instance
            .enumerate_device_extension_properties(p)
            .map_err(err)?
            .iter()
            .any(|e| CStr::from_ptr(e.extension_name.as_ptr()) == khr::swapchain::NAME)
        {
            continue;
        }
        let props = probe.instance.get_physical_device_properties(p);
        let mut queue = None;
        for (i, q) in probe
            .instance
            .get_physical_device_queue_family_properties(p)
            .iter()
            .enumerate()
        {
            if q.queue_count != 0
                && q.queue_flags
                    .contains(vk::QueueFlags::GRAPHICS | vk::QueueFlags::COMPUTE)
                && probe
                    .loader
                    .get_physical_device_surface_support(p, i as u32, probe.surface)
                    .map_err(err)?
            {
                queue = Some(i as u32);
                break;
            }
        }
        let Some(queue) = queue else { continue };
        let caps = probe
            .loader
            .get_physical_device_surface_capabilities(p, probe.surface)
            .map_err(err)?;
        let formats = probe
            .loader
            .get_physical_device_surface_formats(p, probe.surface)
            .map_err(err)?;
        let modes = probe
            .loader
            .get_physical_device_surface_present_modes(p, probe.surface)
            .map_err(err)?;
        if formats.is_empty() || modes.is_empty() {
            continue;
        }
        result.push(DeviceSurface {
            name: CStr::from_ptr(props.device_name.as_ptr())
                .to_string_lossy()
                .into_owned(),
            api_version: props.api_version,
            graphics_compute_present_family: queue,
            min_images: caps.min_image_count,
            max_images: caps.max_image_count,
            current_extent: caps.current_extent,
            formats,
            present_modes: modes,
            color_attachment_supported: caps
                .supported_usage_flags
                .contains(vk::ImageUsageFlags::COLOR_ATTACHMENT),
        });
    }
    Ok(result)
}
