//! Which kind of work a program stands for. The person can change it for each program.

pub const CATEGORIES: [&str; 7] = ["coding", "design", "browsing", "communication", "meetings", "documents", "other"];

const KNOWN: [(&str, &[&str]); 6] = [
    ("coding", &[
        "code", "code - insiders", "cursor", "windsurf", "zed", "antigravity", "devenv", "idea64", "pycharm64", "webstorm64", "phpstorm64",
        "rider64", "clion64", "goland64", "rustrover64", "datagrip64", "studio64", "eclipse", "sublime_text", "notepad++", "nvim", "gvim",
        "windowsterminal", "powershell", "pwsh", "cmd", "conhost", "openconsole", "mintty", "wezterm-gui", "alacritty", "claude", "opencode",
        "githubdesktop", "gitkraken", "sourcetree", "postman", "insomnia", "dbeaver", "docker desktop", "unity", "unrealeditor", "godot",
    ]),
    ("design", &[
        "figma", "photoshop", "illustrator", "indesign", "adobe premiere pro", "afterfx", "adobe xd", "lightroom", "resolve", "capcut",
        "blender", "inkscape", "krita", "canva", "sketchup", "acad", "mspaint", "paintstudio.view", "coreldrw", "lunacy", "photo", "designer", "publisher",
    ]),
    ("browsing", &["chrome", "msedge", "firefox", "brave", "opera", "vivaldi", "arc", "iexplore", "chromium", "librewolf", "zen", "tor"]),
    ("communication", &[
        "outlook", "olk", "hxoutlook", "thunderbird", "slack", "discord", "telegram", "whatsapp", "whatsapp.root", "messenger", "signal", "skype", "viber", "mailspring",
    ]),
    ("meetings", &["zoom", "ms-teams", "teams", "webex", "ciscocollabhost", "webexmta", "atmgr", "g2mcomm", "gotomeeting", "bluejeans"]),
    ("documents", &[
        "winword", "excel", "powerpnt", "onenote", "onenoteim", "acrobat", "acrord32", "notepad", "wordpad", "soffice.bin", "soffice", "wps", "et", "wpp",
        "obsidian", "notion", "sumatrapdf", "foxitpdfreader", "foxitreader", "logseq", "typora", "evernote",
    ]),
];

/// `app` is the program's file name in small letters, without ".exe".
pub fn of(app: &str) -> &'static str {
    if app.starts_with("gimp") {
        return "design";
    }
    KNOWN.iter().find(|(_, apps)| apps.contains(&app)).map_or("other", |(category, _)| category)
}

/// Usually not for work. During a focus session the app asks about them, and only then.
const DISTRACTING: &[&str] = &[
    "steam", "steamwebhelper", "epicgameslauncher", "battle.net", "riotclientservices", "leagueclientux", "robloxplayerbeta", "minecraft",
    "discord", "telegram", "whatsapp", "whatsapp.root", "messenger", "instagram", "tiktok", "netflix", "primevideo", "disneyplus", "twitch",
];

pub fn distracting(app: &str) -> bool {
    DISTRACTING.contains(&app)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_programs_have_one_known_category() {
        let all: Vec<&str> = KNOWN.iter().flat_map(|(_, apps)| apps.iter().copied()).collect();
        for app in &all {
            assert_eq!(all.iter().filter(|a| a == &app).count(), 1, "{app} is listed twice");
            assert_eq!(*app, app.to_lowercase());
            assert!(CATEGORIES.contains(&of(app)));
        }
        assert_eq!((of("chrome"), of("gimp-2.10"), of("my-own-tool")), ("browsing", "design", "other"));
    }
}
