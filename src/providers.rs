use crate::{Error, Result};
use reqwest::{Client, Url};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{env, time::Duration};

#[derive(Clone, Copy, PartialEq, Debug, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Provider {
    Llama,
    Ollama,
    Api,
}

#[derive(Clone, Serialize, Deserialize)]
pub struct Connection {
    pub id: String,
    pub name: String,
    pub kind: Provider,
    pub url: String,
    #[serde(skip_serializing, default)]
    pub api_key: String,
}

impl Connection {
    pub fn validate(&self) -> Result<()> {
        if self.name.trim().is_empty()
            || self.name.len() > 60
            || self.name.chars().any(char::is_control)
        {
            return Err(Error::bad("Nombre de conexión inválido"));
        }
        let url = Url::parse(&self.url).map_err(|_| Error::bad("URL de proveedor inválida"))?;
        if url.host().is_none()
            || url.query().is_some()
            || url.fragment().is_some()
            || !url.username().is_empty()
            || url.password().is_some()
            || self.api_key.len() > 4096
        {
            return Err(Error::bad("URL o clave de proveedor inválida"));
        }
        match self.kind {
            Provider::Api if url.scheme() != "https" => {
                return Err(Error::bad("La API requiere HTTPS"));
            }
            Provider::Llama | Provider::Ollama
                if url.scheme() != "http"
                    || !matches!(
                        url.host_str(),
                        Some("127.0.0.1" | "localhost" | "[::1]" | "::1")
                    ) =>
            {
                return Err(Error::bad(
                    "El proveedor local debe usar localhost por HTTP",
                ));
            }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Clone)]
pub struct Engines {
    client: Client,
    api: Option<Url>,
}

pub struct Output {
    pub text: String,
    pub tokens: Option<u64>,
}

impl Engines {
    pub fn new() -> std::result::Result<Self, Box<dyn std::error::Error>> {
        let api = env::var("HYBRID_API_URL")
            .ok()
            .map(|url| Url::parse(&url))
            .transpose()?;
        if let Some(url) = &api
            && (url.scheme() != "https"
                || url.host().is_none()
                || url.query().is_some()
                || url.fragment().is_some()
                || !url.username().is_empty()
                || url.password().is_some())
        {
            return Err(
                "HYBRID_API_URL requiere una URL base HTTPS sin credenciales ni parámetros".into(),
            );
        }
        let client = Client::builder()
            .no_proxy()
            .redirect(reqwest::redirect::Policy::none())
            .connect_timeout(Duration::from_secs(4))
            .timeout(Duration::from_secs(180))
            .build()?;
        Ok(Self { client, api })
    }
    pub fn api_host(&self) -> Option<&str> {
        self.api.as_ref()?.host_str()
    }

    async fn request(
        &self,
        provider: Provider,
        connection: Option<&Connection>,
        payload: Option<Value>,
    ) -> Result<Value> {
        let (base, key) = match provider {
            Provider::Llama => ("http://127.0.0.1:8080/v1", "HYBRID_LLAMA_KEY"),
            Provider::Ollama => ("http://127.0.0.1:11434/api", "HYBRID_OLLAMA_KEY"),
            Provider::Api => (
                if connection.is_some() {
                    ""
                } else {
                    self.api
                        .as_ref()
                        .ok_or(Error::bad("API desactivada"))?
                        .as_str()
                        .trim_end_matches('/')
                },
                "HYBRID_API_KEY",
            ),
        };
        let path = match (provider, payload.is_some()) {
            (Provider::Ollama, true) => "chat",
            (Provider::Ollama, false) => "tags",
            (_, true) => "chat/completions",
            (_, false) => "models",
        };
        let base = connection.map(|c| c.url.as_str()).unwrap_or(base);
        let url = format!("{}/{path}", base.trim_end_matches('/'));
        let mut req = if let Some(body) = payload {
            self.client.post(url).json(&body)
        } else {
            self.client.get(url).timeout(Duration::from_secs(6))
        };
        if connection.is_some_and(|c| {
            Url::parse(&c.url)
                .ok()
                .and_then(|u| u.host_str().map(str::to_owned))
                .as_deref()
                == Some("api.anthropic.com")
        }) {
            req = req.header("anthropic-version", "2026-10-21");
        }
        if let Some(token) = connection
            .map(|c| c.api_key.as_str())
            .filter(|s| !s.is_empty())
        {
            req = req.bearer_auth(token);
        } else if connection.is_none()
            && let Ok(token) = env::var(key)
        {
            req = req.bearer_auth(token);
        }
        let mut res = req.send().await.map_err(|e| {
            if e.is_timeout() {
                Error::bad("Tiempo de espera agotado")
            } else {
                Error::bad("Sin conexión con el proveedor")
            }
        })?;
        if !res.status().is_success() {
            return Err(Error::bad(
                "El proveedor rechazó la petición. Revisa modelo, contexto y credenciales.",
            ));
        }
        let mut bytes = Vec::new();
        while let Some(chunk) = res
            .chunk()
            .await
            .map_err(|_| Error::bad("Respuesta interrumpida"))?
        {
            if bytes.len() + chunk.len() > 2_097_152 {
                return Err(Error::bad("Respuesta demasiado grande"));
            }
            bytes.extend_from_slice(&chunk);
        }
        serde_json::from_slice(&bytes).map_err(|_| Error::bad("Respuesta de modelo inválida"))
    }

