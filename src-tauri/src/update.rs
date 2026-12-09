//! Checks GitHub for a newer Sleekmeeter release.

use crate::LockExt;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Emitter, Manager};

pub const REPO: &str = "minimalhandle/SleekMeeter";
/// Test versions for people who opted in (Settings → Updates → Also offer test versions).
/// Only copies with that setting look here, so nobody else is ever offered these.
pub const BETA_REPO: &str = "minimalhandle/SleekMeeter-beta";
pub const CURRENT: &str = env!("CARGO_PKG_VERSION");

#[derive(PartialEq, Eq, PartialOrd, Ord)]
enum Ident {
    Num(u64),
    Text(String),
}

/// Sort key for a version, so `a > b` means "a is newer". A release beats any pre-release of
/// the same number (0.22.0 > 0.22.0-beta.1), pre-releases compare part by part (beta.2 >
/// beta.1), and a local `-dev` build sits just below the version it was made from
/// (0.22.0-beta.1-dev < 0.22.0-beta.1), so the updater moves it on to the published one.
fn order(v: &str) -> (Vec<u64>, bool, Vec<Ident>, bool) {
    let v = v.trim().trim_start_matches(['v', 'V']);
    let (core, pre) = v.split_once('-').unwrap_or((v, ""));
    let dev = pre == "dev" || pre.ends_with("-dev");
    let rest = pre.strip_suffix("dev").unwrap_or(pre).trim_end_matches('-');
    let rest = if dev { rest } else { pre };
    let ids = rest
        .split('.')
        .filter(|p| !p.is_empty())
        .map(|p| p.parse().map(Ident::Num).unwrap_or_else(|_| Ident::Text(p.to_string())))
        .collect();
    (parts(core), pre.is_empty(), ids, !dev)
}

pub(crate) fn newer(a: &str, b: &str) -> bool {
    order(a) > order(b)
}

pub(crate) fn parts(v: &str) -> Vec<u64> {
    v.trim()
        .trim_start_matches(['v', 'V'])
        .split(['.', '-'])
        .map_while(|p| p.parse::<u64>().ok())
        .collect()
}

fn get_json(url: &str) -> Result<Value, String> {
    let body = ureq::get(url)
        .set(
            "User-Agent",
            concat!("Sleekmeeter/", env!("CARGO_PKG_VERSION")),
        )
        .set("Accept", "application/vnd.github+json")
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| match e {
            // GitHub allows 60 unsigned API calls an hour per internet connection, shared by
            // everything on it. Say so plainly instead of blaming the connection.
            ureq::Error::Status(403 | 429, ref r)
                if r.header("x-ratelimit-remaining") == Some("0") =>
            {
                rate_limited(r.header("x-ratelimit-reset"))
            }
            ureq::Error::Status(code, _) => {
                format!("GitHub answered with an error ({code}). Try again later.")
            }
            ureq::Error::Transport(_) => {
                "Couldn't reach GitHub. Check your internet connection and try again.".into()
            }
        })?
        .into_string()
        .map_err(|e| format!("Couldn't check for updates: {e}"))?;
    serde_json::from_str(&body).map_err(|e| format!("Couldn't read the update info: {e}"))
}

/// The message for GitHub's hourly limit. `reset` is the Unix time it lifts.
fn rate_limited(reset: Option<&str>) -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mins = reset
        .and_then(|r| r.trim().parse::<u64>().ok())
        .map(|r| r.saturating_sub(now).div_ceil(60).max(1));
    match mins {
        Some(1) => "GitHub's hourly limit for update checks on this internet connection is used up. Try again in a minute.".into(),
        Some(m) => format!("GitHub's hourly limit for update checks on this internet connection is used up. Try again in {m} minutes."),
        None => "GitHub's hourly limit for update checks on this internet connection is used up. Try again later.".into(),
    }
}

fn releases(repo: &str) -> Result<Vec<Value>, String> {
    let list = get_json(&format!(
        "https://api.github.com/repos/{repo}/releases?per_page=20"
    ))?;
    Ok(list.as_array().cloned().unwrap_or_default())
}

