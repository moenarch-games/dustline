//! Where the models come from: `assets/kits/` of this repository. Natively they are read where they
//! lie, in the browser as the archives that `scripts/build-web.sh` packs of them beside the page.

use crate::stage::{Field, Kit, Kits};
use render_engine_kits::texture::Encoding;

/// A kit the game is played with: its folder, and what names its contents (`export.ref.json`).
struct Models(
    &'static str,
    #[cfg_attr(not(target_arch = "wasm32"), expect(dead_code))] &'static str,
);

const MODELS: Models = Models(
    "wasteland-kit",
    include_str!("../../../assets/kits/wasteland-kit/export.ref.json"),
);
const FIELD: Models = Models(
    "wasteland-field",
    include_str!("../../../assets/kits/wasteland-field/export.ref.json"),
);

impl Models {
    /// The kit's files: in the directory `other` names, or in this repository.
    #[cfg(not(target_arch = "wasm32"))]
    fn files(&self, other: &str) -> Result<render_engine_kits::Dir, String> {
        let kits = concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets/kits");
        let folder = std::env::var_os(other).map_or_else(
            || std::path::Path::new(kits).join(self.0),
            std::path::PathBuf::from,
        );
        if folder.join("manifest.json").is_file() {
            Ok(render_engine_kits::Dir(folder))
        } else {
            Err(format!("no {} in {}", self.0, folder.display()))
        }
    }

    /// Asks for the kit's archive beside the page.
    #[cfg(target_arch = "wasm32")]
    fn ask(&self) -> Result<js_sys::Promise, String> {
        let window = web_sys::window().ok_or("no window")?;
        let named: serde_json::Value =
            serde_json::from_str(self.1).expect("the kit's name is JSON");
        // The hash in the address keeps a cached older kit away.
        let hash = named["sha256"].as_str().unwrap_or_default();
        let address = format!("{}.tar?{}", self.0, hash.get(..12).unwrap_or_default());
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
        crate::stage::untar(&bytes)
    }
}

/// Reads the kits from `$DUSTLINE_KIT` and `$DUSTLINE_FIELD`, or from this repository.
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
