//! Scheduled tasks of installed software (Windows' own folder is left alone), through the Task
//! Scheduler API.
use windows::core::{Interface, BSTR};
use windows::Win32::Foundation::VARIANT_BOOL;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_INPROC_SERVER};
use windows::Win32::System::TaskScheduler::{
    IExecAction, ITaskFolder, ITaskService, TaskScheduler, TASK_ACTION_EXEC, TASK_ENUM_HIDDEN,
    TASK_TRIGGER_BOOT, TASK_TRIGGER_LOGON, TASK_TRIGGER_TYPE2,
};
use windows::Win32::System::Variant::VARIANT;

use crate::com::Com;
use crate::startup::{Entry, Source};

fn root() -> windows::core::Result<(ITaskService, ITaskFolder)> {
    // SAFETY: standard activation of the Task Scheduler; COM is initialized by the caller.
    unsafe {
        let service: ITaskService = CoCreateInstance(&TaskScheduler, None, CLSCTX_INPROC_SERVER)?;
        let empty = VARIANT::default();
        service.Connect(&empty, &empty, &empty, &empty)?;
        let folder = service.GetFolder(&BSTR::from("\\"))?;
        Ok((service, folder))
    }
}

/// Command line and whether it runs at boot or logon.
fn describe(
    task: &windows::Win32::System::TaskScheduler::IRegisteredTask,
) -> windows::core::Result<(String, bool)> {
    // SAFETY: plain COM getters on a live task; output pointers are valid.
    unsafe {
        let definition = task.Definition()?;
        let mut command = String::new();
        let actions = definition.Actions()?;
        let mut count = 0;
        actions.Count(&mut count)?;
        for index in 1..=count {
            let action = actions.get_Item(index)?;
            let mut kind = Default::default();
            action.Type(&mut kind)?;
            if kind == TASK_ACTION_EXEC {
                let exec: IExecAction = action.cast()?;
                let (mut path, mut arguments) = (BSTR::new(), BSTR::new());
                exec.Path(&mut path)?;
                exec.Arguments(&mut arguments)?;
                command = format!("{path} {arguments}").trim().to_string();
                break;
            }
        }
        let triggers = definition.Triggers()?;
        let mut count = 0;
        triggers.Count(&mut count)?;
        let mut at_start = false;
        for index in 1..=count {
            let mut kind = TASK_TRIGGER_TYPE2::default();
            triggers.get_Item(index)?.Type(&mut kind)?;
            at_start |= kind == TASK_TRIGGER_BOOT || kind == TASK_TRIGGER_LOGON;
        }
        Ok((command, at_start))
    }
}

fn walk(folder: &ITaskFolder, entries: &mut Vec<Entry>) -> windows::core::Result<()> {
    // SAFETY: collections are indexed from 1 up to their own count.
    unsafe {
        let tasks = folder.GetTasks(TASK_ENUM_HIDDEN.0)?;
        for index in 1..=tasks.Count()? {
            let Ok(task) = tasks.get_Item(&VARIANT::from(index)) else {
                continue;
            };
            let (Ok(path), Ok(name), Ok(enabled)) = (task.Path(), task.Name(), task.Enabled())
            else {
                continue;
            };
            let Ok((command, at_start)) = describe(&task) else {
                continue;
            };
            // Tasks that run no program (COM handlers) are not startup items a user manages.
            if command.is_empty() {
                continue;
            }
            let mut entry = Entry::new(
                Source::Task,
                &path.to_string(),
                name.to_string(),
                command,
                enabled.as_bool(),
            );
            entry.scheduled = !at_start;
            entries.push(entry);
        }
        let folders = folder.GetFolders(0)?;
        for index in 1..=folders.Count()? {
            let child = folders.get_Item(&VARIANT::from(index))?;
            if !child
                .Path()?
                .to_string()
                .eq_ignore_ascii_case(r"\Microsoft")
            {
                // A folder that cannot be read is left out.
                let _ = walk(&child, entries);
            }
        }
        Ok(())
    }
}

pub fn list() -> Vec<Entry> {
    let _com = Com::start();
    let mut entries = Vec::new();
    if let Ok((_service, folder)) = root() {
        let _ = walk(&folder, &mut entries);
    }
    entries
}

fn allowed(path: &str) -> bool {
    path.starts_with('\\') && !path.to_lowercase().starts_with(r"\microsoft\")
}

pub fn enabled(path: &str) -> Option<bool> {
    let _com = Com::start();
    let (_service, folder) = root().ok()?;
    // SAFETY: looks up a task by path and reads one property.
    unsafe {
        let task = folder.GetTask(&BSTR::from(path)).ok()?;
        task.Enabled().ok().map(VARIANT_BOOL::as_bool)
    }
}

pub fn set_enabled(path: &str, enabled: bool) -> windows::core::Result<()> {
    if !allowed(path) {
        return Err(windows::Win32::Foundation::E_ACCESSDENIED.into());
    }
    let _com = Com::start();
    let (_service, folder) = root()?;
    // SAFETY: looks up a task by path and writes its enabled flag.
    unsafe {
        folder
            .GetTask(&BSTR::from(path))?
            .SetEnabled(VARIANT_BOOL::from(enabled))
    }
}
