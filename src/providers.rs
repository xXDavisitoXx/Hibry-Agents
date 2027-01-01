use crate::{Error, Result, office::Agent, workspace::Workspace};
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
        agent: &Agent,
        connection: Option<&Connection>,
        prompt: &str,
    ) -> Result<Output> {
        let p = agent.provider;
        let model = &agent.model;
        let role = &agent.role;
        let limit = agent.limit;
        let workspace = agent
            .workspace
            .as_deref()
            .map(Workspace::open)
            .transpose()?;
        let access = if workspace.is_some() {
            "Puedes listar, leer y escribir archivos de texto dentro del workspace asignado mediante las herramientas. Usa rutas relativas. Las escrituras se aplican directamente; comprueba el contenido antes de reemplazar un archivo."
        } else {
            "No tienes acceso a archivos ni herramientas."
        };
        let mut body = json!({"model":model,"stream":false,"messages":[
            {"role":"system","content":format!("Tu función en el equipo es {role}. Responde con el resultado de la tarea en el idioma del usuario. {access}")},
            {"role":"user","content":prompt}]});
        if workspace.is_some() {
            body["tools"] = json!([
                {"type":"function","function":{"name":"list_files","description":"Lista hasta 100 entradas de una carpeta del workspace. Usa una ruta relativa o una cadena vacía para la raíz.","parameters":{"type":"object","properties":{"directory":{"type":"string"}},"required":["directory"]}}},
                {"type":"function","function":{"name":"read_file","description":"Lee un archivo de texto UTF-8 de hasta 32 KB dentro del workspace. Usa una ruta relativa.","parameters":{"type":"object","properties":{"path":{"type":"string"}},"required":["path"]}}},
                {"type":"function","function":{"name":"write_file","description":"Crea o reemplaza directamente un archivo de texto UTF-8 de hasta 32 KB dentro del workspace. Usa una ruta relativa y una carpeta existente.","parameters":{"type":"object","properties":{"path":{"type":"string"},"content":{"type":"string"}},"required":["path","content"]}}}
            ]);
        }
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
        let mut used = 0;
        let mut used_output = 0u32;
        let mut tokens = Some(0u64);
        let mut modified = Vec::<String>::new();
        loop {
            let res = self
                .request(p, connection, Some(body.clone()))
                .await
                .map_err(|e| {
                    if modified.is_empty() {
                        e
                    } else {
                        Error::bad(
                            "La tarea falló después de escribir archivos; revisa el workspace",
                        )
                    }
                })?;
            let message = if p == Provider::Ollama {
                &res["message"]
            } else {
                &res["choices"][0]["message"]
            };
            if let Some(n) = if p == Provider::Ollama {
                res["prompt_eval_count"]
                    .as_u64()
                    .zip(res["eval_count"].as_u64())
                    .and_then(|(a, b)| a.checked_add(b))
            } else {
                res.pointer("/usage/total_tokens").and_then(Value::as_u64)
            } {
                tokens = tokens.and_then(|total| total.checked_add(n));
            } else {
                tokens = None;
            }
            let calls = message["tool_calls"]
                .as_array()
                .filter(|calls| !calls.is_empty());
            let generated = if p == Provider::Ollama {
                res["eval_count"].as_u64()
            } else {
                res.pointer("/usage/completion_tokens")
                    .and_then(Value::as_u64)
            };
            if let Some(generated) = generated {
                used_output = used_output.saturating_add(generated.min(u32::MAX as u64) as u32);
            }
            let Some(calls) = calls else {
                let mut output = parse(p, &res).map_err(|e| {
                    if modified.is_empty() { e } else { Error::bad("La tarea escribió archivos pero no devolvió un resultado final; revisa el workspace") }
                })?;
                output.tokens = tokens;
                if !modified.is_empty() {
                    output.text.push_str("\n\nArchivos escritos: ");
                    output.text.push_str(&modified.join(", "));
                }
                return Ok(output);
            };
            let workspace = workspace.as_ref().ok_or(Error::bad(
                "El proveedor solicitó herramientas sin workspace",
            ))?;
            if generated.is_none() {
                return Err(Error::bad(
                    "El proveedor no informa los tokens usados por las herramientas",
                ));
            }
            let remaining = limit.saturating_sub(used_output);
            if remaining == 0 {
                return Err(Error::bad("Límite de tokens de salida alcanzado"));
            }
            if used + calls.len() > 8 {
                return Err(Error::bad("Límite de operaciones de archivos alcanzado"));
            }
            body["messages"]
                .as_array_mut()
                .ok_or(Error::internal())?
                .push(message.clone());
            for call in calls {
                used += 1;
                let name = call
                    .pointer("/function/name")
                    .and_then(Value::as_str)
                    .ok_or(Error::bad("Herramienta inválida"))?;
                let result = file_tool(workspace, call, &mut modified)
                    .unwrap_or_else(|e| json!({"error":e.to_string()}).to_string());
                let tool_message = if p == Provider::Ollama {
                    json!({"role":"tool","tool_name":name,"content":result})
                } else {
                    let id = call["id"]
                        .as_str()
                        .ok_or(Error::bad("Identificador de herramienta inválido"))?;
                    json!({"role":"tool","tool_call_id":id,"content":result})
                };
                body["messages"]
                    .as_array_mut()
                    .ok_or(Error::internal())?
                    .push(tool_message);
            }
            if p == Provider::Ollama {
                body["options"]["num_predict"] = json!(remaining);
            } else {
                body["max_tokens"] = json!(remaining);
            }
        }
    }
}

