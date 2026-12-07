//! AppKit asks for a promised file after the receiver accepts the drop.

use std::ffi::{CStr, OsStr};
use std::io;
use std::os::unix::ffi::OsStrExt as _;
use std::path::{Path, PathBuf};
use std::ptr;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use block2::Block;
use objc2::rc::Retained;
use objc2::runtime::{AnyObject, ProtocolObject};
use objc2::{ClassType, DeclaredClass, declare_class, msg_send_id, mutability};
use objc2_app_kit::{NSDraggingItem, NSFilePromiseProvider, NSFilePromiseProviderDelegate};
use objc2_foundation::{
    MainThreadMarker, NSError, NSObject, NSObjectProtocol, NSOperationQueue, NSString, NSURL,
};

use super::Outcome;

pub type WritePromise = Arc<dyn Fn(&Path, &Path) -> io::Result<()> + Send + Sync>;

pub(super) fn item(
    main: MainThreadMarker,
    source: &Path,
    write: WritePromise,
    copy_accepted: Arc<AtomicBool>,
) -> Result<Retained<NSDraggingItem>, Outcome> {
    let name = source
        .file_name()
        .and_then(OsStr::to_str)
        .ok_or(Outcome::Unavailable)?;
    // SAFETY: The AppKit objects are initialized on the main thread. The provider keeps its
    // delegate alive for as long as it can request the promised file.
    unsafe {
        let delegate: Retained<Delegate> = msg_send_id![
            super(Delegate::alloc().set_ivars(Promise {
                source: source.to_path_buf(),
                name: name.to_owned(),
                write,
                copy_accepted,
            })),
            init
        ];
        let provider = NSFilePromiseProvider::initWithFileType_delegate(
            NSFilePromiseProvider::alloc(),
            &NSString::from_str("public.data"),
            ProtocolObject::from_ref(&*delegate),
        );
        provider.setUserInfo(Some(&*delegate as &AnyObject));
        Ok(NSDraggingItem::initWithPasteboardWriter(
            main.alloc(),
            ProtocolObject::from_ref(&*provider),
        ))
    }
}

struct Promise {
    source: PathBuf,
    name: String,
    write: WritePromise,
    copy_accepted: Arc<AtomicBool>,
}

declare_class!(
    struct Delegate;

    // SAFETY: The delegate's state is immutable and the copy callback supports background threads.
    unsafe impl ClassType for Delegate {
        type Super = NSObject;
        type Mutability = mutability::InteriorMutable;
        const NAME: &'static str = "KorttyPromisedFileDelegate";
    }

    impl DeclaredClass for Delegate { type Ivars = Promise; }
    unsafe impl NSObjectProtocol for Delegate {}

    // SAFETY: The methods match AppKit's file promise selectors. The pasteboard gets only a
    // filename and the delegate writes bytes through the application's checked copy function.
    unsafe impl NSFilePromiseProviderDelegate for Delegate {
        #[method_id(filePromiseProvider:fileNameForType:)]
        fn filename(&self, _: &NSFilePromiseProvider, _: &NSString) -> Retained<NSString> {
            NSString::from_str(&self.ivars().name)
        }

        #[method_id(operationQueueForFilePromiseProvider:)]
        fn queue(&self, _: &NSFilePromiseProvider) -> Retained<NSOperationQueue> {
            // SAFETY: The operation queue can be created on any thread.
            unsafe { NSOperationQueue::new() }
        }

        #[method(filePromiseProvider:writePromiseToURL:completionHandler:)]
        fn write(&self, _: &NSFilePromiseProvider, destination: &NSURL, done: &Block<dyn Fn(*mut NSError)>) {
            let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.ivars().copy_to(destination)
            }));
            let error = (!matches!(result, Ok(Ok(())))).then(|| {
                // SAFETY: Creating an NSError with an immutable domain is thread-safe.
                unsafe { NSError::errorWithDomain_code_userInfo(
                    &NSString::from_str("kortty.AppKitFilePromise"),
                    1,
                    None,
                ) }
            });
            done.call((error.as_deref().map_or(ptr::null_mut(), |error| ptr::from_ref(error).cast_mut()),));
        }
    }
);

impl Promise {
    fn copy_to(&self, destination: &NSURL) -> io::Result<()> {
        if !self.copy_accepted.load(Ordering::Acquire) {
            return Err(io::Error::from(io::ErrorKind::PermissionDenied));
        }
        // SAFETY: AppKit holds an immutable URL for the duration of the write callback.
        if unsafe { !destination.isFileURL() } {
            return Err(io::Error::from(io::ErrorKind::InvalidInput));
        }
        // SAFETY: File URLs have a NUL-terminated filesystem representation owned by the URL.
        let path = unsafe { CStr::from_ptr(destination.fileSystemRepresentation().as_ptr()) };
        let path = Path::new(OsStr::from_bytes(path.to_bytes()));
        // NSFilePromiseProvider already holds the coordinated write claim here.
        (self.write)(&self.source, path)
    }
}
