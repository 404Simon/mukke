use std::path::{Path, PathBuf};
use std::process::Command;
use std::{env, fs};

use sha2::{Digest, Sha256};

const REVISION: &str = "ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9";
const FONTS: [(&str, &str, &str); 2] = [
    (
        "figtree.ttf",
        "ofl/figtree/Figtree%5Bwght%5D.ttf",
        "26ad3db9b31ff7dde67a91ff515d022d2f495cd506590699cf264f0bfe6fb714",
    ),
    (
        "sofia.ttf",
        "ofl/sofiasansextracondensed/SofiaSansExtraCondensed%5Bwght%5D.ttf",
        "69b42c883ad334def49b044fffa5391358f6b1a668259f18fdcdc0bfe854fc45",
    ),
];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-env-changed=MUKKE_FONTS");
    let output = PathBuf::from(env::var_os("OUT_DIR").expect("cargo sets OUT_DIR"));
    let provided = env::var_os("MUKKE_FONTS").map(PathBuf::from);
    for (name, path, hash) in FONTS {
        let target = output.join(name);
        if is_intact(&target, hash) {
            continue;
        }
        match &provided {
            Some(folder) => {
                fs::copy(folder.join(name), &target).expect("MUKKE_FONTS holds the fonts");
            }
            None => download(path, &target),
        }
        assert!(is_intact(&target, hash), "{name} has the wrong checksum");
    }
}

fn is_intact(path: &Path, hash: &str) -> bool {
    fs::read(path).is_ok_and(|bytes| format!("{:x}", Sha256::digest(bytes)) == hash)
}

fn download(path: &str, target: &Path) {
    let url = format!("https://raw.githubusercontent.com/google/fonts/{REVISION}/{path}");
    let status = Command::new("curl")
        .args([
            "--fail",
            "--silent",
            "--show-error",
            "--location",
            "--output",
        ])
        .arg(target)
        .arg(url)
        .status()
        .expect("curl is installed");
    assert!(status.success(), "could not download {path}");
}
