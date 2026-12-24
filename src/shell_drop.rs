use std::{cell::Cell, sync::mpsc::Sender};
use windows::{
    core::{implement, Ref, Result},
    Win32::{
        Foundation::{HWND, POINTL},
        System::{
            Com::{CoTaskMemFree, IDataObject},
            Ole::*,
            SystemServices::MODIFIERKEYS_FLAGS,
        },
        UI::Shell::{
            IShellItemArray, SHCreateShellItemArrayFromDataObject, SIGDN_DESKTOPABSOLUTEPARSING,
            SIGDN_FILESYSPATH,
        },
    },
};
use windows_sys::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};
pub const EVENT: u32 = WM_APP + 56;
pub enum Event {
    Hover(Option<(i32, i32)>),
    Pin(Option<(i32, i32)>, Vec<String>),
}
#[implement(IDropTarget)]
struct Target {
    dock: HWND,
    at_dock: bool,
    events: Sender<Event>,
    last: Cell<Option<(i32, i32)>>,
}
impl Target {
    fn send(&self, event: Event) {
        if self.events.send(event).is_ok() {
            unsafe {
                PostMessageW(self.dock.0, EVENT, 0, 0);
            }
        }
    }
    fn hover(&self, x: Option<(i32, i32)>) {
        if self.at_dock && self.last.replace(x) != x {
            self.send(Event::Hover(x));
        }
    }
}
unsafe fn effect(out: *mut DROPEFFECT) {
    if let Some(v) = out.as_mut() {
        *v = if v.0 & DROPEFFECT_LINK.0 != 0 {
            DROPEFFECT_LINK
        } else {
            DROPEFFECT(v.0 & DROPEFFECT_COPY.0)
        };
    }
}
unsafe fn paths(data: &IDataObject) -> Result<Vec<String>> {
    let items: IShellItemArray = SHCreateShellItemArrayFromDataObject(data)?;
    let mut paths = Vec::new();
    for i in 0..items.GetCount()?.min(16) {
        let Ok(item) = items.GetItemAt(i) else {
            continue;
        };
        let file = item.GetDisplayName(SIGDN_FILESYSPATH);
        let virtual_item = file.is_err();
        let Ok(name) = file.or_else(|_| item.GetDisplayName(SIGDN_DESKTOPABSOLUTEPARSING)) else {
            continue;
        };
        let path = name.to_string();
        CoTaskMemFree(Some(name.0.cast()));
        if let Ok(path) = path {
            if !virtual_item {
                paths.push(path);
            } else if let Some((_, id)) = super::shortcuts::system(&path) {
                paths.push(id.into());
            }
        }
    }
    Ok(paths)
}
impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        _: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        unsafe {
            effect(out);
        }
        self.hover(Some((pt.x, pt.y)));
        Ok(())
    }
    fn DragOver(&self, _: MODIFIERKEYS_FLAGS, pt: &POINTL, out: *mut DROPEFFECT) -> Result<()> {
        unsafe {
            effect(out);
        }
        self.hover(Some((pt.x, pt.y)));
        Ok(())
    }
    fn DragLeave(&self) -> Result<()> {
        self.hover(None);
        Ok(())
    }
    fn Drop(
        &self,
        data: Ref<IDataObject>,
        _: MODIFIERKEYS_FLAGS,
        pt: &POINTL,
        out: *mut DROPEFFECT,
    ) -> Result<()> {
        self.hover(None);
        unsafe {
            effect(out);
            if out.is_null() || (*out).0 == 0 {
                return Ok(());
            }
            let files = data.ok().and_then(|o| paths(o)).unwrap_or_default();
            if files.is_empty() {
                *out = DROPEFFECT_NONE;
            } else {
                self.send(Event::Pin(self.at_dock.then_some((pt.x, pt.y)), files));
            }
        }
        Ok(())
    }
}
pub struct Registration(HWND);
impl Drop for Registration {
    fn drop(&mut self) {
        unsafe {
            let _ = RevokeDragDrop(self.0);
        }
    }
}
pub unsafe fn register(
    hwnd: super::HWND,
    dock: super::HWND,
    events: Sender<Event>,
) -> Option<Registration> {
    let target: IDropTarget = Target {
        dock: HWND(dock),
        at_dock: hwnd == dock,
        events,
        last: Cell::new(None),
    }
    .into();
    RegisterDragDrop(HWND(hwnd), &target).ok()?;
    Some(Registration(HWND(hwnd)))
}
#[test]
fn desktop_computer_data_object() {
    use windows::Win32::UI::Shell::{BHID_DataObject, IShellItem, SHCreateItemFromParsingName};
    unsafe {
        OleInitialize(None).unwrap();
        {
            let name = super::w(super::dock::COMPUTER);
            let item: IShellItem =
                SHCreateItemFromParsingName(windows::core::PCWSTR(name.as_ptr()), None).unwrap();
            let data: IDataObject = item.BindToHandler(None, &BHID_DataObject).unwrap();
            assert_eq!(paths(&data).unwrap(), [super::dock::COMPUTER]);
        }
        OleUninitialize();
    }
}
