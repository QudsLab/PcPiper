// PcPiper, Copyright (C) 2026 QudsLab. GPL-3.0-only with the added terms in NOTICE.md.
//! What kind of program an app is, so a long list can be looked through: what is opened every day, games, work, parts of
//! the system, and everything that only few people ever choose.
use crate::{scene::*, wall::Some1};

pub const DAILY: u8 = 0; pub const GAME: u8 = 1; pub const WORK: u8 = 2; pub const SYSTEM: u8 = 3; pub const ADVANCED: u8 = 4;
const NAMES: [&str; 7] = ["Daily", "Games", "Work", "System", "Advanced", "All", "Selected"];
pub const ALL: usize = 5; const CHOSEN: usize = 6;

/// Folders where games are.
const GAMES: [&str; 13] = ["/steamapps/common/", "/epic games/", "/games/", "/xboxgames/", "/gog galaxy/", "/gog games/", "/riot games/", "/ea games/", "/ubisoft/", "/battle.net/", "/hoyoplay/", "/steam/", "/minecraft"];
/// Folders of the system and of drivers.
const SYSTEMS: [&str; 18] = [":/windows/", "/windowsapps/microsoftwindows.", "/nvidia corporation/", "/amd/", "/intel/", "/realtek/", "/windows defender", "/program files/wsl/", "/common files/microsoft shared/", "/microsoft/edgeupdate/", "/microsoft/edgewebview/", "/system/library/", "/usr/libexec/", "/usr/lib/", "/usr/sbin/", "/sbin/", "/usr/bin/x", "/system/applications/utilities/"];
/// Folders of what was built, unpacked for a moment, or belongs inside another program.
const INNER: [&str; 15] = ["/target/debug/", "/target/release/", "/node_modules/", "/appdata/local/temp/", "/tmp/", "/usr/bin/", "/mingw64/", "/.cargo/", "/.rustup/", "/extcap/", "/cli-plugins/", "/app/resources/", "/scripts/", "/plugins/", "/toolchains/"];
/// Programs that come with another one and that nobody starts.
const HELPERS: [&str; 19] = ["update", "crash", "helper", "unins", "setup", "install", "service", "svc", "daemon", "watchdog", "broker", "handler", "agent", "nativehost", "native-host", "webhelper", "overlay", "squirrel", "openvpnserv"];
const FOR_WORK: [&str; 58] = ["visual studio", "word", "excel", "powerpoint", "onenote", "outlook", "microsoft teams", "slack", "zoom", "notion", "obsidian", "figma", "photoshop", "illustrator", "adobe", "acrobat", "premiere", "after effects", "blender", "kicad", "prusa", "cura", "autocad", "fusion", "freecad", "libreoffice", "github desktop", "claude", "chatgpt", "codex", "cursor", "postman", "onedrive", "dropbox", "google drive", "obs studio", "davinci", "gimp", "inkscape", "thunderbird", "mail", "jetbrains", "intellij", "pycharm", "webstorm", "android studio", "sublime", "notepad++", "affinity", "canva", "linear", "trello", "evernote", "webex", "anydesk", "teamviewer", "vector", "audacity"];
const FOR_FEW: [&str; 31] = ["powershell", "terminal", "command", "python", "node.js", "java", "docker", "git", "wireshark", "vpn", "openvpn", "wireguard", "wiresock", "proxifier", "proxifyre", "openssh", "putty", "winscp", "filezilla", "virtualbox", "vmware", "hyper-v", "curl", "debug", "kubectl", "server", "sdk", "driver", "tunnl", "cloudflare warp", "msys"];

