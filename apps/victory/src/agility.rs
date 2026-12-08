//! Supported executable exports (no SDK-configuration COM API required).
#[unsafe(no_mangle)]
pub static D3D12SDKVersion: u32 = 621;

// The ABI of &'static u8 is a single non-null pointer to the first byte. The
// PE data export is therefore a const char* (not the inline string bytes).
#[unsafe(no_mangle)]
pub static D3D12SDKPath: &u8 = &b".\\D3D12\\\0"[0];
