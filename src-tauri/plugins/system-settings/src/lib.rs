//! The System Settings plugin: one command per System Settings pane, opened through the
//! `x-apple.systempreferences:<extension bundle id>` URL scheme.
//!
//! The pane list is curated: the extensions' own display names are unreliable (`WiFiSettings`,
//! empty, internal names). Panes whose extension isn't installed on this Mac are left out.
//! Icons are the extension bundles' own (what the System Settings sidebar shows).

use std::path::Path;

use tauri::AppHandle;

use keyflow_macos as macos;
use keyflow_macos::icon::TYPE_PREFIX as ICON_TYPE_PREFIX;
use keyflow_plugin::{Command, Plugin, command_id};

pub const ID: &str = "system-settings";

const EXTENSIONS_DIR: &str = "/System/Library/ExtensionKit/Extensions";
struct Pane {
    key: &'static str,
    title: &'static str,
    /// Bundle name in [`EXTENSIONS_DIR`], to check the pane exists on this Mac.
    bundle: &'static str,
    /// Extension bundle id, the target of the URL.
    extension: &'static str,
    /// Uniform type whose icon to show, for extensions without a bundle icon of their own.
    icon_type: Option<&'static str>,
}

const fn pane(
    key: &'static str,
    title: &'static str,
    bundle: &'static str,
    extension: &'static str,
) -> Pane {
    Pane {
        key,
        title,
        bundle,
        extension,
        icon_type: None,
    }
}

/// Battery's extension has no icon; the sidebar shows this type's.
const BATTERY_ICON: &str = "com.apple.graphic-icon.battery";

#[rustfmt::skip]
const PANES: &[Pane] = &[
    pane("apple-account", "Apple Account", "AppleIDSettings.appex", "com.apple.systempreferences.AppleIDSettings"),
    pane("family", "Family", "FamilySettings.appex", "com.apple.Family-Settings.extension"),
    pane("wifi", "Wi-Fi", "Wi-Fi.appex", "com.apple.wifi-settings-extension"),
    pane("bluetooth", "Bluetooth", "Bluetooth.appex", "com.apple.BluetoothSettings"),
    pane("network", "Network", "Network.appex", "com.apple.Network-Settings.extension"),
    pane("vpn", "VPN", "VPN.appex", "com.apple.NetworkExtensionSettingsUI.NESettingsUIExtension"),
    Pane { icon_type: Some(BATTERY_ICON), ..pane("battery", "Battery", "PowerPreferences.appex", "com.apple.Battery-Settings.extension") },
    pane("general", "General", "GeneralSettings.appex", "com.apple.systempreferences.GeneralSettings"),
    pane("about", "About", "AboutExtension.appex", "com.apple.SystemProfiler.AboutExtension"),
    pane("software-update", "Software Update", "SoftwareUpdateSettingsExtension.appex", "com.apple.Software-Update-Settings.extension"),
    pane("storage", "Storage", "Storage.appex", "com.apple.settings.Storage"),
    pane("airdrop-handoff", "AirDrop & Handoff", "AirDropHandoffExtension.appex", "com.apple.AirDrop-Handoff-Settings.extension"),
    pane("login-items", "Login Items & Extensions", "LoginItems.appex", "com.apple.LoginItems-Settings.extension"),
    pane("language-region", "Language & Region", "Localization.appex", "com.apple.Localization-Settings.extension"),
    pane("date-time", "Date & Time", "DateAndTime Extension.appex", "com.apple.Date-Time-Settings.extension"),
    pane("sharing", "Sharing", "Sharing.appex", "com.apple.Sharing-Settings.extension"),
    pane("time-machine", "Time Machine", "TimeMachineSettings.appex", "com.apple.Time-Machine-Settings.extension"),
    pane("transfer-reset", "Transfer or Reset", "TransferResetExtension.appex", "com.apple.Transfer-Reset-Settings.extension"),
    pane("startup-disk", "Startup Disk", "StartupDisk.appex", "com.apple.Startup-Disk-Settings.extension"),
    pane("accessibility", "Accessibility", "AccessibilitySettingsExtension.appex", "com.apple.Accessibility-Settings.extension"),
    pane("appearance", "Appearance", "Appearance.appex", "com.apple.Appearance-Settings.extension"),
    pane("control-center", "Control Center", "ControlCenterSettings.appex", "com.apple.ControlCenter-Settings.extension"),
    pane("desktop-dock", "Desktop & Dock", "DesktopSettings.appex", "com.apple.Desktop-Settings.extension"),
    pane("displays", "Displays", "DisplaysExt.appex", "com.apple.Displays-Settings.extension"),
    pane("spotlight", "Spotlight", "SpotlightPreferenceExtension.appex", "com.apple.Spotlight-Settings.extension"),
    pane("siri", "Siri", "SiriPreferenceExtension.appex", "com.apple.Siri-Settings.extension"),
    pane("wallpaper", "Wallpaper", "Wallpaper.appex", "com.apple.Wallpaper-Settings.extension"),
    pane("notifications", "Notifications", "NotificationsSettings.appex", "com.apple.Notifications-Settings.extension"),
    pane("sound", "Sound", "Sound.appex", "com.apple.Sound-Settings.extension"),
    pane("focus", "Focus", "FocusSettingsExtension.appex", "com.apple.Focus-Settings.extension"),
    pane("screen-time", "Screen Time", "ScreenTimePreferencesExtension.appex", "com.apple.Screen-Time-Settings.extension"),
    pane("lock-screen", "Lock Screen", "LockScreen.appex", "com.apple.Lock-Screen-Settings.extension"),
    pane("privacy-security", "Privacy & Security", "SecurityPrivacyExtension.appex", "com.apple.settings.PrivacySecurity.extension"),
    pane("touch-id", "Touch ID & Password", "Touch ID & Password.appex", "com.apple.Touch-ID-Settings.extension"),
    pane("users-groups", "Users & Groups", "UsersGroups.appex", "com.apple.Users-Groups-Settings.extension"),
    pane("internet-accounts", "Internet Accounts", "InternetAccountsSettingsExtension.appex", "com.apple.Internet-Accounts-Settings.extension"),
    pane("game-center", "Game Center", "GameCenterMacOSSettingsExtension.appex", "com.apple.Game-Center-Settings.extension"),
    pane("game-controllers", "Game Controllers", "GameControllerMacSettings.appex", "com.apple.Game-Controller-Settings.extension"),
    pane("wallet", "Wallet & Apple Pay", "WalletSettingsExtension.appex", "com.apple.WalletSettingsExtension"),
    pane("keyboard", "Keyboard", "KeyboardSettings.appex", "com.apple.Keyboard-Settings.extension"),
    pane("mouse", "Mouse", "MouseExtension.appex", "com.apple.Mouse-Settings.extension"),
    pane("trackpad", "Trackpad", "TrackpadExtension.appex", "com.apple.Trackpad-Settings.extension"),
    pane("printers-scanners", "Printers & Scanners", "PrinterScannerSettings.appex", "com.apple.Print-Scan-Settings.extension"),
];

