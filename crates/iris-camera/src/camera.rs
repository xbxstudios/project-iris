//! What Windows asks of a camera DLL.
use std::{
    ffi::c_void,
    ptr::null_mut,
    sync::{
        atomic::{AtomicI32, Ordering::SeqCst},
        Mutex,
    },
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::MediaFoundation::*,
        System::Com::{StructuredStorage::PROPVARIANT, *},
    },
};
use windows_core::implement;

pub const CLSID: GUID = GUID::from_u128(0x56B8C869_FD05_4BF6_8B4B_277DFB26E42B);
pub const CLSID_TEXT: &str = "{56B8C869-FD05-4BF6-8B4B-277DFB26E42B}";

/// Windows may unload the DLL once nothing from it is alive.
static OBJECTS: AtomicI32 = AtomicI32::new(0);
pub(crate) struct Alive;
impl Alive {
    pub fn new() -> Self {
        OBJECTS.fetch_add(1, SeqCst);
        Alive
    }
}
impl Drop for Alive {
    fn drop(&mut self) {
        OBJECTS.fetch_sub(1, SeqCst);
    }
}

pub(crate) fn attributes(n: u32) -> Result<IMFAttributes> {
    let mut a = None;
    unsafe {
        MFCreateAttributes(&mut a, n)?;
    }
    Ok(a.unwrap())
}

type G = *const GUID;
#[implement(IMFActivate)]
struct Activator {
    attrs: IMFAttributes,
    src: Mutex<Option<IMFMediaSourceEx>>,
    _a: Alive,
}
// Windows keeps its own notes on the activator, so all attribute calls go to a normal attribute store.
macro_rules! forward { ($($n:ident($($a:ident: $t:ty),*) $(-> $r:ty)?;)*) => { $(forward!(@ $n($($a: $t),*) $(-> $r)?);)* };
    (@ $n:ident($($a:ident: $t:ty),*)) => { fn $n(&self, $($a: $t),*) -> Result<()> { unsafe { (self.attrs.vtable().$n)(self.attrs.as_raw(), $($a),*).ok() } } };
    (@ $n:ident($($a:ident: $t:ty),*) -> $r:ty) => { fn $n(&self, $($a: $t),*) -> Result<$r> { unsafe { let mut o: $r = std::mem::zeroed(); (self.attrs.vtable().$n)(self.attrs.as_raw(), $($a,)* &mut o).ok()?; Ok(o) } } } }
impl IMFAttributes_Impl for Activator_Impl {
    forward! {
        GetItem(k: G, v: *mut PROPVARIANT); GetItemType(k: G) -> MF_ATTRIBUTE_TYPE; CompareItem(k: G, v: *const PROPVARIANT) -> BOOL;
        GetUINT32(k: G) -> u32; GetUINT64(k: G) -> u64; GetDouble(k: G) -> f64; GetGUID(k: G) -> GUID; GetStringLength(k: G) -> u32;
        GetString(k: G, p: PWSTR, c: u32, l: *mut u32); GetAllocatedString(k: G, p: *mut PWSTR, l: *mut u32); GetBlobSize(k: G) -> u32;
        GetBlob(k: G, p: *mut u8, c: u32, l: *mut u32); GetAllocatedBlob(k: G, p: *mut *mut u8, l: *mut u32); GetUnknown(k: G, r: G, p: *mut *mut c_void);
        SetItem(k: G, v: *const PROPVARIANT); DeleteItem(k: G); DeleteAllItems(); SetUINT32(k: G, v: u32); SetUINT64(k: G, v: u64); SetDouble(k: G, v: f64);
        SetGUID(k: G, v: G); SetBlob(k: G, p: *const u8, c: u32); LockStore(); UnlockStore(); GetCount() -> u32; GetItemByIndex(i: u32, k: *mut GUID, v: *mut PROPVARIANT);
    }
    fn Compare(&self, o: Ref<'_, IMFAttributes>, m: MF_ATTRIBUTES_MATCH_TYPE) -> Result<BOOL> {
        unsafe { self.attrs.Compare(o.as_ref(), m) }
    }
    fn SetString(&self, k: G, v: &PCWSTR) -> Result<()> {
        unsafe { self.attrs.SetString(k, *v) }
    }
    fn SetUnknown(&self, k: G, v: Ref<'_, IUnknown>) -> Result<()> {
        unsafe { self.attrs.SetUnknown(k, v.as_ref()) }
    }
    fn CopyAllItems(&self, d: Ref<'_, IMFAttributes>) -> Result<()> {
        unsafe { self.attrs.CopyAllItems(d.as_ref()) }
    }
}
impl IMFActivate_Impl for Activator_Impl {
    fn ActivateObject(&self, iid: G, out: *mut *mut c_void) -> Result<()> {
        let mut s = self.src.lock().unwrap();
        if s.is_none() {
            *s = Some(crate::source::create(&self.attrs)?);
        }
        unsafe { s.as_ref().unwrap().query(iid, out).ok() }
    }
    fn ShutdownObject(&self) -> Result<()> {
        Ok(())
    }
    fn DetachObject(&self) -> Result<()> {
        *self.src.lock().unwrap() = None;
        Ok(())
    }
}

#[implement(IClassFactory)]
struct Factory;
impl IClassFactory_Impl for Factory_Impl {
    fn CreateInstance(&self, outer: Ref<'_, IUnknown>, iid: G, out: *mut *mut c_void) -> Result<()> {
        if outer.is_some() {
            return Err(CLASS_E_NOAGGREGATION.into());
        }
        let attrs = attributes(8)?;
        unsafe {
            attrs.SetUINT32(&MF_VIRTUALCAMERA_PROVIDE_ASSOCIATED_CAMERA_SOURCES, 1)?;
            attrs.SetGUID(&MFT_TRANSFORM_CLSID_Attribute, &CLSID)?;
            let a = IMFActivate::from(Activator { attrs: attrs.clone(), src: Mutex::new(None), _a: Alive::new() });
            // With the driver, Windows may ask for the camera itself right away.
            if a.query(iid, out).is_ok() {
                Ok(())
            } else {
                crate::source::create(&attrs)?.query(iid, out).ok()
            }
        }
    }
    fn LockServer(&self, l: BOOL) -> Result<()> {
        OBJECTS.fetch_add(if l.as_bool() { 1 } else { -1 }, SeqCst);
        Ok(())
    }
}

/// # Safety
/// Called by COM with valid pointers.
#[no_mangle]
pub unsafe extern "system" fn DllGetClassObject(class: G, iid: G, out: *mut *mut c_void) -> HRESULT {
    if out.is_null() {
        return E_POINTER;
    }
    *out = null_mut();
    if *class != CLSID {
        return CLASS_E_CLASSNOTAVAILABLE;
    }
    IClassFactory::from(Factory).query(iid, out)
}
#[no_mangle]
pub extern "system" fn DllCanUnloadNow() -> HRESULT {
    if OBJECTS.load(SeqCst) == 0 {
        S_OK
    } else {
        S_FALSE
    }
}
