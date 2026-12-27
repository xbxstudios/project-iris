//! Tries the installed webcam and says what Windows answers. For finding problems: cargo run -p iris-media --example webcam -- list start remove list
#[cfg(windows)]
mod tool {
    use windows::{
        core::*,
        Win32::{Media::MediaFoundation::*, System::Com::*},
    };
    fn list() -> Result<Vec<String>> {
        unsafe {
            let mut a = None;
            MFCreateAttributes(&mut a, 1)?;
            let a = a.unwrap();
            a.SetGUID(&MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE, &MF_DEVSOURCE_ATTRIBUTE_SOURCE_TYPE_VIDCAP_GUID)?;
            let (mut p, mut n) = (std::ptr::null_mut(), 0);
            MFEnumDeviceSources(&a, &mut p, &mut n)?;
            let mut v = vec![];
            for d in std::slice::from_raw_parts_mut(p, n as usize) {
                let d = d.take().unwrap();
                let (mut s, mut l) = (PWSTR::null(), 0);
                d.GetAllocatedString(&MF_DEVSOURCE_ATTRIBUTE_FRIENDLY_NAME, &mut s, &mut l)?;
                v.push(s.to_string().unwrap());
                CoTaskMemFree(Some(s.0 as _));
            }
            CoTaskMemFree(Some(p as _));
            Ok(v)
        }
    }
    pub fn main() {
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
            MFStartup(MF_VERSION, 0).unwrap();
        }
        println!("installed: {:?}", iris_media::webcam::installed());
        for a in std::env::args().skip(1) {
            let t = std::time::Instant::now();
            let r = match a.as_str() {
                "list" => format!("{:?}", list()),
                "start" => format!("{:?}", iris_media::webcam::start("Iris")),
                "remove" => format!("{:?}", iris_media::webcam::remove("Iris")),
                n => {
                    std::thread::sleep(std::time::Duration::from_millis(n.parse().unwrap()));
                    continue;
                }
            };
            println!("{a}: {r} ({} ms)", t.elapsed().as_millis());
        }
    }
}
#[cfg(windows)]
fn main() {
    tool::main()
}
#[cfg(not(windows))]
fn main() {
    println!("On Linux, use: v4l2-ctl --list-devices")
}
