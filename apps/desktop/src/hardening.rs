//! Asks the OS not to write this process's memory to core dumps, which could hold an
//! unlocked book's key (NFR-SECURITY 7.3).

/// Turns core dumps off where the platform allows it; does nothing elsewhere.
pub fn harden_process() {
    #[cfg(target_os = "linux")]
    {
        let _ =
            rustix::process::set_dumpable_behavior(rustix::process::DumpableBehavior::NotDumpable);
    }
    #[cfg(all(unix, not(target_os = "linux")))]
    {
        let none = rustix::process::Rlimit {
            current: Some(0),
            maximum: Some(0),
        };
        let _ = rustix::process::setrlimit(rustix::process::Resource::Core, none);
    }
}
