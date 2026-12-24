//! Build: cargo build --release --target wasm32-unknown-unknown
//! Then copy target/wasm32-unknown-unknown/release/count.wasm next to plugin.json.

/// PraxelOS asks for room, then writes the input there.
#[no_mangle]
pub extern "C" fn alloc(len: u32) -> u32 {
    Vec::leak(vec![0u8; len as usize]).as_ptr() as u32
}
#[no_mangle]
pub extern "C" fn handle(at: u32, len: u32) -> u64 {
    let input = unsafe { std::slice::from_raw_parts(at as *const u8, len as usize) };
    let text = String::from_utf8_lossy(input);
    let words = text.split_whitespace().count();
    let out = Vec::leak(format!("{words} {}, {} characters", if words == 1 { "word" } else { "words" }, text.chars().count()).into_bytes());
    (out.as_ptr() as u64) << 32 | out.len() as u64
}
