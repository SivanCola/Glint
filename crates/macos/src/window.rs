//! Only query the known panel ID. No desktop enumeration or pixel capture.
use std::ffi::c_void;
type Object = *const c_void;

#[repr(C)]
#[derive(Default)]
struct Rect {
    x: f64,
    y: f64,
    width: f64,
    height: f64,
}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    static kCGWindowBounds: Object;
    fn CGWindowListCopyWindowInfo(options: u32, id: u32) -> Object;
    fn CGRectMakeWithDictionaryRepresentation(dict: Object, rect: *mut Rect) -> bool;
}

#[link(name = "CoreFoundation", kind = "framework")]
unsafe extern "C" {
    fn CFArrayGetCount(array: Object) -> isize;
    fn CFArrayGetValueAtIndex(array: Object, index: isize) -> Object;
    fn CFDictionaryGetValue(dict: Object, key: Object) -> Object;
    fn CFRelease(obj: Object);
}

/// Top-left in desktop points. A native drag may finish before Rune republishes
/// its cached screen transform, so sample the panel just before switching.
pub fn panel_origin(id: u32) -> Option<(f32, f32)> {
    if id == 0 {
        return None;
    }
    let mut rect = Rect::default();
    // SAFETY: IncludingWindow returns a retained CFArray of window dictionaries.
    // Check count before borrowing the first element and release the array once,
    // after copying its required kCGWindowBounds into the CGRect-shaped buffer.
    let ok = unsafe {
        let list = CGWindowListCopyWindowInfo(1 << 3, id);
        if list.is_null() {
            return None;
        }
        let found = if CFArrayGetCount(list) == 1 {
            let item = CFArrayGetValueAtIndex(list, 0);
            let bounds = CFDictionaryGetValue(item, kCGWindowBounds);
            !bounds.is_null() && CGRectMakeWithDictionaryRepresentation(bounds, &mut rect)
        } else {
            false
        };
        CFRelease(list);
        found
    };
    (ok && rect.width > 0. && rect.height > 0.).then_some((rect.x as f32, rect.y as f32))
}
