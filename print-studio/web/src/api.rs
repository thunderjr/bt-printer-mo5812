use gloo_net::http::{Request, Response};
use ps_api::*;
use serde::{de::DeserializeOwned, Serialize};

async fn decode<T: DeserializeOwned>(r: Response) -> Result<T, String> {
    if r.ok() { return r.json::<T>().await.map_err(|e| e.to_string()); }
    let st = r.status();
    match r.json::<ApiError>().await { Ok(e) => Err(e.error), Err(_) => Err(format!("HTTP {st}")) }
}

pub async fn get<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    decode(Request::get(path).send().await.map_err(|e| e.to_string())?).await
}
pub async fn post<B: Serialize, T: DeserializeOwned>(path: &str, body: &B) -> Result<T, String> {
    decode(Request::post(path).json(body).map_err(|e| e.to_string())?.send().await.map_err(|e| e.to_string())?).await
}
pub async fn put<B: Serialize, T: DeserializeOwned>(path: &str, body: &B) -> Result<T, String> {
    decode(Request::put(path).json(body).map_err(|e| e.to_string())?.send().await.map_err(|e| e.to_string())?).await
}
pub async fn post_empty<T: DeserializeOwned>(path: &str) -> Result<T, String> {
    decode(Request::post(path).send().await.map_err(|e| e.to_string())?).await
}
pub async fn upload(file: web_sys::File) -> Result<UploadInfo, String> {
    let fd = web_sys::FormData::new().map_err(|_| "FormData")?;
    fd.append_with_blob_and_filename("file", &file, &file.name()).map_err(|_| "append")?;
    decode(Request::post("/api/uploads").body(fd).map_err(|e| e.to_string())?.send().await.map_err(|e| e.to_string())?).await
}
