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

    async fn request(&self, provider: Provider, payload: Option<Value>) -> Result<Value> {
        let (base, key) = match provider {
            Provider::Llama => ("http://127.0.0.1:8080/v1", "HYBRID_LLAMA_KEY"),
            Provider::Ollama => ("http://127.0.0.1:11434/api", "HYBRID_OLLAMA_KEY"),
            Provider::Api => (
                self.api
                    .as_ref()
                    .ok_or(Error::bad("API desactivada"))?
                    .as_str()
                    .trim_end_matches('/'),
                "HYBRID_API_KEY",
            ),
        };
        let path = match (provider, payload.is_some()) {
            (Provider::Ollama, true) => "chat",
            (Provider::Ollama, false) => "tags",
            (_, true) => "chat/completions",
            (_, false) => "models",
        };
        let url = format!("{base}/{path}");
        let mut req = if let Some(body) = payload {
            self.client.post(url).json(&body)
        } else {
            self.client.get(url).timeout(Duration::from_secs(6))
        };
        if let Ok(token) = env::var(key) {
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

    pub async fn models(&self, p: Provider) -> Result<Vec<Value>> {
        let body = self.request(p, None).await?;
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
        let res = self.request(p, Some(body)).await?;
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
