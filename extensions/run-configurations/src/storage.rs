use crate::profiles::{Store, parse_store};
use std::{fs, io::{self, Write}, path::Path};

// Both paths are inside the extension's WASI-preopened work directory.
const PATH: &str = "run-configurations.json";
const TEMP: &str = "run-configurations.json.tmp";

pub fn load() -> Result<Store, String> {
    match fs::read_to_string(PATH) {
        Ok(json) => parse_store(&json),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(Store::default()),
        Err(e) => Err(format!("Read {PATH}: {e}")),
    }
}

pub fn save(store: &Store) -> Result<(), String> {
    store.validate()?;
    let json = serde_json::to_vec_pretty(store).map_err(|e| e.to_string())?;
    // Never delete the previous file to make a failed replacement work.
    // A replacement failure is reported; the previous configuration survives.
    let result = (|| -> io::Result<()> {
        let mut temp = fs::File::create(TEMP)?;
        temp.write_all(&json)?;
        temp.flush()?;
        drop(temp);
        fs::rename(Path::new(TEMP), Path::new(PATH))
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(TEMP);
        return Err(format!("Save {PATH}: {e}"));
    }
    Ok(())
}
