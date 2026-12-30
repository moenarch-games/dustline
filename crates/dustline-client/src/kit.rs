//! Where the models come from: natively the directories `scripts/fetch-kit.sh` unpacks two releases
//! into, in the browser their archives beside the page. They are the ones that
//! `assets/wasteland-kit.pin.json` and `assets/wasteland-field.pin.json` name; anything else is
//! refused.

use crate::stage::{Field, Kit, Kits};
use render_engine_kits::texture::Encoding;
use sha2::{Digest, Sha256};

/// A release the game is played with: its name and its pin.
struct Release(&'static str, &'static str);

const MODELS: Release = Release(
    "wasteland-kit",
    include_str!("../../../assets/wasteland-kit.pin.json"),
);
const FIELD: Release = Release(
    "wasteland-field",
    include_str!("../../../assets/wasteland-field.pin.json"),
);

impl Release {
    /// A SHA-256 the pin names.
    fn pinned(&self, what: &str) -> String {
        let pin: serde_json::Value = serde_json::from_str(self.1).expect("the pin is JSON");
        pin[what].as_str().unwrap_or_default().to_owned()
    }

    fn check(&self, bytes: &[u8], what: &str) -> Result<(), String> {
        let hash: String = Sha256::digest(bytes)
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        if hash == self.pinned(what) {
            Ok(())
        } else {
            Err(format!(
                "{} has the {what} {hash}, not the pinned one",
                self.0
            ))
        }
    }

    /// The release's files: in the directory `other` names, or where the script puts them.
    #[cfg(not(target_arch = "wasm32"))]
    fn files(&self, other: &str) -> Result<render_engine_kits::Dir, String> {
        let other = std::env::var_os(other);
        let target = concat!(env!("CARGO_MANIFEST_DIR"), "/../../target");
        let folder = other.clone().map_or_else(
            || std::path::Path::new(target).join(self.0),
            std::path::PathBuf::from,
        );
        let manifest = std::fs::read(folder.join("manifest.json"));
        let manifest = manifest
            .map_err(|error| format!("no {} ({error}); scripts/fetch-kit.sh fetches it", self.0))?;
        if other.is_none() {
            self.check(&manifest, "manifestSha256")?;
        }
        Ok(render_engine_kits::Dir(folder))
    }

    /// Asks for the release's archive beside the page.
    #[cfg(target_arch = "wasm32")]
    fn ask(&self) -> Result<js_sys::Promise, String> {
        let window = web_sys::window().ok_or("no window")?;
        // The hash in the address keeps a cached older release away.
        let address = format!("{}.tar?{}", self.0, &self.pinned("sha256")[..12]);
        Ok(window.fetch_with_str(&address))
    }

    /// The files of the archive that was asked for.
    #[cfg(target_arch = "wasm32")]
    async fn files(
        &self,
        answer: js_sys::Promise,
    ) -> Result<std::collections::HashMap<String, Vec<u8>>, String> {
        use wasm_bindgen::{JsCast, JsValue};
        use wasm_bindgen_futures::JsFuture;
        let failed = |error: JsValue| format!("{} did not come: {error:?}", self.0);
        let answer = JsFuture::from(answer).await;
        let answer: web_sys::Response = answer.map_err(failed)?.dyn_into().map_err(failed)?;
        if !answer.ok() {
            return Err(format!("{} did not come: HTTP {}", self.0, answer.status()));
        }
        let body = JsFuture::from(answer.array_buffer().map_err(failed)?).await;
        let bytes = js_sys::Uint8Array::new(&body.map_err(failed)?).to_vec();
        self.check(&bytes, "sha256")?;
        crate::stage::untar(&bytes)
    }
}

/// Reads the kits from `$DUSTLINE_KIT` and `$DUSTLINE_FIELD`, or from `target`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read(encoding: Encoding) -> Result<Kits, String> {
    Ok(Kits {
        models: Kit::read(MODELS.files("DUSTLINE_KIT")?, encoding)?,
        field: Field::read(FIELD.files("DUSTLINE_FIELD")?, encoding)?,
    })
}

/// Fetches both kits, at once.
#[cfg(target_arch = "wasm32")]
pub async fn fetch(encoding: Encoding) -> Result<Kits, String> {
    // Both are on their way before the first is waited for.
    let (models, field) = (MODELS.ask()?, FIELD.ask()?);
    let models = Kit::read(MODELS.files(models).await?, encoding)?;
    let field = Field::read(FIELD.files(field).await?, encoding)?;
    Ok(Kits { models, field })
}
