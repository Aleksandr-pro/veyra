//! VEYRA Engine 2.0 development laboratory. This module deliberately is not
//! selected by the Android presenter yet. The working GLES game remains intact.
pub mod culling;
#[cfg(feature="software-meshlets")]
pub(crate) mod meshlets;
#[cfg(feature="software-hiz")]
pub(crate) mod hiz;
pub mod graph;
#[cfg(any(target_os = "linux", target_os = "android", target_os = "windows"))]
pub mod vulkan;
#[cfg(target_os = "android")]
pub mod android_surface;
