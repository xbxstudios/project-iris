//! The few parts of Microsoft's User-Mode Driver Framework this driver needs, version 2.15, for 64-bit Windows.
//! Written by hand so that nobody needs the Windows Driver Kit to build Iris. Layouts and numbers are those of its
//! headers (`wdffuncenum.h`, `wdfdriver.h`, `wdfdevice.h`), and the entry does what its `WdfDriverStubUm.lib` does.
use std::{
    ffi::c_void,
    mem::transmute,
    ptr::{addr_of, addr_of_mut, null, null_mut},
};

type Status = i32;
type Handle = *mut c_void;
const INVALID_PARAMETER: Status = 0xC000_000D_u32 as i32;

/// What the driver host hands over. Only the start of it is used.
#[repr(C)]
struct Loader {
    size: u32,
    bind: unsafe extern "system" fn(Handle, *mut Bind, *mut Handle) -> Status,
    rest: [usize; 5],
}
/// Which framework this driver was made for, and where its table of functions goes.
#[repr(C)]
struct Bind {
    size: u32,
    component: *const u16,
    major: u32,
    minor: u32,
    build: u32,
    count: u32,
    table: *mut *const usize,
    module: Handle,
}
#[repr(C)]
struct Config {
    size: u32,
    add: unsafe extern "system" fn(Handle, Handle) -> Status,
    unload: usize,
    flags: u32,
    tag: u32,
}
#[repr(C)]
struct Text {
    bytes: u16,
    room: u16,
    at: *const u16,
}
#[repr(C)]
struct Guid(u32, u16, u16, [u8; 8]);

const COMPONENT: [u16; 11] = wide(b"WUDFx02000\0");
/// The same name as `Reference` in the INF file. It ties these interfaces to the values there.
const REFERENCE: [u16; 11] = wide(b"IrisCamera\0");
const fn wide<const N: usize>(s: &[u8; N]) -> [u16; N] {
    let (mut w, mut i) = ([0; N], 0);
    while i < N {
        w[i] = s[i] as u16;
        i += 1;
    }
    w
}
/// Cameras, video devices, capture devices. The same three as in the INF file.
static LISTS: [Guid; 3] = [
    Guid(0xe532_3777, 0xf976, 0x4f5b, [0x9b, 0x55, 0xb9, 0x46, 0x99, 0xc4, 0x6e, 0x44]),
    Guid(0x6994_ad05, 0x93ef, 0x11d0, [0xa3, 0xcc, 0x00, 0xa0, 0xc9, 0x22, 0x31, 0x96]),
    Guid(0x65e8_773d, 0x8f56, 0x11d0, [0xa3, 0xb9, 0x00, 0xa0, 0xc9, 0x22, 0x31, 0x96]),
];

const FUNCTIONS: u32 = 257;
const DEVICE_CREATE: usize = 25;
const DEVICE_CREATE_INTERFACE: usize = 27;
const DRIVER_CREATE: usize = 57;

// Written once by the host, before it calls anything else here.
static mut TABLE: *const usize = null();
static mut GLOBALS: Handle = null_mut();
static mut BIND: Bind = Bind {
    size: size_of::<Bind>() as u32,
    component: null(),
    major: 2,
    minor: 15,
    build: 0,
    count: FUNCTIONS,
    table: null_mut(),
    module: null_mut(),
};
static NAME: [u16; 11] = COMPONENT;
static WHICH: [u16; 11] = REFERENCE;

/// Where the driver host starts.
/// # Safety
/// Called once by the driver host with valid pointers.
#[no_mangle]
pub unsafe extern "system" fn FxDriverEntryUm(
    loader: *const c_void,
    context: Handle,
    driver: Handle,
    registry: *const c_void,
) -> Status {
    let loader = loader as *const Loader;
    if loader.is_null() || ((*loader).size as usize) < size_of::<Loader>() {
        return INVALID_PARAMETER;
    }
    let bind = addr_of_mut!(BIND);
    (*bind).component = NAME.as_ptr();
    (*bind).table = addr_of_mut!(TABLE);
    let r = ((*loader).bind)(context, bind, addr_of_mut!(GLOBALS));
    if r < 0 {
        return r;
    }
    let config = Config { size: size_of::<Config>() as u32, add: device, unload: 0, flags: 0, tag: 0 };
    let create: unsafe extern "system" fn(
        Handle,
        Handle,
        *const c_void,
        *const c_void,
        *const Config,
        *mut Handle,
    ) -> Status = transmute(function(DRIVER_CREATE));
    create(GLOBALS, driver, registry, null(), &config, null_mut())
}
unsafe fn function(n: usize) -> usize {
    *addr_of!(TABLE).read().add(n)
}