impl Pane {
    fn bundle_path(&self) -> String {
        format!("{EXTENSIONS_DIR}/{}", self.bundle)
    }

    fn icon(&self) -> String {
        match self.icon_type {
            Some(uti) => format!("{ICON_TYPE_PREFIX}{uti}"),
            None => self.bundle_path(),
        }
    }
}

pub struct SystemSettingsPlugin {
    /// The panes installed on this Mac, sorted by title.
    panes: Vec<&'static Pane>,
}

impl Default for SystemSettingsPlugin {
    fn default() -> Self {
        let mut panes: Vec<&Pane> = PANES
            .iter()
            .filter(|p| Path::new(&p.bundle_path()).exists())
            .collect();
        panes.sort_by_key(|p| p.title.to_lowercase());
        Self { panes }
    }
}

impl SystemSettingsPlugin {
    fn pane(&self, key: &str) -> Option<&Pane> {
        self.panes.iter().copied().find(|p| p.key == key)
    }
}

impl Plugin for SystemSettingsPlugin {
    fn id(&self) -> &'static str {
        ID
    }

    fn title(&self) -> &'static str {
        "System Settings"
    }

    fn commands(&self, _app: &AppHandle) -> Vec<Command> {
        self.panes
            .iter()
            .map(|p| Command {
                id: command_id(ID, p.key),
                title: p.title.to_owned(),
                subtitle: "System Settings",
                icon: p.icon(),
                file: None,
                actions: Vec::new(),
                shortcut: None,
                running: false,
                card: None,
            })
            .collect()
    }

    fn run(&self, _app: &AppHandle, key: &str) -> Result<(), String> {
        let pane = self
            .pane(key)
            .ok_or_else(|| format!("unknown System Settings pane {key:?}"))?;
        macos::open_url(&format!("x-apple.systempreferences:{}", pane.extension))
    }

    fn exists(&self, key: &str) -> bool {
        self.pane(key).is_some()
    }
}
