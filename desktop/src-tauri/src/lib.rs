const KEYRING_SERVICE: &str = "com.mangorelayer.desktop";
const KEYRING_ACCOUNT: &str = "cloud_access_token";

fn keyring_entry() -> Result<keyring::Entry, String> {
    keyring::Entry::new(KEYRING_SERVICE, KEYRING_ACCOUNT).map_err(|error| error.to_string())
}

#[tauri::command]
fn store_access_token(token: String) -> Result<(), String> {
    if token.trim().is_empty() {
        return Err("access token must not be empty".to_owned());
    }
    keyring_entry()?
        .set_password(&token)
        .map_err(|error| error.to_string())
}

#[tauri::command]
fn load_access_token() -> Result<Option<String>, String> {
    match keyring_entry()?.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(error) => Err(error.to_string()),
    }
}

#[tauri::command]
fn clear_access_token() -> Result<(), String> {
    match keyring_entry()?.delete_credential() {
        Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
        Err(error) => Err(error.to_string()),
    }
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            store_access_token,
            load_access_token,
            clear_access_token
        ])
        .run(tauri::generate_context!())
        .expect("error while running Mango Relayer");
}
