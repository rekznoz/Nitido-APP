//! The optional notices: a drive that is almost full and a disk that reports damage. Deciding what
//! deserves a notice is pure; showing it uses Windows' own notifications.
use std::collections::BTreeSet;

use windows::core::HSTRING;
use windows::Data::Xml::Dom::XmlDocument;
use windows::UI::Notifications::{ToastNotification, ToastNotificationManager};
use winreg::enums::HKEY_CURRENT_USER;
use winreg::RegKey;

use crate::settings::Language;
use crate::smart::DiskHealth;

/// How Windows knows who is notifying. Registered only while notices are wanted.
const APP_ID: &str = "Nitido.App";
const REGISTRATION: &str = r"Software\Classes\AppUserModelId\Nitido.App";

#[derive(Debug, Clone)]
pub struct Volume {
    pub mount: String,
    pub total: u64,
    pub free: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Notice {
    /// Identifies the situation, so it is told once and again only if it changes.
    pub key: String,
    pub title: String,
    pub body: String,
}

/// Everything that currently deserves a notice.
pub fn current(volumes: &[Volume], disks: &[DiskHealth], language: Language) -> Vec<Notice> {
    let spanish = language == Language::Es;
    let pick = |es: String, en: String| if spanish { es } else { en };
    let full = volumes
        .iter()
        .filter(|v| v.total > 0 && v.free.saturating_mul(10) <= v.total)
        .map(|v| {
            let free = v.free / (1024 * 1024 * 1024);
            Notice {
                key: format!("full|{}", v.mount),
                title: pick(
                    format!("La unidad {} está casi llena", v.mount),
                    format!("Drive {} is almost full", v.mount),
                ),
                body: pick(
                    format!("Quedan {free} GB libres."),
                    format!("{free} GB left."),
                ),
            }
        });
    let failing = disks.iter().filter(|d| d.verdict == "risk").map(|d| {
        let disk = if d.letters.is_empty() {
            d.name.clone()
        } else {
            d.letters.join(" ")
        };
        // The counts are part of the key: damage that grows is worth telling again.
        let damage: Vec<String> = d
            .health
            .findings
            .iter()
            .filter(|f| f.serious)
            .map(|f| format!("{}={}", f.code, f.count))
            .collect();
        Notice {
            key: format!("disk|{}|{}", d.name, damage.join(",")),
            title: pick(
                format!("El disco {disk} informa de daños"),
                format!("Disk {disk} reports damage"),
            ),
            body: pick(
                "Copia tus datos cuanto antes. Los detalles están en Mantenimiento › Discos."
                    .into(),
                "Copy your data as soon as possible. Details are in Maintenance › Disks.".into(),
            ),
        }
    });
    full.chain(failing).collect()
}

/// The notices not yet told, and what to remember for next time. A situation that ended is
/// forgotten, so that it is told again if it comes back.
pub fn fresh(current: Vec<Notice>, told: &BTreeSet<String>) -> (Vec<Notice>, BTreeSet<String>) {
    let remember = current.iter().map(|n| n.key.clone()).collect();
    let new = current
        .into_iter()
        .filter(|n| !told.contains(&n.key))
        .collect();
    (new, remember)
}

pub fn register() -> std::io::Result<()> {
    let (key, _) = RegKey::predef(HKEY_CURRENT_USER).create_subkey(REGISTRATION)?;
    key.set_value("DisplayName", &"Nítido")
}

/// Removes the one key `register` creates; nothing to do if it is not there.
pub fn unregister() {
    let _ = RegKey::predef(HKEY_CURRENT_USER).delete_subkey(REGISTRATION);
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// The WinRT factories are cached for the life of the process, so COM must stay up as long:
/// tearing it down after one notification makes the next one crash.
fn keep_com_alive() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: no arguments; the returned cookie is deliberately never given back.
        let _ = unsafe { windows::Win32::System::Com::CoIncrementMTAUsage() };
    });
}

/// Shows one Windows notification. Windows may keep it quiet, for example while a game is full
/// screen; it stays in the notification centre.
pub fn show(notice: &Notice) -> windows::core::Result<()> {
    keep_com_alive();
    let xml = XmlDocument::new()?;
    xml.LoadXml(&HSTRING::from(format!(
        "<toast><visual><binding template=\"ToastGeneric\"><text>{}</text><text>{}</text></binding></visual></toast>",
        escape(&notice.title),
        escape(&notice.body)
    )))?;
    let toast = ToastNotification::CreateToastNotification(&xml)?;
    ToastNotificationManager::CreateToastNotifierWithId(&HSTRING::from(APP_ID))?.Show(&toast)
}

/// How many of this program's notifications Windows is holding.
pub fn held() -> windows::core::Result<u32> {
    keep_com_alive();
    ToastNotificationManager::History()?
        .GetHistoryWithId(&HSTRING::from(APP_ID))?
        .Size()
}
