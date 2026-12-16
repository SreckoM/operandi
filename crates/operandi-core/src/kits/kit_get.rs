//! Renderer kits Operandi can fetch for the user (Get Arnold Kit… and
//! Get 3Delight Kit… in Preferences, Rendering page; `operandi.kit.get`):
//! which kits, where their releases are, and how a release's package is
//! picked and checked.
//!
//! Only the kit is fetched, never the renderer it connects: the Arnold
//! kit carries arnold-usd's plug-in, and Arnold itself comes from
//! Autodesk; the 3Delight kit carries HydraNSI, and 3Delight comes from
//! its maker. A kit's GitHub repository publishes one `.opkit` per
//! platform, named `<id>-<version>-<platform>.opkit` (what
//! `scripts/package-kit.sh` writes), and a [`SUMS_FILE`] listing each
//! package's SHA-256. The fetching itself is the app's (it has the
//! network); everything here is plain data, testable offline.
use crate::Result;

/// A kit Operandi offers to get.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GettableKit {
    /// Its kit id (`arnold`).
    pub id: &'static str,
    /// What the button names (`Get Arnold Kit…`).
    pub label: &'static str,
    /// The GitHub repository whose releases carry it (`owner/name`).
    pub repo: &'static str,
    /// What the user installs separately for it to work.
    pub needs: &'static str,
}

/// Every kit Operandi can get, in the order Preferences shows them
/// (sorted by id). A new renderer kit is one more entry.
pub const GETTABLE: &[GettableKit] = &[
    GettableKit {
        id: "arnold",
        label: "Arnold",
        repo: "operandi3d/operandi-kit-arnold",
        needs: "Arnold itself, from Arnold's download site",
    },
    // Kit ids start with a letter, so 3Delight's is `delight`.
    GettableKit {
        id: "delight",
        label: "3Delight",
        repo: "operandi3d/operandi-kit-3delight",
        needs: "3Delight itself, a free download from its maker",
    },
];

/// The checksum list each release carries.
pub const SUMS_FILE: &str = "SHA256SUMS.txt";

/// The gettable kit with id `id`.
pub fn gettable(id: &str) -> Option<&'static GettableKit> {
    GETTABLE.iter().find(|k| k.id == id)
}

/// GitHub's public list of `repo`'s releases, newest first.
pub fn releases_url(repo: &str) -> String {
    format!("https://api.github.com/repos/{repo}/releases")
}

/// The package a release offers for one platform.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pick {
    /// The release's tag (`v0.1.0`).
    pub tag: String,
    /// The package's file name (`arnold-0.1.0-macos-aarch64.opkit`).
    pub file: String,
    pub url: String,
    /// Where the release's [`SUMS_FILE`] is.
    pub sums_url: String,
}

#[derive(serde::Deserialize)]
struct Release {
    tag_name: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
    #[serde(default)]
    assets: Vec<Asset>,
}

#[derive(serde::Deserialize)]
struct Asset {
    name: String,
    browser_download_url: String,
}

/// The newest release of `kit` with a package for `platform`
/// (`macos-aarch64`), from GitHub's release list `json`. The errors say
/// plainly what's missing: no release yet, or none for this computer.
pub fn pick(json: &str, kit: &GettableKit, platform: &str) -> Result<Pick> {
    let releases: Vec<Release> = serde_json::from_str(json)
        .map_err(|e| format!("GitHub's release list for {} isn't readable: {e}", kit.repo))?;
    let published: Vec<&Release> = releases
        .iter()
        .filter(|r| !r.draft && !r.prerelease)
        .collect();
    let Some(newest) = published.first() else {
        return Err(no_release(kit));
    };
    let prefix = format!("{}-", kit.id);
    let suffix = format!("-{platform}.opkit");
    for r in &published {
        let Some(package) = r
            .assets
            .iter()
            .find(|a| a.name.starts_with(&prefix) && a.name.ends_with(&suffix))
        else {
            continue;
        };
        let sums = r
            .assets
            .iter()
            .find(|a| a.name == SUMS_FILE)
            .ok_or(format!(
                "The {} kit's release {} has no {SUMS_FILE} to check the download with",
                kit.label, r.tag_name
            ))?;
        return Ok(Pick {
            tag: r.tag_name.clone(),
            file: package.name.clone(),
            url: package.browser_download_url.clone(),
            sums_url: sums.browser_download_url.clone(),
        });
    }
    Err(format!(
        "The {} kit has no download for this computer ({platform}) yet; its newest release is {}",
        kit.label, newest.tag_name
    ))
}

/// "No release yet", for an empty list or a repository GitHub doesn't
/// know (yet).
pub fn no_release(kit: &GettableKit) -> String {
    format!(
        "The {} kit has no release yet (github.com/{})",
        kit.label, kit.repo
    )
}

/// Check `bytes` against `file`'s line in a `shasum -a 256` list.
pub fn check_sum(bytes: &[u8], sums: &str, file: &str) -> Result<()> {
    let want = sums
        .lines()
        .filter_map(|l| l.split_once(char::is_whitespace))
        .find(|(_, name)| name.trim().trim_start_matches('*') == file)
        .map(|(hash, _)| hash.to_ascii_lowercase())
        .ok_or(format!("{SUMS_FILE} doesn't list {file}"))?;
    let got = sha256_hex(bytes);
    if got == want {
        Ok(())
    } else {
        Err(format!(
            "{file} didn't download correctly (its checksum doesn't match); try again"
        ))
    }
}

pub use operandi_files::digest::sha256_hex;

#[cfg(test)]
mod tests {
    use super::*;

    /// Each gettable kit has a usable kit id (3Delight's can't be
    /// `3delight`), and the list stays sorted by id.
    #[test]
    fn gettable_kits_have_kit_ids_in_order() {
        for kit in GETTABLE {
            crate::kit_manifest::check_id(kit.id).unwrap();
        }
        let ids: Vec<&str> = GETTABLE.iter().map(|k| k.id).collect();
        let mut sorted = ids.clone();
        sorted.sort_unstable();
        assert_eq!(ids, sorted);
        assert_eq!(gettable("delight").unwrap().label, "3Delight");
    }

    #[test]
    fn sha256_matches_the_standard_vectors() {
        assert_eq!(
            sha256_hex(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        assert_eq!(
            sha256_hex(b"abcdbcdecdefdefgefghfghighijhijkijkljklmklmnlmnomnopnopq"),
            "248d6a61d20638b8e5c026930c3e6039a33ce45964ff2167f6ecedd419db06c1"
        );
        // A million a's: many blocks.
        assert_eq!(
            sha256_hex(&vec![b'a'; 1_000_000]),
            "cdc76e5c9914fb9281a1c7e284d73e67f1809a48a497200e046d39ccc7112cd0"
        );
    }
}
