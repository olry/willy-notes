//! Lists the microphones and speakers, and picks the right one.

use anyhow::{Context, Result};
use cpal::traits::{DeviceTrait, HostTrait};
use cpal::{Device, SupportedStreamConfig};
use std::panic::AssertUnwindSafe;

const NOT_FOR_TALKING: [&str; 17] = [
    "cam", "webcam", "facecam", "camera", "caméra", "brio", "kiyo", "droidcam", "iriun", "obs",
    "virtual", "virtuel", "nomachine", "voicemeeter", "steam", "stereo mix", "mixage stéréo",
];

/**
 * Lists the microphones or the speakers that are connected right now.
 */
pub fn names(is_microphone: bool) -> Vec<String> {
    connected(is_microphone).into_iter().map(|(name, _)| name).collect()
}

/**
 * The device used when the user did not choose one.
 *
 * For the computer's sound it is always the one Windows plays on.
 */
pub fn automatic(is_microphone: bool) -> Option<String> {
    let speakers = windows_default(false).and_then(|device| name_of(&device));
    if !is_microphone {
        return speakers;
    }
    let default = windows_default(true).and_then(|device| name_of(&device));
    pick_microphone(default, &names(true), &speakers.unwrap_or_default())
}

/**
 * The device chosen in the Windows sound settings.
 */
fn windows_default(is_microphone: bool) -> Option<Device> {
    let host = cpal::default_host();
    if is_microphone { host.default_input_device() } else { host.default_output_device() }
}

/**
 * Keeps the Windows microphone, unless it is a camera or a virtual one.
 *
 * Then the microphone of the headset being listened to is best, then any real
 * one. A camera is still better than nothing.
 */
fn pick_microphone(default: Option<String>, all: &[String], speakers: &str) -> Option<String> {
    if default.as_deref().is_some_and(is_for_talking) {
        return default;
    }
    let mut real = all.iter().filter(|name| is_for_talking(name));
    let same_headset = real.clone().find(|name| hardware(name) == hardware(speakers));
    same_headset.or(real.next()).cloned().or(default)
}

/**
 * False for cameras and for virtual devices made by other programs.
 */
fn is_for_talking(name: &str) -> bool {
    let words = name.to_lowercase().replace(|letter: char| !letter.is_alphanumeric(), " ");
    let words = format!(" {words} ");
    !NOT_FOR_TALKING.iter().any(|bad| words.contains(&format!(" {bad} ")))
}

/**
 * The part in parentheses: "Microphone (G06-BT)" and "Speakers (G06-BT)" are one headset.
 */
fn hardware(name: &str) -> &str {
    name.split_once('(').map_or(name, |(_, hardware)| hardware)
}

/**
 * The name Windows shows for a device.
 *
 * The sound library panics when the device is unplugged at this very moment,
 * which must not close the app.
 */
fn name_of(device: &Device) -> Option<String> {
    let description = std::panic::catch_unwind(AssertUnwindSafe(|| device.description()));
    Some(description.ok()?.ok()?.name().to_string())
}

/**
 * Every connected device with its name.
 */
fn connected(is_microphone: bool) -> Vec<(String, Device)> {
    let host = cpal::default_host();
    let devices: Vec<Device> = if is_microphone {
        host.input_devices().into_iter().flatten().collect()
    } else {
        host.output_devices().into_iter().flatten().collect()
    };
    devices.into_iter().filter_map(|device| Some((name_of(&device)?, device))).collect()
}

/**
 * The wanted device if it is connected, or else the automatic one, with its name.
 *
 * Two screens can have the same name. Then the one Windows uses is taken.
 */
pub fn choose(is_microphone: bool, wanted: &str) -> Option<(String, Device)> {
    let mut devices = connected(is_microphone);
    let is_connected = devices.iter().any(|(name, _)| name == wanted);
    let chosen = if is_connected { wanted.to_string() } else { automatic(is_microphone)? };
    devices.retain(|(name, _)| *name == chosen);
    let default = windows_default(is_microphone).and_then(|device| device.id().ok());
    let position = devices.iter().position(|(_, device)| device.id().ok() == default).unwrap_or(0);
    (position < devices.len()).then(|| devices.swap_remove(position))
}

/**
 * Finds the device to record and its sound format. An empty name means automatic.
 *
 * The last value says when the wanted one is missing.
 */
pub fn find(is_microphone: bool, wanted: &str) -> Result<(Device, SupportedStreamConfig, Option<String>)> {
    let missing = if is_microphone { "no microphone found" } else { "no speakers found" };
    let (name, device) = choose(is_microphone, wanted).context(missing)?;
    let format = if is_microphone { device.default_input_config()? } else { device.default_output_config()? };
    let is_replaced = !wanted.is_empty() && name != wanted;
    Ok((device, format, is_replaced.then(|| format!("{wanted} is not connected, using {name}."))))
}

#[cfg(test)]
mod tests {
    use super::*;

    /**
     * Picks among these microphones while listening on a G06 headset.
     */
    fn pick(default: &str, all: &[&str]) -> Option<String> {
        let all: Vec<String> = all.iter().map(|name| name.to_string()).collect();
        pick_microphone((!default.is_empty()).then(|| default.into()), &all, "Speakers (G06-BT)")
    }

    /**
     * The choice made in Windows is respected when it is a normal microphone.
     */
    #[test]
    fn a_normal_windows_default_microphone_is_kept() {
        let all = ["Microphone (G06-BT)", "Microphone (Yeti Stereo Microphone)"];
        assert_eq!(pick(all[1], &all).unwrap(), all[1]);
    }

    /**
     * The headset wins over other microphones, a camera is the last resort.
     */
    #[test]
    fn a_camera_or_virtual_default_is_replaced_by_the_headset_then_by_any_real_microphone() {
        let camera = "Microphone (Live Streamer CAM 313)";
        let virtual_one = "Microphone (NoMachine Microphone Adapter)";
        let desk = "Microphone (Realtek High Definition Audio)";
        let headset = "Microphone (G06-BT)";
        assert_eq!(pick(camera, &[camera, virtual_one, desk, headset]).unwrap(), headset);
        assert_eq!(pick(virtual_one, &[camera, virtual_one, desk]).unwrap(), desk);
        assert_eq!(pick(camera, &[camera, virtual_one]).unwrap(), camera);
        assert_eq!(pick("", &[]), None);
    }
}
