//! What GStreamer has to do for a recording on Wayland. GNOME and KDE record the screen with it too.

use oddsnap_core::geometry::{Point, Rect};

/// A monitor that the desktop shares.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shared {
    pub node: u32,
    /// In the units of the desktop.
    pub position: Point,
    pub size: (i32, i32),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub node: u32,
    pub monitor: Rect,
    /// What of the monitor is in the recording.
    pub visible: Rect,
}

/// Which of our monitors a stream shows. The desktop counts them in its own units.
pub fn monitor_of(shared: &Shared, monitors: &[Rect]) -> Option<Rect> {
    let distance = |monitor: &Rect| {
        let factor = if shared.size.0 > 0 { f64::from(monitor.w) / f64::from(shared.size.0) } else { 1.0 };
        let away = |theirs: i32, ours: i32| (f64::from(theirs) * factor - f64::from(ours)).abs();
        away(shared.position.x, monitor.x) + away(shared.position.y, monitor.y) + away(shared.size.1, monitor.h)
    };
    monitors.iter().copied().min_by(|a, b| distance(a).total_cmp(&distance(b)))
}

/// None when a monitor is missing that the area is on: a part of the recording would be black.
pub fn parts(shared: &[Shared], area: Rect, monitors: &[Rect]) -> Option<Vec<Part>> {
    let mut parts: Vec<Part> = Vec::new();
    for one in shared {
        let monitor = monitor_of(one, monitors)?;
        let visible = area.intersect(monitor);
        if !visible.is_empty() && !parts.iter().any(|part| part.monitor == monitor) {
            parts.push(Part { node: one.node, monitor, visible });
        }
    }
    let is_there = |monitor: &Rect| area.intersect(*monitor).is_empty() || parts.iter().any(|part| part.monitor == *monitor);
    (!parts.is_empty() && monitors.iter().all(is_there)).then_some(parts)
}

pub fn visible(parts: &[Part]) -> Rect {
    parts.iter().map(|part| part.visible).reduce(Rect::union).unwrap_or(Rect::EMPTY)
}

/// The pictures of several monitors are put together to one. `file` is the open connection to PipeWire.
pub fn steps(file: i32, parts: &[Part]) -> Vec<String> {
    const NEWEST: &str = "queue leaky=downstream max-size-buffers=2 !";
    let read = |part: &Part| {
        let Part { node, monitor, visible } = part;
        // Some desktops give the picture as the monitor is, and say how it is turned.
        format!(
            "pipewiresrc fd={file} path={node} do-timestamp=true keepalive-time=100 always-copy=true ! videoconvert ! videoflip method=automatic ! \
             videoscale ! video/x-raw,width={},height={} ! videocrop left={} top={} right={} bottom={} ! videoconvert ! \
             video/x-raw,format=BGRA,width={},height={} !",
            monitor.w, monitor.h, visible.x - monitor.x, visible.y - monitor.y, monitor.right() - visible.right(), monitor.bottom() - visible.bottom(),
            visible.w, visible.h
        )
    };
    let end = format!("{NEWEST} fdsink fd=1 sync=false");
    let text = match parts {
        [one] => format!("-q {} {end}", read(one)),
        _ => {
            let all = visible(parts);
            let places: String = parts.iter().enumerate().map(|(i, part)| format!("sink_{i}::xpos={} sink_{i}::ypos={} ", part.visible.x - all.x, part.visible.y - all.y)).collect();
            let sources: String = parts.iter().enumerate().map(|(i, part)| format!(" {} {NEWEST} all.sink_{i}", read(part))).collect();
            format!("-q compositor name=all background=transparent {places}! video/x-raw,format=BGRA,width={},height={},framerate=60/1 ! {end}{sources}", all.w, all.h)
        }
    };
    text.split(' ').map(str::to_owned).collect()
}

/// The first pixel of each monitor. With only one there is nothing to wait for.
pub fn corners(parts: &[Part]) -> Vec<usize> {
    let all = visible(parts);
    let first = |part: &Part| ((part.visible.y - all.y) * all.w + part.visible.x - all.x) as usize;
    if parts.len() == 1 { Vec::new() } else { parts.iter().map(first).collect() }
}

/// One monitor can be there a moment before another. Until then its place is see-through.
pub fn has_all(picture: &[u8], corners: &[usize]) -> bool {
    corners.iter().all(|corner| picture[corner * 4 + 3] != 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    const MONITORS: [Rect; 2] = [Rect::new(0, 0, 3840, 2160), Rect::new(3840, 0, 1920, 1080)];

    fn shared(node: u32, x: i32, w: i32, h: i32) -> Shared {
        Shared { node, position: Point { x, y: 0 }, size: (w, h) }
    }

    #[test]
    fn a_monitor_is_found_in_other_units() {
        assert_eq!(monitor_of(&shared(1, 0, 1920, 1080), &MONITORS), Some(MONITORS[0]));
        assert_eq!(monitor_of(&shared(1, 1920, 1920, 1080), &[Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 1920, 1080)]).unwrap().x, 1920);
        assert_eq!(monitor_of(&shared(1, 0, 0, 0), &[]), None);
    }

    #[test]
    fn one_monitor_is_cut() {
        let parts = parts(&[shared(42, 0, 1920, 1080)], Rect::new(100, 50, 640, 480), &MONITORS).unwrap();
        let text = steps(7, &parts).join(" ");
        assert!(text.starts_with("-q pipewiresrc fd=7 path=42 "), "{text}");
        assert!(text.contains(" videoscale ! video/x-raw,width=3840,height=2160 ! videocrop left=100 top=50 right=3100 bottom=1630 ! "), "{text}");
        assert!(text.ends_with(" video/x-raw,format=BGRA,width=640,height=480 ! queue leaky=downstream max-size-buffers=2 ! fdsink fd=1 sync=false"), "{text}");
        assert!(!text.contains("  ") && corners(&parts).is_empty());
    }

    #[test]
    fn several_are_put_together() {
        let monitors = [Rect::new(0, 0, 1920, 1080), Rect::new(1920, 0, 1280, 720)];
        let both = [shared(1, 0, 1920, 1080), shared(2, 1920, 1280, 720)];
        let area = Rect::new(1900, 10, 40, 20);
        let parts = parts(&both, area, &monitors).unwrap();
        let text = steps(3, &parts).join(" ");
        assert!(text.contains("sink_0::xpos=0 sink_0::ypos=0 sink_1::xpos=20 sink_1::ypos=0 ! video/x-raw,format=BGRA,width=40,height=20,framerate=60/1 !"), "{text}");
        assert!(text.contains(" ! queue leaky=downstream max-size-buffers=2 ! all.sink_0 pipewiresrc fd=3 path=2 "), "{text}");
        assert_eq!(corners(&parts), [0, 20]);
        let mut picture = vec![0; 40 * 20 * 4];
        picture[3] = 255;
        assert!(!has_all(&picture, &corners(&parts)));
        picture[20 * 4 + 3] = 255;
        assert!(has_all(&picture, &corners(&parts)));
        // The second monitor was not shared.
        assert_eq!(super::parts(&both[..1], area, &monitors), None);
        assert_eq!(super::parts(&[], area, &monitors), None);
    }
}