fn file_tool(workspace: &Workspace, call: &Value, modified: &mut Vec<String>) -> Result<String> {
    let name = call
        .pointer("/function/name")
        .and_then(Value::as_str)
        .ok_or(Error::bad("Herramienta inválida"))?;
    let args = match &call["function"]["arguments"] {
        Value::String(raw) => serde_json::from_str::<Value>(raw)
            .map_err(|_| Error::bad("Argumentos de herramienta inválidos"))?,
        Value::Object(_) => call["function"]["arguments"].clone(),
        _ => return Err(Error::bad("Argumentos de herramienta inválidos")),
    };
    match name {
        "list_files" => args["directory"]
            .as_str()
            .ok_or(Error::bad("Ruta de carpeta inválida"))
            .and_then(|path| workspace.list(path).map(|v| v.to_string())),
        "read_file" => args["path"]
            .as_str()
            .ok_or(Error::bad("Ruta de archivo inválida"))
            .and_then(|path| workspace.read(path)),
        "write_file" => args["path"]
            .as_str()
            .zip(args["content"].as_str())
            .ok_or(Error::bad("Ruta o contenido inválidos"))
            .and_then(|(path, content)| {
                workspace.write(path, content)?;
                if !modified.iter().any(|entry| entry == path) {
                    modified.push(path.to_owned());
                }
                Ok(format!("Archivo guardado: {path}"))
            }),
        _ => Err(Error::bad("Herramienta desconocida")),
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
    fn tool_arguments_from_ollama_and_chat_completions_write_files() {
        let directory = std::env::current_dir()
            .unwrap()
            .join(format!(".hybrid-tool-{}", crate::random()));
        std::fs::create_dir(&directory).unwrap();
        let workspace = Workspace::open(directory.to_str().unwrap()).unwrap();
        let mut modified = Vec::new();
        let ollama = json!({"function":{"name":"write_file","arguments":{"path":"answer.txt","content":"hecho"}}});
        assert!(
            file_tool(&workspace, &ollama, &mut modified)
                .unwrap()
                .contains("answer.txt")
        );
        let completions =
            json!({"function":{"name":"read_file","arguments":"{\"path\":\"answer.txt\"}"}});
        assert_eq!(
            file_tool(&workspace, &completions, &mut modified).unwrap(),
            "hecho"
        );
        assert_eq!(modified, ["answer.txt"]);
        std::fs::remove_dir_all(directory).unwrap();
    }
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
