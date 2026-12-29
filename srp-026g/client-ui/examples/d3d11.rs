//! Exercise the actual 32-bit DLL on an offscreen D3D11 target. Read back
//! the composite, compare every channel and make sure game state survived.
#[cfg(windows)]
#[path = "d3d11/clipboard.rs"]
mod clipboard;
#[cfg(windows)]
#[path = "../tests/support/mod.rs"]
mod support;

#[cfg(not(windows))]
fn main() {
    eprintln!("Use tools/check rust-ui-d3d11 for the Windows probe");
}

#[cfg(windows)]
fn main() {
    probe::run();
}

#[cfg(windows)]
mod probe {
    use super::clipboard;
    use skhid_ui::{CursorAtlas, Movie, Viewport};
    use ui_abi::{Api, Argument, Entry, Event, RenderMode, Text};
    use windows::{
        Win32::{
            Foundation::HMODULE,
            Graphics::{Direct3D::*, Direct3D11::*, Dxgi::Common::*},
            System::LibraryLoader::{GetProcAddress, LoadLibraryW},
        },
        core::{Interface, PCSTR, w},
    };

    fn load() -> Api {
        // SAFETY: the DLL from this build is beside the probe and never unloaded.
        let module = unsafe { LoadLibraryW(w!("skhid_ui.dll")) }.expect("LoadLibrary");
        // SAFETY: the export name is a C string, the module stays loaded.
        let address = unsafe { GetProcAddress(module, PCSTR(ui_abi::ENTRY.as_ptr().cast())) }
            .expect("v1 export");
        // SAFETY: v1 names our Entry export, with no arguments.
        let entry =
            unsafe { std::mem::transmute::<unsafe extern "system" fn() -> isize, Entry>(address) };
        // SAFETY: the DLL returns the shared immutable table.
        let api = unsafe { *entry() };
        assert_eq!(api.version, ui_abi::VERSION);
        assert_eq!(api.size, size_of::<Api>() as u32);
        assert_eq!(api.event_size, size_of::<Event>() as u32);
        api
    }

    struct Output {
        ctx: ID3D11DeviceContext,
        surface: ID3D11Texture2D,
        target: ID3D11RenderTargetView,
        staging: ID3D11Texture2D,
        viewport: D3D11_VIEWPORT,
        dimensions: Viewport,
    }

    impl Output {
        fn new(dimensions: Viewport) -> Self {
            let (width, height) = dimensions.dimensions();
            let mut device = None;
            let mut ctx = None;
            // SAFETY: create the default adapter's device with fresh outputs.
            unsafe {
                D3D11CreateDevice(
                    None,
                    D3D_DRIVER_TYPE_HARDWARE,
                    HMODULE::default(),
                    D3D11_CREATE_DEVICE_FLAG(0),
                    None,
                    D3D11_SDK_VERSION,
                    Some(&mut device),
                    None,
                    Some(&mut ctx),
                )
            }
            .expect("D3D11CreateDevice");
            let device = device.unwrap();
            let ctx = ctx.unwrap();
            let mut desc = D3D11_TEXTURE2D_DESC {
                Width: width,
                Height: height,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_R8G8B8A8_UNORM,
                SampleDesc: DXGI_SAMPLE_DESC {
                    Count: 1,
                    Quality: 0,
                },
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_RENDER_TARGET.0 as u32,
                ..Default::default()
            };
            let mut surface = None;
            // SAFETY: descriptor defines one uninitialized render target.
            unsafe { device.CreateTexture2D(&desc, None, Some(&mut surface)) }.unwrap();
            let surface = surface.unwrap();
            let mut target = None;
            // SAFETY: default view of the previous texture, same device.
            unsafe { device.CreateRenderTargetView(&surface, None, Some(&mut target)) }.unwrap();
            let target = target.unwrap();
            desc.Usage = D3D11_USAGE_STAGING;
            desc.BindFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            let mut staging = None;
            // SAFETY: matching staging texture with read access only.
            unsafe { device.CreateTexture2D(&desc, None, Some(&mut staging)) }.unwrap();
            let viewport = D3D11_VIEWPORT {
                TopLeftX: 3.,
                TopLeftY: 7.,
                Width: 31.,
                Height: 29.,
                MinDepth: 0.25,
                MaxDepth: 0.75,
            };
            // SAFETY: this test owns the context and the target.
            unsafe { ctx.OMSetRenderTargets(Some(&[Some(target.clone())]), None) };
            // SAFETY: one valid viewport, copied by the call.
            unsafe { ctx.RSSetViewports(Some(&[viewport])) };
            // SAFETY: test the state restored to an unrelated topology.
            unsafe { ctx.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_POINTLIST) };
            Self {
                ctx,
                surface,
                target,
                staging: staging.unwrap(),
                viewport,
                dimensions,
            }
        }

        fn present(&self, api: Api, movie: u32) -> u32 {
            self.present_mode(api, movie, RenderMode::Replace)
        }

        fn present_mode(&self, api: Api, movie: u32, mode: RenderMode) -> u32 {
            let (width, height) = self.dimensions.dimensions();
            // SAFETY: our target is bound on the exclusively owned context.
            unsafe { (api.present)(movie, width, height, self.ctx.as_raw(), mode) }
        }

        fn check_bindings(&self) {
            let mut viewport = D3D11_VIEWPORT::default();
            let mut count = 1;
            // SAFETY: there is room for the single viewport requested.
            unsafe { self.ctx.RSGetViewports(&mut count, Some(&mut viewport)) };
            assert_eq!(count, 1);
            assert_eq!(viewport, self.viewport);
            // SAFETY: valid immediate context on this thread.
            assert_eq!(
                unsafe { self.ctx.IAGetPrimitiveTopology() },
                D3D_PRIMITIVE_TOPOLOGY_POINTLIST
            );
            let mut targets = [None];
            // SAFETY: a writable slot for the first bound view.
            unsafe { self.ctx.OMGetRenderTargets(Some(&mut targets), None) };
            assert_eq!(targets[0].as_ref(), Some(&self.target));
        }

        fn pixels(&self) -> Vec<u8> {
            // SAFETY: identical formats and dimensions, staging and default usage.
            unsafe { self.ctx.CopyResource(&self.staging, &self.surface) };
            let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
            // SAFETY: one staging subresource with read access.
            unsafe {
                self.ctx
                    .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            }
            .unwrap();
            let (w, h) = self.dimensions.dimensions();
            let mut result = Vec::with_capacity((w * h * 4) as usize);
            for y in 0..h {
                // SAFETY: each mapped row contains w RGBA texels through
                // Unmap. Skip any driver padding at the end of each row.
                let row = unsafe {
                    std::slice::from_raw_parts(
                        mapped
                            .pData
                            .cast::<u8>()
                            .add((y * mapped.RowPitch) as usize),
                        (w * 4) as usize,
                    )
                };
                result.extend_from_slice(row);
            }
            // SAFETY: the mapping above succeeded and no row escapes.
            unsafe { self.ctx.Unmap(&self.staging, 0) };
            result
        }

        fn check(&self, api: Api, atlas: &CursorAtlas, frame: u32, x: i32, y: i32) {
            // SAFETY: movie 1 is open and input arguments are scalar.
            unsafe { (api.cursor)(1, frame) };
            // SAFETY: the same live movie, coordinates by value.
            unsafe { (api.pointer)(1, x as f32, y as f32) };
            self.check_tile(api, 1, atlas, frame, (x, y));
        }

