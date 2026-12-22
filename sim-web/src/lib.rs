//! Single-worker byte mailbox. JS re-reads memory.buffer after every allocation.
//! No address refers to a World. The response is valid until the next call.
use std::cell::RefCell;
#[derive(Default)]
struct Mailbox {
    input: Vec<u8>,
    output: Vec<u8>,
    session: sim_core::Session,
}
thread_local! { static BOX:RefCell<Mailbox>=RefCell::new(Mailbox::default()); }

// SAFETY: ls_* symbols are the only exports of this dedicated cdylib with this prefix.
#[unsafe(no_mangle)]
pub extern "C" fn ls_tick_ms() -> u32 {
    sim_core::TICK_MS
}
#[unsafe(no_mangle)]
pub extern "C" fn ls_input(len: u32) -> *mut u8 {
    BOX.with_borrow_mut(|m| {
        if len == 0 || len > 1_048_576 {
            m.input.clear();
            return std::ptr::null_mut();
        }
        m.input.resize(len as usize, 0);
        m.input.as_mut_ptr()
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn ls_call() -> u32 {
    BOX.with_borrow_mut(|m| {
        m.output = m.session.request(&m.input);
        m.input.clear();
        m.output.len() as u32
    })
}
#[unsafe(no_mangle)]
pub extern "C" fn ls_output() -> *const u8 {
    BOX.with_borrow(|m| m.output.as_ptr())
}
