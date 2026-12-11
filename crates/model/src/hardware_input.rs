//! Which device input channels a track hears and records from its hardware input path.
//!
//! A single input ("In 2") is a mono source: every channel of the track takes it, so a stereo
//! track hears it on both sides. A path of several inputs ("In 1-2") gives the track's channels
//! the consecutive inputs, left to right, wrapping around the device's channels.

use crate::Route;

/// The 0-based device input that the track's channel `k` takes from `route`, on a device with
/// `device_channels` inputs; `None` when the route is not a hardware input path. Allocation-free,
/// so the audio thread can call it.
pub fn hardware_input_channel(route: &Route, k: usize, device_channels: usize) -> Option<usize> {
    let Route::Hardware(h) = route else { return None };
    let path = h.trim_start_matches("In ");
    let first = path.split(['-', ' ']).next().and_then(|n| n.parse::<usize>().ok()).map_or(0, |n| n.saturating_sub(1));
    let input = if path.contains('-') { first.saturating_add(k) } else { first };
    Some(input % device_channels.max(1))
}

#[cfg(test)]
mod tests {
    use super::hardware_input_channel;
    use crate::Route;

    fn hardware_input_channels(route: &Route, channels: usize, device_channels: usize) -> Option<Vec<usize>> {
        (0..channels).map(|k| hardware_input_channel(route, k, device_channels)).collect()
    }

    #[test]
    fn a_single_input_feeds_both_sides_and_a_pair_stays_split() {
        let input = |h: &str| Route::Hardware(h.into());
        assert_eq!(hardware_input_channels(&input("In 2"), 2, 2), Some(vec![1, 1]), "a guitar on input 2 is heard left and right");
        assert_eq!(hardware_input_channels(&input("In 1-2"), 2, 2), Some(vec![0, 1]));
        assert_eq!(hardware_input_channels(&input("In 3"), 1, 4), Some(vec![2]));
        assert_eq!(hardware_input_channels(&Route::None, 2, 2), None);
    }
}