/// The newest published release. With `beta` (Settings → Updates → test versions), the main
/// repo's pre-releases and the beta repo's releases count too. GitHub's /releases/latest
/// can't make that choice, so we read the lists.
fn newest_release(beta: bool) -> Result<Value, String> {
    let (main, api) = match releases(REPO) {
        Ok(list) => (list, true),
        // GitHub's API failed (usually its hourly limit): read the plain release pages, which
        // that limit doesn't cover. If those fail too, report the API's reason.
        Err(e) => match web_releases(REPO, beta) {
            Ok(list) => {
                log_info!("Update check: {e} Used GitHub's release pages instead");
                (list, false)
            }
            Err(_) => return Err(e),
        },
    };
    // The beta repo may be empty or unreachable: then only the main releases count.
    let test = if !beta {
        Vec::new()
    } else if api {
        releases(BETA_REPO)
            .or_else(|_| web_releases(BETA_REPO, true))
            .unwrap_or_default()
    } else {
        web_releases(BETA_REPO, true).unwrap_or_default()
    };
    pick(main, test, beta).ok_or_else(|| "No releases published yet".to_string())
}

/* ---------------- without the API ---------------- */

fn web_get(url: &str) -> Result<ureq::Response, String> {
    ureq::get(url)
        .set(
            "User-Agent",
            concat!("Sleekmeeter/", env!("CARGO_PKG_VERSION")),
        )
        .timeout(Duration::from_secs(8))
        .call()
        .map_err(|e| e.to_string())
}

/// Releases read from github.com's pages instead of the API, in the API's shape.
/// The Atom feed has no pre-release flag, so without `all` only /releases/latest is used
/// (GitHub points it at the newest full release). The feed covers everything for opted-in copies.
fn web_releases(repo: &str, all: bool) -> Result<Vec<Value>, String> {
    let tags = if all {
        let feed = web_get(&format!("https://github.com/{repo}/releases.atom"))?
            .into_string()
            .map_err(|e| e.to_string())?;
        feed_tags(repo, &feed)
    } else {
        let resp = web_get(&format!("https://github.com/{repo}/releases/latest"))?;
        tag_from_url(repo, resp.get_url()).into_iter().collect()
    };
    Ok(tags.iter().map(|t| web_release(repo, t)).collect())
}

/// The tag in a `https://github.com/{repo}/releases/tag/{tag}` link.
fn tag_from_url(repo: &str, url: &str) -> Option<String> {
    let prefix = format!("https://github.com/{repo}/releases/tag/").to_lowercase();
    if !url.to_lowercase().starts_with(&prefix) {
        return None;
    }
    let tag = url[prefix.len()..].split(['?', '#', '/', '"']).next()?;
    (!tag.is_empty()).then(|| tag.to_string())
}

/// Every release tag linked from a releases.atom feed.
fn feed_tags(repo: &str, feed: &str) -> Vec<String> {
    let mut tags: Vec<String> = feed
        .split("href=\"")
        .skip(1)
        .filter_map(|s| tag_from_url(repo, s.split('"').next().unwrap_or("")))
        .collect();
    tags.dedup();
    tags
}

/// A release in the API's shape, with its files named the way scripts/package.ps1 names them.
/// The pages give no checksums, so these downloads aren't checked against one.
fn web_release(repo: &str, tag: &str) -> Value {
    let ver = tag.trim_start_matches(['v', 'V']);
    let assets: Vec<Value> = [
        format!("Sleekmeeter-{ver}-setup.exe"),
        format!("Sleekmeeter-{ver}.msi"),
        format!("Sleekmeeter-{ver}-portable.zip"),
    ]
    .into_iter()
    .map(|name| {
        json!({
            "browser_download_url": format!("https://github.com/{repo}/releases/download/{tag}/{name}"),
            "name": name,
        })
    })
    .collect();
    json!({
        "tag_name": tag,
        "prerelease": false,
        "draft": false,
        "html_url": format!("https://github.com/{repo}/releases/tag/{tag}"),
        "assets": assets,
    })
}