    pub async fn models(&self, p: Provider, connection: Option<&Connection>) -> Result<Vec<Value>> {
        let body = self.request(p, connection, None).await?;
        let (list, id) = if p == Provider::Ollama {
            ("models", "name")
        } else {
            ("data", "id")
        };
        let mut models:Vec<_>=body[list].as_array().ok_or(Error::bad("Catálogo no compatible"))?
            .iter().filter_map(|m|{
                let name=m[id].as_str()?;
                if name.is_empty() || name.len()>180 {return None;}
                Some(json!({"name":name,"loaded":m.pointer("/status/value").and_then(Value::as_str)==Some("loaded"),"context":m["context_length"].as_u64()}))
            }).take(500).collect();
        models.sort_by_key(|m| m["loaded"] != true);
        Ok(models)
    }

    pub async fn run(
        &self,
        p: Provider,
        connection: Option<&Connection>,
        model: &str,
        role: &str,
        prompt: &str,
        limit: u32,
    ) -> Result<Output> {
        let mut body = json!({"model":model,"stream":false,"messages":[
            {"role":"system","content":format!("Tu función en el equipo es {role}. Responde con el resultado de la tarea en el idioma del usuario. No tienes acceso a archivos ni herramientas.")},
            {"role":"user","content":prompt}]});
        match p {
            Provider::Ollama => {
                body["options"] = json!({"num_predict":limit});
            }
            Provider::Llama => {
                body["max_tokens"] = json!(limit);
                body["chat_template_kwargs"] = json!({"enable_thinking":false});
            }
            Provider::Api => body["max_tokens"] = json!(limit),
        }
        let res = self.request(p, connection, Some(body)).await?;
        parse(p, &res)
    }
}

fn parse(p: Provider, res: &Value) -> Result<Output> {
    let (path, tokens) = if p == Provider::Ollama {
        (
            "/message/content",
            res["prompt_eval_count"]
                .as_u64()
                .zip(res["eval_count"].as_u64())
                .and_then(|(a, b)| a.checked_add(b)),
        )
    } else {
        (
            "/choices/0/message/content",
            res.pointer("/usage/total_tokens").and_then(Value::as_u64),
        )
    };
    let text = res
        .pointer(path)
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or(Error::bad(
            "Sin respuesta final. Comprueba el modelo o aumenta el límite de salida.",
        ))?;
    if text.len() > 65536 {
        return Err(Error::bad("Resultado demasiado grande"));
    }
    Ok(Output {
        text: text.into(),
        tokens,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn connection_urls_require_local_http_or_remote_https() {
        let mut c = Connection {
            id: String::new(),
            name: "Local".into(),
            kind: Provider::Ollama,
            url: "http://127.0.0.1:11434/api".into(),
            api_key: String::new(),
        };
        assert!(c.validate().is_ok());
        c.url = "http://192.168.1.1:11434/api".into();
        assert!(c.validate().is_err());
        c.kind = Provider::Api;
        assert!(c.validate().is_err());
        c.url = "https://example.com/v1".into();
        assert!(c.validate().is_ok());
    }
    #[test]
    fn response_formats() {
        let llama = json!({"choices":[{"message":{"content":"Hola"}}],"usage":{"total_tokens":25}});
        let ollama = json!({"message":{"content":"Hola"},"prompt_eval_count":21,"eval_count":4});
        for (p, v) in [(Provider::Llama, llama), (Provider::Ollama, ollama)] {
            let out = parse(p, &v).unwrap();
            assert_eq!(out.tokens, Some(25));
            assert_eq!(out.text, "Hola");
            assert!(parse(p, &json!({})).is_err());
        }
    }
}
