//! Which kind of program someone is working in, for a setup of its own.

use crate::bar::Bar;
use crate::settings::Item;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Group {
    /// Everything that has no setup of its own.
    #[default]
    Other,
    Terminal,
    Remote,
    Browser,
}

const TERMINALS: &[&str] = &[
    "windowsterminal", "openconsole", "conhost", "cmd", "powershell", "pwsh", "mintty", "alacritty", "wezterm-gui",
    "hyper", "tabby", "warp", "putty", "kitty", "mobaxterm", "termius", "securecrt", "xshell",
];
const REMOTES: &[&str] = &[
    "winbox", "winbox64", "mstsc", "msrdc", "windows365", "vncviewer", "tvnviewer", "anydesk", "teamviewer", "rustdesk",
    "parsecd", "moonlight", "virtualboxvm", "vmware", "vmconnect",
];
const EDITORS: &[&str] = &["code", "cursor", "devenv", "idea64", "pycharm64", "sublime_text", "notepad++", "gvim"];
const BROWSERS: &[&str] = &[
    "msedge", "chrome", "firefox", "brave", "opera", "vivaldi", "arc", "zen", "librewolf", "waterfox", "chromium",
    "floorp", "thorium", "iexplore",
];
/// Parts of Windows that come up for a moment, on top of whatever someone is working in.
const PASSING: &[&str] = &[
    "", "bramble", "startmenuexperiencehost", "searchhost", "searchapp", "shellexperiencehost", "textinputhost", "lockapp",
    "screenclippinghost", "snippingtool", "consent",
];

/// Programs where every character counts. The name is that of the file, in lower case and
/// without ".exe".
pub fn is_verbatim(program: &str) -> bool {
    [TERMINALS, REMOTES, EDITORS].iter().any(|list| list.contains(&program))
}

impl Group {
    pub const ALL: [Group; 4] = [Group::Other, Group::Terminal, Group::Remote, Group::Browser];
    /// Those with a setup of their own.
    pub const SPECIAL: [Group; 3] = [Group::Terminal, Group::Remote, Group::Browser];

    /// None for things that do not count as a change of program.
    pub fn of(program: &str) -> Option<Group> {
        match () {
            _ if PASSING.contains(&program) => None,
            _ if TERMINALS.contains(&program) => Some(Group::Terminal),
            _ if REMOTES.contains(&program) => Some(Group::Remote),
            _ if BROWSERS.contains(&program) => Some(Group::Browser),
            _ => Some(Group::Other),
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Group::Other => "Everywhere",
            Group::Terminal => "Terminals",
            Group::Remote => "Remote",
            Group::Browser => "Browsers",
        }
    }

    /// Shown for a moment when the keyboard changes for it.
    pub fn greeting(self) -> &'static str {
        match self {
            Group::Other => "Usual setup",
            Group::Terminal => "Terminal setup",
            Group::Remote => "Remote setup",
            Group::Browser => "Browser setup",
        }
    }

    /// Its settings: for the F1 to F12 row, the trackpad and the action bar.
    pub fn items(self) -> Option<[Item; 3]> {
        match self {
            Group::Other => None,
            Group::Terminal => Some([Item::TerminalRow, Item::TerminalPad, Item::TerminalBar]),
            Group::Remote => Some([Item::RemoteRow, Item::RemotePad, Item::RemoteBar]),
            Group::Browser => Some([Item::BrowserRow, Item::BrowserPad, Item::BrowserBar]),
        }
    }

    /// The action bar to begin with. Whatever is also on the usual one is in the same place.
    pub fn bar(self) -> Bar {
        let left = match self {
            Group::Other => return Bar::default(),
            Group::Terminal => "select,copy,paste,clipboard,commands,find,zoom_out,zoom_in,new_tab,stop,screenshot,switch_app",
            Group::Remote => "select,copy,paste,clipboard,commands,cut,select_all,undo,redo,stop,screenshot,switch_app",
            Group::Browser => "select,copy,paste,clipboard,back,forward,reload,find,new_tab,close_tab,full_screen,switch_app",
        };
        Bar { left: Bar::read(left), ..Bar::default() }
    }

    /// Added to the names of its action bar in the settings file.
    pub fn suffix(self) -> &'static str {
        match self {
            Group::Other => "",
            Group::Terminal => "_terminal",
            Group::Remote => "_remote",
            Group::Browser => "_browser",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn programs_are_known_by_their_file() {
        assert_eq!(Group::of("windowsterminal"), Some(Group::Terminal));
        assert_eq!(Group::of("mstsc"), Some(Group::Remote));
        assert_eq!(Group::of("brave"), Some(Group::Browser));
        assert_eq!(Group::of("winword"), Some(Group::Other));
        assert_eq!(Group::of("searchhost"), None);
        assert_eq!(Group::of(""), None);
        assert!(is_verbatim("winbox64") && is_verbatim("code") && !is_verbatim("msedge") && !is_verbatim("winword"));
        let all: Vec<_> = [TERMINALS, REMOTES, EDITORS, BROWSERS, PASSING].concat();
        for (i, name) in all.iter().enumerate() {
            assert!(!all[..i].contains(name) && *name == name.to_lowercase(), "{name}");
        }
    }

    #[test]
    fn their_bars_are_complete_and_keep_things_in_place() {
        let usual = Bar::default();
        for g in Group::SPECIAL {
            let bar = g.bar();
            let mut mended = bar.clone();
            mended.mend();
            assert_eq!(mended, bar, "{g:?}");
            assert_eq!(bar.left.len(), usual.left.len(), "{g:?} names a button that does not exist");
            assert_eq!(bar.left[..4], usual.left[..4]);
            assert_eq!(bar.left.last(), usual.left.last());
            assert_ne!(bar, usual);
        }
        for g in [Group::Terminal, Group::Remote] {
            assert_eq!(g.bar().left[9], usual.left[9], "nobody should miss Stop");
        }
    }
}
