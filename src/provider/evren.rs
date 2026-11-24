use crate::{
    config::Config,
    error::{Error, Result},
};
use serde::Deserialize;
#[derive(Debug)]
pub struct ProviderCheck {
    pub model_available: bool,
}
#[derive(Deserialize)]
struct Models {
    data: Vec<Model>,
}
#[derive(Deserialize)]
struct Model {
    id: String,
}
pub async fn check_api(config: &Config) -> Result<ProviderCheck> {
    let key = std::env::var("EVREN_API_KEY")
        .map_err(|_| Error::Provider("EVREN_API_KEY is not set".into()))?;
    let url = format!("{}/models", config.evren_endpoint.trim_end_matches('/'));
    let response = reqwest::Client::new()
        .get(url)
        .bearer_auth(key)
        .send()
        .await
        .map_err(|_| Error::Provider("EVREN API is unreachable".into()))?;
    if !response.status().is_success() {
        return Err(Error::Provider(format!(
            "EVREN API returned HTTP {}",
            response.status()
        )));
    }
    let models: Models = response
        .json()
        .await
        .map_err(|_| Error::Provider("EVREN API returned invalid model data".into()))?;
    Ok(ProviderCheck {
        model_available: models.data.into_iter().any(|m| m.id == config.evren_model),
    })
}
