//! Default render endpoint. Reads never alter the system mixer.
use windows::{
    core::{Interface, Result, GUID, PCWSTR},
    Win32::{
        Foundation::PROPERTYKEY,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::{
            StructuredStorage::{PropVariantClear, PropVariantToStringAlloc},
            *,
        },
    },
};
const FRIENDLY: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
    pid: 14,
};

#[derive(Default, Clone, PartialEq)]
pub struct Output {
    pub id: String,
    pub name: String,
}
#[derive(Default, Clone, PartialEq)]
pub struct State {
    pub device: Output,
    pub volume: u32,
    pub muted: bool,
}
impl State {
    pub fn text(&self) -> String {
        if self.device.id.is_empty() {
            "无设备".into()
        } else if self.muted {
            "静音".into()
        } else {
            format!("{}%", self.volume)
        }
    }
}
unsafe fn enumerator() -> Result<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_INPROC_SERVER)
}
unsafe fn current() -> Result<IMMDevice> {
    enumerator()?.GetDefaultAudioEndpoint(eRender, eMultimedia)
}
unsafe fn output(d: &IMMDevice) -> Result<Output> {
    let id = d.GetId()?;
    let s = id.to_string();
    CoTaskMemFree(Some(id.0.cast()));
    let id = s?;
    let name = (|| -> Result<String> {
        let mut val = d.OpenPropertyStore(STGM_READ)?.GetValue(&FRIENDLY)?;
        let raw = PropVariantToStringAlloc(&val);
        let _ = PropVariantClear(&mut val);
        let raw = raw?;
        let text = raw.to_string();
        CoTaskMemFree(Some(raw.0.cast()));
        Ok(text?)
    })()
    .unwrap_or_else(|_| "音频输出".into());
    Ok(Output { id, name })
}
pub fn outputs() -> Result<Vec<Output>> {
    unsafe {
        let list = enumerator()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut result = vec![];
        for i in 0..list.GetCount()? {
            if let Ok(d) = list.Item(i).and_then(|d| output(&d)) {
                result.push(d);
            }
        }
        Ok(result)
    }
}
unsafe fn control() -> Result<IAudioEndpointVolume> {
    current()?.Activate(CLSCTX_ALL, None)
}
fn read() -> Result<State> {
    unsafe {
        let d = current()?;
        let mix: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        Ok(State {
            device: output(&d)?,
            volume: (mix.GetMasterVolumeLevelScalar()? * 100.).round() as u32,
            muted: mix.GetMute()?.as_bool(),
        })
    }
}
pub fn state() -> State {
    read().unwrap_or_default()
}
pub fn set(value: i32) -> Result<()> {
    unsafe {
        let mix = control()?;
        mix.SetMasterVolumeLevelScalar(value.clamp(0, 100) as f32 / 100., std::ptr::null())?;
        if value > 0 && mix.GetMute()?.as_bool() {
            mix.SetMute(false, std::ptr::null())?;
        }
        Ok(())
    }
}
pub fn adjust(delta: i32) -> Result<()> {
    if delta != 0 {
        set(read()?.volume as i32 + delta)?;
    }
    Ok(())
}
pub fn mute() -> Result<()> {
    unsafe {
        let mix = control()?;
        mix.SetMute(!mix.GetMute()?.as_bool(), std::ptr::null())
    }
}

// IPolicyConfig is optional. ABI reference: https://github.com/LizardByte/Sunshine/blob/master/src/platform/windows/PolicyConfig.h
windows_core::imp::define_interface!(Policy, PolicyVtbl, 0xf8679f50_850a_41cf_9c72_430f290290c8);
#[repr(C)]
pub struct PolicyVtbl {
    base: windows_core::IUnknown_Vtbl,
    unused: [usize; 10],
    set_default:
        unsafe extern "system" fn(*mut core::ffi::c_void, PCWSTR, ERole) -> windows_core::HRESULT,
}
const CLIENT: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);
pub fn select(id: &str) -> Result<()> {
    unsafe {
        let name = super::w(id);
        let endpoint = PCWSTR(name.as_ptr());
        let devices = enumerator()?;
        let _device = devices.GetDevice(endpoint)?;
        let policy: Policy = CoCreateInstance(&CLIENT, None, CLSCTX_INPROC_SERVER)?;
        let apply = |id, role| (policy.vtable().set_default)(policy.as_raw(), id, role).ok();
        let old = devices
            .GetDefaultAudioEndpoint(eRender, eConsole)
            .and_then(|d| output(&d))
            .ok();
        apply(endpoint, eConsole)?;
        if let Err(e) = apply(endpoint, eMultimedia) {
            if let Some(old) = old {
                let _ = apply(PCWSTR(super::w(&old.id).as_ptr()), eConsole);
            }
            return Err(e);
        }
        Ok(())
    }
}
#[test]
fn read_only_audio() {
    unsafe {
        windows::Win32::System::Ole::OleInitialize(None).unwrap();
        let list = outputs().unwrap_or_default();
        let s = state();
        assert!(s.volume <= 100);
        if !s.device.id.is_empty() {
            assert!(list.iter().any(|o| o.id == s.device.id));
        }
        eprintln!(
            "output count {}, default available {}, policy available {}",
            list.len(),
            !s.device.id.is_empty(),
            CoCreateInstance::<_, Policy>(&CLIENT, None, CLSCTX_INPROC_SERVER).is_ok()
        );
        windows::Win32::System::Ole::OleUninitialize();
    }
}
