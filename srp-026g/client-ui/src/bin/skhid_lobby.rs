//! Private lobby worker for skhid_ui.dll. No CLI, files or network.
#![forbid(unsafe_code)]

fn main() -> std::process::ExitCode {
    skhid_ui::run_worker()
}