/// The newest of the releases this copy may take. On a tie the main repo's release wins.
fn pick(main: Vec<Value>, test: Vec<Value>, beta: bool) -> Option<Value> {
    test.into_iter()
        .chain(
            main.into_iter()
                .filter(|r| beta || !r["prerelease"].as_bool().unwrap_or(false)),
        )
        .filter(|r| !r["draft"].as_bool().unwrap_or(false))
        .max_by_key(|r| order(r["tag_name"].as_str().unwrap_or("")))
}

/// Release pages and downloads come only from Sleekmeeter's own repos.
fn ours(url: &str, tail: &str) -> bool {
    let url = url.to_lowercase();
    [REPO, BETA_REPO]
        .iter()
        .any(|r| url.starts_with(&format!("https://github.com/{r}/{tail}").to_lowercase()))
}

/// { current, latest, newer, url } for the newest published release.
pub fn latest(beta: bool) -> Result<Value, String> {
    let release = newest_release(beta)?;
    let tag = release["tag_name"].as_str().unwrap_or("");
    let latest = tag.trim_start_matches(['v', 'V']).to_string();
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let kind = InstallKind::detect(&exe);
    Ok(json!({
        "current": CURRENT,
        "latest": latest,
        "newer": !latest.is_empty() && newer(&latest, CURRENT),
        "url": release["html_url"],
        "canInstall": kind.asset(&release).is_some(),
        // The MSI, or a copy in a folder only administrators can change: Windows will ask.
        "asksPermission": kind.asks_permission(&exe),
    }))
}

/// Open a release page in the default browser. Only links into this repo are allowed.
pub fn open(url: &str) -> Result<(), String> {
    if !ours(url, "") {
        return Err("That link isn't a Sleekmeeter release".into());
    }
    crate::open_browser(url)
}

/* ---------------- installing the update ---------------- */

struct Asset {
    url: String,
    name: String,
    sha256: Option<String>,
}

