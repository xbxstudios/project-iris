//! The webcam's driver: a user-mode driver that does nothing but tell Windows that a camera is there. The picture still
//! comes from `iris-camera`, which Windows finds through the INF file. A crash here can't take Windows down.
#[cfg(windows)]
mod framework;

/// The driver's DLL and its package, as named in the INF file.
pub const DLL: &str = "iris_driver.dll";
pub const PACKAGE: &str = "iris_driver";
/// What the device is called inside Windows. The INF file is written for it.
pub const HARDWARE_ID: &str = r"Root\IrisCamera";
/// Which version of the driver this is, see build.rs.
pub const BUILD: &str = env!("SOURCE_BUILD");

/// The INF file for a camera called `name`, whose picture comes from the class `clsid`.
pub fn inf(name: &str, clsid: &str) -> String {
    // Quotes end a text there, and a percent sign starts a placeholder.
    let name = name.replace('"', "\"\"").replace('%', "%%");
    include_str!("driver.inf")
        .replace("@NAME@", &name)
        .replace("@CLSID@", clsid)
        .replace("\r\n", "\n")
        .replace('\n', "\r\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_inf_fits_the_rest() {
        let t = inf("50% \"A\"", "{1}");
        assert!(
            t.contains("Name      = \"50%% \"\"A\"\"\"\r\n")
                && t.contains("CustomCaptureSourceClsid,,{1}\r\n")
                && !t.contains('@')
        );
        assert!(
            t.contains(HARDWARE_ID) && t.contains(&format!("%13%\\{DLL}")) && t.contains(&format!("{PACKAGE}.cat"))
        );
    }
}
