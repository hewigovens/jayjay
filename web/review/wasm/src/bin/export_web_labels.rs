use std::{env, error::Error, fs, path::PathBuf};

use jayjay_core::image_diff::ImageDiffMode;
use jayjay_i18n::Language;

fn main() -> Result<(), Box<dyn Error>> {
    let output = PathBuf::from(env::args().nth(1).ok_or("expected output directory")?);
    let labels = output.join("labels");
    fs::create_dir_all(&labels)?;
    fs::write(
        output.join("imageModes.json"),
        serde_json::to_vec(&ImageDiffMode::ALL.map(ImageDiffMode::id))?,
    )?;
    for tag in Language::all()
        .map(|language| language.tag)
        .chain(["en-XA"])
    {
        fs::write(
            labels.join(format!("{tag}.json")),
            jj_diff_web::ui_labels(tag),
        )?;
    }
    Ok(())
}
