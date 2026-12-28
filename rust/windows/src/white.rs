//! How bright paper white is on a monitor with HDR. Follows the slider for that in the settings of Windows.

use windows_sys::Win32::Devices::Display::*;
use windows_sys::Win32::Foundation::LUID;

/// What Windows itself starts with, for the rare monitor that does not say.
const USUAL: f32 = 2.5;

/// In multiples of 80 nits. `name` is the one Windows has for the monitor, like `\\\\.\\DISPLAY1`.
pub fn level(name: &[u16; 32]) -> f32 {
    let white = find(name).and_then(|(adapter, id)| {
        // SAFETY: the request says its own size.
        unsafe {
            let mut white: DISPLAYCONFIG_SDR_WHITE_LEVEL = std::mem::zeroed();
            white.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL,
                size: size_of::<DISPLAYCONFIG_SDR_WHITE_LEVEL>() as u32,
                adapterId: adapter,
                id,
            };
            (DisplayConfigGetDeviceInfo(&mut white.header) == 0).then(|| white.SDRWhiteLevel as f32 / 1000.0)
        }
    });
    white.filter(|white| *white > 0.0).unwrap_or(USUAL)
}

/// Whether Windows mixes light on this monitor and not the values of colors: with HDR, and with automatic color
/// management, where it still calls itself a normal one.
pub fn mixes_light(name: &[u16; 32]) -> bool {
    const ENABLED: u32 = 2;
    const WIDE_COLOR_ENFORCED: u32 = 4;
    find(name).is_some_and(|(adapter, id)| {
        // SAFETY: the request says its own size.
        unsafe {
            let mut color: DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO = std::mem::zeroed();
            color.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO,
                size: size_of::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>() as u32,
                adapterId: adapter,
                id,
            };
            DisplayConfigGetDeviceInfo(&mut color.header) == 0 && color.Anonymous.value & (ENABLED | WIDE_COLOR_ENFORCED) != 0
        }
    })
}

/// What the other calls want instead of the name.
fn find(name: &[u16; 32]) -> Option<(LUID, u32)> {
    // SAFETY: every request says its own size, and the lists are as long as Windows said.
    unsafe {
        let (mut paths, mut modes) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut paths, &mut modes) != 0 {
            return None;
        }
        let mut path_list = vec![std::mem::zeroed::<DISPLAYCONFIG_PATH_INFO>(); paths as usize];
        let mut mode_list = vec![std::mem::zeroed::<DISPLAYCONFIG_MODE_INFO>(); modes as usize];
        let result = QueryDisplayConfig(
            QDC_ONLY_ACTIVE_PATHS, &mut paths, path_list.as_mut_ptr(), &mut modes, mode_list.as_mut_ptr(), std::ptr::null_mut(),
        );
        if result != 0 {
            return None;
        }
        for path in &path_list[..paths as usize] {
            let mut source: DISPLAYCONFIG_SOURCE_DEVICE_NAME = std::mem::zeroed();
            source.header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: path.sourceInfo.adapterId,
                id: path.sourceInfo.id,
            };
            let end = |text: &[u16]| text.iter().position(|c| *c == 0).unwrap_or(text.len());
            if DisplayConfigGetDeviceInfo(&mut source.header) != 0
                || source.viewGdiDeviceName[..end(&source.viewGdiDeviceName)] != name[..end(name)]
            {
                continue;
            }
            return Some((path.targetInfo.adapterId, path.targetInfo.id));
        }
        None
    }
}