fn asset(release: &Value, ends_with: &str) -> Option<Asset> {
    release["assets"].as_array()?.iter().find_map(|a| {
        let name = a["name"].as_str()?;
        let url = a["browser_download_url"].as_str()?;
        if !name.to_lowercase().ends_with(ends_with) || !ours(url, "releases/download/") {
            return None;
        }
        Some(Asset {
            url: url.to_string(),
            name: name.to_string(),
            sha256: a["digest"]
                .as_str()
                .and_then(|d| d.strip_prefix("sha256:"))
                .map(|d| d.to_lowercase()),
        })
    })
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum InstallKind {
    PerUser,
    Msi,
    Portable,
}

impl InstallKind {
    fn detect(exe: &Path) -> Self {
        if exe.with_file_name("uninstall.exe").is_file() {
            Self::PerUser
        } else if registered_msi(exe) {
            Self::Msi
        } else {
            Self::Portable
        }
    }

    fn asset(self, release: &Value) -> Option<Asset> {
        let suffix = match self {
            Self::PerUser => "-setup.exe",
            Self::Msi => ".msi",
            Self::Portable => "-portable.zip",
        };
        asset(release, suffix)
    }

    fn asks_permission(self, exe: &Path) -> bool {
        self == Self::Msi || exe.parent().is_some_and(|dir| !writable(dir))
    }
}

/// Tauri's MSI records the selected installation directory in Windows' uninstall registry.
/// Older bundles also wrote a named InstallDir value in their product key.
#[cfg(windows)]
fn registered_msi(exe: &Path) -> bool {
    use winreg::enums::{HKEY_LOCAL_MACHINE, KEY_READ, KEY_WOW64_32KEY, KEY_WOW64_64KEY};
    use winreg::RegKey;

    let machine = RegKey::predef(HKEY_LOCAL_MACHINE);
    [KEY_WOW64_64KEY, KEY_WOW64_32KEY].into_iter().any(|view| {
        let access = KEY_READ | view;
        let Ok(uninstall) = machine.open_subkey_with_flags(
            r"SOFTWARE\Microsoft\Windows\CurrentVersion\Uninstall",
            access,
        ) else {
            return false;
        };
        uninstall.enum_keys().filter_map(Result::ok).any(|name| {
            let Ok(entry) = uninstall.open_subkey_with_flags(&name, access) else {
                return false;
            };
            if entry.get_value::<u32, _>("WindowsInstaller").ok() != Some(1)
                || !entry
                    .get_value::<String, _>("DisplayName")
                    .is_ok_and(|name| name.eq_ignore_ascii_case("Sleekmeeter"))
                || !entry
                    .get_value::<String, _>("Publisher")
                    .is_ok_and(|name| name.eq_ignore_ascii_case("Sleekmeeter"))
            {
                return false;
            }
            let location = entry
                .get_value::<String, _>("InstallLocation")
                .ok()
                .filter(|dir| !dir.is_empty())
                .or_else(|| {
                    machine
                        .open_subkey_with_flags(r"SOFTWARE\Sleekmeeter\Sleekmeeter", access)
                        .ok()?
                        .get_value("InstallDir")
                        .ok()
                });
            location.is_some_and(|dir| msi_location_matches(exe, Path::new(&dir)))
        })
    })
}

#[cfg(not(windows))]
fn registered_msi(_exe: &Path) -> bool {
    false
}

#[cfg(any(windows, test))]
fn msi_location_matches(exe: &Path, dir: &Path) -> bool {
    dir.is_absolute()
        && std::fs::canonicalize(dir.join("Sleekmeeter.exe"))
            .is_ok_and(|registered| std::fs::canonicalize(exe).is_ok_and(|exe| exe == registered))
}

fn download(app: &AppHandle, a: &Asset, dest: &Path) -> Result<(), String> {
    let resp = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout_read(Duration::from_secs(30))
        .build()
        .get(&a.url)
        .set(
            "User-Agent",
            concat!("Sleekmeeter/", env!("CARGO_PKG_VERSION")),
        )
        .call()
        .map_err(|e| format!("Couldn't download the update: {e}"))?;
    let total: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let mut reader = resp.into_reader();
    let mut file =
        std::fs::File::create(dest).map_err(|e| format!("Couldn't save the update: {e}"))?;
    let mut hash = Sha256::new();
    let mut buf = vec![0u8; 64 * 1024];
    let (mut done, mut last) = (0u64, Instant::now());
    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("The download was interrupted: {e}"))?;
        if n == 0 {
            break;
        }
        hash.update(&buf[..n]);
        file.write_all(&buf[..n])
            .map_err(|e| format!("Couldn't save the update: {e}"))?;
        done += n as u64;
        if last.elapsed() > Duration::from_millis(200) {
            last = Instant::now();
            let pct = (done * 100).checked_div(total).unwrap_or(0);
            let _ = app.emit("update-progress", json!({ "percent": pct }));
        }
    }
    drop(file);
    let _ = app.emit("update-progress", json!({ "percent": 100 }));
    if let Some(want) = &a.sha256 {
        let got = format!("{:x}", hash.finalize());
        if &got != want {
            let _ = std::fs::remove_file(dest);
            return Err(
                "The downloaded update didn't match GitHub's checksum, so it wasn't installed"
                    .into(),
            );
        }
    }
    Ok(())
}

/// A PowerShell string literal.
fn ps(p: &Path) -> String {
    format!("'{}'", p.to_string_lossy().replace('\'', "''"))
}

fn msi_update_script(pid: u32, msi: &Path, exe: &Path) -> String {
    // The MSI's WiX MajorUpgrade runs RemoveExistingProducts inside the install transaction.
    // Keep that rollback available and let the unelevated script restart the app afterward.
    format!(
        "$msi = {}\n$exe = {}\n$oldProcess = {pid}\n",
        ps(msi),
        ps(exe)
    ) + r#"
function Show-UpdateNotice($message) {
    Add-Type -AssemblyName System.Windows.Forms
    [void][System.Windows.Forms.MessageBox]::Show($message, 'Sleekmeeter update')
}

Wait-Process -Id $oldProcess -Timeout 30 -ErrorAction SilentlyContinue
if (Get-Process -Id $oldProcess -ErrorAction SilentlyContinue) {
    Show-UpdateNotice 'Close Sleekmeeter and try the update again.'
    exit 1
}

$notice = $null
try {
    $installDir = Split-Path -LiteralPath $exe
    $arguments = '/i "' + $msi + '" /passive /norestart INSTALLDIR="' + $installDir + '"'
    $installer = Start-Process -FilePath "$env:SystemRoot\System32\msiexec.exe" -Verb RunAs -ArgumentList $arguments -Wait -PassThru -ErrorAction Stop
    if ($installer.ExitCode -eq 3010) {
        $notice = 'Restart Windows to finish updating Sleekmeeter.'
    } elseif ($installer.ExitCode -ne 0) {
        throw "Windows Installer returned code $($installer.ExitCode)."
    }
} catch {
    $notice = "Sleekmeeter couldn't install the update. $($_.Exception.Message)"
}

try {
    if (Test-Path -LiteralPath $exe -PathType Leaf) {
        Start-Process -FilePath $exe -ErrorAction Stop
    } elseif (-not $notice) {
        $notice = "The installer finished, but Sleekmeeter couldn't find its executable."
    }
} catch {
    $notice = "$notice Sleekmeeter couldn't restart. $($_.Exception.Message)".Trim()
}
if ($notice) { Show-UpdateNotice $notice }
"#
}

