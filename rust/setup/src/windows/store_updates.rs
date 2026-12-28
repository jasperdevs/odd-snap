//! Updates one app from the Microsoft Store, such as Python, without opening the Store. The `windows` package leaves
//! this part of Windows out, so what is used of it is described at the end.

use calls::{Item, Manager, Options, State};
use oddsnap_uploads::Stop;
use std::time::Duration;
use windows::core::{Result, HSTRING};

const CLIENT: &str = "OddSnap";
const CANCELED: &str = "The update was cancelled in the Microsoft Store.";
const FAILED: &str = "The Microsoft Store could not finish the update.";

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Progress {
    /// From 0 to 0.99, when it is known.
    pub done: Option<f64>,
    /// The old version is being replaced, which can't be measured.
    pub is_replacing: bool,
}

#[derive(Debug, PartialEq)]
pub enum StoreProblem {
    Canceled,
    /// English, to be translated.
    Failed(String),
}

impl From<windows::core::Error> for StoreProblem {
    fn from(error: windows::core::Error) -> Self {
        Self::Failed(error.message())
    }
}

/// Asks Microsoft, so not on the thread of the windows. `product` is the id in the Store.
pub fn has_update(product: &str) -> Result<bool> {
    Ok(find(product, false)?.is_some())
}

/// Comes back when the new version is there. Also fine when there was nothing to update.
pub fn update(product: &str, stop: &Stop, report: &mut dyn FnMut(Progress)) -> std::result::Result<(), StoreProblem> {
    let Some(item) = find(product, true)? else { return Ok(()) };
    let mut last = Progress::default();
    loop {
        if stop.is_over() {
            item.cancel()?;
            return Err(StoreProblem::Canceled);
        }
        let status = item.status()?;
        let Some(now) = progress(status.state()?, status.percent()?, || status.error())? else { return Ok(()) };
        if now != last {
            last = now;
            report(now);
        }
        std::thread::sleep(Duration::from_millis(300));
    }
}

/// Nothing when it is done.
fn progress(state: State, percent: f64, error: impl Fn() -> Option<String>) -> std::result::Result<Option<Progress>, StoreProblem> {
    match state {
        State::COMPLETED => Ok(None),
        State::CANCELED => Err(StoreProblem::Failed(CANCELED.into())),
        State::ERROR => Err(StoreProblem::Failed(error().unwrap_or_else(|| FAILED.into()))),
        _ => {
            let is_replacing = state == State::INSTALLING;
            let done = (!is_replacing && percent > 0.0).then(|| percent.round().min(99.0) / 100.0);
            Ok(Some(Progress { done, is_replacing }))
        }
    }
}

fn find(product: &str, install: bool) -> Result<Option<Item>> {
    let options = Options::new()?;
    options.install_what_is_found(install)?;
    match Manager::new()?.search(&HSTRING::from(product), &HSTRING::from(CLIENT), &options)?.join() {
        Ok(item) => Ok(Some(item)),
        // No update comes as an empty answer, which is an "error" that says all is well.
        Err(error) if error.code().is_ok() => Ok(None),
        Err(error) => Err(error),
    }
}

/// From the description that Windows has of it (Windows.ApplicationModel.Store.Preview.InstallControl, read with
/// windows-bindgen 0.65). The order of the functions counts. The ones that nobody uses are `usize`.
mod calls {
    use std::ffi::c_void;
    use windows::core::{
        imp, IInspectable, IInspectable_Vtbl, IUnknown, Interface, Result, RuntimeName, RuntimeType, Type, GUID, HRESULT, HSTRING,
    };
    use windows_future::IAsyncOperation;

    type This = *mut c_void;

