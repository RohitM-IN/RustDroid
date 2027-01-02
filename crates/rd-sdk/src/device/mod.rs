//! What the system does for an application. [`Device`] is the one handle to it; each capability
//! is a module that adds its methods, and a new service is a new module.

mod alarms;
mod audio;
mod downloads;
mod exchange;
mod files;
mod index;
mod kept;
mod media;
mod network;
mod notifications;
mod permissions;
mod picker;
mod space;
mod system;
mod work;

/// What the system can tell an application.
pub struct Device;
