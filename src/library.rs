// Load desktop libraries only when needed so X11-only systems can still run UColor.
use anyhow::{bail, ensure, Result};
use nix::libc::{self, c_void};
use std::ffi::{CStr, CString};

pub struct Library(*mut c_void);

impl Library {
    // GTK and GIO register process-wide types and callbacks. Keep them loaded.
    pub fn open(names: &[&str]) -> Result<Self> {
        let mut reason = String::new();
        for name in names {
            let path = CString::new(*name)?;
            unsafe {
                let handle = libc::dlopen(path.as_ptr(), libc::RTLD_NOW | libc::RTLD_LOCAL);
                if !handle.is_null() {
                    return Ok(Self(handle));
                }
                let error = libc::dlerror();
                if !error.is_null() {
                    reason = CStr::from_ptr(error).to_string_lossy().into_owned();
                }
            }
        }
        bail!("Could not load {} ({})", names.join(" or "), reason)
    }

    // The caller must use the exported function's exact C ABI and signature.
    pub unsafe fn symbol<T: Copy>(&self, name: &str) -> Result<T> {
        let symbol = CString::new(name)?;
        let ptr = libc::dlsym(self.0, symbol.as_ptr());
        ensure!(!ptr.is_null(), "Missing desktop library function {}", name);
        ensure!(
            std::mem::size_of::<T>() == std::mem::size_of_val(&ptr),
            "Invalid function pointer"
        );
        Ok(std::mem::transmute_copy(&ptr))
    }
}

macro_rules! gio_api {
    ($api:ident; $($name:ident: $ty:ty),* $(,)?) => {
        struct $api { $($name: $ty,)* }
        impl $api {
            fn load() -> anyhow::Result<Self> {
                let lib = $crate::library::Library::open(&["libgio-2.0.so.0", "libgio-2.0.so"])?;
                unsafe { Ok(Self { $($name: lib.symbol::<$ty>(stringify!($name))?,)* }) }
            }
        }
    };
}

pub(crate) use gio_api;
