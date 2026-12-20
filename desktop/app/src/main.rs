#![windows_subsystem = "windows"]
mod cli;
mod gui;
mod jobs;
mod render;
mod update;
use std::path::PathBuf;
use windows_sys::Win32::{
    Foundation::{CloseHandle, INVALID_HANDLE_VALUE},
    System::{
        Console::{ATTACH_PARENT_PROCESS, AttachConsole},
        Diagnostics::ToolHelp::*,
    },
};

// Explorer supplies plain paths on drop. A terminal may also supply one
// positional path, so a path alone is insufficient to choose the GUI.
fn from_explorer() -> bool {
    unsafe {
        let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
        if snap == INVALID_HANDLE_VALUE {
            return false;
        }
        let mut proc = PROCESSENTRY32W::default();
        proc.dwSize = std::mem::size_of_val(&proc) as u32;
        let mut parent = 0;
        let mut shells = vec![];
        let mut more = Process32FirstW(snap, &mut proc);
        while more != 0 {
            if proc.th32ProcessID == std::process::id() {
                parent = proc.th32ParentProcessID;
            }
            let name = &proc.szExeFile[..proc
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(proc.szExeFile.len())];
            if name.len() == 12
                && String::from_utf16_lossy(name).eq_ignore_ascii_case("explorer.exe")
            {
                shells.push(proc.th32ProcessID);
            }
            more = Process32NextW(snap, &mut proc);
        }
        CloseHandle(snap);
        shells.contains(&parent)
    }
}
fn main() {
    let args: Vec<_> = std::env::args_os().collect();
    let force = args.get(1).is_some_and(|s| s == "--gui");
    if args.len() == 1
        || force
        || (args[1..]
            .iter()
            .all(|a| !a.to_string_lossy().starts_with('-'))
            && from_explorer())
    {
        let files = args
            .into_iter()
            .skip(if force { 2 } else { 1 })
            .map(PathBuf::from)
            .collect();
        if let Err(e) = gui::run(files) {
            rfd::MessageDialog::new()
                .set_level(rfd::MessageLevel::Error)
                .set_title("m2sky")
                .set_description(format!("无法启动窗口\n{e:#}"))
                .show();
            std::process::exit(1);
        }
    } else {
        unsafe {
            AttachConsole(ATTACH_PARENT_PROCESS);
        }
        if let Err(e) = cli::run(args) {
            eprintln!("错误  {e:#}");
            std::process::exit(1)
        }
    }
}