/// Start a hidden script that waits for this process to exit, swaps in the new version and
/// starts Sleekmeeter again.
fn run_after_exit(script: &str) -> Result<(), String> {
    let path: PathBuf = std::env::temp_dir().join("sleekmeeter-update.ps1");
    std::fs::write(&path, script).map_err(|e| format!("Couldn't prepare the update: {e}"))?;
    let mut cmd = std::process::Command::new("powershell");
    cmd.args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&path);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        // CREATE_NO_WINDOW alone: it still outlives this process. Adding DETACHED_PROCESS makes
        // PowerShell exit at once without running the script.
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("Couldn't start the update: {e}"))?;
    // The script waits for this process, so ending now means it failed. Stay open if so.
    let started = Instant::now();
    while started.elapsed() < Duration::from_millis(800) {
        if let Ok(Some(_)) = child.try_wait() {
            return Err("Couldn't start the update. Use the download page instead".to_string());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

static BUSY: AtomicBool = AtomicBool::new(false);

/// Download the newest version and set up its installation. On Ok the caller must exit the app:
/// a hidden script then installs the update and starts Sleekmeeter again.
pub fn install(app: &AppHandle) -> Result<(), String> {
    if BUSY.swap(true, Ordering::SeqCst) {
        return Err("An update is already downloading".into());
    }
    let result = install_inner(app);
    if result.is_err() {
        BUSY.store(false, Ordering::SeqCst);
    }
    result
}

fn install_inner(app: &AppHandle) -> Result<(), String> {
    let beta = crate::settings::flag(
        &app.state::<crate::Settings>().0.locked(),
        "betaUpdates",
    );
    let release = newest_release(beta)?;
    let tag = release["tag_name"].as_str().unwrap_or("");
    if !newer(tag, CURRENT) {
        return Err("You already have the newest version".into());
    }
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    let kind = InstallKind::detect(&exe);
    let elevate = kind.asks_permission(&exe);
    let a = kind
        .asset(&release)
        .ok_or("This release has no file for in-app updates. Use the download page instead")?;
    let dir = std::env::temp_dir().join("Sleekmeeter-update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| format!("Couldn't prepare the update: {e}"))?;
    let file = dir.join(&a.name);
    log_info!("Updating to {tag}: downloading {}", a.name);
    download(app, &a, &file)?;

    if elevate {
        log_info!("Sleekmeeter's folder needs administrator rights: the update will ask Windows");
    }
    let pid = std::process::id();
    let script = if kind == InstallKind::PerUser {
        // The per-user setup runs silently, replaces the files in place and keeps the settings
        // (they live in %APPDATA%). /UPDATE stops the old uninstaller from removing the
        // start-with-Windows entry and the shortcuts. In the user's own folder it needs no
        // Windows prompt; in a protected folder it asks for administrator rights.
        format!(
            "$setup = {setup}\n$exe = {exe}\n\
             try {{ Wait-Process -Id {pid} -Timeout 30 }} catch {{ }}\n\
             try {{ Start-Process $setup -ArgumentList '/S /UPDATE' -Wait{verb} }} catch {{ }}\n\
             Start-Process $exe\n",
            setup = ps(&file),
            exe = ps(&exe),
            verb = if elevate { " -Verb RunAs" } else { "" },
        )
    } else if kind == InstallKind::Msi {
        msi_update_script(pid, &file, &exe)
    } else {
        let swap = format!(
            "$zip = {zip}\n$exe = {exe}\n$tmp = {tmp}\n\
             try {{\n\
               Expand-Archive -LiteralPath $zip -DestinationPath $tmp -Force\n\
               $new = Join-Path $tmp 'Sleekmeeter.exe'\n\
               for ($i = 0; $i -lt 20; $i++) {{\n\
                 try {{ Copy-Item -LiteralPath $new -Destination $exe -Force -ErrorAction Stop; break }} catch {{ Start-Sleep -Milliseconds 500 }}\n\
               }}\n\
             }} catch {{ }}\n",
            zip = ps(&file),
            exe = ps(&exe),
            tmp = ps(&dir.join("unzipped")),
        );
        let wait = format!("try {{ Wait-Process -Id {pid} -Timeout 30 }} catch {{ }}\n");
        if elevate {
            // Only the copy runs as administrator; Sleekmeeter itself starts again as you.
            let inner = dir.join("swap.ps1");
            std::fs::write(&inner, swap)
                .map_err(|e| format!("Couldn't prepare the update: {e}"))?;
            format!(
                "$inner = {inner}\n$exe = {exe}\n{wait}\
                 try {{ Start-Process powershell -Verb RunAs -Wait -WindowStyle Hidden -ArgumentList ('-NoProfile -ExecutionPolicy Bypass -File \"' + $inner + '\"') }} catch {{ }}\n\
                 Start-Process $exe\n",
                inner = ps(&inner),
                exe = ps(&exe),
            )
        } else {
            format!("{wait}{swap}Start-Process $exe\n")
        }
    };
    run_after_exit(&script)
}

/// Can this process create files in `dir` without asking for administrator rights?
fn writable(dir: &Path) -> bool {
    let probe = dir.join(".sleekmeeter-update-test");
    let ok = std::fs::write(&probe, b"").is_ok();
    let _ = std::fs::remove_file(&probe);
    ok
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_protected_folder_is_not_writable() {
        let dir = std::env::temp_dir();
        assert!(writable(&dir));
        assert!(!dir.join(".sleekmeeter-update-test").exists());
        assert!(!writable(&dir.join("no such folder here")));
    }

    #[test]
    fn selects_updates_for_each_install_kind() {
        let release = |tag: &str, suffixes: &[&str]| {
            json!({ "assets": suffixes.iter().map(|suffix| {
                let name = format!("Sleekmeeter-{tag}{suffix}");
                json!({
                    "name": name,
                    "browser_download_url": format!("https://github.com/{REPO}/releases/download/v{tag}/{name}"),
                })
            }).collect::<Vec<_>>() })
        };
        let stable = release("0.23.0", &[".msi", "-setup.exe", "-portable.zip"]);
        let beta = release("0.23.0-beta.9", &["-setup.exe", "-portable.zip"]);
        for (kind, suffix) in [
            (InstallKind::Msi, ".msi"),
            (InstallKind::PerUser, "-setup.exe"),
            (InstallKind::Portable, "-portable.zip"),
        ] {
            assert!(kind.asset(&stable).unwrap().name.ends_with(suffix));
        }
        assert!(InstallKind::Msi.asset(&beta).is_none());
        assert!(InstallKind::Portable
            .asset(&beta)
            .unwrap()
            .name
            .ends_with("-portable.zip"));
    }

    #[test]
    fn portable_exe_under_program_files_does_not_match_another_install() {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("sleekmeeter-install-kind-{stamp}"));
        let installed = root.join("Program Files").join("Sleekmeeter");
        let portable = installed.join("Portable copy");
        std::fs::create_dir_all(&portable).unwrap();
        let installed_exe = installed.join("Sleekmeeter.exe");
        let portable_exe = portable.join("Sleekmeeter.exe");
        std::fs::write(&installed_exe, b"").unwrap();
        std::fs::write(&portable_exe, b"").unwrap();

        let installed_matches = msi_location_matches(&installed_exe, &installed);
        let portable_matches = msi_location_matches(&portable_exe, &installed);
        let portable_kind = InstallKind::detect(&portable_exe);
        std::fs::remove_dir_all(root).unwrap();

        assert!(installed_matches);
        assert!(!portable_matches);
        assert_eq!(portable_kind, InstallKind::Portable);
    }

    #[test]
    fn dev_builds_update_to_the_published_version() {
        assert!(newer("0.22.0", "0.22.0-beta.1-dev"));
        assert!(newer("0.22.0", "0.22.0-dev"));
        assert!(newer("0.22.0-beta.1", "0.22.0-beta.1-dev"));
        assert!(newer("v0.22.0-beta.2", "0.22.0-beta.1"));
        assert!(newer("0.22.0", "0.22.0-beta.1"));
        assert!(newer("0.22.1", "0.22.0"));
        assert!(!newer("0.22.0-beta.1-dev", "0.22.0-beta.1"));
        assert!(!newer("0.21.3", "0.22.0-beta.1-dev"));
        assert!(!newer("0.22.0", "0.22.0"));
        assert!(!newer("0.22.0-dev", "0.22.0-dev"));
    }

    #[test]
    fn only_opted_in_copies_see_test_versions() {
        let rel =
            |tag: &str, pre: bool| json!({ "tag_name": tag, "prerelease": pre, "draft": false });
        let main = || vec![rel("v0.15.3", false), rel("v0.15.5", true)];
        let test = vec![rel("v0.15.4", false)];
        assert_eq!(
            pick(main(), Vec::new(), false).unwrap()["tag_name"],
            "v0.15.3"
        );
        assert_eq!(
            pick(main(), test.clone(), true).unwrap()["tag_name"],
            "v0.15.5"
        );
        assert_eq!(
            pick(vec![rel("v0.15.3", false)], test, true).unwrap()["tag_name"],
            "v0.15.4"
        );
        assert!(ours(
            "https://github.com/minimalhandle/SleekMeeter-beta/releases/download/v0.15.4/x.exe",
            "releases/download/"
        ));
        assert!(!ours(
            "https://github.com/someone/else/releases/download/v1/x.exe",
            "releases/download/"
        ));
    }

    #[test]
    fn release_pages_stand_in_for_the_api() {
        let feed = r#"<feed><link rel="alternate" href="https://github.com/minimalhandle/SleekMeeter-beta/releases"/>
<entry><link rel="alternate" type="text/html" href="https://github.com/minimalhandle/SleekMeeter-beta/releases/tag/v0.17.1"/></entry>
<entry><link rel="alternate" type="text/html" href="https://github.com/minimalhandle/SleekMeeter-beta/releases/tag/v0.15.7"/></entry>
<entry><link href="https://github.com/someone/else/releases/tag/v9.9.9"/></entry></feed>"#;
        assert_eq!(feed_tags(BETA_REPO, feed), vec!["v0.17.1", "v0.15.7"]);
        assert_eq!(
            tag_from_url(
                REPO,
                "https://github.com/minimalhandle/SleekMeeter/releases/tag/v0.17.0"
            ),
            Some("v0.17.0".into())
        );
        // /releases/latest with no release stays on the list page.
        assert_eq!(
            tag_from_url(
                REPO,
                "https://github.com/minimalhandle/SleekMeeter/releases"
            ),
            None
        );
        let rel = web_release(BETA_REPO, "v0.17.1");
        let setup = asset(&rel, "-setup.exe").unwrap();
        assert_eq!(setup.name, "Sleekmeeter-0.17.1-setup.exe");
        assert!(setup
            .url
            .ends_with("/SleekMeeter-beta/releases/download/v0.17.1/Sleekmeeter-0.17.1-setup.exe"));
        assert!(setup.sha256.is_none());
        assert!(asset(&rel, ".msi").is_some() && asset(&rel, "-portable.zip").is_some());
        let main = vec![web_release(REPO, "v0.17.0")];
        assert_eq!(pick(main, vec![rel], true).unwrap()["tag_name"], "v0.17.1");
    }
}