    macro_rules! class {
        ($name:ident, $first:ident, $path:literal) => {
            #[repr(transparent)]
            #[derive(Clone, Debug, PartialEq, Eq)]
            pub struct $name(IUnknown);
            imp::interface_hierarchy!($name, IUnknown, IInspectable);
            impl RuntimeType for $name {
                const SIGNATURE: imp::ConstBuffer = imp::ConstBuffer::for_class::<Self, $first>();
            }
            // SAFETY: an object of this class is given as its first interface, with the functions and the id of that.
            unsafe impl Interface for $name {
                type Vtable = <$first as Interface>::Vtable;
                const IID: GUID = <$first as Interface>::IID;
            }
            impl RuntimeName for $name {
                const NAME: &'static str = concat!("Windows.ApplicationModel.Store.Preview.InstallControl.", $path);
            }
        };
    }

    macro_rules! interface {
        ($name:ident, $functions:ident, $id:literal) => {
            imp::define_interface!($name, $functions, $id);
            impl RuntimeType for $name {
                const SIGNATURE: imp::ConstBuffer = imp::ConstBuffer::for_interface::<Self>();
            }
        };
    }

    macro_rules! create {
        ($name:ident) => {
            pub fn new() -> Result<Self> {
                static FACTORY: imp::FactoryCache<$name, imp::IGenericFactory> = imp::FactoryCache::new();
                FACTORY.call(|factory| factory.ActivateInstance::<Self>())
            }
        };
    }

    class!(Manager, IManager, "AppInstallManager");
    class!(Item, IItem, "AppInstallItem");
    class!(Status, IStatus, "AppInstallStatus");
    class!(Options, IOptions, "AppUpdateOptions");

    interface!(IManager, ManagerFunctions, 0x9353e170_8441_4b45_bd72_7c2fa925beee);
    interface!(IManager6, Manager6Functions, 0xc9e7d408_f27a_4471_b2f4_e76efcbebcca);
    interface!(IItem, ItemFunctions, 0x49d3dfab_168a_4cbf_a93a_9e448c82737d);
    interface!(IStatus, StatusFunctions, 0x936dccfa_2450_4126_88b1_6127a644dd5c);
    interface!(IOptions, OptionsFunctions, 0x26f0b02f_c2f3_4aea_af8c_6308dd9db85f);
    interface!(IOptions2, Options2Functions, 0xf4646e08_ed26_4bf9_9679_48f628e53df8);

    #[repr(C)]
    pub struct ManagerFunctions {
        base: IInspectable_Vtbl,
    }

    #[repr(C)]
    pub struct Manager6Functions {
        base: IInspectable_Vtbl,
        search_all: usize,
        search_all_for_user: usize,
        search: unsafe extern "system" fn(This, This, This, This, This, This, *mut This) -> HRESULT,
    }

    #[repr(C)]
    pub struct ItemFunctions {
        base: IInspectable_Vtbl,
        product: usize,
        family: usize,
        kind: usize,
        is_from_user: usize,
        status: unsafe extern "system" fn(This, *mut This) -> HRESULT,
        cancel: unsafe extern "system" fn(This) -> HRESULT,
    }

    #[repr(C)]
    pub struct StatusFunctions {
        base: IInspectable_Vtbl,
        state: unsafe extern "system" fn(This, *mut State) -> HRESULT,
        size: usize,
        downloaded: usize,
        percent: unsafe extern "system" fn(This, *mut f64) -> HRESULT,
        error: unsafe extern "system" fn(This, *mut HRESULT) -> HRESULT,
    }

    #[repr(C)]
    pub struct OptionsFunctions {
        base: IInspectable_Vtbl,
    }

    #[repr(C)]
    pub struct Options2Functions {
        base: IInspectable_Vtbl,
        installs: unsafe extern "system" fn(This, *mut bool) -> HRESULT,
        set_installs: unsafe extern "system" fn(This, bool) -> HRESULT,
    }

    #[repr(transparent)]
    #[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
    pub struct State(pub i32);

    impl State {
        pub const INSTALLING: Self = Self(5);
        pub const COMPLETED: Self = Self(6);
        pub const CANCELED: Self = Self(7);
        pub const ERROR: Self = Self(9);
    }

    impl Manager {
        create!(Manager);