fn stem(path: &str) -> &str { let f = path.rsplit(['\\', '/']).next().unwrap_or(path); f.strip_suffix(".exe").or_else(|| f.strip_suffix(".EXE")).unwrap_or(f) }
/// A word of its own, not a part of another one: "word" is not in "password".
fn has(text: &str, word: &str) -> bool { text.match_indices(word).any(|(i, _)| { let side = |c: Option<char>| c.is_none_or(|c| !c.is_alphanumeric()); side(text[..i].chars().next_back()) && (side(text[i + word.len()..].chars().next()) || word.len() > 5) }) }
/// `known`: it is installed, or was put into the list by the person. `kind` is what the system says.
pub fn of(title: &str, path: &str, known: bool, kind: &str) -> u8 {
    let p = path.to_lowercase().replace('\\', "/"); let name = title.to_lowercase(); let file = stem(&p); let any = |l: &[&str], t: &str| l.iter().any(|w| t.contains(w));
    match kind { "game" => return GAME, "browser" => return DAILY, _ => {} }
    if any(&SYSTEMS, &p) { return SYSTEM; }
    if !known && (any(&INNER, &p) || any(&HELPERS, file) || any(&HELPERS, &name)) { return ADVANCED; }
    if any(&GAMES, &p) { return GAME; } if FOR_FEW.iter().any(|w| has(&name, w)) { return ADVANCED; }
    if file == "code" || FOR_WORK.iter().any(|w| has(&name, w)) { return WORK; }
    // Without a name of its own, only that of its file in small letters, it was not made to be seen.
    if !known && (name.is_empty() || title == name && name == file || name == format!("{file}.exe")) { ADVANCED } else { DAILY }
}
/// Whether its pictures a second say something: games, players of films, browsers and the like, and whatever fills the whole screen.
pub fn plays(title: &str, path: &str, full: bool) -> bool { let sort = of(title, path, true, ""); sort == GAME || sort == DAILY || full && sort != SYSTEM }
#[test]
fn knows_what_plays() {
    assert!(plays("It Takes Two", r"D:\SteamLibrary\steamapps\common\ItTakesTwo\ItTakesTwo.exe", false) && plays("VLC media player", r"C:\Program Files\VideoLAN\VLC\vlc.exe", false) && plays("Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", false));
    assert!(!plays("Windows Explorer", r"C:\Windows\explorer.exe", true) && !plays("Visual Studio Code", r"C:\Programs\Code.exe", false));
}
/// Several files of one name are one app for the person: the main one keeps its place, the others go to what only few need and say which file they are.
pub fn tidy(l: &mut Vec<Some1>) {
    // This program itself is nothing to choose.
    l.retain(|a| { let f = stem(&a.path).to_lowercase(); !(a.title == "PcPiper" || f.starts_with("pcpiper-native") || f.starts_with("pcpiper_native")) });
    let mut first: std::collections::HashMap<String, usize> = Default::default();
    let better = |a: &Some1, b: &Some1| (a.sort == ADVANCED, !a.known, a.idle, a.path.len()) < (b.sort == ADVANCED, !b.known, b.idle, b.path.len());
    let twice: Vec<usize> = (0..l.len()).filter_map(|i| { let key = l[i].title.to_lowercase(); match first.get(&key).copied() { None => { first.insert(key, i); None } Some(o) => if better(&l[i], &l[o]) { first.insert(key, i); Some(o) } else { Some(i) } } }).collect();
    for i in twice { let a = &mut l[i]; if a.sort != SYSTEM { a.sort = ADVANCED; } let f = stem(&a.path).to_string(); if !f.is_empty() && !a.title.eq_ignore_ascii_case(&f) { a.title = format!("{} ({f})", a.title); } }
}
/// The kinds to choose from, with how many there are. Only what has something in it is offered. Gives back the one that counts now.
pub fn tabs(ui: &mut Ui, key: &str, bar: &mut R, l: &[Some1], chosen: usize, now: &mut usize) -> usize {
    let n = |i: usize| match i { ALL => l.len(), CHOSEN => chosen, i => l.iter().filter(|a| a.sort as usize == i).count() };
    let there: Vec<usize> = (0..NAMES.len()).filter(|i| n(*i) > 0).collect(); let shown = if there.contains(now) { *now } else { there.first().copied().unwrap_or(ALL) };
    let names: Vec<String> = there.iter().map(|i| format!("{}  {}", NAMES[*i], n(*i))).collect(); let short = Ui::pick_width(&names.iter().map(String::as_str).collect::<Vec<_>>()) > bar.w; let names: Vec<&str> = if short { there.iter().map(|i| NAMES[*i]).collect() } else { names.iter().map(String::as_str).collect() };
    if let Some(i) = ui.pick_l(key, bar, &names, there.iter().position(|i| *i == shown).unwrap_or(0)) { *now = there[i]; } shown
}
pub fn fits(a: &Some1, tab: usize, chosen: bool) -> bool { match tab { ALL => true, CHOSEN => chosen, t => a.sort as usize == t } }

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn puts_apps_where_they_belong() {
        for (title, path, known, kind, want) in [
            ("Google Chrome", r"C:\Program Files\Google\Chrome\Application\chrome.exe", true, "browser", DAILY), ("Discord", r"C:\Users\x\AppData\Local\Discord\app-1\Discord.exe", false, "", DAILY), ("VLC media player", r"C:\Program Files\VideoLAN\VLC\vlc.exe", true, "app", DAILY), ("WhatsApp", r"C:\Program Files\WindowsApps\5319275A.WhatsApp_1\WhatsApp.exe", false, "", DAILY),
            ("It Takes Two", r"D:\SteamLibrary\steamapps\common\ItTakesTwo\ItTakesTwo.exe", false, "", GAME), ("Steam", r"C:\Program Files (x86)\Steam\steam.exe", true, "app", GAME), ("HoYoPlay", r"D:\Games\HoYoPlay\launcher.exe", true, "app", GAME), ("Steam Client WebHelper", r"C:\Program Files (x86)\Steam\bin\steamwebhelper.exe", false, "", ADVANCED),
            ("Visual Studio Code", r"D:\VSCode\Code.exe", true, "app", WORK), ("Microsoft Word", r"C:\Program Files\Microsoft Office\root\Office16\WINWORD.EXE", false, "", WORK), ("KiCad EDA 10.0.7", r"C:\KiCad\bin\kicad.exe", true, "app", WORK),
            ("Windows Explorer", r"C:\Windows\explorer.exe", false, "", SYSTEM), ("NVIDIA Container", r"C:\Program Files\NVIDIA Corporation\NvContainer\nvcontainer.exe", false, "", SYSTEM), ("PowerShell 7", r"C:\Program Files\PowerShell\7\pwsh.exe", false, "", ADVANCED),
            ("grep", r"D:\Git\usr\bin\grep.exe", false, "", ADVANCED), ("x-0c7e73", r"D:\x\target\debug\deps\x-0c7e73.exe", false, "", ADVANCED), ("Git for Windows", r"C:\Program Files\Git\cmd\git.exe", true, "app", ADVANCED), ("Update", r"C:\Users\x\AppData\Local\GitHubDesktop\Update.exe", false, "", ADVANCED), ("OpenVPN GUI", r"C:\Program Files\OpenVPN\bin\openvpn-gui.exe", true, "app", ADVANCED),
            ("Password Safe", r"C:\Program Files\PWSafe\pwsafe.exe", true, "app", DAILY), ("Firefox", "/usr/lib/firefox/firefox", true, "browser", DAILY), ("bash", "/usr/bin/bash", false, "", ADVANCED), ("Files", "/usr/bin/nautilus", true, "app", DAILY),
        ] { assert_eq!(of(title, path, known, kind), want, "{title}"); }
    }
    #[test]
    fn one_app_stands_there_once() {
        let a = |title: &str, path: &str, known: bool, idle: bool| Some1 { app: path.to_lowercase(), title: title.into(), path: path.into(), known, idle, sort: DAILY, ..Default::default() };
        let mut l = vec![a("Proton", r"C:\P\service.exe", false, false), a("Proton", r"C:\P\Proton.exe", true, true), a("proton", r"C:\P\old\deep\p2.exe", false, true), a("PcPiper", r"C:\PcPiper\PcPiper.exe", false, false), a("Other", r"C:\o.exe", false, false)]; tidy(&mut l);
        assert_eq!(l.iter().map(|a| (a.title.as_str(), a.sort)).collect::<Vec<_>>(), [("Proton (service)", ADVANCED), ("Proton", DAILY), ("proton (p2)", ADVANCED), ("Other", DAILY)]);
    }
}
