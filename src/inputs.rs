//! Windows recording endpoints. Listing reads device metadata only.
use anyhow::{Context, Result};
use std::collections::{BTreeMap, HashSet};
use windows::{
    Win32::{
        Devices::FunctionDiscovery::{PKEY_Device_DeviceDesc, PKEY_Device_FriendlyName},
        Media::Audio::{
            DEVICE_STATE_ACTIVE, IMMDevice, IMMDeviceEnumerator, MMDeviceEnumerator, eCapture,
            eConsole,
        },
        System::Com::{
            CLSCTX_ALL, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx, CoTaskMemFree,
            CoUninitialize, STGM_READ,
        },
    },
    core::BSTR,
};

#[derive(serde::Serialize)]
pub struct Input {
    pub device: String,
    pub name: String,
    pub default: bool,
}

fn endpoint_id(device: &IMMDevice) -> Option<String> {
    unsafe {
        let id = device.GetId().ok()?;
        if id.is_null() {
            return None;
        }
        // GetId transfers a task-allocator string even if decoding fails.
        let decoded = id.to_string();
        CoTaskMemFree(Some(id.0.cast()));
        decoded.ok().filter(|id| !id.is_empty())
    }
}

fn friendly_name(device: &IMMDevice) -> Option<String> {
    let store = unsafe { device.OpenPropertyStore(STGM_READ).ok()? };
    [PKEY_Device_FriendlyName, PKEY_Device_DeviceDesc]
        .iter()
        .find_map(|key| {
            // Both the property variant and the converted BSTR own their storage.
            let value = unsafe { store.GetValue(key).ok()? };
            let name = BSTR::try_from(&value).ok()?.to_string();
            let name = name.trim();
            (!name.is_empty()).then(|| name.to_owned())
        })
}

fn make_list(devices: BTreeMap<String, String>, default: Option<String>) -> Vec<Input> {
    let mut names = HashSet::new();
    let mut inputs = Vec::with_capacity(devices.len());
    // Allocate suffixes in endpoint ID order so changing the default doesn't
    // swap the labels of otherwise identical microphones.
    for (device, base) in devices {
        let mut name = base.clone();
        let mut index = 1;
        while !names.insert(name.to_lowercase()) {
            index += 1;
            name = format!("{base} ({index})");
        }
        inputs.push(Input {
            default: Some(&device) == default.as_ref(),
            device,
            name,
        });
    }
    inputs.sort_by_cached_key(|input| (!input.default, input.name.to_lowercase()));
    inputs
}

pub fn list() -> Result<Vec<Input>> {
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() };
        }
    }
    unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
    let _apartment = Apartment;
    let enumerator: IMMDeviceEnumerator =
        unsafe { CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL) }
            .context("Could not access Windows audio devices")?;
    let endpoints = unsafe { enumerator.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE) }
        .context("Could not list recording devices. Check the Windows Audio service.")?;
    let default = unsafe { enumerator.GetDefaultAudioEndpoint(eCapture, eConsole) }
        .ok()
        .and_then(|device| endpoint_id(&device));
    let mut devices = BTreeMap::new();
    for index in 0..unsafe { endpoints.GetCount()? } {
        // A USB or Bluetooth endpoint may disappear during a refresh.
        let Ok(device) = (unsafe { endpoints.Item(index) }) else {
            continue;
        };
        let Some(id) = endpoint_id(&device) else {
            continue;
        };
        let name = friendly_name(&device).unwrap_or_else(|| "Audio input".into());
        if unsafe { device.GetState() }.is_ok_and(|state| state == DEVICE_STATE_ACTIVE) {
            devices.insert(id, name);
        }
    }
    Ok(make_list(devices, default))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unique_labels_survive_default_changes() {
        let devices = BTreeMap::from([
            ("a".into(), "Mic".into()),
            ("b".into(), "Mic".into()),
            ("c".into(), "Line In".into()),
        ]);
        let first = make_list(devices.clone(), Some("b".into()));
        assert_eq!(first[0].device, "b");
        assert_eq!(first[0].name, "Mic (2)");
        assert_eq!(first[1].name, "Line In");
        let second = make_list(devices, None);
        assert!(second.iter().all(|i| !i.default));
        assert_eq!(second[2].name, first[0].name);
        assert_eq!(second[2].device, first[0].device);
    }

    #[test]
    #[ignore = "requires Windows Audio, enumerates input metadata without opening a stream"]
    fn enumerate_input_metadata() -> Result<()> {
        let inputs = list()?;
        let mut ids = HashSet::new();
        let mut labels = HashSet::new();
        for (index, device) in inputs.iter().enumerate() {
            assert!(!device.device.is_empty() && ids.insert(&device.device));
            assert!(!device.name.is_empty() && labels.insert(device.name.to_lowercase()));
            assert!(!device.default || index == 0);
        }
        println!("Available Windows input devices: {}", inputs.len());
        Ok(())
    }
}