/// Windows found the device from the INF file. Puts it on the three lists and is done.
unsafe extern "system" fn device(_: Handle, mut init: Handle) -> Status {
    let create: unsafe extern "system" fn(Handle, *mut Handle, *const c_void, *mut Handle) -> Status =
        transmute(function(DEVICE_CREATE));
    let list: unsafe extern "system" fn(Handle, Handle, *const Guid, *const Text) -> Status =
        transmute(function(DEVICE_CREATE_INTERFACE));
    let mut device = null_mut();
    let r = create(GLOBALS, &mut init, null(), &mut device);
    if r < 0 {
        return r;
    }
    let bytes = size_of_val(&WHICH) as u16;
    let which = Text { bytes: bytes - 2, room: bytes, at: WHICH.as_ptr() };
    LISTS.iter().map(|l| list(GLOBALS, device, l, &which)).find(|r| *r < 0).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;
    static CALLS: Mutex<Vec<String>> = Mutex::new(vec![]);
    static mut ADD: Option<unsafe extern "system" fn(Handle, Handle) -> Status> = None;
    static mut FAKE: [usize; FUNCTIONS as usize] = [0; FUNCTIONS as usize];
    fn note(s: String) {
        CALLS.lock().unwrap().push(s)
    }

    // A stand-in for the driver host. It only answers the functions this driver should call.
    unsafe extern "system" fn bind(c: Handle, b: *mut Bind, g: *mut Handle) -> Status {
        let name: String = (0..10).map(|i| *(*b).component.add(i) as u8 as char).collect();
        note(format!("bind {} {name} {}.{} {}", c as usize, (*b).major, (*b).minor, (*b).count));
        *(*b).table = addr_of!(FAKE) as _;
        *g = 7 as _;
        0
    }
    unsafe extern "system" fn driver(
        g: Handle,
        d: Handle,
        r: *const c_void,
        _: *const c_void,
        c: *const Config,
        _: *mut Handle,
    ) -> Status {
        ADD = Some((*c).add);
        note(format!("driver {} {} {} {}", g as usize, d as usize, r as usize, (*c).size));
        0
    }
    unsafe extern "system" fn create(g: Handle, i: *mut Handle, _: *const c_void, d: *mut Handle) -> Status {
        note(format!("device {} {}", g as usize, *i as usize));
        *d = 9 as _;
        0
    }
    unsafe extern "system" fn list(_: Handle, d: Handle, l: *const Guid, t: *const Text) -> Status {
        let name = String::from_utf16_lossy(std::slice::from_raw_parts((*t).at, (*t).bytes as usize / 2));
        note(format!("list {} {:08x} {name} {}", d as usize, (*l).0, (*t).room));
        if (*l).0 == 0x65e8_773d {
            -5
        } else {
            0
        }
    }

    #[test]
    fn tells_windows_about_the_camera() {
        assert_eq!(
            (size_of::<Loader>(), size_of::<Bind>(), size_of::<Config>(), size_of::<Guid>()),
            (0x38, 0x30, 32, 16)
        );
        unsafe {
            FAKE[DRIVER_CREATE] = driver as *const () as usize;
            FAKE[DEVICE_CREATE] = create as *const () as usize;
            FAKE[DEVICE_CREATE_INTERFACE] = list as *const () as usize;
            assert_eq!(FxDriverEntryUm(null(), null_mut(), null_mut(), null()), INVALID_PARAMETER);
            let l = Loader { size: 0x38, bind, rest: [0; 5] };
            assert_eq!(FxDriverEntryUm(&l as *const _ as _, 1 as _, 2 as _, 3 as _), 0);
            // A failure reaches Windows, so the app hears of it and goes back to the other camera.
            assert_eq!(ADD.unwrap()(4 as _, 5 as _), -5);
        }
        assert_eq!(
            *CALLS.lock().unwrap(),
            [
                "bind 1 WUDFx02000 2.15 257",
                "driver 7 2 3 32",
                "device 7 5",
                "list 9 e5323777 IrisCamera 22",
                "list 9 6994ad05 IrisCamera 22",
                "list 9 65e8773d IrisCamera 22"
            ]
        );
        assert!(crate::inf("", "").contains(&format!("Reference = \"{}\"", String::from_utf16_lossy(&WHICH[..10]))));
    }
}
