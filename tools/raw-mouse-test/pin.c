/* A stand-in for the game's mouse as patch 271 reads it: a window over the
 * whole screen on the main thread; on a second thread a message-only window
 * the mouse's raw input is registered for, the cursor clipped to the middle
 * pixel of the client area, and a poll every 16 ms that says which window is
 * in front and what raw input brought.
 *   pin.exe shared   flags 0 (revisions 80 to 86)
 *   pin.exe alone    RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE while in front
 * A low-level mouse hook on the main thread counts the left button's presses
 * it sees. Writes pin.log beside it. Esc, closing the window or 60 seconds
 * end it. */
#include <windows.h>
#include <stdio.h>
#include <string.h>

static FILE *out;
static HWND game;
static int alone;
static volatile LONG legacy_downs, hook_downs;

static LRESULT CALLBACK hook(int code, WPARAM wparam, LPARAM lparam)
{
    if (code >= 0 && wparam == WM_LBUTTONDOWN) InterlockedIncrement(&hook_downs);
    return CallNextHookEx(NULL, code, wparam, lparam);
}

static void say(const char *format, ...)
{
    va_list arguments;
    va_start(arguments, format);
    fprintf(out, "%lu pin: ", GetTickCount());
    vfprintf(out, format, arguments);
    fputc('\n', out);
    fflush(out);
    va_end(arguments);
}

static LRESULT CALLBACK proc(HWND window, UINT message, WPARAM wparam, LPARAM lparam)
{
    switch (message) {
    case WM_LBUTTONDOWN: InterlockedIncrement(&legacy_downs); break;
    case WM_KEYDOWN: if (wparam == VK_ESCAPE) DestroyWindow(window); break;
    case WM_TIMER: DestroyWindow(window); break;
    case WM_PAINT: {
        PAINTSTRUCT paint;
        RECT client;
        HDC dc = BeginPaint(window, &paint);
        GetClientRect(window, &client);
        client.top = client.bottom / 4;
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, RGB(255, 255, 255));
        DrawTextA(dc, alone ? "pin (alone): click the left button 5 times, then press Esc. Ends by itself after 60 seconds."
                            : "pin (shared): click the left button 5 times, then press Esc. Ends by itself after 60 seconds.",
                  -1, &client, DT_CENTER | DT_SINGLELINE);
        EndPaint(window, &paint);
        return 0;
    }
    case WM_ACTIVATE: say(LOWORD(wparam) ? "the window: WM_ACTIVATE active" : "the window: WM_ACTIVATE inactive"); break;
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcA(window, message, wparam, lparam);
}

static int registered(HWND inbox, DWORD flags)
{
    RAWINPUTDEVICE device = {1, 2, flags, inbox};
    if (!RegisterRawInputDevices(&device, 1, sizeof device)) {
        say("RegisterRawInputDevices flags 0x%lx refused, error %lu", flags, GetLastError());
        return 0;
    }
    say("the mouse registered with flags 0x%lx", flags);
    return 1;
}

