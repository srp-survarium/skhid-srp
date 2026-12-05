/* A "dot" overlay: a small topmost layered window at the screen's centre.
 *   dot.exe opaque      hit where it is drawn (not click-through)
 *   dot.exe through     WS_EX_TRANSPARENT: click-through (the control)
 *   dot.exe noactivate  hit, but WS_EX_NOACTIVATE
 * Writes what it gets to dot.log beside it. Ends by itself after 60 seconds
 * (or with Esc while it has the keyboard). */
#include <windows.h>
#include <stdio.h>
#include <string.h>

static FILE *out;

static void say(const char *what)
{
    fprintf(out, "%lu dot: %s\n", GetTickCount(), what);
    fflush(out);
}

static LRESULT CALLBACK proc(HWND window, UINT message, WPARAM wparam, LPARAM lparam)
{
    switch (message) {
    case WM_MOUSEACTIVATE: say("WM_MOUSEACTIVATE"); break;
    case WM_LBUTTONDOWN: say("WM_LBUTTONDOWN"); break;
    case WM_LBUTTONUP: say("WM_LBUTTONUP"); break;
    case WM_ACTIVATE: say(LOWORD(wparam) ? "WM_ACTIVATE active" : "WM_ACTIVATE inactive"); break;
    case WM_PAINT: {
        PAINTSTRUCT paint;
        HDC dc = BeginPaint(window, &paint);
        HBRUSH red = CreateSolidBrush(RGB(255, 0, 0));
        FillRect(dc, &paint.rcPaint, red);
        DeleteObject(red);
        EndPaint(window, &paint);
        return 0;
    }
    case WM_KEYDOWN: if (wparam == VK_ESCAPE) DestroyWindow(window); break;
    case WM_TIMER: DestroyWindow(window); break;
    case WM_DESTROY: PostQuitMessage(0); return 0;
    }
    return DefWindowProcA(window, message, wparam, lparam);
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
    DWORD ex = WS_EX_TOPMOST | WS_EX_LAYERED | WS_EX_TOOLWINDOW;
    WNDCLASSA class = {0};
    MSG message;
    HWND window;
    int size = 9, x = GetSystemMetrics(SM_CXSCREEN) / 2 - size / 2, y = GetSystemMetrics(SM_CYSCREEN) / 2 - size / 2;

    beside();
    out = fopen("dot.log", "a");
    if (strstr(line, "through")) ex |= WS_EX_TRANSPARENT;
    if (strstr(line, "noactivate")) ex |= WS_EX_NOACTIVATE;
    class.lpfnWndProc = proc;
    class.hInstance = instance;
    class.lpszClassName = "SkhidTestDot";
    class.hCursor = LoadCursorA(NULL, (LPCSTR)IDC_ARROW);
    RegisterClassA(&class);
    window = CreateWindowExA(ex, "SkhidTestDot", "dot", WS_POPUP, x, y, size, size, NULL, NULL, instance, NULL);
    SetLayeredWindowAttributes(window, 0, 255, LWA_ALPHA);
    ShowWindow(window, SW_SHOWNOACTIVATE);
    SetTimer(window, 1, 60000, NULL);
    fprintf(out, "%lu dot: started (%s) at %d,%d size %d, ex style 0x%08lx\n", GetTickCount(), line, x, y, size, ex);
    fflush(out);
    while (GetMessageA(&message, NULL, 0, 0) > 0) {
        TranslateMessage(&message);
        DispatchMessageA(&message);
    }
    return 0;
}
