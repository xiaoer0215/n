use crate::auth;
use base64::{engine::general_purpose::STANDARD, Engine};
use rsa::{pkcs8::DecodePublicKey, Oaep, RsaPublicKey};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::sync::Mutex;
use zeroize::{Zeroize, Zeroizing};

const UNAVAILABLE: &str = "credential_store_unavailable";
#[cfg(windows)]
pub(crate) fn scope_directory()->Result<std::path::PathBuf,String>{store::directory()}
static LOCK: Mutex<()> = Mutex::new(());

#[derive(Serialize, Deserialize)]
struct Entry { account: String, password: String }
impl Drop for Entry { fn drop(&mut self) { self.password.zeroize(); } }

fn service() -> String {
    format!("AI-Helper.login.{:x}", Sha256::digest(concat!(env!("AI_HELPER_BRAND_ID"), "\0", env!("AI_HELPER_BRAND_SITE_URL")).as_bytes()))
}

#[cfg(windows)]
pub(crate) mod store {
    use super::*;
    use std::{fs, io::Write, path::{Component, Path, PathBuf, Prefix}, ptr};
    use windows_sys::Win32::{Foundation::LocalFree, Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN,
    }};
    fn external(path: &Path) -> bool {
        matches!(path.components().next(), Some(Component::Prefix(p)) if matches!(p.kind(), Prefix::Disk(d) | Prefix::VerbatimDisk(d) if !d.eq_ignore_ascii_case(&b'C'))) && path.is_absolute()
    }
    pub(crate) fn directory() -> Result<PathBuf, String> {
        let local = dirs::data_local_dir().ok_or(UNAVAILABLE)?;
        let profile = dirs::home_dir().ok_or(UNAVAILABLE)?;
        let directory = if external(&local) { local.join("AI-Helper/credentials") } else {
            let drive = [Path::new("D:/"),Path::new("E:/")].into_iter().find(|p| p.is_dir()).ok_or(UNAVAILABLE)?;
            drive.join("AI-Helper-Private").join(format!("{:x}", Sha256::digest(profile.as_os_str().as_encoded_bytes())))
        };
        // Do not follow existing junctions that redirect the vault onto C:.
        let ancestor = directory.ancestors().find(|p| p.exists()).ok_or(UNAVAILABLE)?;
        if !external(&fs::canonicalize(ancestor).map_err(|_|UNAVAILABLE)?) { return Err(UNAVAILABLE.into()); }
        Ok(directory)
    }
    fn path(scope: &str) -> Result<PathBuf, String> {
        Ok(directory()?.join(format!("{}.dpapi",scope)))
    }
    fn crypt(bytes: &[u8], scope: &str, encrypt: bool) -> Result<Zeroizing<Vec<u8>>, String> {
        let input = CRYPT_INTEGER_BLOB { cbData: bytes.len().try_into().map_err(|_|UNAVAILABLE)?, pbData: bytes.as_ptr() as *mut u8 };
        let entropy = CRYPT_INTEGER_BLOB { cbData: scope.len().try_into().map_err(|_|UNAVAILABLE)?, pbData: scope.as_ptr() as *mut u8 };
        let mut output = CRYPT_INTEGER_BLOB {cbData:0,pbData:ptr::null_mut()};
        unsafe {
            let ok = if encrypt {
                CryptProtectData(&input, ptr::null(), &entropy, ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            } else {
                CryptUnprotectData(&input, ptr::null_mut(), &entropy, ptr::null(), ptr::null(), CRYPTPROTECT_UI_FORBIDDEN, &mut output)
            };
            if ok == 0 { return Err(UNAVAILABLE.into()); }
            let data = std::slice::from_raw_parts_mut(output.pbData,output.cbData as usize);
            let result = Zeroizing::new(data.to_vec());
            data.zeroize();
            LocalFree(output.pbData.cast());
            Ok(result)
        }
    }
    pub(crate) fn load(scope: &str) -> Result<Option<Zeroizing<Vec<u8>>>,String> {
        let path = path(scope)?;
        match fs::symlink_metadata(&path) {
            Err(e) if e.kind()==std::io::ErrorKind::NotFound => return Ok(None),
            Ok(m) if m.is_file() && !m.file_type().is_symlink() && m.len()<=2_000_000 => (),
            _ => return Err(UNAVAILABLE.into()),
        }
        crypt(&fs::read(path).map_err(|_|UNAVAILABLE)?, scope, false).map(Some)
    }
    pub(crate) fn save(scope: &str, data: Option<&[u8]>) -> Result<(),String> {
        let path = path(scope)?;
        if let Some(raw)=data {
            let sealed=crypt(raw,scope,true)?;
            let parent=path.parent().ok_or(UNAVAILABLE)?;
            fs::create_dir_all(parent).map_err(|_|UNAVAILABLE)?;
            let mut staging=tempfile::NamedTempFile::new_in(parent).map_err(|_|UNAVAILABLE)?;
            staging.write_all(&sealed).map_err(|_|UNAVAILABLE)?;
            staging.as_file().sync_all().map_err(|_|UNAVAILABLE)?;
            staging.persist(path).map_err(|_|UNAVAILABLE)?;
        } else if let Err(e)=fs::remove_file(path) {
            if e.kind()!=std::io::ErrorKind::NotFound { return Err(UNAVAILABLE.into()); }
        }
        Ok(())
    }
    #[test]
    fn dpapi_fixture_is_opaque_and_bound_to_scope() {
        let data=b"synthetic-test-only";
        let blob=crypt(data,"fixture-a",true).unwrap();
        assert!(!blob.windows(data.len()).any(|part|part==data));
        assert_eq!(crypt(&blob,"fixture-a",false).unwrap().as_slice(),data);
        assert!(crypt(&blob,"fixture-b",false).is_err());
        assert!(!external(Path::new("C:/fixture")));
    }
}