static DWORD WINAPI logic(void *unused)
{
    HWND inbox = CreateWindowExA(0, "Message", NULL, 0, 0, 0, 0, 0, HWND_MESSAGE, NULL, NULL, NULL);
    HWND front_before = (HWND)-1;
    DWORD flags_now = 0;
    long packets = 0, downs = 0, ups = 0, legacy_before = 0;
    (void)unused;
    registered(inbox, 0);
    for (;;) {
        MSG message;
        HWND front = GetForegroundWindow();
        long packets_before = packets, downs_before = downs;
        while (PeekMessageW(&message, inbox, WM_INPUT, WM_INPUT, PM_REMOVE)) {
            RAWINPUT input;
            UINT size = sizeof input;
            if (GetRawInputData((HRAWINPUT)message.lParam, RID_INPUT, &input, &size, sizeof(RAWINPUTHEADER)) != (UINT)-1
                && input.header.dwType == RIM_TYPEMOUSE) {
                packets++;
                if (input.data.mouse.usButtonFlags & RI_MOUSE_LEFT_BUTTON_DOWN) downs++;
                if (input.data.mouse.usButtonFlags & RI_MOUSE_LEFT_BUTTON_UP) ups++;
            }
            DefWindowProcW(inbox, WM_INPUT, message.wParam, message.lParam);
        }
        if (front != front_before) {
            char class[64] = "";
            DWORD process = 0;
            if (front) {
                GetClassNameA(front, class, sizeof class);
                GetWindowThreadProcessId(front, &process);
            }
            if (front == game) say("the game in front");
            else if (!front) say("no window in front: no mouse input, %ld packets so far", packets);
            else say("another window in front (class %s, %s): no mouse input, %ld packets so far", class,
                     process == GetCurrentProcessId() ? "the game's own" : "another program's", packets);
            front_before = front;
        }
        if (front == game) {
            RECT client;
            POINT corner = {0, 0};
            DWORD want = alone ? RIDEV_NOLEGACY | RIDEV_CAPTUREMOUSE : 0;
            GetClientRect(game, &client);
            ClientToScreen(game, &corner);
            client.left = corner.x + client.right / 2;
            client.top = corner.y + client.bottom / 2;
            client.right = client.left + 1;
            client.bottom = client.top + 1;
            ClipCursor(&client);
            if (flags_now != want && registered(inbox, want)) flags_now = want;
            if (downs != downs_before)
                say("in front: raw input's left button down (%ld downs, %ld ups, %ld packets); the system's left button %s; "
                    "the low-level hook has seen %ld downs",
                    downs, ups, packets, GetAsyncKeyState(VK_LBUTTON) & 0x8000 ? "down" : "up", (long)hook_downs);
        } else {
            if (flags_now && registered(inbox, 0)) flags_now = 0;
            if (packets != packets_before) say("behind: %ld packets taken and dropped", packets - packets_before);
        }
        if (legacy_downs != legacy_before) {
            legacy_before = legacy_downs;
            say("the window got WM_LBUTTONDOWN (%ld so far)", legacy_before);
        }
        Sleep(16);
    }
    return 0;
}

/* The log goes beside the program, wherever it was started from. */
static void beside(void)
{
    char path[MAX_PATH];
    char *slash;
    if (!GetModuleFileNameA(NULL, path, sizeof path)) return;
    slash = strrchr(path, '\\');
    if (slash) { *slash = 0; SetCurrentDirectoryA(path); }
}

int WINAPI WinMain(HINSTANCE instance, HINSTANCE previous, LPSTR line, int show)
{
    WNDCLASSA class = {0};
    MSG message;

    beside();
    out = fopen("pin.log", "a");
    alone = strstr(line, "alone") != NULL;
    class.lpfnWndProc = proc;
    class.hInstance = instance;
    class.lpszClassName = "SkhidTestGame";
    class.hbrBackground = (HBRUSH)GetStockObject(DKGRAY_BRUSH);
    RegisterClassA(&class);
    game = CreateWindowExA(0, "SkhidTestGame", "pin", WS_POPUP | WS_VISIBLE, 0, 0, GetSystemMetrics(SM_CXSCREEN),
                           GetSystemMetrics(SM_CYSCREEN), NULL, NULL, instance, NULL);
    SetForegroundWindow(game);
    say("started (%s): the window %p, screen %dx%d", alone ? "alone" : "shared", (void *)game, GetSystemMetrics(SM_CXSCREEN),
        GetSystemMetrics(SM_CYSCREEN));
    SetWindowsHookExA(WH_MOUSE_LL, hook, instance, 0);
    SetTimer(game, 1, 60000, NULL);
    CreateThread(NULL, 0, logic, NULL, 0, NULL);
    while (GetMessageA(&message, NULL, 0, 0) > 0) {
        TranslateMessage(&message);
        DispatchMessageA(&message);
    }
    ClipCursor(NULL);
    say("ended: the window got %ld WM_LBUTTONDOWN, the low-level hook saw %ld downs", (long)legacy_downs, (long)hook_downs);
    return 0;
}
