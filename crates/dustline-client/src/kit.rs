//! Where the wasteland kit comes from: natively the directory `scripts/fetch-kit.sh` unpacks it
//! into, in the browser the release's archive beside the page. Both are the one release
//! `assets/wasteland-kit.pin.json` names; anything else is refused.

use crate::stage::Kit;
use render_engine_kits::texture::Encoding;
use sha2::{Digest, Sha256};

const PIN: &str = include_str!("../../../assets/wasteland-kit.pin.json");

/// A SHA-256 the pin names.
fn pinned(what: &str) -> String {
    let pin: serde_json::Value = serde_json::from_str(PIN).expect("the pin is JSON");
    pin[what].as_str().unwrap_or_default().to_owned()
}

fn check(bytes: &[u8], what: &str) -> Result<(), String> {
    let hash: String = Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    if hash == pinned(what) {
        Ok(())
    } else {
        Err(format!(
            "the model kit has the {what} {hash}, not the pinned one"
        ))
    }
}

/// Reads the kit from `$DUSTLINE_KIT` or `target/wasteland-kit`.
#[cfg(not(target_arch = "wasm32"))]
pub fn read(encoding: Encoding) -> Result<Kit, String> {
    let folder = std::env::var_os("DUSTLINE_KIT").map_or_else(
        || concat!(env!("CARGO_MANIFEST_DIR"), "/../../target/wasteland-kit").into(),
        std::path::PathBuf::from,
    );
    let manifest = std::fs::read(folder.join("manifest.json"))
        .map_err(|error| format!("no model kit ({error}); scripts/fetch-kit.sh fetches it"))?;
    if std::env::var_os("DUSTLINE_KIT").is_none() {
        check(&manifest, "manifestSha256")?;
    }
    Kit::read(render_engine_kits::Dir(folder), encoding)
}

/// Fetches the kit's archive from beside the page.
#[cfg(target_arch = "wasm32")]
pub async fn fetch(encoding: Encoding) -> Result<Kit, String> {
    use wasm_bindgen::{JsCast, JsValue};
    use wasm_bindgen_futures::JsFuture;
    let failed = |error: JsValue| format!("the model kit did not come: {error:?}");
    let window = web_sys::window().ok_or("no window")?;
    // The hash in the address keeps a cached older release away.
    let address = format!("wasteland.kit.tar?{}", &pinned("sha256")[..12]);
    let answer = JsFuture::from(window.fetch_with_str(&address)).await;
    let answer: web_sys::Response = answer.map_err(failed)?.dyn_into().map_err(failed)?;
    if !answer.ok() {
        return Err(format!(
            "the model kit did not come: HTTP {}",
            answer.status()
        ));
    }
    let body = JsFuture::from(answer.array_buffer().map_err(failed)?).await;
    let bytes = js_sys::Uint8Array::new(&body.map_err(failed)?).to_vec();
    check(&bytes, "sha256")?;
    Kit::read(crate::stage::untar(&bytes)?, encoding)
}
