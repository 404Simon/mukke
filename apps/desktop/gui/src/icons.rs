use std::sync::LazyLock;

use icondata_core::Icon as IconData;
use rune::text::icon::OwnedIcon;
use rune::{El, icon};

macro_rules! icons {
    ($($name:ident => $data:ident),* $(,)?) => {
        #[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
        pub enum Icon { $($name),* }

        static OUTLINES: LazyLock<Vec<OwnedIcon>> = LazyLock::new(|| {
            vec![$(outline(stringify!($name), icondata_lu::$data, "none")),*]
        });

        static FILLED: LazyLock<Vec<OwnedIcon>> = LazyLock::new(|| {
            vec![$(outline(concat!(stringify!($name), "-filled"), icondata_lu::$data, "currentColor")),*]
        });
    };
}

icons! {
    Albums => LuDisc3,
    ArrowDown => LuArrowDown,
    ArrowLeft => LuArrowLeft,
    ArrowUp => LuArrowUp,
    Artist => LuUserRound,
    AudioLines => LuAudioLines,
    BeatMap => LuWaypoints,
    Check => LuCheck,
    ChevronDown => LuChevronDown,
    ChevronLeft => LuChevronLeft,
    ChevronRight => LuChevronRight,
    CircleCheck => LuCircleCheck,
    CirclePlus => LuCirclePlus,
    Close => LuX,
    Command => LuCommand,
    Copy => LuCopy,
    Discover => LuCompass,
    Download => LuDownload,
    Downloaded => LuCircleCheckBig,
    External => LuExternalLink,
    Eye => LuEye,
    EyeOff => LuEyeOff,
    Headphones => LuHeadphones,
    Heart => LuHeart,
    History => LuHistory,
    Home => LuHouse,
    Infinity => LuInfinity,
    Key => LuKeyRound,
    Laptop => LuLaptop,
    Library => LuLibrary,
    ListEnd => LuListEnd,
    ListMusic => LuListMusic,
    ListStart => LuListStart,
    LogOut => LuLogOut,
    Maximize => LuMaximize2,
    Mic => LuMicVocal,
    Monitor => LuMonitor,
    Moon => LuMoon,
    More => LuEllipsis,
    Music => LuMusic2,
    PanelLeft => LuPanelLeft,
    Pause => LuPause,
    Phone => LuSmartphone,
    Play => LuPlay,
    Plus => LuPlus,
    Radio => LuRadio,
    Refresh => LuRefreshCw,
    Repeat => LuRepeat,
    RepeatOne => LuRepeat1,
    Retry => LuRotateCcw,
    Scan => LuScanLine,
    Search => LuSearch,
    SearchEmpty => LuSearchX,
    Settings => LuSettings,
    Shield => LuShieldCheck,
    Shuffle => LuShuffle,
    SkipBack => LuSkipBack,
    SkipForward => LuSkipForward,
    Speaker => LuMonitorSpeaker,
    Spinner => LuLoaderCircle,
    Sun => LuSun,
    Trash => LuTrash2,
    Upload => LuUpload,
    Users => LuUsers,
    VolumeHigh => LuVolume2,
    VolumeLow => LuVolume1,
    VolumeOff => LuVolumeX,
}

fn outline(name: &'static str, data: IconData, fill: &str) -> OwnedIcon {
    let body = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="{fill}" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round">{}</svg>"#,
        data.data
    );
    OwnedIcon::svg(name, body)
}

#[expect(clippy::indexing_slicing, reason = "every icon has a drawing")]
impl Icon {
    pub fn draw(self, size: f32) -> El {
        icon(OUTLINES[self as usize].clone(), size)
    }

    pub fn filled(self, size: f32) -> El {
        icon(FILLED[self as usize].clone(), size)
    }
}
