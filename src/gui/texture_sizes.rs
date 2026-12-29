//! Pixel sizes of chat textures, kept after eviction so a row does not change height when its
//! image leaves memory and the message declares no `media_size`.
use std::cell::RefCell;
use std::collections::{HashMap, VecDeque};

/// A few hundred KiB at most.
pub const MAX_REMEMBERED_TEXTURE_SIZES: usize = 4096;

#[derive(Default)]
struct TextureSizes {
    sizes: HashMap<String, [usize; 2]>,
    order: VecDeque<String>,
}

thread_local! {
    static TEXTURE_SIZES: RefCell<TextureSizes> = RefCell::default();
}

/// Remembers the size of an uploaded texture. Call frames and avatars have fixed layouts, and
/// tombstone pixels are not real images, so those are ignored.
pub fn remember_texture_size(key: &str, size: [usize; 2]) {
    let fixed_layout = ["call_", "avt_", "ava_"].iter().any(|p| key.starts_with(p));
    if fixed_layout || size[0] <= 2 || size[1] <= 2 {
        return;
    }
    TEXTURE_SIZES.with(|cell| {
        let memory = &mut *cell.borrow_mut();
        if memory.sizes.insert(key.to_owned(), size).is_none() {
            memory.order.push_back(key.to_owned());
        }
        if memory.order.len() > MAX_REMEMBERED_TEXTURE_SIZES {
            if let Some(oldest) = memory.order.pop_front() {
                memory.sizes.remove(&oldest);
            }
        }
    });
}

pub fn remembered_texture_size(key: &str) -> Option<[usize; 2]> {
    TEXTURE_SIZES.with(|cell| cell.borrow().sizes.get(key).copied())
}
