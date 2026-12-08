//! App-local WARP deployment. Never changes the DLL search path or System32.
use std::ffi::OsStr;
use std::os::windows::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use windows::Win32::Foundation::E_FAIL;
use windows::Win32::Graphics::Direct3D12::ID3D12Device;
use windows::core::{Error, Result};
use windows_sys::Win32::Foundation::HMODULE;
use windows_sys::Win32::System::LibraryLoader::{
    GetModuleFileNameW, GetModuleHandleW, GetProcAddress, LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR,
    LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows_sys::Win32::System::SystemInformation::GetSystemDirectoryW;

const CAPABILITY_MARKER: &str = "victory WARP runtime verified";
const WARP_NAME: &str = "d3d10warp.dll";
const CORE_NAME: &str = "D3D12Core.dll";

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Mode {
    Hardware,
    System,
    Bundled,
}

struct Runtime {
    mode: Mode,
    warp: Option<PathBuf>,
    core: Option<PathBuf>,
    sdk: Option<u32>,
}

fn win_error(text: impl AsRef<str>) -> Error {
    Error::new(E_FAIL, text.as_ref())
}

fn wide(text: &OsStr) -> Vec<u16> {
    text.encode_wide().chain([0]).collect()
}

fn module(name: &str) -> Option<HMODULE> {
    let name = wide(OsStr::new(name));
    // SAFETY: name is NUL-terminated and remains live for the call.
    let h = unsafe { GetModuleHandleW(name.as_ptr()) };
    (!h.is_null()).then_some(h)
}

fn full_name(handle: HMODULE) -> Result<PathBuf> {
    let mut text = vec![0u16; 32768];
    // SAFETY: the buffer is live and writable for the declared length.
    let len = unsafe { GetModuleFileNameW(handle, text.as_mut_ptr(), text.len() as u32) } as usize;
    if len == 0 || len >= text.len() {
        return Err(win_error("Could not identify the loaded Direct3D module"));
    }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&text[..len])))
}

fn system_dir() -> Result<PathBuf> {
    let mut text = vec![0u16; 32768];
    // SAFETY: the buffer is live and writable for the declared length.
    let len = unsafe { GetSystemDirectoryW(text.as_mut_ptr(), text.len() as u32) } as usize;
    if len == 0 || len >= text.len() {
        return Err(win_error("Could not identify the Windows system directory"));
    }
    Ok(PathBuf::from(std::ffi::OsString::from_wide(&text[..len])))
}

fn sdk_export() -> Option<u32> {
    // SAFETY: NULL returns the executable module; this export, when present,
    // is the unsigned 32-bit DATA symbol defined by our Windows executable.
    unsafe {
        let exe = GetModuleHandleW(std::ptr::null());
        if exe.is_null() {
            return None;
        }
        let exported = GetProcAddress(exe, c"D3D12SDKVersion".as_ptr().cast())?;
        Some((exported as *const u32).read_unaligned())
    }
}

fn same_file(actual: &Path, expected: &Path) -> bool {
    actual.canonicalize().ok().zip(expected.canonicalize().ok())
        .is_some_and(|(actual, expected)| actual.as_os_str().eq_ignore_ascii_case(expected.as_os_str()))
}

fn check_path(handle: HMODULE, expected: &Path) -> Result<PathBuf> {
    let actual = full_name(handle)?;
    if !same_file(&actual, expected) {
        return Err(win_error(format!(
            "Unexpected Direct3D module: loaded {}, expected {}. Restart with the appropriate executable.",
            actual.display(), expected.display()
        )));
    }
    Ok(actual)
}