        pub fn search(&self, product: &HSTRING, client: &HSTRING, options: &Options) -> Result<IAsyncOperation<Item>> {
            let this = self.cast::<IManager6>()?;
            let (none, mut found) = (HSTRING::new(), std::ptr::null_mut());
            // SAFETY: the texts and options live until it returns, and what it gives is owned by the result.
            unsafe {
                let text = |text: &HSTRING| std::mem::transmute_copy::<HSTRING, This>(text);
                let (sku, vector) = (text(&none), text(&none));
                (this.vtable().search)(this.as_raw(), text(product), sku, vector, text(client), options.as_raw(), &mut found)
                    .and_then(|| Type::from_abi(found))
            }
        }
    }

    impl Item {
        pub fn status(&self) -> Result<Status> {
            let mut status = std::ptr::null_mut();
            // SAFETY: what it gives is owned by the result.
            unsafe { (self.vtable().status)(self.as_raw(), &mut status).and_then(|| Type::from_abi(status)) }
        }

        pub fn cancel(&self) -> Result<()> {
            // SAFETY: only needs the object.
            unsafe { (self.vtable().cancel)(self.as_raw()).ok() }
        }
    }

    impl Status {
        pub fn state(&self) -> Result<State> {
            let mut state = State::default();
            // SAFETY: it writes one number.
            unsafe { (self.vtable().state)(self.as_raw(), &mut state) }.map(|| state)
        }

        pub fn percent(&self) -> Result<f64> {
            let mut percent = 0.0;
            // SAFETY: it writes one number.
            unsafe { (self.vtable().percent)(self.as_raw(), &mut percent) }.map(|| percent)
        }

        pub fn error(&self) -> Option<String> {
            let mut code = HRESULT(0);
            // SAFETY: it writes one number.
            unsafe { (self.vtable().error)(self.as_raw(), &mut code) }.ok().ok()?;
            code.is_err().then(|| code.message()).filter(|text| !text.is_empty())
        }
    }

    impl Options {
        create!(Options);

        pub fn install_what_is_found(&self, on: bool) -> Result<()> {
            let this = self.cast::<IOptions2>()?;
            // SAFETY: only takes a yes or no.
            unsafe { (this.vtable().set_installs)(this.as_raw(), on).ok() }
        }

        #[cfg(test)]
        pub fn installs_what_is_found(&self) -> Result<bool> {
            let (this, mut on) = (self.cast::<IOptions2>()?, false);
            // SAFETY: it writes one yes or no.
            unsafe { (this.vtable().installs)(this.as_raw(), &mut on) }.map(|| on)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use super::calls::{IManager, IManager6};
    use windows::core::Interface;

    #[test]
    fn how_far_it_is() {
        let of = |state, percent| progress(State(state), percent, || None);
        let at = |done, is_replacing| Ok(Some(Progress { done, is_replacing }));
        assert_eq!(of(0, 0.0), at(None, false));
        assert_eq!(of(3, 41.6), at(Some(0.42), false));
        assert_eq!(of(3, 100.0), at(Some(0.99), false));
        assert_eq!(of(5, 80.0), at(None, true));
        assert_eq!(of(6, 100.0), Ok(None));
        assert_eq!(of(7, 10.0), Err(StoreProblem::Failed(CANCELED.into())));
        assert_eq!(of(9, 10.0), Err(StoreProblem::Failed(FAILED.into())));
        assert_eq!(progress(State(9), 0.0, || Some("No space".into())), Err(StoreProblem::Failed("No space".into())));
    }

    // Makes the objects but searches nothing, so Microsoft is not asked and nothing is updated.
    #[test]
    fn windows_has_what_is_described_here() {
        let options = Options::new().unwrap();
        for on in [true, false] {
            options.install_what_is_found(on).unwrap();
            assert_eq!(options.installs_what_is_found().unwrap(), on);
        }
        let manager = Manager::new().unwrap();
        assert!(manager.cast::<IManager>().is_ok() && manager.cast::<IManager6>().is_ok());
    }
}
