//! The virtual webcam: a Media Foundation camera source, loaded by the Windows camera service.
//! It hands out whatever frame the app last wrote, or a placeholder while there is none.
//! Linux has a kernel module for this, so only `picture` is used there.
#![allow(non_snake_case, linker_messages)]
#[cfg(windows)]
mod camera;
#[cfg(windows)]
pub mod link;
#[cfg(windows)]
pub mod name;
pub mod picture;
#[cfg(windows)]
mod source;

#[cfg(windows)]
pub use camera::*;

/// Which version of the camera this is, see build.rs.
pub const BUILD: &str = env!("SOURCE_BUILD");