fn prepare_once() -> Result<Runtime> {
    let sdk = sdk_export();
    let choice = std::env::var_os("VICTORY_WARP_RUNTIME");
    let mode = match choice.as_deref() {
        None if sdk.is_some() => Mode::Bundled,
        None if crate::switch::on("VICTORY_D3D12_WARP") => Mode::System,
        None => Mode::Hardware,
        Some(s) if s == "bundled" && sdk.is_some() => Mode::Bundled,
        Some(s) if s == "system" && sdk.is_none() => Mode::System,
        Some(_) => return Err(win_error(
            "Use victory-warp.exe for VICTORY_WARP_RUNTIME=bundled, or victory.exe for VICTORY_WARP_RUNTIME=system."
        )),
    };
    let mut runtime = Runtime { mode, warp: None, core: None, sdk };
    if mode != Mode::Bundled {
        if mode == Mode::System {
            runtime.warp = Some(system_dir()?.join(WARP_NAME));
        }
        return Ok(runtime);
    }

    let exe = std::env::current_exe().map_err(|e| win_error(format!("current_exe: {e}")))?;
    let base = exe.parent().ok_or_else(|| win_error("Executable has no parent directory"))?;
    let warp = base.join("WARP").join(WARP_NAME);
    let core = base.join("D3D12").join(CORE_NAME);
    for path in [&warp, &core] {
        if !path.is_file() {
            return Err(win_error(format!("Missing redistributable: {}. Extract the complete ZIP.", path.display())));
        }
    }
    // Reject a DLL already loaded from the wrong location instead of claiming
    // that a late load can replace it.
    if let Some(h) = module(WARP_NAME) {
        check_path(h, &warp)?;
    } else {
        let path = wide(warp.as_os_str());
        // SAFETY: full executable-relative path and a restricted dependency search.
        // Intentionally retain this reference for the entire process.
        let h = unsafe {
            LoadLibraryExW(path.as_ptr(), std::ptr::null_mut(),
                LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32)
        };
        if h.is_null() {
            return Err(win_error(format!(
                "Could not load {}: {}. Try Iniciar-WARP.bat --system in a new process.",
                warp.display(), std::io::Error::last_os_error()
            )));
        }
        check_path(h, &warp)?;
    }
    runtime.warp = Some(warp);
    runtime.core = Some(core);
    Ok(runtime)
}

fn prepared() -> Result<&'static Runtime> {
    static READY: OnceLock<std::result::Result<Runtime, String>> = OnceLock::new();
    READY.get_or_init(|| prepare_once().map_err(|e| e.to_string()))
        .as_ref().map_err(win_error)
}

pub(crate) fn prepare() -> Result<Mode> {
    Ok(prepared()?.mode)
}

// The MSVC version resource API is used directly to avoid adding a Windows
// metadata feature (or a new dependency) to the locked Cargo graph.
#[link(name = "version")]
unsafe extern "system" {
    fn GetFileVersionInfoSizeW(filename: *const u16, ignored: *mut u32) -> u32;
    fn GetFileVersionInfoW(filename: *const u16, ignored: u32, size: u32, data: *mut std::ffi::c_void) -> i32;
    fn VerQueryValueW(data: *const std::ffi::c_void, key: *const u16, value: *mut *mut std::ffi::c_void, size: *mut u32) -> i32;
}

fn version(path: &Path) -> Option<String> {
    let path = wide(path.as_os_str());
    let root = [b'\\' as u16, 0];
    // SAFETY: inputs are NUL-terminated and Version APIs fill live out parameters.
    unsafe {
        let mut ignored = 0;
        let size = GetFileVersionInfoSizeW(path.as_ptr(), &mut ignored);
        if size == 0 || size > 16 * 1024 * 1024 { return None; }
        let mut data = vec![0u32; (size as usize).div_ceil(4)];
        if GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) == 0 { return None; }
        let mut value = std::ptr::null_mut();
        let mut len = 0;
        if VerQueryValueW(data.as_ptr().cast(), root.as_ptr(), &mut value, &mut len) == 0 ||
            value.is_null() || len < 16 { return None; }
        let words = value.cast::<u32>();
        if words.read_unaligned() != 0xFEEF04BD { return None; }
        let ms = words.add(2).read_unaligned();
        let ls = words.add(3).read_unaligned();
        Some(format!("{}.{}.{}.{}", ms >> 16, ms & 0xffff, ls >> 16, ls & 0xffff))
    }
}

pub(crate) fn verify(device: &ID3D12Device) -> Result<()> {
    let info = prepared()?;
    if info.mode == Mode::Hardware { return Ok(()); }
    let warp = module(WARP_NAME).ok_or_else(|| win_error("WARP device did not load d3d10warp.dll"))?;
    let warp = check_path(warp, info.warp.as_ref().expect("software mode has a WARP path"))?;
    let core = match &info.core {
        Some(expected) => {
            let handle = module(CORE_NAME).ok_or_else(|| win_error("The app-local Agility D3D12Core did not load"))?;
            Some(check_path(handle, expected)?)
        }
        None => module(CORE_NAME).and_then(|handle| full_name(handle).ok()),
    };
    let sm = crate::capabilities::highest_shader_model(device);
    let shader_model = sm.map_or_else(|| "unknown".into(), |n| format!("{}.{}", n >> 4, n & 15));
    let runtime = if info.mode == Mode::Bundled { "bundled" } else { "system" };
    let warp_version = version(&warp);
    let core_version = core.as_deref().and_then(version);
    tracing::info!(
        runtime, warp_path = %warp.display(), warp_file_version = ?warp_version,
        agility_sdk = ?info.sdk, core_path = ?core, core_file_version = ?core_version,
        shader_model, highest_shader_model = ?sm,
        CAPABILITY_MARKER
    );
    if info.mode == Mode::Bundled && sm.is_none_or(|n| n < 0x66) {
        return Err(win_error(format!("Bundled WARP initialized but reported SM {shader_model}; SM 6.6 is required by the translator.")));
    }
    Ok(())
}