        fn check_tile(
            &self,
            api: Api,
            movie: u32,
            atlas: &CursorAtlas,
            frame: u32,
            (x, y): (i32, i32),
        ) {
            // SAFETY: unorm surface created for this device.
            unsafe {
                self.ctx
                    .ClearRenderTargetView(&self.target, &[0., 0., 1., 1.])
            };
            assert_eq!(
                self.present(api, movie),
                1,
                "Rust declined cursor frame {frame}"
            );
            self.check_bindings();
            let pixels = self.pixels();
            let (art, (l, t)) = atlas.place(frame, x as f32, y as f32).unwrap();
            let (aw, ah) = art.dimensions();
            let (width, _) = self.dimensions.dimensions();
            for (i, pixel) in pixels.as_chunks::<4>().0.iter().enumerate() {
                let col = (i as u32 % width) as i32 - l;
                let row = (i as u32 / width) as i32 - t;
                let expected = if (0..aw as i32).contains(&col) && (0..ah as i32).contains(&row) {
                    let [r, g, b, a] =
                        art.rgba().as_chunks::<4>().0[(row as u32 * aw + col as u32) as usize];
                    [r, g, b.saturating_add(255 - a), 255]
                } else {
                    [0, 0, 255, 255]
                };
                assert!(
                    pixel.iter().zip(expected).all(|(&a, b)| a.abs_diff(b) <= 1),
                    "frame {frame} pixel {i} got {pixel:?}, expected {expected:?}"
                );
            }
        }
    }

    macro_rules! slot {
        ($object:expr, $offset:expr, $kind:ty) => {{
            // SAFETY: the live ABI object starts with its method table.
            let methods = unsafe { $object.read() } as *const u32;
            // SAFETY: each call below names the game's actual slot.
            let address = unsafe { methods.add($offset / 4).read() };
            assert_ne!(address, 0);
            // SAFETY: the supplied thiscall type is that slot's convention.
            unsafe { std::mem::transmute::<u32, $kind>(address) }
        }};
    }

    use std::{
        ffi::c_void,
        sync::atomic::{AtomicU32, Ordering},
    };

    unsafe extern "thiscall" fn retain(state: *mut c_void) {
        // SAFETY: all states supplied by this probe are live AtomicU32s.
        let count = unsafe { &*state.cast::<AtomicU32>() };
        count.fetch_add(1, Ordering::SeqCst);
    }

    unsafe extern "thiscall" fn release(state: *mut c_void) {
        // SAFETY: the owner keeps the count live until after movie close.
        let count = unsafe { &*state.cast::<AtomicU32>() };
        count.fetch_sub(1, Ordering::SeqCst);
    }

    static FUNCTIONS: AtomicU32 = AtomicU32::new(0);
    static PRIVATE: AtomicU32 = AtomicU32::new(0);
    static CHANGES: AtomicU32 = AtomicU32::new(0);
    static MOVES: AtomicU32 = AtomicU32::new(0);

    #[repr(C)]
    struct MockFunction {
        refs: AtomicU32,
        reserved: u32,
        recipient: *const u32,
    }

    #[repr(C)]
    struct MockExternal {
        refs: AtomicU32,
        reserved: [u32; 2],
        recipient: &'static u32,
        api: Api,
        reads: AtomicU32,
    }

    unsafe extern "thiscall" fn external(
        handler: *mut c_void,
        movie: *mut c_void,
        method: *const u8,
        _: *mut c_void,
        count: u32,
    ) {
        // SAFETY: only the probe's MockExternal can call this function.
        let state = unsafe { &*handler.cast::<MockExternal>() };
        // SAFETY: the DLL pins the method's UTF-8 C string.
        let name = unsafe { std::ffi::CStr::from_ptr(method.cast()) };
        if name == c"uro_fov" {
            assert_eq!(count, 0);
            assert_eq!(*state.recipient, 11);
            let args = ["uro_fov", "View", "75", "50", "100"]
                .map(|s| Argument::String(Text::from_bytes(s.as_bytes()).unwrap()));
            let reply = Event::Invoke {
                method: Text::from_bytes(b"root.srp_slider_option").unwrap(),
                arguments: args.as_ptr(),
                count: args.len() as u32,
            };
            // SAFETY: the handler re-enters its live movie with pinned strings.
            assert_eq!(unsafe { (state.api.event)(movie as u32, &reply) }, 0);
            state.reads.fetch_add(1, Ordering::SeqCst);
        }
    }

    unsafe extern "thiscall" fn function(handler: *mut c_void, params: *const c_void) {
        // SAFETY: the DLL pins the seven fields used by 0x2AFA20.
        let params = unsafe { &*params.cast::<[u32; 7]>() };
        // SAFETY: all standalone handlers are live MockFunctions.
        let recipient = unsafe { (*handler.cast::<MockFunction>()).recipient };
        // SAFETY: every test recipient pins its class word until close.
        let target = unsafe { recipient.read() };
        if target == 14 {
            assert_eq!(params[5], 1);
            // SAFETY: one live managed array holding a single move.
            let array = unsafe { &*(params[4] as *const [u32; 6]) };
            assert_eq!(array[1], 0x49);
            let interface = array[0] as *const u32;
            let size = slot!(
                interface,
                0x28,
                unsafe extern "thiscall" fn(*const u32, u32) -> u32
            );
            let get = slot!(
                interface,
                0x30,
                unsafe extern "thiscall" fn(*const u32, u32, u32, *mut u32) -> u32
            );
            let field = slot!(
                interface,
                0x10,
                unsafe extern "thiscall" fn(*const u32, u32, *const u8, *mut u32, u32) -> u32
            );
            let release = slot!(
                interface,
                8,
                unsafe extern "thiscall" fn(*const u32, *const u32, u32)
            );
            // SAFETY: the callback borrows the array.
            assert_eq!(unsafe { size(interface, array[2]) }, 1);
            let mut item = [0u32; 6];
            // SAFETY: element zero exists and the output is initialized.
            assert_eq!(unsafe { get(interface, array[2], 0, item.as_mut_ptr()) }, 1);
            assert_eq!(item[1], 0x48);
            assert_eq!(item[0], array[0]);
            for (name, expected) in [
                (c"profile", 1),
                (c"id", 123456),
                (c"dict_id", 38),
                (c"sourceSlot", 100),
                (c"targetSlot", 9),
                (c"count", 33),
            ] {
                let mut value = [0u32; 6];
                // SAFETY: the probe owns the element and the output slot.
                assert_eq!(
                    unsafe {
                        field(
                            interface,
                            item[2],
                            name.as_ptr().cast(),
                            value.as_mut_ptr(),
                            0,
                        )
                    },
                    1
                );
                assert_eq!(value[1..3], [4, expected]);
            }
            // SAFETY: consume the reference from GetElement.
            unsafe { release(interface, item.as_ptr(), item[2]) };
            // SAFETY: the movie provided the callback result slot.
            unsafe { (params[0] as *mut [u32; 6]).write([0, 2, 1, 0, 0, 0]) };
            MOVES.fetch_add(1, Ordering::SeqCst);
            return;
        }
        if target == 15 {
            assert_eq!(params[5], 1);
            // SAFETY: the setter supplies one boolean argument.
            let arg = unsafe { &*(params[4] as *const [u32; 6]) };
            assert_eq!(arg[1], 2);
            // SAFETY: the result slot is writable for this callback.
            unsafe { (params[0] as *mut [u32; 6]).write(*arg) };
            let index = CHANGES.fetch_add(1, Ordering::SeqCst);
            assert_eq!(arg[2], [1, 0][index as usize]);
            return;
        }
        assert_eq!(params[5], 2);
        // SAFETY: the chat operation owns exactly two live arguments.
        let args = unsafe { &*(params[4] as *const [[u32; 6]; 2]) };
        let private = args[1][2] == 4;
        if private {
            assert_eq!(args[1][1], 4);
            for _ in 0..2 {
                assert_eq!(
                    query_scalar(params[1] as *mut u32, c"root.active_tab_id", 4),
                    37
                );
            }
        } else {
            assert_eq!(args[1][1..3], [4, 6]);
        }
        let input = args[0][0] as *const u32;
        let get = slot!(
            input,
            0x10,
            unsafe extern "thiscall" fn(*const u32, u32, *const u8, *mut u32, u32) -> u32
        );
        let mut text = [0u32; 6];
        // SAFETY: the first argument is the pinned chat input object.
        assert_eq!(
            unsafe {
                get(
                    input,
                    args[0][2],
                    c"text".as_ptr().cast(),
                    text.as_mut_ptr(),
                    0,
                )
            },
            1
        );
        assert_eq!(text[1], 0x46);
        // SAFETY: the live returned value owns its managed string node.
        let bytes = unsafe { (text[2] as *const *const i8).read() };
        // SAFETY: the node contains a NUL-terminated UTF-8 test string.
        assert!(
            unsafe { std::ffi::CStr::from_ptr(bytes) } == c"Кіт",
            "unexpected chat text"
        );
        let drop_value = slot!(
            input,
            8,
            unsafe extern "thiscall" fn(*const u32, *const u32, u32)
        );
        // SAFETY: return the one reference from GetMember.
        unsafe { drop_value(input, text.as_ptr(), text[2]) };
        // SAFETY: the first parameter is the writable result value.
        unsafe { (params[0] as *mut [u32; 6]).write([0, 2, 1, 0, 0, 0]) };
        if private {
            PRIVATE.fetch_add(1, Ordering::SeqCst);
        } else {
            FUNCTIONS.fetch_add(1, Ordering::SeqCst);
        }
    }

    fn create(api: Api, movie: Movie, data: &[u8], expected: u32) -> *mut u32 {
        let name = movie.path();
        let mut object = std::ptr::null_mut();
        // SAFETY: the slices and output live through the call, the
        // callbacks through close. 41 is the owning view's cookie.
        let result = unsafe {
            (api.create)(
                41,
                name.as_ptr(),
                name.len() as u32,
                data.as_ptr(),
                data.len() as u32,
                &ui_abi::Engine {
                    retain,
                    release,
                    external,
                    function,
                    // This probe uses a one-word object which is 2 while held.
                    external_vtable: 2,
                    function_vtable: 2,
                    recipients: ui_abi::Recipients {
                        hud: 10,
                        options: 11,
                        lobby: 12,
                        chat: 13,
                        relocate: 14,
                        checkbox: 15,
                        slider: [16, 17],
                        selector: [18, 19, 20, 21, 22],
                    },
                },
                &mut object,
            )
        };
        assert_eq!(result, expected);
        assert_eq!(object.is_null(), expected == 0);
        object.cast()
    }

    fn independent(api: Api, device: &Output, bytes: &[u8], atlas: &CursorAtlas) {
        create(api, Movie::LobbyMenu, bytes, 0);
        create(api, Movie::Cursor, &bytes[..128], 0);
        let object = create(api, Movie::Cursor, bytes, 1);
        assert!(!object.is_null());
        let id = object as u32;
        // SAFETY: successful create supplies the game ABI object until close.
        let root = unsafe { object.add(3).read() } as *const u32;
        // SAFETY: the same two reads made by Movie::Invoke at 0x51160A.
        let owner = unsafe { root.add(2).read() };
        assert_eq!(owner, id);
        // SAFETY: the optional timer is the seventh word of the live movie.
        assert_eq!(unsafe { object.add(6).read() }, 0);
        // SAFETY: StateBag starts at +8.
        let bag = unsafe { object.add(2) };
        let data = slot!(object, 0x98, unsafe extern "thiscall" fn(u32) -> u32);
        let states = slot!(bag, 0, unsafe extern "thiscall" fn(u32) -> u32);
        let advance = slot!(
            object,
            0x5c,
            unsafe extern "thiscall" fn(u32, f32, u32, u32) -> f32
        );
        let viewport = slot!(object, 0x2c, unsafe extern "thiscall" fn(u32, *const u32));
        let alpha = slot!(object, 0x80, unsafe extern "thiscall" fn(u32, f32));
        let align = slot!(object, 0x3c, unsafe extern "thiscall" fn(u32, u32));
        let scale = slot!(object, 0x34, unsafe extern "thiscall" fn(u32, u32));
        // SAFETY: the live cursor receives the same settings as at 0x28D735.
        unsafe { alpha(id, 0.) };
        // SAFETY: the same view receives the top-left enum as at 0x28D7D5.
        unsafe { align(id, 5) };
        // SAFETY: the same view receives NoScale as at 0x28D7ED.
        unsafe { scale(id, 0) };
        let event = slot!(
            object,
            0x88,
            unsafe extern "thiscall" fn(u32, *const u32) -> u32
        );
        type Invoke =
            unsafe extern "thiscall" fn(*const u32, *const u8, *mut u32, *const u32, u32) -> u32;
        let invoke = slot!(root, 0xc4, Invoke);
        let optional = slot!(root, 0xc8, Invoke);
        // SAFETY: all calls use their live owner and correctly typed arguments.
        assert_eq!(unsafe { data(id) }, 41);
        // SAFETY: the StateBag implementation is the bag itself.
        assert_eq!(unsafe { states(bag as u32) }, bag as u32);
        let assign = slot!(bag, 8, unsafe extern "thiscall" fn(u32, u32, u32));
        let acquire = slot!(bag, 12, unsafe extern "thiscall" fn(u32, u32) -> u32);
        let first = AtomicU32::new(1);
        let second = AtomicU32::new(1);
        let a = std::ptr::from_ref(&first) as u32;
        let b = std::ptr::from_ref(&second) as u32;
        for _ in 0..2 {
            // SAFETY: the state and bag are live through movie close.
            unsafe { assign(bag as u32, 6, a) };
            assert_eq!(first.load(Ordering::SeqCst), 2);
        }
        // SAFETY: GetStateAddRef on the same bag.
        let held = unsafe { acquire(bag as u32, 6) };
        assert_eq!(held, a);
        assert_eq!(first.load(Ordering::SeqCst), 3);
        // SAFETY: both states are still live when replacing the handler.
        unsafe { assign(bag as u32, 6, b) };
        assert_eq!(first.load(Ordering::SeqCst), 2);
        assert_eq!(second.load(Ordering::SeqCst), 2);
        // SAFETY: the reference obtained by GetStateAddRef.
        unsafe { release(held as *mut c_void) };
        assert_eq!(first.load(Ordering::SeqCst), 1);
        // SAFETY: clearing the same slot releases its last movie reference.
        unsafe { assign(bag as u32, 6, 0) };
        assert_eq!(second.load(Ordering::SeqCst), 1);
        // The game can delete the handler while the movie still owns it.
        // SAFETY: assign a live object before its direct destruction.
        unsafe { assign(bag as u32, 6, b) };
        assert_eq!(second.load(Ordering::SeqCst), 2);
        (api.retire)(b);
        (api.retire)(b);
        second.store(0, Ordering::SeqCst);
        // SAFETY: the live bag may no longer lend the deleted handler.
        assert_eq!(unsafe { acquire(bag as u32, 6) }, 0);
        assert_eq!(second.load(Ordering::SeqCst), 0);
        // Reuse the same allocation. Replacing the retired registration
        // cannot drop a reference belonging to the new object.
        second.store(1, Ordering::SeqCst);
        // SAFETY: leave the new state for the close path to release.
        unsafe { assign(bag as u32, 6, b) };
        assert_eq!(second.load(Ordering::SeqCst), 2);
        // SAFETY: the bag now lends the live second generation.
        let held = unsafe { acquire(bag as u32, 6) };
        assert_eq!(held, b);
        // SAFETY: the acquired reference from the second generation.
        unsafe { release(held as *mut c_void) };
        let mut size = [0u32; 13];
        (size[0], size[1]) = device.dimensions.dimensions();
        // SAFETY: this is a complete viewport with valid buffer dimensions.
        unsafe { viewport(id, size.as_ptr()) };
        // SAFETY: the optional method has no result or argument list.
        assert_eq!(
            unsafe {
                optional(
                    root,
                    c"root.set_viewport".as_ptr().cast(),
                    std::ptr::null_mut(),
                    std::ptr::null(),
                    0,
                )
            },
            0
        );
        let moved = [1, 0, 131.0f32.to_bits(), 153.0f32.to_bits(), 0, 0, 0];
        // SAFETY: complete mouse move on this instance.
        assert_eq!(unsafe { event(id, moved.as_ptr()) }, 1);
        for n in 1..=atlas.count() as u32 {
            let value = [0, 4, n, 0, 0, 0];
            // SAFETY: exact game call, one live uint with no result request.
            let selected = unsafe {
                invoke(
                    root,
                    c"root.setCursor".as_ptr().cast(),
                    std::ptr::null_mut(),
                    value.as_ptr(),
                    1,
                )
            };
            assert_eq!(selected, 1);
            // SAFETY: the game advances by one frame, taking the result in ST0.
            assert_eq!(unsafe { advance(id, 1. / 60., 0, 1) }, 0.);
            device.check_tile(api, id, atlas, n, (131, 153));
        }
        // SAFETY: no method of the independent instance is used after close.
        unsafe { (api.close)(id) };
        assert_eq!(second.load(Ordering::SeqCst), 1);
        assert_eq!(device.present(api, id), 0);
        println!("Independent cursor passed factory refusal, virtual calls and all frames");
    }

    fn expect_form(api: Api, id: u32) {
        let start = std::time::Instant::now();
        loop {
            let mut action = std::mem::MaybeUninit::uninit();
            // SAFETY: aligned, writable caller-owned action storage.
            if unsafe { (api.next_login)(id, action.as_mut_ptr()) } == 1 {
                // SAFETY: success initialized the whole action.
                match unsafe { action.assume_init() } {
                    ui_abi::LoginAction::Submit(form) => {
                        assert!(form.login.text() == c"test-player");
                        assert!(form.password.text() == c"test-only");
                        assert!(form.save);
                        break;
                    }
                    ui_abi::LoginAction::Sound(_) | ui_abi::LoginAction::Cursor(_) => (),
                    _ => panic!("unexpected movie callback"),
                }
            }
            assert!(start.elapsed().as_secs() < 15, "missing login action");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }
    }

    fn send_input(api: Api, id: u32) -> impl Fn(Event) {
        move |event| {
            // SAFETY: the live probe movie owns the input stream and
            // these keyboard events contain only scalars.
            assert_eq!(unsafe { (api.event)(id, &event) }, 1);
        }
    }

    fn independent_login(api: Api, device: &Output, bytes: &[u8]) {
        create(api, Movie::LoginMenu, &bytes[..128], 0);
        let object = create(api, Movie::LoginMenu, bytes, 2);
        let id = object as u32;
        // SAFETY: CreateObject, SetVariable and GetVariable all use this root.
        let root = unsafe { object.add(3).read() } as *const u32;
        let construct = slot!(
            root,
            0x98,
            unsafe extern "thiscall" fn(*const u32, *mut u32, u32, u32, u32)
        );
        let mut row = [0u32; 6];
        // SAFETY: a plain object with no constructor arguments.
        unsafe { construct(root, row.as_mut_ptr(), 0, 0, 0) };
        assert_eq!(row[1], 0x48);
        let interface = row[0] as *const u32;
        let add = slot!(
            interface,
            4,
            unsafe extern "thiscall" fn(*const u32, *const u32, u32)
        );
        let drop_value = slot!(
            interface,
            8,
            unsafe extern "thiscall" fn(*const u32, *const u32, u32)
        );
        let member = slot!(
            interface,
            0x14,
            unsafe extern "thiscall" fn(*const u32, u32, *const u8, *const u32, u32) -> u32
        );
        let copy = row;
        // SAFETY: a live managed value receives its copied reference.
        unsafe { add(interface, copy.as_ptr(), copy[2]) };
        let value = [0, 6, c"Гравець".as_ptr() as u32, 0, 0, 0];
        // SAFETY: both key and string are NUL-terminated static game strings.
        let accepted = unsafe {
            member(
                interface,
                row[2],
                c"login_default_text".as_ptr().cast(),
                value.as_ptr(),
                0,
            )
        };
        assert_eq!(accepted, 1);
        let text = |s: &'static str| Text::from_bytes(s.as_bytes()).unwrap();
        let args = [Argument::Object(row[2])];
        for event in [
            Event::Invoke {
                method: text("root.set_localization_data"),
                arguments: args.as_ptr(),
                count: 1,
            },
            Event::Set {
                path: text("root.save_checkbox.selected"),
                value: Argument::Bool(true),
            },
            Event::Set {
                path: text("root.login_input.text"),
                value: Argument::String(text("test-player")),
            },
            Event::Set {
                path: text("root.password_input.text"),
                value: Argument::String(text(if clipboard::isolated() {
                    "test-onl"
                } else {
                    "test-only"
                })),
            },
        ] {
            // SAFETY: the arena owns method delivery and pins all arguments.
            assert_eq!(unsafe { (api.event)(id, &event) }, 0);
        }
        // SAFETY: release exactly the original value.
        unsafe { drop_value(interface, row.as_ptr(), row[2]) };
        let get = slot!(
            root,
            0xa8,
            unsafe extern "thiscall" fn(*const u32, *mut u32, *const u8) -> u32
        );
        let mut check = [0; 6];
        // SAFETY: initialized output and the same path queried at 0x28CF7C.
        let found = unsafe {
            get(
                root,
                check.as_mut_ptr(),
                c"root.save_checkbox.selected".as_ptr().cast(),
            )
        };
        assert_eq!((found, check[1], check[2]), (1, 2, 1));
        let viewport = slot!(object, 0x2c, unsafe extern "thiscall" fn(u32, *const u32));
        let mut size = [0u32; 13];
        (size[0], size[1]) = device.dimensions.dimensions();
        // SAFETY: SetViewport pins both dimensions.
        unsafe { viewport(id, size.as_ptr()) };
        let advance = slot!(
            object,
            0x5c,
            unsafe extern "thiscall" fn(u32, f32, u32, u32) -> f32
        );
        let collect = slot!(object, 0xc0, unsafe extern "thiscall" fn(u32, u32));
        // SAFETY: the two constructor calls on a live login movie.
        assert_eq!(unsafe { advance(id, 0.1, 1, 1) }, 0.);
        // SAFETY: collection mode 2 on the same live movie.
        unsafe { collect(id, 2) };
        let start = std::time::Instant::now();
        while device.present(api, id) == 0 {
            assert!(
                start.elapsed().as_secs() < 30,
                "independent login failed to display"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        if clipboard::isolated() {
            let focus = Event::Set {
                path: text("root.password_input.focused"),
                value: Argument::Uint(1),
            };
            // SAFETY: the event data is static and the login view is live.
            assert_eq!(unsafe { (api.event)(id, &focus) }, 0);
            // SAFETY: lay out the newly focused field.
            unsafe { advance(id, 0.1, 1, 1) };
            clipboard::password(send_input(api, id), || {
                let mut value = [0u32; 6];
                // SAFETY: a synchronous query with fresh result storage.
                assert_eq!(
                    unsafe {
                        get(
                            root,
                            value.as_mut_ptr(),
                            c"root.save_checkbox.selected".as_ptr().cast(),
                        )
                    },
                    1
                );
            });
        }
        let input = slot!(
            object,
            0x88,
            unsafe extern "thiscall" fn(u32, *const u32) -> u32
        );
        for tag in [5, 6] {
            let key = [tag, 0, 13, 0, 0, 0, 0];
            // SAFETY: a complete key event with Enter and no modifiers.
            assert_eq!(unsafe { input(id, key.as_ptr()) }, 1);
        }
        expect_form(api, id);
        // SAFETY: read back after key-up so any second action has arrived.
        assert_eq!(
            unsafe {
                get(
                    root,
                    check.as_mut_ptr(),
                    c"root.save_checkbox.selected".as_ptr().cast(),
                )
            },
            1
        );
        let mut extra = std::mem::MaybeUninit::uninit();
        // SAFETY: aligned, writable caller-owned action storage.
        assert_eq!(unsafe { (api.next_login)(id, extra.as_mut_ptr()) }, 0);
        // SAFETY: no call on this movie remains after close.
        unsafe { (api.close)(id) };
        // SAFETY: the copied value owns its interface through its own release.
        unsafe { drop_value(interface, copy.as_ptr(), copy[2]) };
        assert_eq!(device.present(api, id), 0);
        println!(
            "Independent login passed localization, input, checkbox readback, single submit and close"
        );
    }

    fn connect(
        api: Api,
        object: *mut u32,
        handler: &MockFunction,
        path: &std::ffi::CStr,
        key: &std::ffi::CStr,
    ) {
        // SAFETY: the pinned movie's fourth word is its root.
        let root = unsafe { object.add(3).read() } as *const u32;
        let get = slot!(
            root,
            0xa8,
            unsafe extern "thiscall" fn(*const u32, *mut u32, *const u8) -> u32
        );
        let make = slot!(
            root,
            0xa0,
            unsafe extern "thiscall" fn(*const u32, *mut u32, u32, u32)
        );
        let mut chat = [0u32; 6];
        let mut callback = [0u32; 6];
        // SAFETY: the game paths at 0x20949F and 0x221933, fresh output.
        assert_eq!(
            unsafe { get(root, chat.as_mut_ptr(), path.as_ptr().cast()) },
            1
        );
        assert_eq!(chat[1], 0x4a);
        // SAFETY: handler lives through movie close. Null user data.
        unsafe {
            make(
                root,
                callback.as_mut_ptr(),
                std::ptr::from_ref(handler) as u32,
                0,
            )
        };
        assert_eq!(handler.refs.load(Ordering::SeqCst), 2);
        let member = slot!(
            chat[0] as *const u32,
            0x14,
            unsafe extern "thiscall" fn(u32, u32, *const u8, *const u32, u32) -> u32
        );
        // SAFETY: chat, callback and key are all live.
        assert_eq!(
            unsafe { member(chat[0], chat[2], key.as_ptr().cast(), callback.as_ptr(), 1,) },
            1
        );
        for value in [&mut chat, &mut callback] {
            // SAFETY: the game drops its two temporary values immediately.
            assert_eq!(
                unsafe {
                    (api.access)(
                        ui_abi::Access::Release,
                        value.as_mut_ptr().cast(),
                        std::ptr::null(),
                        0,
                        std::ptr::null_mut(),
                    )
                },
                1
            );
        }
    }

    fn hud_chat(api: Api, object: *mut u32, handler: &MockFunction) {
        let id = object as u32;
        connect(api, object, handler, c"root.chat", c"send_function");
        let text = |s: &'static str| Text::from_bytes(s.as_bytes()).unwrap();
        let args = [Argument::Object(7001), Argument::Uint(6)];
        for event in [
            Event::NewObject { object: 7001 },
            Event::Member {
                object: 7001,
                name: text("text"),
                source: None,
                value: Argument::String(text("Кіт")),
            },
            Event::Invoke {
                method: text("root.chat.send_function"),
                arguments: args.as_ptr(),
                count: 2,
            },
        ] {
            // SAFETY: inputs live through the synchronous copy.
            assert_eq!(unsafe { (api.event)(id, &event) }, 0);
        }
        let advance = slot!(
            object,
            0x5c,
            unsafe extern "thiscall" fn(u32, f32, u32, u32) -> f32
        );
        let start = std::time::Instant::now();
        while FUNCTIONS.load(Ordering::SeqCst) == 0 {
            // SAFETY: same thread that registered the handler.
            unsafe { advance(id, 0.01, 0, 1) };
            assert!(start.elapsed().as_secs() < 10, "missing chat reply");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        assert_eq!(FUNCTIONS.load(Ordering::SeqCst), 1);
    }

    fn query_bool(object: *mut u32, key: &std::ffi::CStr) -> bool {
        query_scalar(object, key, 2) != 0
    }

    fn query_scalar(object: *mut u32, key: &std::ffi::CStr, tag: u32) -> u32 {
        // SAFETY: the live movie owns its root at +0Ch.
        let root = unsafe { object.add(3).read() } as *const u32;
        let call = slot!(
            root,
            0xc4,
            unsafe extern "thiscall" fn(*const u32, *const u8, *mut u32, *const u32, u32) -> u32
        );
        let mut result = [0u32; 6];
        let asked = std::time::Instant::now();
        // SAFETY: the query takes no arguments and returns a scalar.
        assert_eq!(
            unsafe {
                call(
                    root,
                    key.as_ptr().cast(),
                    result.as_mut_ptr(),
                    std::ptr::null(),
                    0,
                )
            },
            1,
            "{key:?} not answered after {:?}",
            asked.elapsed()
        );
        assert_eq!(result[1], tag, "{key:?}");
        result[2]
    }

    fn private_chat(api: Api, object: *mut u32, handler: &MockFunction) {
        connect(api, object, handler, c"root.chat", c"send_function");
        let text = |s: &'static str| Text::from_bytes(s.as_bytes()).unwrap();
        let send = |event| {
            // SAFETY: the event and argument buffers live through delivery.
            assert_eq!(unsafe { (api.event)(object as u32, &event) }, 0);
        };
        let invoke = |name, args: &[Argument]| {
            send(Event::Invoke {
                method: text(name),
                arguments: args.as_ptr(),
                count: args.len() as u32,
            })
        };
        send(Event::NewArray { array: 7050 });
        send(Event::Append {
            array: 7050,
            value: Argument::Uint(4),
        });
        send(Event::NewObject { object: 7051 });
        send(Event::Member {
            object: 7051,
            name: text("text"),
            source: None,
            value: Argument::String(text("Кіт")),
        });
        // Only 37 exists in the native recipient list. Send once while
        // present, then reject a closed tab even if its SWF is still up.
        invoke("root.show_chat", &[Argument::Bool(true)]);
        for id in [37, 38] {
            let row = 7100 + id;
            send(Event::NewObject { object: row });
            for (name, value) in [
                ("id", Argument::Uint(id)),
                ("name", Argument::String(text("Example"))),
                ("channels", Argument::Array(7050)),
                ("channel_to_send", Argument::Uint(4)),
                ("closable", Argument::Bool(true)),
                ("save_history", Argument::Bool(false)),
                ("tabs_group_id", Argument::Uint(0)),
            ] {
                send(Event::Member {
                    object: row,
                    name: text(name),
                    source: None,
                    value,
                });
            }
            invoke("root.add_tab", &[Argument::Object(row)]);
            invoke("root.focus_tab", &[Argument::Uint(id)]);
            assert_eq!(query_scalar(object, c"root.active_tab_id", 4), id);
            if id == 37 {
                // Exercise incoming chat through the helper, including
                // the tab's dynamically dispatched addMessage. A
                // rejected call would stop the worker before the query.
                send(Event::NewObject { object: 7052 });
                for (name, value) in [
                    ("type", Argument::Uint(4)),
                    ("tab_id", Argument::Uint(id)),
                    ("name", Argument::String(text("Example"))),
                    ("text", Argument::String(text("Рядок"))),
                    ("color", Argument::String(text("White"))),
                ] {
                    send(Event::Member {
                        object: 7052,
                        name: text(name),
                        source: None,
                        value,
                    });
                }
                invoke("root.add_chat_message", &[Argument::Object(7052)]);
                assert_eq!(query_scalar(object, c"root.active_tab_id", 4), id);
                assert_eq!(PRIVATE.load(Ordering::SeqCst), 0);
            }
            if id == 37 && clipboard::isolated() {
                clipboard::lobby(send_input(api, object as u32), || {
                    assert!(query_bool(object, c"root.is_typing"));
                });
                invoke("root.finish_typing_message", &[]);
            } else {
                invoke(
                    "root.chat.send_function",
                    &[Argument::Object(7051), Argument::Uint(4)],
                );
            }
            assert_eq!(query_scalar(object, c"root.active_tab_id", 4), id);
            assert_eq!(PRIVATE.load(Ordering::SeqCst), 1);
        }
        println!(
            "Private chat received a line, selected the live tab and declined the retired one"
        );
    }

    fn lobby(api: Api, object: *mut u32, handler: &MockFunction) {
        connect(
            api,
            object,
            handler,
            c"_root.player_profile",
            c"_relocateFunction",
        );
        let text = |s: &'static str| Text::from_bytes(s.as_bytes()).unwrap();
        let send = |event| {
            // SAFETY: the event and argument buffers live through delivery.
            assert_eq!(unsafe { (api.event)(object as u32, &event) }, 0);
        };
        send(Event::NewArray { array: 7015 });
        send(Event::NewObject { object: 7016 });
        for (name, value) in [
            ("profile", 1),
            ("id", 123456),
            ("dict_id", 38),
            ("sourceSlot", 100),
            ("targetSlot", 9),
            ("count", 33),
        ] {
            send(Event::Member {
                object: 7016,
                name: text(name),
                source: None,
                value: Argument::Uint(value),
            });
        }
        send(Event::Append {
            array: 7015,
            value: Argument::Object(7016),
        });
        let rows = [Argument::Array(7015)];
        send(Event::Invoke {
            method: text("root.player_profile._relocateFunction"),
            arguments: rows.as_ptr(),
            count: 1,
        });
        assert!(!query_bool(object, c"root.is_typing"));
        assert_eq!(MOVES.load(Ordering::SeqCst), 1);
        assert!(!query_bool(object, c"root.has_active_window"));
        send(Event::Invoke {
            method: text("root.toggle_interface"),
            arguments: std::ptr::null(),
            count: 0,
        });
        assert!(query_bool(object, c"root.interface_hidden"));
        assert!(!query_bool(object, c"root.get_mouse_over"));
        assert!(query_bool(object, c"root.has_active_window"));
        send(Event::Invoke {
            method: text("root.close_active_window"),
            arguments: std::ptr::null(),
            count: 0,
        });
        assert!(!query_bool(object, c"root.interface_hidden"));
        assert!(!query_bool(object, c"root.has_active_window"));
    }

    fn menu_checkbox(api: Api, object: *mut u32, handler: &MockFunction) {
        // SAFETY: the pinned movie's fourth word is its root.
        let root = unsafe { object.add(3).read() } as *const u32;
        let new_object = slot!(
            root,
            0x98,
            unsafe extern "thiscall" fn(*const u32, *mut u32, u32, u32, u32)
        );
        let new_array = slot!(
            root,
            0x9c,
            unsafe extern "thiscall" fn(*const u32, *mut u32)
        );
        let new_func = slot!(
            root,
            0xa0,
            unsafe extern "thiscall" fn(*const u32, *mut u32, u32, u32)
        );
        let mut row = [0u32; 6];
        let mut rows = [0u32; 6];
        let mut function = [0u32; 6];
        // SAFETY: all constructors get separate initialized output slots.
        unsafe { new_object(root, row.as_mut_ptr(), 0, 0, 0) };
        // SAFETY: the same root and a fresh value.
        unsafe { new_array(root, rows.as_mut_ptr()) };
        // SAFETY: the handler remains live until after movie close.
        unsafe {
            new_func(
                root,
                function.as_mut_ptr(),
                std::ptr::from_ref(handler) as u32,
                0,
            )
        };
        assert_eq!(handler.refs.load(Ordering::SeqCst), 2);
        let mut label = [0, 6, c"Invite".as_ptr() as u32, 0, 0, 0];
        for (key, value) in [(c"setter", &mut function), (c"label", &mut label)] {
            // SAFETY: the arena's own SetMember supplies the object,
            // member name and live value for the duration of this call.
            assert_eq!(
                unsafe {
                    (api.access)(
                        ui_abi::Access::SetMember,
                        row.as_mut_ptr().cast(),
                        key.as_ptr().cast(),
                        0,
                        value.as_mut_ptr().cast(),
                    )
                },
                1
            );
        }
        // SAFETY: fresh array, first element, live row.
        assert_eq!(
            unsafe {
                (api.access)(
                    ui_abi::Access::SetElement,
                    rows.as_mut_ptr().cast(),
                    std::ptr::null(),
                    0,
                    row.as_mut_ptr().cast(),
                )
            },
            1
        );
        for value in [&mut function, &mut row] {
            // SAFETY: dispose of both temporaries before the array is used.
            assert_eq!(
                unsafe {
                    (api.access)(
                        ui_abi::Access::Release,
                        value.as_mut_ptr().cast(),
                        std::ptr::null(),
                        0,
                        std::ptr::null_mut(),
                    )
                },
                1
            );
        }
        let id = object as u32;
        let text = |s: &'static str| Text::from_bytes(s.as_bytes()).unwrap();
        let args = [Argument::Uint(0), Argument::Array(rows[2])];
        let show = [Argument::Bool(true)];
        let labels = [Argument::Array(7010)];
        let initial = [
            Argument::Uint(0),
            Argument::Array(7011),
            Argument::Bool(true),
        ];
        let invoke = slot!(
            root,
            0xc4,
            unsafe extern "thiscall" fn(*const u32, *const u8, *mut u32, *const u32, u32) -> u32
        );
        for event in [
            Event::NewArray { array: 7010 },
            Event::NewObject { object: 7012 },
            Event::Member {
                object: 7012,
                source: None,
                name: text("name"),
                value: Argument::String(text("gameplay_options_type")),
            },
            Event::Member {
                object: 7012,
                source: None,
                name: text("label"),
                value: Argument::String(text("Gameplay")),
            },
            Event::Append {
                array: 7010,
                value: Argument::Object(7012),
            },
            Event::Invoke {
                method: text("root.set_labels"),
                arguments: labels.as_ptr(),
                count: 1,
            },
            Event::Invoke {
                method: text("root.set_settings"),
                arguments: args.as_ptr(),
                count: 2,
            },
            Event::NewArray { array: 7011 },
            Event::NewObject { object: 7013 },
            Event::Member {
                object: 7013,
                source: None,
                name: text("id"),
                value: Argument::Uint(0),
            },
            Event::Member {
                object: 7013,
                source: None,
                name: text("value"),
                value: Argument::Bool(false),
            },
            Event::Append {
                array: 7011,
                value: Argument::Object(7013),
            },
            Event::Invoke {
                method: text("root.set_values"),
                arguments: initial.as_ptr(),
                count: 3,
            },
            Event::Invoke {
                method: text("root.show_settings"),
                arguments: show.as_ptr(),
                count: 1,
            },
            Event::Set {
                path: text("root.settings_window.settings_content._setter_invite.selected"),
                value: Argument::Bool(true),
            },
            Event::Set {
                path: text("root.settings_window.settings_content._setter_invite.selected"),
                value: Argument::Bool(false),
            },
        ] {
            // SAFETY: the named method and its values are pinned through delivery.
            assert_eq!(unsafe { (api.event)(id, &event) }, 0);
            if let Event::Invoke { method, .. } = event {
                // SAFETY: the name is one of the pinned literals above.
                let bytes = unsafe { std::slice::from_raw_parts(method.data, method.len as usize) };
                let name = std::ffi::CString::new(bytes).unwrap();
                // SAFETY: complete each Invoke at the owner's root as the
                // game does before issuing the next setup call.
                assert_eq!(
                    unsafe {
                        invoke(
                            root,
                            name.as_ptr().cast(),
                            std::ptr::null_mut(),
                            std::ptr::null(),
                            0,
                        )
                    },
                    1
                );
            }
        }
        // SAFETY: release the remaining array after the call copied its data.
        assert_eq!(
            unsafe {
                (api.access)(
                    ui_abi::Access::Release,
                    rows.as_mut_ptr().cast(),
                    std::ptr::null(),
                    0,
                    std::ptr::null_mut(),
                )
            },
            1
        );
        let advance = slot!(
            object,
            0x5c,
            unsafe extern "thiscall" fn(u32, f32, u32, u32) -> f32
        );
        let start = std::time::Instant::now();
        while CHANGES.load(Ordering::SeqCst) < 2 {
            // SAFETY: the registered thread advances its menu.
            unsafe { advance(id, 0.01, 0, 1) };
            assert!(start.elapsed().as_secs() < 10, "missing checkbox callback");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
    }

    fn damage_effects(api: Api, device: &Output, object: *mut u32) {
        let id = object as u32;
        let invoke = |name: &'static str, args: &[Argument]| {
            let event = Event::Invoke {
                method: Text::from_bytes(name.as_bytes()).unwrap(),
                arguments: args.as_ptr(),
                count: args.len() as u32,
            };
            // SAFETY: object belongs to this independent HUD. Keep both
            // the complete slice and the method string alive through return.
            assert_eq!(unsafe { (api.event)(id, &event) }, 0);
        };
        let draw = |color: [f32; 4]| {
            // SAFETY: this test owns the context and its bound target.
            unsafe { device.ctx.ClearRenderTargetView(&device.target, &color) };
            assert_eq!(device.present(api, id), 1);
            device.check_bindings();
            device.pixels()
        };
        let white = [1.; 4];
        let wait_for = |active: bool| {
            let start = std::time::Instant::now();
            loop {
                let pixels = draw(white);
                let changed = pixels
                    .as_chunks::<4>()
                    .0
                    .iter()
                    .filter(|p| p[1] < 235)
                    .count();
                let area = pixels.len() / 4;
                let ready = if active {
                    changed > area / 8
                } else {
                    changed < area / 50
                };
                if ready {
                    break;
                }
                assert!(
                    start.elapsed().as_secs() < 10,
                    "damage visible {active}, changed {changed} of {area}"
                );
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        };
        invoke("root.hide_interface", &[Argument::Bool(true)]);
        assert!(query_bool(object, c"root.interface_hidden"));
        wait_for(false);
        invoke("root.add_effect", &[Argument::Uint(0), Argument::Uint(0)]);
        invoke(
            "root.update_effect",
            &[Argument::Uint(0), Argument::Number(0.9f64.to_le_bytes())],
        );
        wait_for(true);
        // A multiply over black is black, even where an opaque texture
        // contains white. A normal source-over pass would cover the scene.
        let dark = draw([0., 0., 0., 1.]);
        let bright = dark
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| p[..3].iter().any(|&v| v > 8))
            .count();
        assert!(
            bright < dark.len() / 4 / 50,
            "damage replaced {bright} black pixels"
        );
        invoke("root.remove_effect", &[Argument::Uint(0)]);
        wait_for(false);
        invoke("root.add_effect", &[Argument::Uint(4), Argument::Uint(1)]);
        invoke(
            "root.update_effect",
            &[Argument::Uint(4), Argument::Number(0.65f64.to_le_bytes())],
        );
        // The flare contributes light even over black. Through the
        // clear parts of the mud layer those very same pixels must
        // preserve the underlying scene when its brightness changes.
        let start = std::time::Instant::now();
        loop {
            let black = draw([0., 0., 0., 1.]);
            let gray = draw([0.4, 0.4, 0.4, 1.]);
            let lit = black
                .as_chunks::<4>()
                .0
                .iter()
                .zip(gray.as_chunks::<4>().0)
                .filter(|(b, g)| (0..3).any(|i| b[i] > 8 && g[i].saturating_sub(b[i]) > 75))
                .count();
            if lit > black.len() / 4 / 100 {
                break;
            }
            assert!(
                start.elapsed().as_secs() < 10,
                "additive flash lit only {lit} pixels"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        invoke("root.remove_effect", &[Argument::Uint(4)]);
        wait_for(false);
        invoke("root.hide_interface", &[Argument::Bool(false)]);
        assert!(!query_bool(object, c"root.interface_hidden"));
        println!("Damage multiplies the scene and grenade light adds behind the hidden HUD");
    }

    fn independent_overlay(api: Api, device: &Output, kind: Movie, bytes: &[u8]) {
        let object = create(api, kind, bytes, 2);
        let id = object as u32;
        if kind == Movie::PlayerIcons {
            let restart = slot!(object, 0x58, unsafe extern "thiscall" fn(u32, u32));
            // SAFETY: initialize_match requests a fresh frame at 0x234B00.
            unsafe { restart(id, 1) };
        }
        let viewport = slot!(object, 0x2c, unsafe extern "thiscall" fn(u32, *const u32));
        let mut size = [0u32; 13];
        (size[0], size[1]) = device.dimensions.dimensions();
        // SAFETY: the same game-sized viewport on the live instance.
        unsafe { viewport(id, size.as_ptr()) };
        let start = std::time::Instant::now();
        while device.present(api, id) == 0 {
            assert!(start.elapsed().as_secs() < 30, "{kind:?} failed to display");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        // SAFETY: simulate a frame with no target before rebinding it.
        unsafe { device.ctx.OMSetRenderTargets(None, None) };
        assert_eq!(device.present(api, id), 0);
        // SAFETY: rebind the target on its own immediate context.
        unsafe {
            device
                .ctx
                .OMSetRenderTargets(Some(&[Some(device.target.clone())]), None)
        };
        assert_eq!(device.present(api, id), 1);
        let external = MockExternal {
            refs: AtomicU32::new(1),
            reserved: [0; 2],
            recipient: match kind {
                Movie::MainMenu => &11,
                Movie::LobbyMenu => &12,
                _ => &10,
            },
            api,
            reads: AtomicU32::new(0),
        };
        if matches!(kind, Movie::MainMenu | Movie::Hud | Movie::LobbyMenu) {
            // SAFETY: the live movie's state bag starts at +8.
            let bag = unsafe { object.add(2) };
            let assign = slot!(bag, 8, unsafe extern "thiscall" fn(u32, u32, u32));
            // SAFETY: the state outlives movie close.
            unsafe { assign(bag as u32, 6, std::ptr::from_ref(&external) as u32) };
            assert_eq!(external.refs.load(Ordering::SeqCst), 2);
        }
        let handler = MockFunction {
            refs: AtomicU32::new(1),
            reserved: 0,
            recipient: match kind {
                Movie::MainMenu => &15,
                Movie::LobbyMenu => &14,
                _ => &13,
            },
        };
        // Two native chat rows, each 40h bytes of name then the tab id.
        let mut rows = [[0u32; 17]; 2];
        rows[0][16] = 8;
        rows[1][16] = 37;
        let live = rows.as_ptr_range();
        let recipient = [13, 0, 0, 0, 0, 0, live.start as u32, live.end as u32];
        let chat = MockFunction {
            refs: AtomicU32::new(1),
            reserved: 0,
            recipient: recipient.as_ptr(),
        };
        if kind == Movie::Hud {
            damage_effects(api, device, object);
            hud_chat(api, object, &handler);
            assert!(!query_bool(object, c"root.interface_hidden"));
        } else if kind == Movie::MainMenu {
            menu_checkbox(api, object, &handler);
            assert!(external.reads.load(Ordering::SeqCst) > 0);
            assert_eq!(CHANGES.load(Ordering::SeqCst), 2);
        } else if kind == Movie::LobbyMenu {
            lobby(api, object, &handler);
            private_chat(api, object, &chat);
            // A permanently lost command stream has no original
            // display underneath it. Warn once and keep the game
            // object alive until its owner releases the view.
            let rejected = Event::Unsupported(ui_abi::Reason::Invocation);
            // SAFETY: the live movie and the scalar event are pinned.
            assert_eq!(unsafe { (api.event)(id, &rejected) }, 2);
            assert_eq!(device.present(api, id), ui_abi::MOVIE_STOPPED);
            assert_eq!(device.present(api, id), 0);
            assert_eq!(external.refs.load(Ordering::SeqCst), 2);
            println!("Lost lobby reported once, callback ownership preserved");
        }
        if kind == Movie::ReplayPlayer {
            let key = Event::ReplayKey(Text::from_bytes(b"pause").unwrap());
            // SAFETY: the operation name is static.
            assert_eq!(unsafe { (api.event)(id, &key) }, 1);
            let mut action = std::mem::MaybeUninit::uninit();
            loop {
                // SAFETY: aligned, writable storage for one action.
                if unsafe { (api.next_replay)(id, action.as_mut_ptr()) } == 1 {
                    // SAFETY: the successful call initialized the output.
                    assert!(matches!(
                        unsafe { action.assume_init() },
                        ui_abi::ReplayAction::Toggle(_)
                    ));
                    break;
                }
                assert!(start.elapsed().as_secs() < 40, "no pause response");
                std::thread::sleep(std::time::Duration::from_millis(10));
            }
        }
        let expected = if kind == Movie::Hud {
            // Emulate game_world_ui destroying both its function and its
            // state before the last movie resource gets collected.
            for count in [&handler.refs, &external.refs] {
                assert_eq!(count.load(Ordering::SeqCst), 2);
                (api.retire)(std::ptr::from_ref(count) as u32);
                count.store(0, Ordering::SeqCst);
            }
            0
        } else {
            1
        };
        // SAFETY: last use of this independent player.
        unsafe { (api.close)(id) };
        assert_eq!(device.present(api, id), 0);
        assert_eq!(handler.refs.load(Ordering::SeqCst), expected);
        assert_eq!(external.refs.load(Ordering::SeqCst), expected);
        assert_eq!(chat.refs.load(Ordering::SeqCst), 1);
        println!("Independent {kind:?} passed startup, target loss, rebind and close");
    }

    fn login(api: Api, device: &Output, bytes: &[u8]) {
        let name = Movie::LoginMenu.path();
        // SAFETY: the name and SWF are borrowed from this frame.
        let result = unsafe {
            (api.open)(
                1,
                name.as_ptr(),
                name.len() as u32,
                bytes.as_ptr(),
                bytes.len() as u32,
            )
        };
        assert_eq!(result, 2);
        let text = |s: &'static str| Text::from_bytes(s.as_bytes()).unwrap();
        let args = [Argument::Object(7)];
        for event in [
            Event::NewObject { object: 7 },
            Event::Member {
                object: 7,
                source: None,
                name: text("login_default_text"),
                value: Argument::String(text("Гравець")),
            },
            Event::Invoke {
                method: text("root.set_localization_data"),
                arguments: args.as_ptr(),
                count: 1,
            },
            Event::Set {
                path: text("root.save_checkbox.selected"),
                value: Argument::Bool(true),
            },
            Event::Set {
                path: text("root.login_input.text"),
                value: Argument::String(text("test-player")),
            },
            Event::Set {
                path: text("root.password_input.text"),
                value: Argument::String(text("test-only")),
            },
            Event::Resize {
                width: 640,
                height: 360,
            },
            Event::Advance { seconds: 0.1 },
        ] {
            // SAFETY: the text is static, and the argument array stays
            // alive until the loop completes.
            assert_eq!(unsafe { (api.event)(1, &event) }, 0);
        }
        // SAFETY: a live offscreen target bound on this thread.
        unsafe {
            device
                .ctx
                .ClearRenderTargetView(&device.target, &[0., 0., 1., 1.])
        };
        let start = std::time::Instant::now();
        while device.present(api, 1) == 0 {
            assert!(
                start.elapsed().as_secs() < 30,
                "login view failed to present"
            );
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        device.check_bindings();
        let covered = device
            .pixels()
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|p| **p != [0, 0, 255, 255])
            .count();
        assert!(covered > 10_000, "{covered} changed pixels");
        let enter = |down| Event::Key {
            code: 13,
            modifiers: 0,
            down,
        };
        for down in [true, false] {
            // SAFETY: the key event contains no borrowed data.
            assert_eq!(unsafe { (api.event)(1, &enter(down)) }, 1);
        }
        expect_form(api, 1);
        // SAFETY: this operation borrows no other data.
        assert_eq!(
            unsafe { (api.event)(1, &Event::Unsupported(ui_abi::Reason::Invocation)) },
            2
        );
        assert_eq!(device.present(api, 1), 0);
        // SAFETY: a scalar-only event on a retired view must fall through.
        assert_eq!(unsafe { (api.event)(1, &enter(true)) }, 2);
        // SAFETY: idempotent close of an already retired view.
        unsafe { (api.close)(1) };
        println!(
            "Login rendered {covered} pixels, submitted the test form and handed back an unsupported call"
        );
    }

    pub fn run() {
        let api = load();
        let overlays = [
            Movie::PlayerIcons,
            Movie::ReplayPlayer,
            Movie::DebugAnimations,
            Movie::Hud,
            Movie::LobbyMenu,
            Movie::MainMenu,
        ];
        let movies = super::support::live_movies(
            &[&[Movie::Cursor, Movie::LoginMenu][..], &overlays].concat(),
        );
        let data = &movies[&Movie::Cursor];
        let name = Movie::Cursor.path();
        // SAFETY: name and data are valid and unchanged for the call.
        assert_eq!(
            unsafe {
                (api.open)(
                    1,
                    name.as_ptr(),
                    name.len() as u32,
                    data.as_ptr(),
                    data.len() as u32,
                )
            },
            1
        );
        for (width, height) in [(640, 360), (2560, 1440)] {
            let viewport = Viewport::new(width, height).unwrap();
            let device = Output::new(viewport);
            assert_eq!(device.present(api, 2), 0);
            let atlas = CursorAtlas::bake(data, viewport).unwrap();
            if width == 640 {
                independent(api, &device, data, &atlas);
                // SAFETY: scalar inputs for the open view.
                unsafe { (api.pointer)(1, 111., 170.) };
                // SAFETY: live target for this immediate context.
                unsafe {
                    device
                        .ctx
                        .ClearRenderTargetView(&device.target, &[0., 0., 1., 1.])
                };
                let before = device.pixels();
                assert_eq!(device.present_mode(api, 1, RenderMode::Compare), 2);
                assert!(
                    device.pixels() == before,
                    "comparison changed the game target"
                );
                device.check_bindings();
                // Use our normal composite as a known identical reference.
                assert_eq!(device.present(api, 1), 1);
                // SAFETY: same view and context, with the original pass complete.
                assert_eq!(unsafe { (api.compare)(device.ctx.as_raw()) }, 1);
                // SAFETY: no pending sample, no retained device.
                assert_eq!(unsafe { (api.compare)(device.ctx.as_raw()) }, 0);
                println!(
                    "Independent comparison leaves the live target intact and reports exact equality"
                );
            }
            for n in 1..=atlas.count() as u32 {
                device.check(api, &atlas, n, 111, 170);
            }
            device.check(api, &atlas, 1, 1, 1);
            device.check(api, &atlas, 2, width as i32 - 6, height as i32 - 5);
            // SAFETY: no active view references this context beyond present.
            unsafe { device.ctx.OMSetRenderTargets(None, None) };
            assert_eq!(device.present(api, 1), 0);
            println!(
                "{width}x{height} passed {} frames, edges, pipeline and fallback",
                atlas.count()
            );
        }
        // SAFETY: scalar view cookie, closing the view opened here.
        unsafe { (api.close)(1) };
        println!("Movie closed");
        let device = Output::new(Viewport::new(640, 360).unwrap());
        assert_eq!(device.present(api, 1), 0);
        login(api, &device, &movies[&Movie::LoginMenu]);
        independent_login(api, &device, &movies[&Movie::LoginMenu]);
        for kind in overlays {
            independent_overlay(api, &device, kind, &movies[&kind]);
        }
        drop(device);
        println!("Closed view declined and device released");
    }
}
