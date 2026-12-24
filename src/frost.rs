// The native accent operates on an HWND rectangle, not its region.  Use a
// backdrop sprite with its OWN geometric clip below the layered UI instead.
use super::*;
use windows::{
    core::{Interface, Result},
    System::DispatcherQueueController,
    Win32::System::WinRT::{
        Composition::ICompositorDesktopInterop, CreateDispatcherQueueController,
        DispatcherQueueOptions, DQTAT_COM_STA, DQTYPE_THREAD_CURRENT,
    },
    UI::Composition::{
        CompositionRoundedRectangleGeometry, Compositor, Desktop::DesktopWindowTarget, SpriteVisual,
    },
};
use windows_numerics::{Vector2, Vector3};

pub(crate) struct Frost {
    sprite: SpriteVisual,
    geometry: CompositionRoundedRectangleGeometry,
    target: DesktopWindowTarget,
    _compositor: Compositor,
    _queue: DispatcherQueueController,
}
impl Frost {
    pub unsafe fn new(h: HWND) -> Result<Self> {
        let queue = CreateDispatcherQueueController(DispatcherQueueOptions {
            dwSize: size_of::<DispatcherQueueOptions>() as u32,
            threadType: DQTYPE_THREAD_CURRENT,
            apartmentType: DQTAT_COM_STA,
        })?;
        let comp = Compositor::new()?;
        Self::attach(h, comp, queue)
    }
    pub unsafe fn sibling(&self, h: HWND) -> Result<Self> {
        Self::attach(h, self._compositor.clone(), self._queue.clone())
    }
    unsafe fn attach(h: HWND, comp: Compositor, queue: DispatcherQueueController) -> Result<Self> {
        let interop: ICompositorDesktopInterop = comp.cast()?;
        let target =
            interop.CreateDesktopWindowTarget(windows::Win32::Foundation::HWND(h), false)?;
        let sprite = comp.CreateSpriteVisual()?;
        let geometry = comp.CreateRoundedRectangleGeometry()?;
        sprite.SetClip(&comp.CreateGeometricClipWithGeometry(&geometry)?)?;
        sprite.SetBrush(&comp.CreateHostBackdropBrush()?)?;
        sprite.SetIsVisible(false)?;
        target.SetRoot(&sprite)?;
        Ok(Self {
            sprite,
            geometry,
            target,
            _compositor: comp,
            _queue: queue,
        })
    }
    pub unsafe fn update(&self, h: HWND, s: f32, enabled: bool) -> Result<()> {
        self.frame(
            h,
            enabled,
            W as f32 * s,
            H as f32 * s,
            FRAME_INSET as f32 * s,
            FRAME_RADIUS as f32 * s,
        )
    }
    pub unsafe fn frame(
        &self,
        h: HWND,
        enabled: bool,
        width: f32,
        height: f32,
        inset: f32,
        radius: f32,
    ) -> Result<()> {
        if !enabled {
            return self.sprite.SetIsVisible(false);
        }
        let dims = Vector2 {
            X: width - 2. * inset,
            Y: height - 2. * inset,
        };
        self.sprite.SetOffset(Vector3 {
            X: inset,
            Y: inset,
            Z: 0.,
        })?;
        self.sprite.SetSize(dims)?;
        self.geometry.SetSize(dims)?;
        self.geometry.SetCornerRadius(Vector2 {
            X: radius,
            Y: radius,
        })?;
        // Older Windows 10 builds need the host backdrop source primed.
        // Never leave the rectangular accent active between frames.
        theme::blur(h, true);
        theme::blur(h, false);
        self.sprite.SetIsVisible(true)
    }
}
impl Drop for Frost {
    fn drop(&mut self) {
        let _ = self.target.Close();
    }
}