/// Exercises the exact same loader/device selection as gameplay, without
/// allocating title resources or opening a window.
pub fn warp_smoke() -> Result<()> {
    use windows::Win32::Graphics::Direct3D12::*;
    use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT_R8G8B8A8_UNORM, DXGI_SAMPLE_DESC};
    use windows::core::Interface;
    if prepare()? == Mode::Hardware {
        return Err(win_error("warp-info requires VICTORY_WARP_RUNTIME=system or victory-warp.exe"));
    }
    let device = crate::capabilities::default_device()?;
    let barycentrics = crate::capabilities::barycentrics(&device);
    let mesh_tier = crate::capabilities::mesh_tier(&device);
    let mesh_native = crate::capabilities::native_mesh(&device);
    let triangle_inputs = !barycentrics.unwrap_or(false)
        && !(cfg!(feature = "diagnostics")
            && std::env::var_os("VICTORY_TRIANGLE_INPUTS").is_some_and(|v| v == "0"));
    let mesh_expansion = !mesh_native && std::env::var_os("VICTORY_MESH_EXPANSION").is_none_or(|v| v != "0");
    tracing::info!(?barycentrics, triangle_inputs, ?mesh_tier, mesh_native, mesh_expansion, "WARP pipeline selection");

    // SAFETY: all D3D12 objects and the descriptor outlive the submission.
    // The render target starts in RENDER_TARGET state and the queue signals an
    // independent fence after executing the closed list.
    unsafe {
        let queue: ID3D12CommandQueue = device.CreateCommandQueue(&D3D12_COMMAND_QUEUE_DESC {
            Type: D3D12_COMMAND_LIST_TYPE_DIRECT,
            ..Default::default()
        })?;
        let alloc: ID3D12CommandAllocator = device.CreateCommandAllocator(D3D12_COMMAND_LIST_TYPE_DIRECT)?;
        let list: ID3D12GraphicsCommandList = device.CreateCommandList(0, D3D12_COMMAND_LIST_TYPE_DIRECT, &alloc, None)?;
        let rtvs: ID3D12DescriptorHeap = device.CreateDescriptorHeap(&D3D12_DESCRIPTOR_HEAP_DESC {
            Type: D3D12_DESCRIPTOR_HEAP_TYPE_RTV, NumDescriptors: 1, ..Default::default()
        })?;
        let mut target: Option<ID3D12Resource> = None;
        device.CreateCommittedResource(
            &D3D12_HEAP_PROPERTIES { Type: D3D12_HEAP_TYPE_DEFAULT, CreationNodeMask: 1, VisibleNodeMask: 1, ..Default::default() },
            D3D12_HEAP_FLAG_NONE,
            &D3D12_RESOURCE_DESC {
                Dimension: D3D12_RESOURCE_DIMENSION_TEXTURE2D,
                Width: 4,
                Height: 4,
                DepthOrArraySize: 1,
                MipLevels: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
                Flags: D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET,
                ..Default::default()
            },
            D3D12_RESOURCE_STATE_RENDER_TARGET,
            None,
            &mut target
        )?;
        let target = target.ok_or_else(|| win_error("WARP did not allocate the offscreen target"))?;
        let rtv = rtvs.GetCPUDescriptorHandleForHeapStart();
        device.CreateRenderTargetView(&target, None, rtv);
        list.ClearRenderTargetView(rtv, &[0.25, 0.5, 0.75, 1.0], None);
        list.Close()?;
        let list: ID3D12CommandList = list.cast()?;
        let fence: ID3D12Fence = device.CreateFence(0, D3D12_FENCE_FLAG_NONE)?;
        queue.ExecuteCommandLists(&[Some(list)]);
        queue.Signal(&fence, 1)?;
        let start = std::time::Instant::now();
        loop {
            device.GetDeviceRemovedReason()?;
            if fence.GetCompletedValue() == 1 {
                break;
            }
            if start.elapsed() > std::time::Duration::from_secs(12) {
                return Err(win_error("WARP offscreen clear did not finish within 12 seconds"));
            }
            std::thread::sleep(std::time::Duration::from_millis(4));
        }
    }
    tracing::info!("WARP offscreen clear completed");
    Ok(())
}