#[cfg(target_os="macos")]
pub(crate) mod store {
    use super::*;
    use security_framework::passwords::{delete_generic_password,get_generic_password,set_generic_password};
    pub(crate) fn load(scope: &str) -> Result<Option<Zeroizing<Vec<u8>>>,String> {
        match get_generic_password(scope,"accounts") {
            Ok(bytes)=>Ok(Some(Zeroizing::new(bytes))),
            Err(e) if e.code()==-25300=>Ok(None),
            Err(_)=>Err(UNAVAILABLE.into()),
        }
    }
    pub(crate) fn save(scope: &str, data:Option<&[u8]>)->Result<(),String>{
        match data {
            Some(bytes)=>set_generic_password(scope,"accounts",bytes).map_err(|_|UNAVAILABLE.into()),
            None=>match delete_generic_password(scope,"accounts") {
                Ok(())=>Ok(()),Err(e) if e.code()==-25300=>Ok(()),Err(_)=>Err(UNAVAILABLE.into())
            }
        }
    }
}

#[cfg(not(any(windows,target_os="macos")))]
pub(crate) mod store {
    use super::*;
    pub(crate) fn load(scope: &str) -> Result<Option<Zeroizing<Vec<u8>>>,String>{Err(UNAVAILABLE.into())}
    pub(crate) fn save(_: &str, _:Option<&[u8]>)->Result<(),String>{Err(UNAVAILABLE.into())}
}

fn entries()->Result<Vec<Entry>,String> {
    match store::load(&service())? { None=>Ok(vec![]),Some(raw)=>serde_json::from_slice(&raw).map_err(|_|UNAVAILABLE.into()) }
}
fn update(account:&str,password:Option<String>)->Result<(),String>{
    let _guard=LOCK.lock().map_err(|_|UNAVAILABLE)?;
    let mut list=entries()?;
    change(&mut list,account,password)?;
    if list.is_empty() {store::save(&service(),None)} else {
        let raw=Zeroizing::new(serde_json::to_vec(&list).map_err(|_|UNAVAILABLE)?);
        store::save(&service(),Some(&raw))
    }
}
fn change(list:&mut Vec<Entry>,account:&str,password:Option<String>)->Result<(),String>{
    list.retain(|e|e.account!=account);
    if let Some(password)=password {
        if list.len()>=50 {return Err(UNAVAILABLE.into());}
        list.insert(0,Entry{account:account.into(),password});
    }
    Ok(())
}

#[tauri::command]
pub async fn remembered_login_accounts()->Result<Vec<String>,String>{
    let _guard=LOCK.lock().map_err(|_|UNAVAILABLE)?;
    Ok(entries()?.iter().map(|e|e.account.clone()).collect())
}
#[tauri::command]
pub async fn forget_login_account(account:String)->Result<(),String>{update(account.trim(),None)}

#[tauri::command]
pub async fn remember_login_account(account:String,password:String,user_id:i64)->Result<(),String>{
    let account=account.trim();
    if account.is_empty()||account.len()>320||password.is_empty()||password.len()>4096{return Err(UNAVAILABLE.into());}
    let state=auth::get_auth_state().await;
    if !state.is_logged_in || state.user.as_ref().map(|u|u.id)!=Some(user_id){return Err(UNAVAILABLE.into());}
    update(account,Some(password))
}

#[tauri::command]
pub async fn login_remembered_account(account:String)->Result<auth::LoginResult,String>{
    let account=account.trim();
    let status=auth::get_site_status().await?;
    if !status.password_login_enabled {return Err("password_login_disabled".into());}
    let password={
        let _guard=LOCK.lock().map_err(|_|UNAVAILABLE)?;
        let mut entry=entries()?.into_iter().find(|e|e.account==account).ok_or(UNAVAILABLE)?;
        Zeroizing::new(std::mem::take(&mut entry.password))
    };
    let mut payload=auth::LoginPayload{username:account.into(),password:None,password_encrypted:None,encryption_key_id:None};
    if status.password_login_encryption_enabled {
        let key=auth::get_encryption_key().await?;
        if !key.enabled||key.kid.is_empty(){return Err("password_encryption_unavailable".into());}
        let rsa=if key.public_key.trim_start().starts_with("-----BEGIN") {
            RsaPublicKey::from_public_key_pem(key.public_key.trim()).map_err(|_|"password_encryption_unavailable")?
        }else{
            let der=STANDARD.decode(key.public_key.split_whitespace().collect::<String>()).map_err(|_|"password_encryption_unavailable")?;
            RsaPublicKey::from_public_key_der(&der).map_err(|_|"password_encryption_unavailable")?
        };
        let encrypted=rsa.encrypt(&mut rand::rngs::OsRng,Oaep::new::<Sha256>(),password.as_bytes()).map_err(|_|"password_encryption_unavailable")?;
        payload.password_encrypted=Some(STANDARD.encode(encrypted));
        payload.encryption_key_id=Some(key.kid);
    }else{payload.password=Some(password.to_string());}
    auth::login(payload).await
}

#[test]
fn saving_an_account_updates_only_its_password_and_forgetting_keeps_others(){
    let mut list=vec![];
    change(&mut list,"first",Some("fixture-one".into())).unwrap();
    change(&mut list,"second",Some("fixture-two".into())).unwrap();
    change(&mut list,"first",Some("updated".into())).unwrap();
    assert_eq!(list.len(),2);
    assert_eq!(list[0].account,"first");
    assert_eq!(list[0].password,"updated");
    change(&mut list,"first",None).unwrap();
    assert_eq!(list.len(),1);
    assert_eq!(list[0].password,"fixture-two");
}
